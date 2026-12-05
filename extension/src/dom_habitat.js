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
    "#noema-habitat-host",
  ].join(",");

  function isSensitiveElement(el) {
    if (!el || el.nodeType !== 1) return true;
    if (el.closest(SENSITIVE_SELECTOR)) return true;
    const style = globalScope.getComputedStyle ? globalScope.getComputedStyle(el) : null;
    if (style && (style.display === "none" || style.visibility === "hidden" || style.opacity === "0")) {
      return true;
    }
    return false;
  }

  function scanVisibleHabitat(options) {
    const opts = options || {};
    const maxWords = opts.maxWords || 220;
    const maxHeadings = opts.maxHeadings || 24;
    const maxImages = opts.maxImages || 16;
    const maxLinks = opts.maxLinks || 40;

    const vw = globalScope.innerWidth || 1280;
    const vh = globalScope.innerHeight || 800;
    const margin = 80;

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
    for (const el of headingEls) {
      if (headings.length >= maxHeadings) break;
      if (isSensitiveElement(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 20 && r.height > 8 && r.bottom >= -margin && r.top <= vh + margin) {
        headings.push({
          x: r.left,
          y: r.top,
          w: r.width,
          h: r.height,
          text: (el.textContent || "").trim().slice(0, 64),
        });
      }
    }

    // 2. Hyperlinks (navigation beacons)
    const linkEls = doc.querySelectorAll("a[href]");
    for (const el of linkEls) {
      if (links.length >= maxLinks) break;
      if (isSensitiveElement(el)) continue;
      const r = el.getBoundingClientRect();
      if (r.width > 12 && r.height > 8 && r.bottom >= 0 && r.top <= vh && r.right >= 0 && r.left <= vw) {
        links.push({
          x: r.left + r.width * 0.5,
          y: r.top + r.height * 0.5,
          w: r.width,
          h: r.height,
          text: (el.textContent || "").trim().slice(0, 40),
        });
      }
    }

    // 3. Visible Images (safe non-destructive visual proxies)
    const imgEls = doc.querySelectorAll("img");
    for (const img of imgEls) {
      if (images.length >= maxImages) break;
      if (isSensitiveElement(img)) continue;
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
          alt: (img.alt || "image").trim().slice(0, 28),
          el: img,
        });
      }
    }

    // 4. Visible Words via Range bounding rects (zero DOM mutation!)
    const walker = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const parent = node.parentElement;
        if (!parent || isSensitiveElement(parent)) return NodeFilter.FILTER_REJECT;
        if (!node.nodeValue || !node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      },
    });

    const range = doc.createRange();
    let textNode;
    while ((textNode = walker.nextNode()) && words.length < maxWords) {
      const parentRect = textNode.parentElement.getBoundingClientRect();
      if (parentRect.bottom < -margin || parentRect.top > vh + margin || parentRect.width < 4) {
        continue;
      }
      const val = textNode.nodeValue;
      const wordRegex = /[A-Za-z0-9\u00C0-\u024F'-]{2,}/g;
      let match;
      while ((match = wordRegex.exec(val)) && words.length < maxWords) {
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
              text: match[0],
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
  };
})(typeof globalThis !== "undefined" ? globalThis : window);
