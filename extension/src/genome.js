// Pure JavaScript BigInt port of crates/noema-core (GENOME_VERSION = 3).
// Works in classic browser scripts (content/popup) and Node.js CommonJS tests.
(function (globalScope) {
  "use strict";

  const GENOME_VERSION = 3;
  const FOUNDING_CATALOG_COUNT = 1111;
  const SPECIMEN_BUNDLE_SCHEMA = "noema.specimen.v2";

  const MASK64 = 0xffffffffffffffffn;
  const C_ADD = 0x9e3779b97f4a7c15n;
  const C_M1 = 0xbf58476d1ce4e5b9n;
  const C_M2 = 0x94d049bb133111ebn;
  const FOUNDING_SALT = 0x4e4f454d415f3131n;

  function mixU64(x) {
    let z = (BigInt(x) + C_ADD) & MASK64;
    z = ((z ^ (z >> 30n)) * C_M1) & MASK64;
    z = ((z ^ (z >> 27n)) * C_M2) & MASK64;
    return (z ^ (z >> 31n)) & MASK64;
  }

  class SplitMix64 {
    constructor(seed) {
      this.state = BigInt(seed) & MASK64;
    }

    nextU64() {
      this.state = (this.state + C_ADD) & MASK64;
      let z = this.state;
      z = ((z ^ (z >> 30n)) * C_M1) & MASK64;
      z = ((z ^ (z >> 27n)) * C_M2) & MASK64;
      return (z ^ (z >> 31n)) & MASK64;
    }

    nextU32() {
      return Number((this.nextU64() >> 32n) & 0xffffffffn);
    }

    nextF32() {
      return Math.fround((this.nextU32() >>> 8) * Math.fround(1.0 / 16777216.0));
    }

    rangeF32(min, max) {
      const fmin = Math.fround(min);
      const fmax = Math.fround(max);
      return Math.fround(fmin + Math.fround(fmax - fmin) * this.nextF32());
    }

    rangeU32(min, maxExclusive) {
      if (maxExclusive <= min) return min;
      return min + (this.nextU32() % (maxExclusive - min));
    }

    chance(prob) {
      return this.nextF32() < Math.fround(prob);
    }
  }

  const TOPOLOGIES = [
    "ArthropodChain",
    "SerpentineRibbon",
    "RadialMedusa",
    "BranchingDendrite",
    "AsymmetricAutomaton",
    "FractalLattice",
    "PolyCoreColony",
    "TensegrityWeb",
  ];

  const TOPOLOGY_LABELS = {
    ArthropodChain: "Arthropod Chain",
    SerpentineRibbon: "Serpentine Ribbon",
    RadialMedusa: "Radial Medusa",
    BranchingDendrite: "Branching Dendrite",
    AsymmetricAutomaton: "Asymmetric Automaton",
    FractalLattice: "Fractal Lattice",
    PolyCoreColony: "Poly-Core Colony",
    TensegrityWeb: "Tensegrity Web",
  };

  const CHAMBERS = [
    "HollowRect",
    "DualCell",
    "CrossCore",
    "NestedDiamond",
    "HexFrame",
    "RibbedCompartment",
    "ConcentricRing",
    "PrismLattice",
    "VesicleCluster",
    "AstrolabeArc",
  ];

  const HEADS = [
    "TwinOcular",
    "CyclopsLens",
    "ArachnidCluster",
    "MandiblePincers",
    "CrescentCrest",
    "TriProngCrown",
    "AntennaArray",
    "SensorHalo",
    "AcousticDish",
  ];

  const DORSALS = [
    "None",
    "WireframeWings",
    "LateralFins",
    "OrbitingSatellites",
    "DorsalSpikes",
    "ResonantHalo",
    "CiliaFringe",
  ];

  const MATERIALS = [
    "LuminousWireframe",
    "TranslucentGlass",
    "ChitinFiligree",
    "BioluminescentInk",
    "PrismaticMesh",
  ];

  const CAPABILITIES = [
    "WordPlucker",
    "OrbitalAttractor",
    "SilkWeaver",
    "ArcResonator",
    "CymaticSculptor",
    "ImageCarrier",
    "ThermalEtcher",
    "HyperlinkExplorer",
    "SymbioticCommunicator",
  ];

  const TIMBRES = [
    "GlassBell",
    "ChitinPercussion",
    "HarmonicPad",
    "CrystallinePluck",
    "SubResonator",
    "WindFilament",
  ];

  const PREFIXES = [
    "Xeno", "Chitin", "Pyro", "Vortex", "Cryo", "Tesla", "Aether", "Nyx", "Lumen", "Kronos",
    "Sclero", "Mycel", "Stridul", "Phasmo", "Vex", "Orphic", "Helio", "Morpho", "Cymat", "Lyra",
    "Aster", "Kinet", "Plect", "Mneme",
  ];

  const SUFFIXES = [
    "weaver", "clast", "mantis", "leviathan", "scythe", "wyrm", "arachne", "cephalon",
    "seraph", "isopod", "stalker", "locust", "hydra", "scolopendra", "drifter", "architect",
    "medusa", "dendrite", "lattice", "filament", "prism", "resonator", "nautilus", "automaton",
  ];

  const GLYPHS = [
    "~*NOEMA*~", "~*KAIROS*~", "~*SYLPH*~", "~*VEXIL*~", "~*ORPHIC*~", "~*XENON*~",
    "~*AETHER*~", "~*CHITIN*~", "~*LYRA*~", "~*THALAS*~", "~*MNEME*~", "~*CYMA*~",
    "~*PHASIS*~", "~*ASTER*~", "~*LUMEN*~", "~*PRISM*~",
  ];

  const FM_RATIOS = [
    0.5,
    1.0,
    Math.fround(Math.SQRT2),
    1.5,
    Math.fround(1.618034),
    2.0,
    2.5,
    Math.fround(Math.E),
    3.0,
    4.0,
  ];

  const CHORD_INTERVALS = [
    Math.fround(1.25),
    Math.fround(1.3333334),
    1.5,
    Math.fround(1.6666666),
    Math.fround(1.875),
    2.0,
  ];

  function formatHexSeed(seedBig) {
    const val = BigInt(seedBig) & MASK64;
    return "0x" + val.toString(16).toUpperCase().padStart(16, "0");
  }

  function foundingSeed(catalogId) {
    const clamped = Math.max(1, Math.min(FOUNDING_CATALOG_COUNT, Number(catalogId) | 0));
    return mixU64(FOUNDING_SALT ^ BigInt(clamped));
  }

  function parseSeedInput(input) {
    const trimmed = String(input || "").trim();
    if (!trimmed) {
      throw new Error("Enter a hex seed (0x...) or #1..#1111");
    }
    if (trimmed.startsWith("#")) {
      const raw = trimmed.slice(1).trim();
      if (!/^\d+$/.test(raw)) {
        throw new Error("Founding catalog ID must be between #1 and #1111");
      }
      const id = Number(raw);
      if (id < 1 || id > FOUNDING_CATALOG_COUNT) {
        throw new Error("Founding catalog ID must be between #1 and #1111");
      }
      return { kind: "founding", catalogId: id, seed: foundingSeed(id) };
    }
    const hexBody = trimmed.replace(/^0[xX]/, "");
    if (!hexBody || hexBody.length > 16 || !/^[0-9a-fA-F]+$/.test(hexBody)) {
      throw new Error("Hex seed must be 1 to 16 hexadecimal digits");
    }
    return { kind: "hex", seed: BigInt("0x" + hexBody) & MASK64 };
  }

  function randomSeed64() {
    const arr = new Uint32Array(2);
    if (globalScope.crypto && globalScope.crypto.getRandomValues) {
      globalScope.crypto.getRandomValues(arr);
    } else {
      arr[0] = (Math.random() * 0xffffffff) >>> 0;
      arr[1] = (Math.random() * 0xffffffff) >>> 0;
    }
    return ((BigInt(arr[0]) << 32n) | BigInt(arr[1])) & MASK64;
  }

  function f32(x) {
    return Math.fround(x);
  }

  function lerpF32(a, b, t) {
    return f32(f32(a) + f32(f32(b) - f32(a)) * f32(t));
  }

  function lerpRgb(a, b, t) {
    return [lerpF32(a[0], b[0], t), lerpF32(a[1], b[1], t), lerpF32(a[2], b[2], t)];
  }

  function hsvToRgb(h, s, v) {
    const fh = f32(h);
    const fs = f32(s);
    const fv = f32(v);
    const c = f32(fv * fs);
    const x = f32(c * f32(1.0 - Math.abs(f32((f32(fh / 60.0) % 2.0) - 1.0))));
    const m = f32(fv - c);
    let r = 0, g = 0, b = 0;
    if (fh < 60.0) { r = c; g = x; b = 0; }
    else if (fh < 120.0) { r = x; g = c; b = 0; }
    else if (fh < 180.0) { r = 0; g = c; b = x; }
    else if (fh < 240.0) { r = 0; g = x; b = c; }
    else if (fh < 300.0) { r = x; g = 0; b = c; }
    else { r = c; g = 0; b = x; }
    return [f32(r + m), f32(g + m), f32(b + m)];
  }

  function pickSymmetryForTopology(topology, rng) {
    if (topology === "RadialMedusa") {
      return { Radial: { folds: rng.rangeU32(5, 10) } };
    }
    if (topology === "FractalLattice") {
      return rng.chance(0.5) ? { Radial: { folds: rng.rangeU32(4, 7) } } : "Bilateral";
    }
    if (topology === "AsymmetricAutomaton") {
      return "Asymmetric";
    }
    if (topology === "SerpentineRibbon") {
      return rng.chance(0.45) ? "ChiralHelix" : "Bilateral";
    }
    if (topology === "PolyCoreColony" || topology === "TensegrityWeb") {
      const roll = rng.rangeU32(0, 3);
      if (roll === 0) return { Radial: { folds: rng.rangeU32(4, 7) } };
      if (roll === 1) return "Asymmetric";
      return "Bilateral";
    }
    return rng.chance(0.82) ? "Bilateral" : "ChiralHelix";
  }

  function pickLocomotionForTopology(topology, rng) {
    switch (topology) {
      case "ArthropodChain":
        return rng.chance(0.75) ? "ArticulatedGait" : "PeristalticTumble";
      case "SerpentineRibbon":
        return "SerpentineUndulation";
      case "RadialMedusa":
        return "MedusaPulse";
      case "BranchingDendrite":
        return "DendriticReach";
      case "AsymmetricAutomaton":
        return rng.chance(0.5) ? "GyroscopicGlide" : "ArticulatedGait";
      case "FractalLattice":
        return "GyroscopicGlide";
      case "PolyCoreColony":
        return "ColonySwarm";
      case "TensegrityWeb":
        return "TensegrityRoll";
      default:
        return "ArticulatedGait";
    }
  }

  function buildAnatomyGenes(topology, rng) {
    const ranges = {
      ArthropodChain: [3, 14, 2, 7, 1, 5],
      SerpentineRibbon: [7, 18, 0, 3, 2, 6],
      RadialMedusa: [5, 9, 0, 2, 4, 9],
      BranchingDendrite: [5, 11, 1, 4, 2, 7],
      AsymmetricAutomaton: [3, 8, 1, 5, 2, 6],
      FractalLattice: [5, 13, 0, 3, 2, 6],
      PolyCoreColony: [4, 12, 1, 4, 2, 6],
      TensegrityWeb: [5, 10, 2, 5, 1, 5],
    };
    const [segMin, segMax, limbMin, limbMax, tendMin, tendMax] = ranges[topology];
    return {
      segment_count: rng.rangeU32(segMin, segMax + 1),
      base_scale: rng.rangeF32(0.76, 1.38),
      taper_profile: rng.rangeU32(0, 6),
      limb_pairs: rng.rangeU32(limbMin, limbMax + 1),
      limb_reach: rng.rangeF32(46.0, 108.0),
      limb_segments: rng.chance(0.65) ? 3 : 2,
      tendril_count: rng.rangeU32(tendMin, tendMax + 1),
      tendril_nodes: rng.rangeU32(4, 9),
      branch_depth: rng.rangeU32(1, 4),
      colony_cores: rng.rangeU32(2, 5),
      asymmetry_bias: rng.rangeF32(-0.85, 0.85),
      oscillation_freq: rng.rangeF32(1.1, 4.2),
      bioluminescence: rng.rangeF32(0.45, 1.0),
    };
  }

  function buildColorPalette(rng) {
    const hueA = rng.rangeF32(0.0, 360.0);
    const harmony = rng.rangeU32(0, 5);
    let offB = 24.0;
    let offC = 332.0;
    if (harmony === 0) { offB = 180.0; offC = 300.0; }
    else if (harmony === 1) { offB = 120.0; offC = 240.0; }
    else if (harmony === 2) { offB = 42.0; offC = 200.0; }
    else if (harmony === 3) { offB = 150.0; offC = 210.0; }

    const hueB = f32(f32(hueA + offB) % 360.0);
    const hueC = f32(f32(hueA + offC) % 360.0);
    const hueG = f32(f32(hueA + 18.0) % 360.0);

    return {
      primary: hsvToRgb(hueA, rng.rangeF32(0.65, 0.96), rng.rangeF32(0.84, 1.0)),
      secondary: hsvToRgb(hueB, rng.rangeF32(0.60, 0.95), rng.rangeF32(0.78, 0.98)),
      accent: hsvToRgb(hueC, rng.rangeF32(0.72, 1.0), 0.98),
      glow: hsvToRgb(hueG, 0.48, 1.0),
    };
  }

  function buildCapabilities(topology, rng) {
    const count = rng.rangeU32(2, 5);
    const chosen = [];
    const anchorMap = {
      ArthropodChain: "SilkWeaver",
      SerpentineRibbon: "WordPlucker",
      RadialMedusa: "OrbitalAttractor",
      BranchingDendrite: "HyperlinkExplorer",
      AsymmetricAutomaton: "ArcResonator",
      FractalLattice: "CymaticSculptor",
      PolyCoreColony: "SymbioticCommunicator",
      TensegrityWeb: "ImageCarrier",
    };
    const anchor = anchorMap[topology];
    if (rng.chance(0.55)) {
      chosen.push({ kind: anchor, affinity: rng.rangeF32(0.55, 1.0) });
    }
    let guard = 0;
    while (chosen.length < count && guard < 32) {
      guard += 1;
      const kind = CAPABILITIES[rng.rangeU32(0, CAPABILITIES.length)];
      if (!chosen.some((c) => c.kind === kind)) {
        chosen.push({ kind, affinity: rng.rangeF32(0.38, 1.0) });
      }
    }
    return chosen;
  }

  function buildSonicGenome(rng) {
    return {
      root_freq: rng.rangeF32(55.0, 360.0),
      scale_id: rng.rangeU32(0, 12),
      fm_ratio: FM_RATIOS[rng.rangeU32(0, FM_RATIOS.length)],
      fm_brightness: rng.rangeF32(0.45, 2.35),
      timbre: TIMBRES[rng.rangeU32(0, TIMBRES.length)],
      rhythm_density: rng.rangeF32(0.28, 0.96),
      chord_interval: CHORD_INTERVALS[rng.rangeU32(0, CHORD_INTERVALS.length)],
    };
  }


  // Integer-only morphology matches noema-core; division truncates as in Rust.
  const intDiv = (a, b) => Math.trunc(a / b);
  const byteClamp = (v) => Math.max(0, Math.min(255, Math.trunc(v)));
  const SEGMENT_RANGES = [[3,14],[7,18],[5,9],[5,11],[3,8],[5,13],[4,12],[5,10]];
  function clampSegment(s) {
    for (const [key, limit] of Object.entries({outer:9,inner:8,partition:7,organelle:7,ornament:7,sensory:6,density:4,membrane:4})) s[key] %= limit;
    s.layers = Math.max(1, Math.min(4, s.layers));
    s.length = Math.max(8, s.length); s.width = Math.max(8, s.width);
    return s;
  }
  function validateMorphology(m) {
    if (!m || typeof m!=="object" || !Array.isArray(m.segments) || !Array.isArray(m.appendages)) {
      throw new Error("Invalid morphology: expected segment and appendage arrays");
    }
    const byteFields=(record,fields,label)=> {
      if(!record || typeof record!=="object")throw new Error(`Invalid morphology ${label}`);
      for(const field of fields)if(!Number.isInteger(record[field]) || record[field]<0 || record[field]>255) {
        throw new Error(`Invalid morphology ${label}.${field}: expected an unsigned byte`);
      }
    };
    for(const [i,segment] of m.segments.entries())byteFields(segment,["length","width","outer","inner","layers","partition","organelle","ornament","sensory","transparency","hue","angle","flex","osc_amp","osc_phase","attach","density","membrane"],`segment ${i}`);
    for(const [i,appendage] of m.appendages.entries())byteFields(appendage,["kind","segment","side","joints","length","taper","branch","node_shape","speed","curl","phase","hue"],`appendage ${i}`);
    byteFields(m,["pattern","pattern_freq"],"pattern");
    const def = {length:128,width:128,outer:0,inner:0,layers:1,partition:0,organelle:0,ornament:0,sensory:0,transparency:128,hue:128,angle:128,flex:128,osc_amp:64,osc_phase:0,attach:128,density:0,membrane:0};
    if (!m.segments.length) m.segments.push(def);
    while (m.segments.length < 2) m.segments.push({...m.segments[m.segments.length-1]});
    m.segments = m.segments.slice(0,18).map(clampSegment);
    m.appendages = m.appendages.slice(0,16);
    let physical = 0;
    m.appendages = m.appendages.filter((a) => {
      a.kind %= 12; a.segment %= m.segments.length; a.side %= 4;
      a.joints = Math.max(2, Math.min(8,a.joints)); a.length = Math.max(24,a.length);
      a.branch %= 4; a.node_shape %= 4;
      physical += a.side === 2 ? 2 : 1;
      return physical <= 22;
    });
    m.pattern %= 6; m.pattern_freq = Math.max(2,Math.min(6,m.pattern_freq));
    return m;
  }
  function taperPercent(profile,i,n) {
    const tri = 100 - Math.abs(intDiv(200*i,Math.max(n-1,1))-100);
    switch(profile) {
      case 0: return 100-intDiv(i*50,Math.max(n,1));
      case 1: return 55+intDiv(tri*45,100);
      case 2: return i%2===0 ? 114 : 72;
      case 3: return 70+intDiv(tri*40,100);
      case 4: return i===0 ? 132 : 86-intDiv(30*i,Math.max(n,1));
      default: return 96;
    }
  }
  function regionTemplate(rng,region,elong,armor,richness) {
    const R = (a,b) => rng.rangeU32(a,b);
    const outer = elong>150 ? [0,4,1,5][R(0,4)] : armor>150 ? [2,3,7,0][R(0,4)] : R(0,9);
    const inner=R(0,8), layers=1+R(0,2+intDiv(richness,128)), partition=R(0,7);
    const organelle=richness>60 ? R(0,7) : 0;
    const ornament=R(0,100)<50 ? 1+R(0,6) : 0;
    const sensory=region===0 ? (R(0,3)<2 ? 1+R(0,5):0) : (R(0,100)<12 ? 1+R(0,5):0);
    const transparency=40+R(0,160), hue=R(0,256);
    const width=elong>150 ? 40+R(0,50) : armor>150 ? 140+R(0,90) : 80+R(0,90);
    const length=byteClamp(60+R(0,100)+intDiv(elong*60,255));
    const angle=elong>150 || armor>150 ? 122+R(0,13) : 96+R(0,65);
    const flex=R(0,256), osc_amp=R(0,256), osc_phase=R(0,256), attach=60+R(0,136), density=R(0,4), membrane=R(0,4);
    return {length,width,outer,inner,layers,partition,organelle,ornament,sensory,transparency,hue,angle,flex,osc_amp,osc_phase,attach,density,membrane};
  }
  function generateMorphology(seed,topology,symmetry) {
    const rng=new SplitMix64(BigInt(seed)^0x4d4f5250485f5633n), R=(a,b)=>rng.rangeU32(a,b);
    const elong=R(0,256), armor=R(0,256), legginess=R(0,256), tendrilDom=R(0,256), richness=R(0,256);
    const [smin,smax]=SEGMENT_RANGES[TOPOLOGIES.indexOf(topology)];
    const jitter=R(0,3)-1;
    const n=Math.max(smin,Math.min(smax,smin+intDiv((smax-smin)*elong,255)+jitter));
    const regions=1+R(0,3), taper=R(0,6), segments=[];
    let start=0;
    for(let r=0;r<regions;r++) {
      const end=r+1===regions ? n : intDiv(n*(r+1),regions);
      const template=regionTemplate(rng,r,elong,armor,richness), period=1+R(0,3), subs=[];
      for(let p=0;p<period;p++) {
        const s={...template};
        if(p>0) {
          s.inner=R(0,8);s.partition=R(0,7);
          if(richness>60)s.organelle=R(0,7);
          const wscale=80+R(0,41);s.width=byteClamp(intDiv(s.width*wscale,100));
        }
        subs.push(s);
      }
      for(let i=start;i<end;i++) {
        const s={...subs[(i-start)%period]}, pct=taperPercent(taper,i,n), jw=R(0,13)-6, jl=R(0,13)-6;
        s.width=byteClamp(intDiv(s.width*pct,100)+jw);
        s.length=byteClamp(intDiv(s.length*(50+intDiv(pct,2)),100)+jl);
        if(R(0,100)<12) {
          const field=['organelle','ornament','partition','inner'][R(0,4)];
          s[field]=R(0,field==='inner'?8:7);
        }
        s.osc_phase=(i*37+s.osc_phase)%256;segments.push(clampSegment(s));
      }
      start=end;
    }
    const appendages=[], asym=symmetry==='Asymmetric', groups=intDiv(legginess*7,255);
    for(let g=0;g<groups;g++) {
      const segment=intDiv(g*n,Math.max(groups,1)),kind=[0,0,0,2,3,4,9,11][R(0,8)];
      const side=asym && R(0,100)<60 ? R(0,2) : 2, joints=kind===4 ? 3+R(0,3) : 2+R(0,3);
      appendages.push({kind,segment,side,joints,length:byteClamp(70+R(0,120)),taper:R(0,256),branch:kind===3?2:R(0,2),node_shape:R(0,4),speed:byteClamp(100+R(0,120)),curl:R(0,256),phase:R(0,256),hue:R(0,256)});
    }
    const antennae=R(0,3);
    for(let i=0;i<antennae;i++)appendages.push({kind:1,segment:0,side:2,joints:3+R(0,3),length:byteClamp(60+R(0,100)),taper:R(0,256),branch:R(0,2),node_shape:R(0,4),speed:byteClamp(90+R(0,100)),curl:R(0,256),phase:R(0,256),hue:R(0,256)});
    const tgroups=intDiv(tendrilDom*6,255);
    for(let i=0;i<tgroups;i++) {
      const kind=[5,5,6,7][R(0,4)], place=R(0,3),segment=place===0?0:place===1?n-1:R(0,n), side=asym?R(0,3):2;
      appendages.push({kind,segment,side,joints:4+R(0,5),length:byteClamp(60+R(0,140)),taper:R(0,256),branch:kind===6?1+R(0,3):0,node_shape:R(0,4),speed:byteClamp(80+R(0,120)),curl:R(0,256),phase:R(0,256),hue:R(0,256)});
    }
    if(R(0,100)<45) {
      const count=1+R(0,2);
      for(let i=0;i<count;i++) {
        const kind=R(0,2)===0?8:10,limit=Math.max(intDiv(n,3),1);
        appendages.push({kind,segment:R(0,limit),side:2,joints:2,length:byteClamp(80+R(0,140)),taper:R(0,256),branch:R(0,3),node_shape:R(0,4),speed:byteClamp(100+R(0,100)),curl:R(0,256),phase:R(0,256),hue:R(0,256)});
      }
    }
    return validateMorphology({segments,appendages,pattern:R(0,6),pattern_freq:2+R(0,5)});
  }


  function segmentColor(morph,palette,i) {
    const n=Math.max(1,morph.segments.length),freq=Math.max(2,morph.pattern_freq), pattern=morph.pattern%6;
    let base=palette.primary;
    if(pattern===1)base=lerpRgb(palette.primary,palette.secondary,i/Math.max(1,n-1));
    else if(pattern===2)base=intDiv(i,Math.max(1,intDiv(freq,2)))%2===0?palette.primary:palette.secondary;
    else if(pattern===3)base=intDiv(i,2)%2===0?palette.primary:palette.secondary;
    else if(pattern===4)base=i%freq===0?palette.accent:palette.primary;
    else if(pattern===5)base=i<intDiv(n,3)?palette.primary:i>intDiv(2*n,3)?palette.accent:palette.secondary;
    const shift=morph.segments[i]?(morph.segments[i].hue-128)*36/128:0;
    const [r,g,b]=base,max=Math.max(r,g,b),min=Math.min(r,g,b),d=max-min;
    let h=d<1e-6?0:Math.abs(max-r)<1e-6?60*((((g-b)/d)%6+6)%6):Math.abs(max-g)<1e-6?60*((b-r)/d+2):60*((r-g)/d+4);
    return hsvToRgb(((h+shift)%360+360)%360,max<1e-6?0:d/max,max);
  }

  function generateGenomeFromSeed(seedBig) {
    const seed = BigInt(seedBig) & MASK64;
    const rng = new SplitMix64(seed);
    const topology = TOPOLOGIES[rng.rangeU32(0, TOPOLOGIES.length)];
    const symmetry = pickSymmetryForTopology(topology, rng);
    const locomotion = pickLocomotionForTopology(topology, rng);

    const primary_chamber = CHAMBERS[rng.rangeU32(0, CHAMBERS.length)];
    const secondary_chamber = CHAMBERS[rng.rangeU32(0, CHAMBERS.length)];
    const head_morphology = HEADS[rng.rangeU32(0, HEADS.length)];
    const dorsal_structure = DORSALS[rng.rangeU32(0, DORSALS.length)];
    const material = MATERIALS[rng.rangeU32(0, MATERIALS.length)];

    const anatomy = buildAnatomyGenes(topology, rng);
    const palette = buildColorPalette(rng);
    const capabilities = buildCapabilities(topology, rng);
    const sonic = buildSonicGenome(rng);
    const speed_mul = rng.rangeF32(0.82, 1.65);

    const pIdx = rng.rangeU32(0, PREFIXES.length);
    const sIdx = rng.rangeU32(0, SUFFIXES.length);
    const gIdx = rng.rangeU32(0, GLYPHS.length);

    return {
      generator_version: GENOME_VERSION,
      seed_u64_hex: formatHexSeed(seed),
      seed_num_unsafe: seed.toString(),
      origin: "Procedural",
      species_name: PREFIXES[pIdx] + SUFFIXES[sIdx],
      glyph_tag: GLYPHS[gIdx],
      topology,
      symmetry,
      primary_chamber,
      secondary_chamber,
      head_morphology,
      dorsal_structure,
      material,
      locomotion,
      speed_mul,
      anatomy,
      palette,
      capabilities,
      sonic,
      morph: generateMorphology(seed, topology, symmetry),
      generation: 0, history: [], legacy_version: 0,
    };
  }

  function generateFoundingGenome(catalogId) {
    const clamped = Math.max(1, Math.min(FOUNDING_CATALOG_COUNT, Number(catalogId) | 0));
    const g = generateGenomeFromSeed(foundingSeed(clamped));
    g.origin = { FoundingCatalog: { catalog_id: clamped } };
    return g;
  }

  function mutateGenome(parent, rate, childSeedBig) {
    const childSeed = BigInt(childSeedBig) & MASK64;
    const fresh = generateGenomeFromSeed(childSeed);
    const rng = new SplitMix64(childSeed ^ 0xa5a55a5a13572468n);
    const r = f32(Math.max(0.05, Math.min(1.0, rate)));
    const child = JSON.parse(JSON.stringify(parent));
    child.seed_u64_hex = formatHexSeed(childSeed);
    child.seed_num_unsafe = childSeed.toString();
    child.generator_version = GENOME_VERSION;
    child.origin = { Mutated: { parent_seed: parent.seed_num_unsafe, rate: r } };

    if (rng.chance(r * 0.28)) {
      child.topology = fresh.topology;
      child.locomotion = fresh.locomotion;
      child.symmetry = fresh.symmetry;
    } else if (rng.chance(r * 0.35)) {
      child.locomotion = pickLocomotionForTopology(child.topology, rng);
    }
    if (rng.chance(r * 0.55)) child.primary_chamber = fresh.primary_chamber;
    if (rng.chance(r * 0.55)) child.secondary_chamber = fresh.secondary_chamber;
    if (rng.chance(r * 0.50)) child.head_morphology = fresh.head_morphology;
    if (rng.chance(r * 0.50)) child.dorsal_structure = fresh.dorsal_structure;
    if (rng.chance(r * 0.45)) child.material = fresh.material;
    if (rng.chance(r * 0.65)) {
      child.palette = fresh.palette;
    } else {
      child.palette.primary = lerpRgb(child.palette.primary, fresh.palette.primary, 0.35);
      child.palette.secondary = lerpRgb(child.palette.secondary, fresh.palette.secondary, 0.35);
      child.palette.accent = lerpRgb(child.palette.accent, fresh.palette.accent, 0.40);
      child.palette.glow = lerpRgb(child.palette.glow, fresh.palette.glow, 0.40);
    }
    if (rng.chance(r * 0.60)) child.anatomy.segment_count = fresh.anatomy.segment_count;
    if (rng.chance(r * 0.60)) {
      child.anatomy.limb_pairs = fresh.anatomy.limb_pairs;
      child.anatomy.limb_reach = fresh.anatomy.limb_reach;
    }
    if (rng.chance(r * 0.60)) {
      child.anatomy.tendril_count = fresh.anatomy.tendril_count;
      child.anatomy.tendril_nodes = fresh.anatomy.tendril_nodes;
    }
    child.anatomy.base_scale = lerpF32(child.anatomy.base_scale, fresh.anatomy.base_scale, r * 0.5);
    child.anatomy.bioluminescence = lerpF32(child.anatomy.bioluminescence, fresh.anatomy.bioluminescence, r * 0.6);
    child.speed_mul = lerpF32(child.speed_mul, fresh.speed_mul, r * 0.5);
    if (rng.chance(r * 0.60)) {
      child.capabilities = fresh.capabilities;
    }
    child.species_name = fresh.species_name;
    child.glyph_tag = fresh.glyph_tag;
    child.generation = Math.min(4294967295, (parent.generation || 0) + 1);
    child.history = [parent.seed_u64_hex];
    child.morph = JSON.parse(JSON.stringify(parent.morph || generateMorphology(BigInt(parent.seed_num_unsafe), parent.topology, parent.symmetry)));
    child.morph.segments = child.morph.segments.map((s,i) => rng.chance(r) ? {...fresh.morph.segments[i%fresh.morph.segments.length]} : s);
    child.morph.appendages = child.morph.appendages.map((a,i) => rng.chance(r) && fresh.morph.appendages.length ? {...fresh.morph.appendages[i%fresh.morph.appendages.length]} : a);
    if(rng.chance(r*.3)) {
      if(rng.chance(.5) && fresh.morph.appendages.length) child.morph.appendages.push({...fresh.morph.appendages[rng.rangeU32(0,fresh.morph.appendages.length)]});
      else child.morph.appendages.pop();
    }
    validateMorphology(child.morph);
    return child;
  }

  function crossbreedGenomes(a, b, childSeedBig) {
    const childSeed = BigInt(childSeedBig) & MASK64;
    const rng = new SplitMix64(childSeed ^ 0x517cc1b727220a95n);
    const pickA = () => rng.chance(0.5);
    const topology = pickA() ? a.topology : b.topology;
    const blendT = rng.rangeF32(0.25, 0.75);
    const capabilities = [];
    for (const cap of [...a.capabilities, ...b.capabilities]) {
      if (!capabilities.some((c) => c.kind === cap.kind) &&
          capabilities.length < 4 && (capabilities.length < 2 || rng.chance(0.55))) {
        capabilities.push({ ...cap });
      }
    }
    if (capabilities.length < 2) {
      capabilities.push(...buildCapabilities(topology, rng));
    }
    const pIdx = rng.rangeU32(0, PREFIXES.length);
    const sIdx = rng.rangeU32(0, SUFFIXES.length);
    const gIdx = rng.rangeU32(0, GLYPHS.length);
    const child = {
      generator_version: GENOME_VERSION,
      seed_u64_hex: formatHexSeed(childSeed),
      seed_num_unsafe: childSeed.toString(),
      origin: { Crossbred: { parent_a: a.seed_num_unsafe, parent_b: b.seed_num_unsafe } },
      species_name: PREFIXES[pIdx] + SUFFIXES[sIdx],
      glyph_tag: GLYPHS[gIdx],
      topology,
      symmetry: pickA() ? a.symmetry : b.symmetry,
      primary_chamber: a.primary_chamber,
      secondary_chamber: b.secondary_chamber,
      head_morphology: pickA() ? a.head_morphology : b.head_morphology,
      dorsal_structure: pickA() ? a.dorsal_structure : b.dorsal_structure,
      material: pickA() ? a.material : b.material,
      locomotion: pickLocomotionForTopology(topology, rng),
      speed_mul: lerpF32(a.speed_mul, b.speed_mul, 0.5),
      anatomy: {
        segment_count: Math.floor((a.anatomy.segment_count + b.anatomy.segment_count) / 2),
        base_scale: lerpF32(a.anatomy.base_scale, b.anatomy.base_scale, blendT),
        taper_profile: pickA() ? a.anatomy.taper_profile : b.anatomy.taper_profile,
        limb_pairs: pickA() ? a.anatomy.limb_pairs : b.anatomy.limb_pairs,
        limb_reach: lerpF32(a.anatomy.limb_reach, b.anatomy.limb_reach, 0.5),
        limb_segments: pickA() ? a.anatomy.limb_segments : b.anatomy.limb_segments,
        tendril_count: Math.floor((a.anatomy.tendril_count + b.anatomy.tendril_count) / 2),
        tendril_nodes: Math.floor((a.anatomy.tendril_nodes + b.anatomy.tendril_nodes) / 2),
        branch_depth: Math.max(a.anatomy.branch_depth, b.anatomy.branch_depth),
        colony_cores: Math.floor((a.anatomy.colony_cores + b.anatomy.colony_cores) / 2),
        asymmetry_bias: lerpF32(a.anatomy.asymmetry_bias, b.anatomy.asymmetry_bias, blendT),
        oscillation_freq: lerpF32(a.anatomy.oscillation_freq, b.anatomy.oscillation_freq, 0.5),
        bioluminescence: lerpF32(a.anatomy.bioluminescence, b.anatomy.bioluminescence, blendT),
      },
      palette: {
        primary: lerpRgb(a.palette.primary, b.palette.primary, blendT),
        secondary: lerpRgb(a.palette.secondary, b.palette.secondary, 1.0 - blendT),
        accent: pickA() ? a.palette.accent : b.palette.accent,
        glow: lerpRgb(a.palette.glow, b.palette.glow, 0.5),
      },
      morph: JSON.parse(JSON.stringify(pickA() ? a.morph : b.morph)),
      generation: Math.min(4294967295,Math.max(a.generation||0,b.generation||0)+1),
      history: [a.seed_u64_hex,b.seed_u64_hex], legacy_version:0,
      capabilities: capabilities.slice(0, 4),
      sonic: {
        root_freq: lerpF32(a.sonic.root_freq, b.sonic.root_freq, blendT),
        scale_id: pickA() ? a.sonic.scale_id : b.sonic.scale_id,
        fm_ratio: pickA() ? a.sonic.fm_ratio : b.sonic.fm_ratio,
        fm_brightness: lerpF32(a.sonic.fm_brightness, b.sonic.fm_brightness, 0.5),
        timbre: pickA() ? a.sonic.timbre : b.sonic.timbre,
        rhythm_density: lerpF32(a.sonic.rhythm_density, b.sonic.rhythm_density, 0.5),
        chord_interval: pickA() ? a.sonic.chord_interval : b.sonic.chord_interval,
      },
    };
    child.morph.segments=child.morph.segments.map((segment,i)=> {
      const donor=pickA()?a.morph:b.morph;
      return donor?.segments.length?{...donor.segments[i%donor.segments.length]}:segment;
    });
    child.morph.appendages=child.morph.appendages.map((appendage,i)=> {
      const donor=pickA()?a.morph:b.morph;
      return donor?.appendages.length?{...donor.appendages[i%donor.appendages.length]}:appendage;
    });
    validateMorphology(child.morph);
    return child;
  }

  function createDefaultProfile(genome, customName) {
    const now = Math.floor(Date.now() / 1000);
    return {
      custom_name: customName || null,
      favorite: false,
      created_at_unix: now,
      last_seen_unix: now,
      age_seconds: 0,
      growth_stage: 1.0,
      words_harvested: 0,
      habitats_visited: [],
      favorite_words: [],
      personality: {
        curiosity: 0.65,
        boldness: 0.5,
        sociability: 0.55,
        playfulness: 0.6,
        contemplation: 0.5,
      },
      memories: [
        {
          timestamp_unix: now,
          kind: "genesis",
          detail: `Emergence of ${genome.species_name} (${TOPOLOGY_LABELS[genome.topology]}) from ${genome.seed_u64_hex}`,
        },
      ],
    };
  }

  function createSpecimenBundle(genome, profile) {
    // Emit JSON compatible with Rust SpecimenBundle (note Rust u64 seed deserializes from integer;
    // for safe JS->Rust exchange we store standard numeric seed when <= MAX_SAFE_INTEGER or use raw JSON BigInt).
    const nowProfile = profile || createDefaultProfile(genome);
    return {
      schema: SPECIMEN_BUNDLE_SCHEMA,
      seed_hex: genome.seed_u64_hex,
      generator_version: GENOME_VERSION,
      genome: {
        generator_version: genome.generator_version,
        seed: genome.seed_u64_hex,
        origin: genome.origin,
        species_name: genome.species_name,
        glyph_tag: genome.glyph_tag,
        topology: genome.topology,
        symmetry: genome.symmetry,
        primary_chamber: genome.primary_chamber,
        secondary_chamber: genome.secondary_chamber,
        head_morphology: genome.head_morphology,
        dorsal_structure: genome.dorsal_structure,
        material: genome.material,
        locomotion: genome.locomotion,
        speed_mul: genome.speed_mul,
        anatomy: genome.anatomy,
        palette: genome.palette,
        capabilities: genome.capabilities,
        sonic: genome.sonic,
        morph: genome.morph,
        generation: genome.generation || 0,
        history: genome.history || [],
        legacy_version: genome.legacy_version || 0,
      },
      profile: nowProfile,
    };
  }

  function parseBundleJson(jsonText) {
    // Preserve 64-bit integer seed precision by quoting large `"seed": 12345...` numbers before JSON.parse
    const safeText = String(jsonText).replace(/"(seed|parent_seed|parent_a|parent_b)"\s*:\s*(\d+)/g, '"$1":"$2"');
    const obj = JSON.parse(safeText);
    if (!obj || obj.schema !== SPECIMEN_BUNDLE_SCHEMA) {
      throw new Error("Unsupported NOEMA specimen schema; DNA was not opened");
    }
    for (const version of [obj.generator_version, obj.genome?.generator_version]) {
      if (!Number.isInteger(version) || version < 1 || version > GENOME_VERSION) {
        throw new Error("Unsupported NOEMA specimen generator; DNA was not opened");
      }
    }
    let seedBig;
    if (obj.seed_hex) {
      seedBig = parseSeedInput(obj.seed_hex).seed;
    } else if (obj.genome && obj.genome.seed !== undefined) {
      seedBig = String(obj.genome.seed).startsWith("0x")
        ? BigInt(obj.genome.seed)
        : BigInt(obj.genome.seed);
    } else {
      throw new Error("Specimen bundle missing genetic seed");
    }
    if(seedBig<0n || seedBig>MASK64)throw new Error("Specimen seed is outside the unsigned 64-bit range");
    if(obj.genome?.seed!==undefined && BigInt(obj.genome.seed)!==seedBig)throw new Error("Specimen seed and seed_hex disagree");
    let needsMorph=!obj.genome || obj.genome.morph===undefined;
    if(obj.genome && obj.genome.morph!==undefined) {
      needsMorph=Array.isArray(obj.genome.morph?.segments) && obj.genome.morph.segments.length===0;
      validateMorphology(obj.genome.morph);
    }
    const regen = generateGenomeFromSeed(seedBig);
    // Saved descendants are full genomes, not seed recipes. Preserve inherited traits.
    if (obj.genome) {
      for (const field of ["generator_version","origin","species_name","glyph_tag","topology","symmetry","primary_chamber","secondary_chamber","head_morphology","dorsal_structure","material","locomotion","speed_mul","anatomy","palette","capabilities","sonic","morph","generation","history","legacy_version"]) {
        if (obj.genome[field] !== undefined) regen[field] = obj.genome[field];
      }
    }
    if(!TOPOLOGIES.includes(regen.topology))throw new Error("Invalid specimen body topology");
    for(const name of ["anatomy","sonic"]) {
      const baseline=generateGenomeFromSeed(seedBig)[name];
      if(!regen[name] || typeof regen[name]!=="object")throw new Error(`Invalid specimen ${name}`);
      for(const [key,value] of Object.entries(baseline))if(typeof value==="number" && (typeof regen[name][key]!=="number" || !Number.isFinite(regen[name][key])))throw new Error(`Invalid specimen ${name}.${key}`);
    }
    if(!regen.palette || ["primary","secondary","accent","glow"].some((name)=>!Array.isArray(regen.palette[name]) || regen.palette[name].length!==3 || regen.palette[name].some((v)=>typeof v!=="number" || !Number.isFinite(v))))throw new Error("Invalid specimen color palette");
    if(!Array.isArray(regen.capabilities) || regen.capabilities.some((c)=>!c || typeof c.kind!=="string" || typeof c.affinity!=="number" || !Number.isFinite(c.affinity)))throw new Error("Invalid specimen capabilities");
    if(typeof regen.speed_mul!=="number" || !Number.isFinite(regen.speed_mul))throw new Error("Invalid specimen speed");
    if (needsMorph) {
      regen.morph = generateMorphology(seedBig, regen.topology, regen.symmetry);
      regen.legacy_version = regen.generator_version || 1;
    }
    regen.generator_version = GENOME_VERSION;
    validateMorphology(regen.morph);
    const profile = obj.profile || createDefaultProfile(regen);
    return { genome: regen, profile };
  }

  function stringifyBundle(bundle) {
    const clone = JSON.parse(JSON.stringify(bundle));
    const seedDec = BigInt(bundle.seed_hex).toString();
    clone.genome.seed = "__NOEMA_SEED_DEC__";
    return JSON.stringify(clone, null, 2).replace('"__NOEMA_SEED_DEC__"', seedDec);
  }

  const api = {
    GENOME_VERSION,
    FOUNDING_CATALOG_COUNT,
    SPECIMEN_BUNDLE_SCHEMA,
    TOPOLOGIES,
    TOPOLOGY_LABELS,
    SplitMix64,
    formatHexSeed,
    foundingSeed,
    parseSeedInput,
    randomSeed64,
    segmentColor,
    generateMorphology,
    validateMorphology,
    generateGenomeFromSeed,
    generateFoundingGenome,
    mutateGenome,
    crossbreedGenomes,
    createDefaultProfile,
    createSpecimenBundle,
    parseBundleJson,
    stringifyBundle,
  };

  globalScope.NoemaGenome = api;
  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : window);
