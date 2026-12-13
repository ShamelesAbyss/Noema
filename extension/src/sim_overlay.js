// NOEMA Browser Habitat Overlay — non-destructive Shadow-DOM canvas simulation
// interacting with live visible webpage geometry (words, headings, links, images).
(function (globalScope) {
  "use strict";

  if (globalScope.__NOEMA_HABITAT__) {
    return;
  }

  const HOST_ID = "noema-habitat-host";
  const tau = Math.PI * 2;

  function rgbCss(rgb, alpha) {
    const r = Math.round(Math.max(0, Math.min(1, rgb[0])) * 255);
    const g = Math.round(Math.max(0, Math.min(1, rgb[1])) * 255);
    const b = Math.round(Math.max(0, Math.min(1, rgb[2])) * 255);
    return `rgba(${r},${g},${b},${alpha})`;
  }

  function lerp(a, b, t) {
    return a + (b - a) * t;
  }

  function lerpAngle(a, b, t) {
    let diff = (b - a) % tau;
    if (diff > Math.PI) diff -= tau;
    else if (diff < -Math.PI) diff += tau;
    return a + diff * t;
  }

  function hasCap(genome, kind) {
    return (genome.capabilities || []).find((c) => c.kind === kind);
  }


  const MORPH_OUTLINES = [
    [[-1,-1],[1,-1],[1,1],[-1,1]],
    [[-1,0],[0,-1],[1,0],[0,1]],
    [[-1,0],[-.5,-1],[.5,-1],[1,0],[.5,1],[-.5,1]],
    [[-1,-.45],[-.55,-1],[.55,-1],[1,-.45],[1,.45],[.55,1],[-.55,1],[-1,.45]],
    [[-1,-.45],[-.55,-1],[.55,-1],[1,-.45],[1,.45],[.55,1],[-.55,1],[-1,.45]],
    [[-1,-1],[0,-.55],[1,-1],[.5,0],[1,1],[0,.55],[-1,1],[-.5,0]],
    [[-1,0],[.4,-1],[1,0],[.4,1]],
    [[-1,-1],[1,-.55],[1,.55],[-1,1]],
    [[-1,-1],[1,0],[-1,1]],
  ];
  function drawMorphSegment(ctx,n,gene,color,inner) {
    const outline=MORPH_OUTLINES[gene.outer%9];
    ctx.lineWidth=1.6;
    for(let layer=0;layer<gene.layers;layer++) {
      const scale=1-layer*.18;
      ctx.beginPath();
      outline.forEach(([x,y],i)=> { const px=x*n.l*.5*scale,py=y*n.w*.5*scale; if(i===0)ctx.moveTo(px,py);else ctx.lineTo(px,py); });
      ctx.closePath();
      if(layer===0) { ctx.fillStyle=rgbCss(color,.05+gene.transparency*.5/255);ctx.fill(); }
      ctx.strokeStyle=rgbCss(layer===0?color:inner,.9);ctx.stroke();
    }
    ctx.strokeStyle=rgbCss(inner,.8);ctx.lineWidth=.8;
    for(let i=0;i<gene.partition;i++) {
      const x=(-.75+1.5*(i+1)/(gene.partition+1))*n.l*.5;
      ctx.beginPath();ctx.moveTo(x,-n.w*.325);ctx.lineTo(x,n.w*.325);ctx.stroke();
    }
    for(let i=0;i<gene.organelle;i++) {
      const t=i*2.39996;
      ctx.beginPath();ctx.arc(Math.cos(t)*n.l*.25,Math.sin(t)*n.w*.25,2+gene.density,0,tau);ctx.stroke();
    }
    ctx.fillStyle=rgbCss(color,.95);
    for(let i=0;i<gene.sensory;i++) {
      const t=(i+.5)/gene.sensory*tau;
      ctx.beginPath();ctx.arc(Math.cos(t)*n.l*.45,Math.sin(t)*n.w*.45,2,0,tau);ctx.fill();
    }
  }

  function createRig(genome, spawnX, spawnY) {
    const scale = Math.max(0.65, Math.min(1.45, genome.anatomy.base_scale || 1.0)) * 0.72;
    const count = Math.max(2, Math.min(18, genome.morph?.segments.length || genome.anatomy.segment_count || 6));
    const topo = genome.topology;
    const nodes = [];
    const links = [];

    if (topo === "RadialMedusa" || topo === "FractalLattice" || topo === "TensegrityWeb") {
      nodes.push({
        x: spawnX,
        y: spawnY,
        vx: 0,
        vy: 0,
        ang: 0,
        w: 32 * scale,
        l: 32 * scale,
        excite: 0,
        localAngle: 0,
        localR: 0,
        level: 0,
        parent: -1,
      });
      const ringCount = topo === "RadialMedusa" ? Math.max(5, Math.min(8, count)) : 5;
      const ringR = 34 * scale;
      for (let i = 0; i < ringCount; i++) {
        const a = (i / ringCount) * tau;
        nodes.push({
          x: spawnX + Math.cos(a) * ringR,
          y: spawnY + Math.sin(a) * ringR,
          vx: 0,
          vy: 0,
          ang: a,
          w: 16 * scale,
          l: 18 * scale,
          excite: 0,
          localAngle: a,
          localR: ringR,
          level: 1,
          parent: 0,
        });
        links.push({ a: 0, b: i + 1, kind: topo === "TensegrityWeb" ? "strut" : "filament" });
        links.push({ a: i + 1, b: ((i + 1) % ringCount) + 1, kind: "tendon" });
      }
    } else if (topo === "BranchingDendrite" || topo === "AsymmetricAutomaton") {
      nodes.push({
        x: spawnX,
        y: spawnY,
        vx: 0,
        vy: 0,
        ang: Math.PI,
        w: 28 * scale,
        l: 28 * scale,
        excite: 0,
        localAngle: 0,
        localR: 0,
        level: 0,
        parent: -1,
      });
      const subCount = Math.min(8, count);
      for (let i = 1; i < subCount; i++) {
        const parent = Math.floor((i - 1) / 2);
        const side = i % 2 === 0 ? 1 : -1;
        const a = side * (0.62 + (i * 0.14)) + (genome.anatomy.asymmetry_bias || 0) * 0.35;
        const r = (28 - Math.min(12, i * 2)) * scale;
        nodes.push({
          x: nodes[parent].x + Math.cos(a) * r,
          y: nodes[parent].y + Math.sin(a) * r,
          vx: 0,
          vy: 0,
          ang: a,
          w: Math.max(10, 22 - i * 1.5) * scale,
          l: Math.max(11, 22 - i * 1.5) * scale,
          excite: 0,
          localAngle: a,
          localR: r,
          level: 1,
          parent,
        });
        links.push({ a: parent, b: i, kind: "strut" });
      }
    } else if (topo === "PolyCoreColony") {
      const cores = Math.max(2, Math.min(4, genome.anatomy.colony_cores || 3));
      const total = Math.max(cores + 2, Math.min(10, count));
      for (let i = 0; i < total; i++) {
        const isCore = i < cores;
        const a = (i / total) * tau;
        const r = i === 0 ? 0 : isCore ? 34 * scale : 24 * scale;
        const parent = isCore ? (i === 0 ? -1 : 0) : i % cores;
        nodes.push({
          x: spawnX + Math.cos(a) * r,
          y: spawnY + Math.sin(a) * r,
          vx: 0,
          vy: 0,
          ang: a,
          w: (isCore ? 24 : 13) * scale,
          l: (isCore ? 24 : 13) * scale,
          excite: 0,
          localAngle: a,
          localR: r,
          level: isCore ? 0 : 1,
          parent,
        });
        if (parent >= 0) links.push({ a: parent, b: i, kind: "filament" });
      }
    } else {
      // ArthropodChain & SerpentineRibbon
      const isSerp = topo === "SerpentineRibbon";
      let ax = 0;
      for (let i = 0; i < count; i++) {
        const frac = i / Math.max(1, count);
        const taper = 1.0 - frac * 0.48;
        const w = Math.max(10, (isSerp ? 20 : 26) * scale * taper);
        const l = Math.max(11, (isSerp ? 18 : 22) * scale * taper);
        nodes.push({
          x: spawnX + ax,
          y: spawnY,
          vx: 0,
          vy: 0,
          ang: Math.PI,
          w,
          l,
          excite: 0,
          localAngle: 0,
          localR: l * 0.85,
          level: 0,
          parent: i - 1,
        });
        ax += l * 0.86;
        if (i > 0) links.push({ a: i - 1, b: i, kind: "strut" });
      }
    }

    // Articulated IK limbs
    const limbs = [];
    const pairs = Math.min(6, genome.anatomy.limb_pairs || 0);
    const reach = Math.min(72, (genome.anatomy.limb_reach || 56) * scale * 0.85);
    for (let p = 0; p < pairs; p++) {
      const nodeIdx = Math.min(nodes.length - 1, Math.floor((p * nodes.length) / Math.max(1, pairs)));
      const seg = nodes[nodeIdx];
      const fwdBias = (0.5 - p / Math.max(1, pairs)) * 18 * scale;
      for (const side of [-1, 1]) {
        limbs.push({
          nodeIdx,
          side,
          reach,
          fwdBias,
          hipX: seg.x,
          hipY: seg.y,
          kneeX: seg.x,
          kneeY: seg.y,
          footX: seg.x + side * reach,
          footY: seg.y,
          stepStartX: seg.x,
          stepStartY: seg.y,
          stepTargetX: seg.x,
          stepTargetY: seg.y,
          stepProg: 1,
          stepping: false,
          excite: 0,
          pitchIdx: (limbs.length + nodeIdx) % 16,
        });
      }
    }

    // Trailing Verlet tendrils
    const tendrils = [];
    const tCount = Math.min(6, genome.anatomy.tendril_count || 2);
    const tNodes = Math.max(4, Math.min(7, genome.anatomy.tendril_nodes || 5));
    for (let t = 0; t < tCount; t++) {
      const attach = t < 2 ? 0 : nodes.length - 1;
      const side = t % 2 === 0 ? 1 : -1;
      const baseOff = attach === 0 ? side * 0.45 : Math.PI + side * 0.35;
      const chain = [];
      for (let n = 0; n < tNodes; n++) {
        chain.push({
          x: nodes[attach].x,
          y: nodes[attach].y,
          vx: 0,
          vy: 0,
          size: Math.max(2.5, (6 - n * 0.6) * scale),
          excite: 0,
        });
      }
      tendrils.push({ attach, baseOff, spacing: 9.5 * scale, nodes: chain });
    }

    // Expand mirrored quantized genes into actual IK and flexible appendages.
    const flaps = [];
    if (genome.morph?.appendages) {
      limbs.length=0; tendrils.length=0;
      for(const gene of genome.morph.appendages) {
        const nodeIdx=gene.segment%nodes.length, seg=nodes[nodeIdx];
        const sides=gene.side===2?[-1,1]:[gene.side===0?-1:gene.side===1?1:0];
        const length=(24+gene.length*110/255)*scale;
        for(const side of sides) {
          if([8,10].includes(gene.kind)) { flaps.push({nodeIdx,side,length,gene}); continue; }
          if([1,5,6,7].includes(gene.kind)) {
            const joints=Math.max(2,Math.min(8,gene.joints)),chain=[];
            for(let i=0;i<joints;i++)chain.push({x:seg.x,y:seg.y,vx:0,vy:0,size:Math.max(1.2,5*(1-i/joints*gene.taper/255)*scale),excite:0});
            tendrils.push({attach:nodeIdx,baseOff:gene.kind===1?side*.55:Math.PI+side*.5,spacing:length/(joints-1),nodes:chain,gene,side});
          } else {
            limbs.push({nodeIdx,side:side||1,reach:length,fwdBias:(128-gene.curl)/128*length*.25,
              hipX:seg.x,hipY:seg.y,kneeX:seg.x,kneeY:seg.y,footX:seg.x+side*length,footY:seg.y,
              stepStartX:seg.x,stepStartY:seg.y,stepTargetX:seg.x,stepTargetY:seg.y,
              stepProg:1,stepping:false,excite:0,pitchIdx:limbs.length%16,gene});
          }
        }
      }
    }
    nodes.forEach((node,i) => {
      const gene = genome.morph?.segments[i];
      if(gene) { node.w=(10+gene.width*76/255)*scale; node.l=(12+gene.length*62/255)*scale; }
    });
    return { nodes, links, limbs, tendrils, flaps, trail: [], trailTimer: 0 };
  }

  class HabitatController {
    constructor() {
      this.host = null;
      this.shadow = null;
      this.canvas = null;
      this.ctx = null;
      this.synthBar = null;
      this.synthTextEl = null;
      this.audio = new globalScope.NoemaAudio.WebSynthEngine();
      this.organisms = [];
      this.habitat = { words: [], headings: [], links: [], images: [], vw: 1280, vh: 800 };
      this.pluckedChips = [];
      this.silkWebs = [];
      this.harvestedWords = [];
      this.lastScanMs = 0;
      this.mouseX = -9999;
      this.mouseY = -9999;
      this.mouseVx = 0;
      this.mouseVy = 0;
      this.rafId = null;
      this.lastTime = 0;

      this._onMouseMove = this.onMouseMove.bind(this);
      this._onScroll = this.onScroll.bind(this);
      this._onResize = this.onResize.bind(this);
      this._loop = this.loop.bind(this);
    }

    mount() {
      if (this.host) return;
      const host = document.createElement("div");
      host.id = HOST_ID;
      host.style.cssText =
        "position:fixed;inset:0;width:100vw;height:100vh;pointer-events:none;z-index:2147483646;";
      const shadow = host.attachShadow({ mode: "open" });

      const style = document.createElement("style");
      style.textContent = `
        :host { all: initial; }
        canvas { position: fixed; inset: 0; width: 100%; height: 100%; pointer-events: none; }
        .noema-strip {
          position: fixed; left: 16px; bottom: 16px; max-width: 560px;
          background: rgba(10, 12, 20, 0.84); backdrop-filter: blur(8px);
          border: 1px solid rgba(110, 195, 255, 0.36); border-radius: 10px;
          padding: 8px 12px; color: #e2e8f8; font: 12px/1.4 ui-monospace, SFMono-Regular, Menlo, monospace;
          display: flex; align-items: center; gap: 10px; pointer-events: auto;
          box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
        }
        .noema-tag { color: #7be8d6; font-weight: 600; letter-spacing: 0.04em; white-space: nowrap; }
        .noema-words { color: #cbd5ee; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
        .noema-btn {
          background: rgba(255, 95, 115, 0.16); color: #ffb3be;
          border: 1px solid rgba(255, 110, 130, 0.45); border-radius: 6px;
          padding: 3px 8px; cursor: pointer; font: inherit; white-space: nowrap;
        }
        .noema-btn:hover { background: rgba(255, 95, 115, 0.32); }
      `;

      const canvas = document.createElement("canvas");
      const strip = document.createElement("div");
      strip.className = "noema-strip";
      const tag = document.createElement("span");
      tag.className = "noema-tag";
      tag.textContent = "NOEMA HABITAT";
      const wordsSpan = document.createElement("span");
      wordsSpan.className = "noema-words";
      wordsSpan.textContent = "Observing visible document geometry...";
      const recallBtn = document.createElement("button");
      recallBtn.className = "noema-btn";
      recallBtn.textContent = "Recall";
      recallBtn.addEventListener("click", () => this.recallAll());

      strip.append(tag, wordsSpan, recallBtn);
      shadow.append(style, canvas, strip);
      document.documentElement.appendChild(host);

      this.host = host;
      this.shadow = shadow;
      this.canvas = canvas;
      this.ctx = canvas.getContext("2d");
      this.synthBar = strip;
      this.synthTextEl = wordsSpan;

      this.resizeCanvas();
      this.refreshHabitat(true);

      globalScope.addEventListener("mousemove", this._onMouseMove, { passive: true });
      globalScope.addEventListener("scroll", this._onScroll, { passive: true });
      globalScope.addEventListener("resize", this._onResize, { passive: true });

      this.lastTime = performance.now();
      this.rafId = requestAnimationFrame(this._loop);
    }

    resizeCanvas() {
      if (!this.canvas || !this.ctx) return;
      const dpr = Math.min(2, globalScope.devicePixelRatio || 1);
      const w = globalScope.innerWidth || 1280;
      const h = globalScope.innerHeight || 800;
      this.canvas.width = Math.floor(w * dpr);
      this.canvas.height = Math.floor(h * dpr);
      this.ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }

    onResize() {
      this.resizeCanvas();
      this.refreshHabitat(true);
    }

    onScroll() {
      this.refreshHabitat(false);
    }

    onMouseMove(e) {
      this.mouseVx = e.clientX - this.mouseX;
      this.mouseVy = e.clientY - this.mouseY;
      this.mouseX = e.clientX;
      this.mouseY = e.clientY;
    }

    refreshHabitat(force) {
      const now = performance.now();
      if (!force && now - this.lastScanMs < 380) return;
      this.lastScanMs = now;
      this.habitat = globalScope.NoemaHabitat.scanVisibleHabitat({ maxWords: 220 });
    }

    releaseOrganism(genome, profile) {
      this.mount();
      if (this.organisms.length >= 4) {
        this.organisms.shift();
      }
      const vw = globalScope.innerWidth || 1280;
      const vh = globalScope.innerHeight || 800;
      const sx = vw * (0.28 + Math.random() * 0.44);
      const sy = vh * (0.25 + Math.random() * 0.45);
      const rig = createRig(genome, sx, sy);
      this.organisms.push({
        genome,
        profile: profile || globalScope.NoemaGenome.createDefaultProfile(genome),
        rig,
        vx: 0,
        vy: 0,
        targetX: sx - 80,
        targetY: sy + 30,
        phase: Math.random() * tau,
        wanderTimer: 0.6,
        actionCooldown: 0.35,
        carriedImage: null,
        carriedTimer: 0,
        beams: [],
      });
    }

    recallAll() {
      if (this.rafId !== null) {
        cancelAnimationFrame(this.rafId);
        this.rafId = null;
      }
      globalScope.removeEventListener("mousemove", this._onMouseMove);
      globalScope.removeEventListener("scroll", this._onScroll);
      globalScope.removeEventListener("resize", this._onResize);
      this.audio.dispose();
      if (this.host && this.host.parentNode) {
        this.host.parentNode.removeChild(this.host);
      }
      this.host = null;
      this.organisms = [];
      this.pluckedChips = [];
      this.silkWebs = [];
      delete globalScope.__NOEMA_HABITAT__;
    }

    loop(now) {
      const dt = Math.min(0.035, Math.max(0.001, (now - this.lastTime) / 1000));
      this.lastTime = now;
      this.refreshHabitat(false);
      this.update(dt, now);
      this.draw(now);
      this.mouseVx *= 0.7;
      this.mouseVy *= 0.7;
      this.rafId = requestAnimationFrame(this._loop);
    }

    update(dt, nowMs) {
      const vw = this.habitat.vw || 1280;
      const vh = this.habitat.vh || 800;

      for (const org of this.organisms) {
        org.phase += dt * 3.1 * (org.genome.speed_mul || 1.0);
        org.wanderTimer -= dt;
        org.actionCooldown = Math.max(0, org.actionCooldown - dt);
        org.carriedTimer = Math.max(0, org.carriedTimer - dt);
        if (org.carriedTimer <= 0) org.carriedImage = null;

        for (const b of org.beams) b.life += dt;
        org.beams = org.beams.filter((b) => b.life < b.maxLife);

        const head = org.rig.nodes[0];
        const distTarget = Math.hypot(org.targetX - head.x, org.targetY - head.y);
        if (org.wanderTimer <= 0 || distTarget < 42) {
          org.wanderTimer = 3.2 + Math.random() * 4.8;
          const pool =
            this.habitat.headings.length && Math.random() < 0.25
              ? this.habitat.headings
              : this.habitat.words.length
              ? this.habitat.words
              : null;
          if (pool) {
            const pick = pool[Math.floor(Math.random() * pool.length)];
            org.targetX = Math.max(48, Math.min(vw - 48, pick.x + (Math.random() - 0.5) * 90));
            org.targetY = Math.max(48, Math.min(vh - 48, pick.y + (Math.random() - 0.5) * 70));
          } else {
            org.targetX = 80 + Math.random() * Math.max(120, vw - 160);
            org.targetY = 80 + Math.random() * Math.max(120, vh - 160);
          }
        }

        const dx = org.targetX - head.x;
        const dy = org.targetY - head.y;
        const dist = Math.hypot(dx, dy);
        if (dist > 14) {
          const dirX = dx / dist;
          const dirY = dy / dist;
          const slither = Math.sin(org.phase * 1.4) * Math.min(90, dist) * 0.24;
          const spd = Math.min(185 * (org.genome.speed_mul || 1), Math.max(36, dist * 1.6));
          const desVx = dirX * spd - dirY * slither;
          const desVy = dirY * spd + dirX * slither;
          org.vx = lerp(org.vx, desVx, Math.min(1, dt * 5.2));
          org.vy = lerp(org.vy, desVy, Math.min(1, dt * 5.2));
        } else {
          org.vx = lerp(org.vx, Math.cos(org.phase) * 14, dt * 3);
          org.vy = lerp(org.vy, Math.sin(org.phase) * 14, dt * 3);
        }

        this.updateRigKinematics(org, dt);
        this.executePageInteractions(org, dt, nowMs);
        this.handlePointerTouch(org);
      }

      // Update floating plucked word chips
      for (const chip of this.pluckedChips) {
        chip.life += dt;
        if (chip.orbitTarget) {
          const c = chip.orbitTarget.rig.nodes[0];
          const d = Math.max(14, Math.hypot(c.x - chip.x, c.y - chip.y));
          if (d < 170) {
            const tx = -(c.y - chip.y) / d;
            const ty = (c.x - chip.x) / d;
            chip.vx = lerp(chip.vx, tx * 125 + ((c.x - chip.x) / d) * (d - 64) * 2.2, dt * 4);
            chip.vy = lerp(chip.vy, ty * 125 + ((c.y - chip.y) / d) * (d - 64) * 2.2, dt * 4);
          }
        }
        chip.x += chip.vx * dt;
        chip.y += chip.vy * dt;
        chip.vx *= 1 - dt * 0.8;
        chip.vy *= 1 - dt * 0.8;
        chip.ang += chip.angVel * dt;
      }
      this.pluckedChips = this.pluckedChips.filter((c) => c.life < c.maxLife);

      for (const w of this.silkWebs) w.life += dt;
      this.silkWebs = this.silkWebs.filter((w) => w.life < w.maxLife);
    }

    updateRigKinematics(org, dt) {
      const nodes = org.rig.nodes;
      const topo = org.genome.topology;
      nodes[0].x += org.vx * dt;
      nodes[0].y += org.vy * dt;
      if (org.vx * org.vx + org.vy * org.vy > 4) {
        nodes[0].ang = lerpAngle(nodes[0].ang, Math.atan2(org.vy, org.vx), Math.min(1, dt * 9));
      }
      nodes[0].excite = Math.max(0, nodes[0].excite - dt * 2.4);

      if (topo === "RadialMedusa" || topo === "FractalLattice" || topo === "TensegrityWeb") {
        const pulse = topo === "RadialMedusa" ? 1 + Math.sin(org.phase * 1.4) * 0.16 : 1;
        const spin = topo === "RadialMedusa" ? org.phase * 0.25 : org.phase * 0.45;
        for (let i = 1; i < nodes.length; i++) {
          const n = nodes[i];
          const a = n.localAngle + spin;
          n.x = lerp(n.x, nodes[0].x + Math.cos(a) * n.localR * pulse, Math.min(1, dt * 10));
          n.y = lerp(n.y, nodes[0].y + Math.sin(a) * n.localR * pulse, Math.min(1, dt * 10));
          n.ang = a;
          n.excite = Math.max(0, n.excite - dt * 2.4);
        }
      } else if (topo === "BranchingDendrite" || topo === "AsymmetricAutomaton") {
        const spin = topo === "AsymmetricAutomaton" ? org.phase * 0.35 : 0;
        for (let i = 1; i < nodes.length; i++) {
          const n = nodes[i];
          const p = nodes[Math.max(0, n.parent)];
          const sway = Math.sin(org.phase * 1.2 + i * 0.6) * 0.14;
          const a = p.ang + n.localAngle + spin + sway;
          n.x = lerp(n.x, p.x + Math.cos(a) * n.localR, Math.min(1, dt * 10));
          n.y = lerp(n.y, p.y + Math.sin(a) * n.localR, Math.min(1, dt * 10));
          n.ang = a;
          n.excite = Math.max(0, n.excite - dt * 2.4);
        }
      } else if (topo === "PolyCoreColony") {
        for (let i = 1; i < nodes.length; i++) {
          const n = nodes[i];
          const p = nodes[Math.max(0, n.parent)];
          const a = n.localAngle + org.phase * 0.45 + i;
          n.x = lerp(n.x, p.x + Math.cos(a) * n.localR, Math.min(1, dt * 6));
          n.y = lerp(n.y, p.y + Math.sin(a) * n.localR, Math.min(1, dt * 6));
          n.excite = Math.max(0, n.excite - dt * 2.4);
        }
      } else {
        const amp = topo === "SerpentineRibbon" ? 5.2 : 1.9;
        for (let i = 1; i < nodes.length; i++) {
          const prev = nodes[i - 1];
          const cur = nodes[i];
          const spacing = (prev.l + cur.l) * 0.52;
          let dx = cur.x - prev.x;
          let dy = cur.y - prev.y;
          const d = Math.hypot(dx, dy) || 1;
          dx /= d;
          dy /= d;
          const lat = Math.sin(org.phase * 1.5 - i * 0.65) * amp;
          cur.x = prev.x + dx * spacing - dy * lat * dt * 12;
          cur.y = prev.y + dy * spacing + dx * lat * dt * 12;
          cur.ang = Math.atan2(-dy, -dx);
          cur.excite = Math.max(0, cur.excite - dt * 2.4);
        }
      }

      // Limbs IK
      let steppingCount = org.rig.limbs.filter((l) => l.stepping).length;
      for (const limb of org.rig.limbs) {
        const seg = nodes[limb.nodeIdx];
        const fx = Math.cos(seg.ang);
        const fy = Math.sin(seg.ang);
        const rx = -fy;
        const ry = fx;
        limb.hipX = seg.x + rx * limb.side * seg.w * 0.48;
        limb.hipY = seg.y + ry * limb.side * seg.w * 0.48;
        limb.excite = Math.max(0, limb.excite - dt * 2.5);

        const idealX = limb.hipX + rx * limb.side * limb.reach + fx * limb.fwdBias + org.vx * 0.12;
        const idealY = limb.hipY + ry * limb.side * limb.reach + fy * limb.fwdBias + org.vy * 0.12;
        if (!limb.stepping) {
          if (Math.hypot(limb.footX - idealX, limb.footY - idealY) > limb.reach * 0.5 && steppingCount < 4) {
            limb.stepping = true;
            limb.stepProg = 0;
            limb.stepStartX = limb.footX;
            limb.stepStartY = limb.footY;
            limb.stepTargetX = idealX;
            limb.stepTargetY = idealY;
            steppingCount += 1;
          }
        } else {
          limb.stepProg += dt * (limb.gene ? 3.5+limb.gene.speed/255*8 : 7.5);
          if (limb.stepProg >= 1) {
            limb.stepProg = 1;
            limb.footX = limb.stepTargetX;
            limb.footY = limb.stepTargetY;
            limb.stepping = false;
            limb.excite = 0.7;
          } else {
            const t = limb.stepProg;
            const s = t * t * (3 - 2 * t);
            const lift = Math.sin(t * Math.PI) * 11;
            limb.footX = lerp(limb.stepStartX, limb.stepTargetX, s) + rx * limb.side * lift;
            limb.footY = lerp(limb.stepStartY, limb.stepTargetY, s) + ry * limb.side * lift;
          }
        }

        const sx = limb.footX - limb.hipX;
        const sy = limb.footY - limb.hipY;
        const sl = Math.hypot(sx, sy) || 1;
        const bend = Math.max(8, (limb.reach * 1.12 - sl) * 0.4);
        limb.kneeX = limb.hipX + sx * 0.42 + (-sy / sl) * limb.side * bend;
        limb.kneeY = limb.hipY + sy * 0.42 + (sx / sl) * limb.side * bend;
      }

      // Tendrils Verlet
      for (let t = 0; t < org.rig.tendrils.length; t++) {
        const tent = org.rig.tendrils[t];
        const seg = nodes[tent.attach];
        tent.nodes[0].x = seg.x;
        tent.nodes[0].y = seg.y;
        const ba = seg.ang + tent.baseOff;
        const bx = Math.cos(ba);
        const by = Math.sin(ba);
        for (let i = 1; i < tent.nodes.length; i++) {
          const prev = tent.nodes[i - 1];
          const cur = tent.nodes[i];
          const wave = Math.sin(org.phase * (tent.gene ? .6+tent.gene.speed/128 : 1.4) - i * 0.5 + t + (tent.gene?.phase||0)/255*tau) * (tent.gene ? 8+tent.gene.curl/255*22 : 18) * (i / tent.nodes.length);
          const desX = prev.x + bx * tent.spacing - by * wave * dt;
          const desY = prev.y + by * tent.spacing + bx * wave * dt;
          const ox = cur.x - prev.x;
          const oy = cur.y - prev.y;
          const ol = Math.hypot(ox, oy) || 1;
          cur.x = prev.x + (ox / ol) * tent.spacing + (desX - cur.x) * Math.min(1, dt * 5);
          cur.y = prev.y + (oy / ol) * tent.spacing + (desY - cur.y) * Math.min(1, dt * 5);
          cur.excite = Math.max(0, cur.excite - dt * 2.4);
        }
      }

      org.rig.trailTimer += dt;
      if (org.rig.trailTimer >= 0.05) {
        org.rig.trailTimer = 0;
        org.rig.trail.push({ x: nodes[0].x, y: nodes[0].y, r: nodes[0].w * 0.45 });
        if (org.rig.trail.length > 10) org.rig.trail.shift();
      }
    }

    executePageInteractions(org, dt, nowMs) {
      if (org.actionCooldown > 0) return;
      const head = org.rig.nodes[0];
      const pal = org.genome.palette;

      // 1. Grab & transport a visible image proxy if ImageCarrier
      if (!org.carriedImage && this.habitat.images.length > 0 && (hasCap(org.genome, "ImageCarrier") || Math.random() < 0.15)) {
        for (const img of this.habitat.images) {
          if (Math.hypot(img.x - head.x, img.y - head.y) < 120) {
            org.carriedImage = { ...img };
            org.carriedTimer = 5.5;
            org.actionCooldown = 0.6;
            this.audio.playNote(org.genome.sonic, 4, "chime", 0, 0.7);
            return;
          }
        }
      }

      // 2. Weave silk strands across visible words/headings
      if (hasCap(org.genome, "SilkWeaver") && this.habitat.words.length >= 2 && this.silkWebs.length < 18) {
        const near = this.habitat.words.filter((w) => Math.hypot(w.x - head.x, w.y - head.y) < 140);
        if (near.length >= 2) {
          const a = near[Math.floor(Math.random() * near.length)];
          const b = near[Math.floor(Math.random() * near.length)];
          if (Math.hypot(a.x - b.x, a.y - b.y) > 20) {
            this.silkWebs.push({
              x1: a.x,
              y1: a.y,
              x2: b.x,
              y2: b.y,
              color: pal.secondary,
              life: 0,
              maxLife: 5.0,
            });
            org.actionCooldown = 0.35;
            return;
          }
        }
      }

      // 3. Pluck / orbit / beam visible words
      if (this.habitat.words.length > 0 && this.pluckedChips.length < 24) {
        for (let i = 0; i < this.habitat.words.length; i++) {
          const w = this.habitat.words[i];
          if (w.pluckedUntil > nowMs) continue;
          const d = Math.hypot(w.x - head.x, w.y - head.y);
          if (d < 95) {
            w.pluckedUntil = nowMs + 6000;
            const orbital = Boolean(hasCap(org.genome, "OrbitalAttractor"));
            const pushX = (w.x - head.x) / Math.max(1, d);
            const pushY = (w.y - head.y) / Math.max(1, d);
            this.pluckedChips.push({
              text: w.text,
              homeX: w.x,
              homeY: w.y,
              homeW: w.w,
              homeH: w.h,
              x: w.x,
              y: w.y,
              vx: pushX * 95 + org.vx * 0.25,
              vy: pushY * 95 + org.vy * 0.25,
              ang: (Math.random() - 0.5) * 0.4,
              angVel: (Math.random() - 0.5) * 2.0,
              color: i % 2 === 0 ? pal.primary : pal.accent,
              orbitTarget: orbital ? org : null,
              life: 0,
              maxLife: 5.2,
            });
            org.beams.push({
              x1: head.x,
              y1: head.y,
              x2: w.x,
              y2: w.y,
              color: pal.accent,
              life: 0,
              maxLife: 0.24,
            });
            this.harvestedWords.push(w.text);
            if (this.harvestedWords.length > 9) this.harvestedWords.shift();
            if (this.synthTextEl) {
              this.synthTextEl.textContent = this.harvestedWords.join(" · ");
            }
            const pan = (head.x / Math.max(1, this.habitat.vw)) * 1.8 - 0.9;
            this.audio.playNote(org.genome.sonic, i % 12, "note", pan, 0.75);
            org.actionCooldown = 0.42;
            break;
          }
        }
      }
    }

    handlePointerTouch(org) {
      const spd = Math.hypot(this.mouseVx, this.mouseVy);
      if (spd < 1.5) return;
      const pan = (this.mouseX / Math.max(1, this.habitat.vw)) * 1.8 - 0.9;
      for (let i = 0; i < org.rig.nodes.length; i++) {
        const n = org.rig.nodes[i];
        if (Math.hypot(n.x - this.mouseX, n.y - this.mouseY) < Math.max(18, n.w) && n.excite < 0.4) {
          n.excite = 1.0;
          this.audio.playNote(org.genome.sonic, i % 12, "note", pan, 0.85);
          break;
        }
      }
    }

    draw() {
      const ctx = this.ctx;
      if (!ctx) return;
      const vw = this.habitat.vw || 1280;
      const vh = this.habitat.vh || 800;
      ctx.clearRect(0, 0, vw, vh);

      // 1. Silk webs across paragraphs
      for (const s of this.silkWebs) {
        const alpha = Math.max(0, 1 - s.life / s.maxLife) * 0.55;
        ctx.strokeStyle = rgbCss(s.color, alpha);
        ctx.lineWidth = 1.1;
        ctx.beginPath();
        ctx.moveTo(s.x1, s.y1);
        ctx.lineTo(s.x2, s.y2);
        ctx.stroke();
      }

      // 2. Subtle veil over plucked source words + floating luminous chips
      for (const chip of this.pluckedChips) {
        const fade = Math.max(0.2, 1 - Math.pow(chip.life / chip.maxLife, 2));
        ctx.fillStyle = `rgba(10, 12, 18, ${0.42 * fade})`;
        ctx.fillRect(chip.homeX - chip.homeW * 0.52, chip.homeY - chip.homeH * 0.5, chip.homeW * 1.04, chip.homeH);

        ctx.save();
        ctx.translate(chip.x, chip.y);
        ctx.rotate(chip.ang);
        const bw = Math.max(32, chip.homeW + 14);
        const bh = Math.max(18, chip.homeH + 6);
        ctx.fillStyle = `rgba(10, 12, 22, ${0.88 * fade})`;
        ctx.strokeStyle = rgbCss(chip.color, 0.92 * fade);
        ctx.lineWidth = 1.3;
        ctx.fillRect(-bw * 0.5, -bh * 0.5, bw, bh);
        ctx.strokeRect(-bw * 0.5, -bh * 0.5, bw, bh);
        ctx.fillStyle = `rgba(240, 245, 255, ${0.95 * fade})`;
        ctx.font = "12px ui-monospace, Menlo, monospace";
        ctx.textAlign = "center";
        ctx.textBaseline = "middle";
        ctx.fillText(chip.text, 0, 0);
        ctx.restore();
      }

      // 3. Organisms
      for (const org of this.organisms) {
        const pal = org.genome.palette;

        // Afterimage trail
        for (let i = 0; i < org.rig.trail.length; i++) {
          const tr = org.rig.trail[i];
          const a = ((i + 1) / org.rig.trail.length) * 0.16;
          ctx.strokeStyle = rgbCss(pal.glow, a);
          ctx.lineWidth = 1;
          ctx.beginPath();
          ctx.arc(tr.x, tr.y, Math.max(4, tr.r * 0.7), 0, tau);
          ctx.stroke();
        }

        // Carried visual image proxy
        if (org.carriedImage && org.carriedImage.el.isConnected &&
            !globalScope.NoemaHabitat.isSensitiveElement(org.carriedImage.el)) {
          const head = org.rig.nodes[0];
          const px = head.x - Math.cos(head.ang) * 56;
          const py = head.y - Math.sin(head.ang) * 56 - 24;
          const pw = Math.min(88, org.carriedImage.w * 0.65);
          const ph = Math.min(64, org.carriedImage.h * 0.65);
          ctx.strokeStyle = rgbCss(pal.accent, 0.65);
          ctx.lineWidth = 1.1;
          ctx.beginPath();
          ctx.moveTo(head.x, head.y);
          ctx.lineTo(px, py);
          ctx.stroke();

          ctx.save();
          ctx.globalAlpha = 0.82;
          ctx.fillStyle = "rgba(10, 12, 22, 0.85)";
          ctx.fillRect(px - pw * 0.5, py - ph * 0.5, pw, ph);
          try {
            ctx.drawImage(org.carriedImage.el, px - pw * 0.5, py - ph * 0.5, pw, ph);
          } catch (_) {
            // Cross-origin fallback: draw luminous geometric proxy frame
          }
          ctx.strokeStyle = rgbCss(pal.accent, 0.95);
          ctx.strokeRect(px - pw * 0.5, py - ph * 0.5, pw, ph);
          ctx.restore();
        }

        // Energy beams
        for (const b of org.beams) {
          const a = Math.max(0, 1 - b.life / b.maxLife);
          ctx.strokeStyle = rgbCss(b.color, a * 0.85);
          ctx.lineWidth = 2.0 * a;
          ctx.beginPath();
          ctx.moveTo(b.x1, b.y1);
          ctx.lineTo(b.x2, b.y2);
          ctx.stroke();
        }

        // Links
        for (const link of org.rig.links) {
          const na = org.rig.nodes[link.a];
          const nb = org.rig.nodes[link.b];
          ctx.strokeStyle = rgbCss(link.kind === "tendon" ? pal.secondary : pal.primary, 0.72);
          ctx.lineWidth = link.kind === "strut" ? 1.7 : 1.1;
          ctx.beginPath();
          ctx.moveTo(na.x, na.y);
          ctx.lineTo(nb.x, nb.y);
          ctx.stroke();
        }

        // Tendrils
        for (const tent of org.rig.tendrils) {
          for (let i = 0; i < tent.nodes.length - 1; i++) {
            const a = tent.nodes[i];
            const b = tent.nodes[i + 1];
            ctx.strokeStyle = rgbCss(pal.secondary, 0.75);
            ctx.lineWidth = 1.3;
            ctx.beginPath();
            ctx.moveTo(a.x, a.y);
            ctx.lineTo(b.x, b.y);
            ctx.stroke();
            if(tent.gene?.kind===6 && i>0 && i%(Math.max(1,3-tent.gene.branch))===0) {
              const a0=Math.atan2(b.y-a.y,b.x-a.x);
              for(const side of [-1,1]) {ctx.beginPath();ctx.moveTo(b.x,b.y);ctx.lineTo(b.x+Math.cos(a0+side*.8)*tent.spacing*.65,b.y+Math.sin(a0+side*.8)*tent.spacing*.65);ctx.stroke();}
            }
            ctx.strokeStyle = rgbCss(pal.primary, 0.8);
            ctx.beginPath();
            ctx.arc(b.x, b.y, b.size * 0.45, 0, tau);
            ctx.stroke();
          }
        }

        // IK Limbs
        for (const limb of org.rig.limbs) {
          ctx.strokeStyle = rgbCss(pal.primary, 0.88);
          ctx.lineWidth = 1.5;
          ctx.beginPath();
          ctx.moveTo(limb.hipX, limb.hipY);
          ctx.lineTo(limb.kneeX, limb.kneeY);
          ctx.lineTo(limb.footX, limb.footY);
          ctx.stroke();
          ctx.fillStyle = rgbCss(pal.accent, 0.95);
          ctx.beginPath();
          ctx.arc(limb.footX, limb.footY, 2.2 + limb.excite * 2, 0, tau);
          ctx.fill();
          if(limb.gene && [2,3,4,9].includes(limb.gene.kind)) {
            const a=Math.atan2(limb.footY-limb.kneeY,limb.footX-limb.kneeX), spread=limb.gene.kind===9?.65:1.0;
            ctx.strokeStyle=rgbCss(pal.accent,.95);ctx.beginPath();
            for(const side of [-1,1]) {
              ctx.moveTo(limb.footX,limb.footY);
              const x=limb.footX+Math.cos(a+side*spread)*9,y=limb.footY+Math.sin(a+side*spread)*9;
              ctx.lineTo(x,y);
              if(limb.gene.kind===9)ctx.lineTo(x+Math.cos(a-side*.5)*5,y+Math.sin(a-side*.5)*5);
            }
            ctx.stroke();
          }
        }

        // Membrane fins and wings share the same bounded portable appendage genes.
        for(const flap of org.rig.flaps) {
          const node=org.rig.nodes[flap.nodeIdx],gene=flap.gene;
          const wave=Math.sin(org.phase*(.7+gene.speed/128)+gene.phase/255*tau);
          ctx.save();ctx.translate(node.x,node.y);ctx.rotate(node.ang+(flap.side||1)*(.75+wave*.24));
          const span=flap.length,depth=span*(gene.kind===10?.7:.4)*(flap.side||1);
          ctx.beginPath();ctx.moveTo(0,0);ctx.lineTo(span*.3,depth);ctx.lineTo(span,depth*.45);ctx.lineTo(span*.8,0);ctx.closePath();
          ctx.fillStyle=rgbCss(pal.secondary,.12);ctx.strokeStyle=rgbCss(pal.accent,.82);ctx.lineWidth=1.2;ctx.fill();ctx.stroke();
          for(let rib=1;rib<=3+gene.branch;rib++) {
            const t=rib/(4+gene.branch);ctx.beginPath();ctx.moveTo(span*.8*t,0);ctx.lineTo(span*t,depth*(1-t*.55));ctx.stroke();
          }
          ctx.restore();
        }
        // Body nodes
        for (let i = 0; i < org.rig.nodes.length; i++) {
          const n = org.rig.nodes[i];
          const pulse = 1 + Math.sin(org.phase * 1.4 - i * 0.4) * 0.05;
          ctx.save();
          ctx.translate(n.x, n.y);
          ctx.rotate(n.ang);
          const gene = org.genome.morph?.segments[i];
          if (gene) {
            drawMorphSegment(ctx,n,gene,globalScope.NoemaGenome.segmentColor(org.genome.morph,pal,i),pal.secondary);
            ctx.restore();
            continue;
          }
          ctx.fillStyle = rgbCss(pal.primary, 0.18 + n.excite * 0.3);
          ctx.strokeStyle = rgbCss(pal.primary, 0.95);
          ctx.lineWidth = 1.6;
          if (org.genome.topology === "RadialMedusa" || org.genome.topology === "PolyCoreColony") {
            const r = n.w * 0.5 * pulse;
            ctx.beginPath();
            ctx.arc(0, 0, r, 0, tau);
            ctx.fill();
            ctx.stroke();
            ctx.strokeStyle = rgbCss(pal.secondary, 0.85);
            ctx.beginPath();
            ctx.arc(0, 0, r * 0.55, 0, tau);
            ctx.stroke();
          } else {
            const lw = n.l * pulse;
            const ww = n.w * pulse;
            ctx.fillRect(-lw * 0.5, -ww * 0.5, lw, ww);
            ctx.strokeRect(-lw * 0.5, -ww * 0.5, lw, ww);
            ctx.strokeStyle = rgbCss(pal.secondary, 0.82);
            ctx.strokeRect(-lw * 0.28, -ww * 0.28, lw * 0.56, ww * 0.56);
          }
          ctx.restore();
        }
      }
    }

    dispatch(msg) {
      if (!msg || !msg.type) return { ok: false, error: "Unknown command" };
      if (msg.type === "NOEMA_RELEASE") {
        this.releaseOrganism(msg.genome, msg.profile);
        return { ok: true, count: this.organisms.length };
      }
      if (msg.type === "NOEMA_RECALL") {
        this.recallAll();
        return { ok: true, count: 0 };
      }
      if (msg.type === "NOEMA_AUDIO") {
        if (typeof msg.volume === "number") this.audio.setVolume(msg.volume);
        if (typeof msg.muted === "boolean") this.audio.setMuted(msg.muted);
        return { ok: true };
      }
      if (msg.type === "NOEMA_STATUS") {
        return {
          ok: true,
          count: this.organisms.length,
          wordsCount: this.habitat.words.length,
          imagesCount: this.habitat.images.length,
          harvested: this.harvestedWords,
        };
      }
      return { ok: false, error: "Unhandled message type" };
    }
  }

  const controller = new HabitatController();
  globalScope.__NOEMA_HABITAT__ = controller;

  if (globalScope.chrome && globalScope.chrome.runtime && globalScope.chrome.runtime.onMessage) {
    globalScope.chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
      sendResponse(controller.dispatch(msg));
      return false;
    });
  }
})(typeof globalThis !== "undefined" ? globalThis : window);
