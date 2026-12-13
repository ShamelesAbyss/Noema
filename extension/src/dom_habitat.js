// Safe, non-destructive visible DOM geometry scanner for NOEMA organisms.
// Never mutates remote page DOM text, never triggers actions, and strictly skips sensitive inputs.
(function (globalScope) {
  "use strict";

  const SENSITIVE_SELECTOR = [
    "input",
    "textarea",
    "select",
    "button",
    "form",
    "option",
    "script",
    "style",
    "noscript",
    "svg",
    "canvas",
    "iframe",
    "code",
    "pre",
    "[contenteditable]",
    "[contenteditable='true']",
    "[type='password']",
    "[autocomplete*='cc-']",
    "[data-sensitive]",
    "[hidden]",
    "[inert]",
    "[aria-hidden='true']",
    "#noema-habitat-host",
  ].join(",");

  // Memoize only within one scan. Re-read styles for a carried image before display.
  function isSensitiveElement(el, cache = new WeakMap()) {
    if (!el || el.nodeType !== 1) return true;
    const visited = [];
    let hidden = false;
    for (let node = el; node; node = node.parentElement) {
      if (cache.has(node)) {
        hidden = cache.get(node);
        break;
      }
      visited.push(node);
      const style = globalScope.getComputedStyle ? globalScope.getComputedStyle(node) : null;
      if (node.matches(SENSITIVE_SELECTOR) || (style && (
        style.display === "none" ||
        style.visibility !== "visible" ||
        Number(style.opacity) <= 0.01 ||
        style.contentVisibility === "hidden"
      ))) {
        // Only this node and its descendants inherit the exclusion.
        hidden = true;
        break;
      }
    }
    for (const node of visited) cache.set(node, hidden);
    return hidden;
  }

  function budget(value, fallback) {
    return Number.isFinite(value) ? Math.max(0, Math.min(fallback, Math.floor(value))) : fallback;
  }

  function scanVisibleHabitat(options) {
    const opts = options || {};
    const maxWords = budget(opts.maxWords, 220);
    const maxHeadings = budget(opts.maxHeadings, 24);
    const maxImages = budget(opts.maxImages, 16);
    const maxLinks = budget(opts.maxLinks, 40);

    const vw = globalScope.innerWidth || 1280;
    const vh = globalScope.innerHeight || 800;
    const margin = 80;
    const sensitiveCache = new WeakMap();
    const isExcluded = (el) => isSensitiveElement(el, sensitiveCache);

    const words = [];
    const headings = [];
    const links = [];
    const images = [];

    const doc = globalScope.document;
    if (!doc || !doc.body) {
      return { words, headings, links, images, vw, vh };
    }

    // 1. Headings (ledges & structural landmarks)
    const headingEls = doc.querySelectorAll("h1, h2, h3, h4");
    for (let index = 0; index < Math.min(headingEls.length, 1024); index++) {
      const el = headingEls[index];
      if (headings.length >= maxHeadings) break;
      if (isExcluded(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 20 && r.height > 8 && r.bottom >= -margin && r.top <= vh + margin) {
        headings.push({
          x: r.left,
          y: r.top,
          w: r.width,
          h: r.height,
        });
      }
    }

    // 2. Hyperlinks (navigation beacons)
    const linkEls = doc.querySelectorAll("a[href]");
    for (let index = 0; index < Math.min(linkEls.length, 1024); index++) {
      const el = linkEls[index];
      if (links.length >= maxLinks) break;
      if (isExcluded(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 12 && r.height > 8 && r.bottom >= 0 && r.top <= vh && r.right >= 0 && r.left <= vw) {
        links.push({
          x: r.left + r.width * 0.5,
          y: r.top + r.height * 0.5,
          w: r.width,
          h: r.height,
        });
      }
    }

    // 3. Visible Images (safe non-destructive visual proxies)
    const imgEls = doc.querySelectorAll("img");
    for (let index = 0; index < Math.min(imgEls.length, 1024); index++) {
      const img = imgEls[index];
      if (images.length >= maxImages) break;
      if (isExcluded(img)) continue;
      const r = img.getBoundingClientRect();
      if (
        r.width >= 36 &&
        r.height >= 36 &&
        r.bottom >= -margin &&
        r.top <= vh + margin &&
        r.right >= 0 &&
        r.left <= vw
      ) {
        images.push({
          x: r.left + r.width * 0.5,
          y: r.top + r.height * 0.5,
          w: Math.min(r.width, 160),
          h: Math.min(r.height, 120),
          aspect: r.width / Math.max(1, r.height),
          el: img,
        });
      }
    }

    // 4. Visible Words via Range bounding rects (zero DOM mutation!)
    // Count all visited nodes, including pruned or offscreen ones, so huge
    // documents cannot monopolize an animation frame.
    let visited = 0;
    const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, {
      acceptNode(node) {
        if (++visited >= 3000) return NodeFilter.FILTER_ACCEPT;
        if (node.nodeType === 1 && isExcluded(node)) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      },
    });

    const range = doc.createRange();
    let textNode;
    let ranges = 0;
    while (visited < 3000 && ranges < 3000 && words.length < maxWords && (textNode = walker.nextNode())) {
      if (visited >= 3000) break;
      if (textNode.nodeType !== 3 || !textNode.parentElement || isExcluded(textNode.parentElement)) continue;
      const parentRect = textNode.parentElement.getBoundingClientRect();
      if (parentRect.bottom < -margin || parentRect.top > vh + margin || parentRect.width < 4) {
        continue;
      }
      const val = textNode.nodeValue.slice(0, 4096);
      const wordRegex = /[A-Za-z0-9\u00C0-\u024F'-]{2,}/g;
      let match;
      while (ranges++ < 3000 && (match = wordRegex.exec(val)) && words.length < maxWords) {
        try {
          range.setStart(textNode, match.index);
          range.setEnd(textNode, match.index + match[0].length);
          const rect = range.getBoundingClientRect();
          if (
            rect.width >= 8 &&
            rect.height >= 8 &&
            rect.height <= 64 &&
            rect.bottom >= 8 &&
            rect.top <= vh - 8 &&
            rect.right >= 0 &&
            rect.left <= vw
          ) {
            const isLink = Boolean(textNode.parentElement.closest("a[href]"));
            words.push({
              text: match[0].slice(0, 64),
              x: rect.left + rect.width * 0.5,
              y: rect.top + rect.height * 0.5,
              w: rect.width,
              h: rect.height,
              isLink,
              pluckedUntil: 0,
              tethered: false,
            });
          }
        } catch (_) {
          // Ignore transient range errors during rapid page layout changes
        }
      }
    }

    return { words, headings, links, images, vw, vh };
  }

  globalScope.NoemaHabitat = {
    scanVisibleHabitat,
    isSensitiveElement,
  };
})(typeof globalThis !== "undefined" ? globalThis : window);
