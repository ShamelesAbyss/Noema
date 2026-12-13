(function () {
  "use strict";

  const G = window.NoemaGenome;
  const STORAGE_KEY = "noema_habitat_state_v2";

  const state = {
    currentGenome: G.generateGenomeFromSeed(0x7e9c4a1f82b6d305n),
    currentProfile: null,
    collection: [],
    volume: 0.45,
    muted: false,
    storageLocked: false,
  };
  state.currentProfile = G.createDefaultProfile(state.currentGenome);

  const el = {
    canvas: document.getElementById("preview-canvas"),
    orgName: document.getElementById("org-name"),
    orgMeta: document.getElementById("org-meta"),
    swatch: document.getElementById("org-swatch"),
    seedDisplay: document.getElementById("seed-display"),
    seedInput: document.getElementById("seed-input"),
    nameInput: document.getElementById("name-input"),
    capPills: document.getElementById("cap-pills"),
    statusBar: document.getElementById("status-bar"),
    colList: document.getElementById("collection-list"),
    colCount: document.getElementById("col-count"),
    btnMute: document.getElementById("btn-mute"),
    volSlider: document.getElementById("vol-slider"),
  };

  function setStatus(msg, isError) {
    el.statusBar.textContent = state.storageLocked
      ? `Saved data kept unchanged. This session is not saving. ${msg}`
      : msg;
    el.statusBar.style.color = isError || state.storageLocked ? "#ff9fb0" : "#8b98b8";
  }

  function rgbStr(c, a) {
    return `rgba(${Math.round(c[0] * 255)},${Math.round(c[1] * 255)},${Math.round(c[2] * 255)},${a})`;
  }

  function renderPreview() {
    const ctx = el.canvas.getContext("2d");
    const w = el.canvas.width;
    const h = el.canvas.height;
    ctx.clearRect(0, 0, w, h);

    const g = state.currentGenome;
    const pal = g.palette;
    const cx = w * 0.5;
    const cy = h * 0.52;
    if(g.morph?.segments.length) {
      const segments=g.morph.segments,radial=["RadialMedusa","FractalLattice","TensegrityWeb"].includes(g.topology);
      const lengths=segments.map((gene)=>12+gene.length*62/255),widths=segments.map((gene)=>10+gene.width*76/255);
      const total=lengths.reduce((a,b)=>a+b,0),scale=Math.min(radial ? .42 : (w-36)/total,(h-24)/(Math.max(...widths)+100),.7);
      const positions=[];
      let cursor=cx-total*scale*.5;
      for(let i=0;i<segments.length;i++) {
        const a=radial?i/segments.length*Math.PI*2:0;
        positions.push({x:radial?cx+Math.cos(a)*32:cursor+lengths[i]*scale*.5,y:radial?cy+Math.sin(a)*32:cy+Math.sin(i*.8)*(g.topology==="SerpentineRibbon"?8:3),angle:a});
        cursor+=lengths[i]*scale;
      }
      // Preview uses the saved genes, including inherited appendage locations and sizes.
      for(const gene of g.morph.appendages) {
        const p=positions[gene.segment%positions.length],sides=gene.side===2?[-1,1]:[gene.side===0?-1:1];
        const length=(24+gene.length*110/255)*scale*.65;
        for(const side of sides) {
          ctx.save();ctx.translate(p.x,p.y);ctx.rotate(p.angle);
          ctx.strokeStyle=rgbStr(pal.secondary,.8);ctx.lineWidth=1;
          ctx.beginPath();ctx.moveTo(0,0);
          if([8,10].includes(gene.kind)) {ctx.lineTo(length*.4,side*length);ctx.lineTo(length,side*length*.4);ctx.closePath();}
          else {ctx.lineTo(length*.3,side*length*.5);ctx.lineTo(length*.1,side*length);}
          ctx.stroke();ctx.restore();
        }
      }
      const outlines=[
        [[-1,-1],[1,-1],[1,1],[-1,1]], [[-1,0],[0,-1],[1,0],[0,1]],
        [[-1,0],[-.5,-1],[.5,-1],[1,0],[.5,1],[-.5,1]],
        [[-1,-.45],[-.55,-1],[.55,-1],[1,-.45],[1,.45],[.55,1],[-.55,1],[-1,.45]],
        [[-1,-.45],[-.55,-1],[.55,-1],[1,-.45],[1,.45],[.55,1],[-.55,1],[-1,.45]],
        [[-1,-1],[0,-.55],[1,-1],[.5,0],[1,1],[0,.55],[-1,1],[-.5,0]],
        [[-1,0],[.4,-1],[1,0],[.4,1]], [[-1,-1],[1,-.55],[1,.55],[-1,1]], [[-1,-1],[1,0],[-1,1]],
      ];
      segments.forEach((gene,i)=> {
        const p=positions[i],color=G.segmentColor(g.morph,pal,i),outline=outlines[gene.outer%9];
        ctx.save();ctx.translate(p.x,p.y);ctx.rotate(p.angle+(gene.angle-128)*.5/128);
        for(let layer=0;layer<gene.layers;layer++) {
          const inset=1-layer*.18;
          ctx.beginPath();outline.forEach(([x,y],j)=> {const px=x*lengths[i]*scale*.5*inset,py=y*widths[i]*scale*.5*inset;if(j===0)ctx.moveTo(px,py);else ctx.lineTo(px,py);});ctx.closePath();
          if(layer===0){ctx.fillStyle=rgbStr(color,.05+gene.transparency*.5/255);ctx.fill();}
          ctx.strokeStyle=rgbStr(layer===0?color:pal.secondary,.95);ctx.lineWidth=layer===0?1.2:.7;ctx.stroke();
        }
        ctx.restore();
      });
      return;
    }
    const count = Math.min(8, Math.max(3, g.anatomy.segment_count));

    ctx.strokeStyle = rgbStr(pal.secondary, 0.5);
    ctx.lineWidth = 1.2;

    if (g.topology === "RadialMedusa" || g.topology === "FractalLattice" || g.topology === "TensegrityWeb") {
      const ring = 34;
      for (let i = 0; i < count; i++) {
        const a = (i / count) * Math.PI * 2;
        const nx = cx + Math.cos(a) * ring;
        const ny = cy + Math.sin(a) * ring;
        ctx.beginPath();
        ctx.moveTo(cx, cy);
        ctx.lineTo(nx, ny);
        ctx.stroke();
        ctx.strokeStyle = rgbStr(pal.primary, 0.92);
        ctx.beginPath();
        ctx.arc(nx, ny, 7, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.fillStyle = rgbStr(pal.primary, 0.22);
      ctx.strokeStyle = rgbStr(pal.accent, 0.98);
      ctx.beginPath();
      ctx.arc(cx, cy, 15, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
    } else {
      const startX = cx - (count * 12) * 0.5;
      for (let i = 0; i < count; i++) {
        const x = startX + i * 20;
        const y = cy + Math.sin(i * 0.8) * (g.topology === "SerpentineRibbon" ? 12 : 4);
        const s = Math.max(8, 18 - i * 1.1);
        ctx.strokeStyle = rgbStr(pal.secondary, 0.72);
        ctx.beginPath();
        ctx.moveTo(x, y);
        ctx.lineTo(x + 6, y - s * 1.1);
        ctx.moveTo(x, y);
        ctx.lineTo(x + 6, y + s * 1.1);
        ctx.stroke();

        ctx.fillStyle = rgbStr(pal.primary, 0.22);
        ctx.strokeStyle = rgbStr(pal.primary, 0.95);
        ctx.fillRect(x - s * 0.5, y - s * 0.5, s, s);
        ctx.strokeRect(x - s * 0.5, y - s * 0.5, s, s);
      }
    }
  }

  function renderUI() {
    const g = state.currentGenome;
    const p = state.currentProfile;
    const displayName = (p && p.custom_name) || g.species_name;

    el.orgName.textContent = displayName;
    el.orgMeta.textContent = `${G.TOPOLOGY_LABELS[g.topology] || g.topology} · ${g.sonic.timbre} (${Math.round(g.sonic.root_freq)} Hz)`;
    el.swatch.style.background = rgbStr(g.palette.primary, 1);
    el.seedDisplay.textContent = g.seed_u64_hex;
    el.nameInput.value = (p && p.custom_name) || "";

    el.capPills.innerHTML = "";
    for (const cap of g.capabilities) {
      const span = document.createElement("span");
      span.className = "cap-pill";
      span.textContent = cap.kind;
      el.capPills.appendChild(span);
    }

    el.btnMute.textContent = state.muted ? "Muted" : "Sound On";
    el.volSlider.value = String(Math.round(state.volume * 100));

    el.colCount.textContent = String(state.collection.length);
    el.colList.innerHTML = "";
    state.collection.forEach((item, idx) => {
      const li = document.createElement("li");
      li.className = "col-item";

      const main = document.createElement("div");
      main.className = "col-main";
      main.addEventListener("click", () => {
        try {
          const parsed = G.parseBundleJson(item.rawJson);
          state.currentGenome = parsed.genome;
          state.currentProfile = parsed.profile;
          renderUI();
          saveStorage();
          setStatus(`Loaded companion ${parsed.profile.custom_name || parsed.genome.species_name}`);
        } catch (err) {
          setStatus(err.message, true);
        }
      });

      const title = document.createElement("div");
      title.className = "col-title";
      title.textContent = `${item.name} · ${G.TOPOLOGY_LABELS[item.topology] || item.topology}`;
      const seed = document.createElement("div");
      seed.className = "col-seed";
      seed.textContent = item.seedHex;
      main.append(title, seed);

      const del = document.createElement("button");
      del.className = "mini-btn";
      del.textContent = "×";
      del.title = "Remove from collection";
      del.addEventListener("click", () => {
        state.collection.splice(idx, 1);
        saveStorage();
        renderUI();
      });

      li.append(main, del);
      el.colList.appendChild(li);
    });

    renderPreview();
  }

  function saveStorage() {
    if (state.storageLocked || !chrome || !chrome.storage || !chrome.storage.local) return;
    const activeBundle = G.createSpecimenBundle(state.currentGenome, state.currentProfile);
    chrome.storage.local.set({
      [STORAGE_KEY]: {
        activeJson: G.stringifyBundle(activeBundle),
        collection: state.collection,
        volume: state.volume,
        muted: state.muted,
      },
    });
  }

  function loadStorage() {
    if (!chrome || !chrome.storage || !chrome.storage.local) {
      renderUI();
      return;
    }
    chrome.storage.local.get([STORAGE_KEY], (res) => {
      const saved = res && res[STORAGE_KEY];
      let storageError;
      if (saved) {
        if (saved.activeJson) {
          try {
            const parsed = G.parseBundleJson(saved.activeJson);
            state.currentGenome = parsed.genome;
            state.currentProfile = parsed.profile;
          } catch (err) {
            state.storageLocked = true;
            storageError = err.message;
          }
        }
        if (Array.isArray(saved.collection)) state.collection = saved.collection;
        if (typeof saved.volume === "number") state.volume = saved.volume;
        if (typeof saved.muted === "boolean") state.muted = saved.muted;
      }
      renderUI();
      if (storageError) setStatus(storageError, true);
    });
  }

  async function withActiveTab(callback) {
    try {
      const tabs = await chrome.tabs.query({ active: true, currentWindow: true });
      const tab = tabs && tabs[0];
      if (!tab || !tab.id) {
        setStatus("No active browser tab found.", true);
        return;
      }
      const url = tab.url || "";
      if (!/^https?:\/\/|^file:\/\//i.test(url)) {
        setStatus("Unsupported page (restricted browser or internal URL).", true);
        return;
      }
      await callback(tab);
    } catch (err) {
      setStatus(`Cannot access tab: ${err.message || err}`, true);
    }
  }

  async function ensureInjected(tabId) {
    await chrome.scripting.executeScript({
      target: { tabId },
      files: [
        "src/genome.js",
        "src/dom_habitat.js",
        "src/audio_web.js",
        "src/sim_overlay.js",
      ],
    });
  }

  document.getElementById("btn-release").addEventListener("click", () => {
    withActiveTab(async (tab) => {
      await ensureInjected(tab.id);
      await chrome.tabs.sendMessage(tab.id, {
        type: "NOEMA_AUDIO",
        volume: state.volume,
        muted: state.muted,
      });
      const res = await chrome.tabs.sendMessage(tab.id, {
        type: "NOEMA_RELEASE",
        genome: state.currentGenome,
        profile: state.currentProfile,
      });
      setStatus(`Released ${state.currentProfile.custom_name || state.currentGenome.species_name} (${res.count} active on page)`);
    });
  });

  document.getElementById("btn-recall").addEventListener("click", () => {
    withActiveTab(async (tab) => {
      try {
        await chrome.tabs.sendMessage(tab.id, { type: "NOEMA_RECALL" });
        setStatus("Recalled all organisms and restored page cleanly.");
      } catch (_) {
        setStatus("No active NOEMA overlay on this tab.");
      }
    });
  });

  document.getElementById("btn-random").addEventListener("click", () => {
    const seed = G.randomSeed64();
    state.currentGenome = G.generateGenomeFromSeed(seed);
    state.currentProfile = G.createDefaultProfile(state.currentGenome);
    saveStorage();
    renderUI();
    setStatus(`Generated ${state.currentGenome.seed_u64_hex}`);
  });

  document.getElementById("btn-mutate").addEventListener("click", () => {
    const childSeed = G.randomSeed64();
    state.currentGenome = G.mutateGenome(state.currentGenome, 0.45, childSeed);
    state.currentProfile = G.createDefaultProfile(state.currentGenome);
    saveStorage();
    renderUI();
    setStatus(`Mutated descendant ${state.currentGenome.seed_u64_hex}`);
  });

  document.getElementById("btn-crossbreed").addEventListener("click", () => {
    let mate = null;
    if (state.collection.length > 0) {
      const pick = state.collection.find((c) => c.seedHex !== state.currentGenome.seed_u64_hex) || state.collection[0];
      try {
        mate = G.parseBundleJson(pick.rawJson).genome;
      } catch (err) {
        setStatus(err.message, true);
        return;
      }
    } else {
      mate = G.generateGenomeFromSeed(G.randomSeed64());
    }
    state.currentGenome = G.crossbreedGenomes(state.currentGenome, mate, G.randomSeed64());
    state.currentProfile = G.createDefaultProfile(state.currentGenome);
    saveStorage();
    renderUI();
    setStatus(`Crossbred descendant ${state.currentGenome.seed_u64_hex}`);
  });

  document.getElementById("btn-copy-seed").addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(state.currentGenome.seed_u64_hex);
      setStatus(`Copied ${state.currentGenome.seed_u64_hex}`);
    } catch (_) {
      setStatus(`Seed: ${state.currentGenome.seed_u64_hex}`);
    }
  });

  document.getElementById("btn-load-seed").addEventListener("click", () => {
    try {
      const parsed = G.parseSeedInput(el.seedInput.value);
      const requestedHex=G.formatHexSeed(parsed.seed);
      let restored=false;
      if(requestedHex===state.currentGenome.seed_u64_hex) {
        restored=true;
      } else {
        const saved=state.collection.find((item)=> {
          try {return G.formatHexSeed(G.parseSeedInput(item.seedHex).seed)===requestedHex;}catch(_){return false;}
        });
        if(saved) {
          const specimen=G.parseBundleJson(saved.rawJson);
          state.currentGenome=specimen.genome;state.currentProfile=specimen.profile;restored=true;
        } else {
          state.currentGenome=parsed.kind==="founding"?G.generateFoundingGenome(parsed.catalogId):G.generateGenomeFromSeed(parsed.seed);
          state.currentProfile=G.createDefaultProfile(state.currentGenome);
        }
      }
      saveStorage();
      renderUI();
      setStatus(`${restored?"Restored saved DNA":"Generated"} ${state.currentGenome.seed_u64_hex}`);
    } catch (err) {
      setStatus(err.message, true);
    }
  });

  document.getElementById("btn-rename").addEventListener("click", () => {
    const name = el.nameInput.value.trim();
    state.currentProfile.custom_name = name || null;
    saveStorage();
    renderUI();
    setStatus(name ? `Named companion '${name}'` : "Cleared custom name");
  });

  document.getElementById("btn-save").addEventListener("click", () => {
    const bundle = G.createSpecimenBundle(state.currentGenome, state.currentProfile);
    const rawJson = G.stringifyBundle(bundle);
    const entry = {
      seedHex: state.currentGenome.seed_u64_hex,
      name: state.currentProfile.custom_name || state.currentGenome.species_name,
      topology: state.currentGenome.topology,
      rawJson,
    };
    const existingIdx = state.collection.findIndex((c) => c.seedHex === entry.seedHex);
    if (existingIdx >= 0) state.collection[existingIdx] = entry;
    else state.collection.unshift(entry);
    saveStorage();
    renderUI();
    setStatus(`Saved ${entry.name} to personal collection.`);
  });

  document.getElementById("btn-export").addEventListener("click", () => {
    const bundle = G.createSpecimenBundle(state.currentGenome, state.currentProfile);
    const blob = new Blob([G.stringifyBundle(bundle)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${state.currentGenome.seed_u64_hex}.noema.json`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    setStatus(`Exported ${state.currentGenome.seed_u64_hex}.noema.json`);
  });

  document.getElementById("file-import").addEventListener("change", async (e) => {
    const file = e.target.files && e.target.files[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = G.parseBundleJson(text);
      state.currentGenome = parsed.genome;
      state.currentProfile = parsed.profile;
      saveStorage();
      renderUI();
      setStatus(`Imported ${parsed.profile.custom_name || parsed.genome.species_name}`);
    } catch (err) {
      setStatus(err.message, true);
    }
    e.target.value = "";
  });

  el.btnMute.addEventListener("click", () => {
    state.muted = !state.muted;
    saveStorage();
    renderUI();
    withActiveTab(async (tab) => {
      try {
        await chrome.tabs.sendMessage(tab.id, { type: "NOEMA_AUDIO", muted: state.muted });
      } catch (_) {}
    });
  });

  el.volSlider.addEventListener("input", () => {
    state.volume = Number(el.volSlider.value) / 100;
    saveStorage();
    withActiveTab(async (tab) => {
      try {
        await chrome.tabs.sendMessage(tab.id, { type: "NOEMA_AUDIO", volume: state.volume });
      } catch (_) {}
    });
  });

  loadStorage();
})();
