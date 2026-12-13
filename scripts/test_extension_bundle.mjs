import { createRequire } from "node:module";
import assert from "node:assert/strict";
import path from "node:path";
import fs from "node:fs";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");

const G = require(path.join(repoRoot, "extension", "src", "genome.js"));

// 1. Hex & Founding seed parsing
const parsedHex = G.parseSeedInput("0x7E9C4A1F82B6D305");
assert.equal(parsedHex.kind, "hex");
assert.equal(G.formatHexSeed(parsedHex.seed), "0x7E9C4A1F82B6D305");

const parsedFounding = G.parseSeedInput("#7");
assert.equal(parsedFounding.kind, "founding");
assert.equal(parsedFounding.catalogId, 7);

assert.throws(() => G.parseSeedInput("#0"));
assert.throws(() => G.parseSeedInput("#1112"));
assert.throws(() => G.parseSeedInput("0xNOTHEX"));

// 2. Mutation & crossbreeding preserve valid genomes and origins
const parentA = G.generateGenomeFromSeed(0x8000000000000001n);
const parentB = G.generateFoundingGenome(15);
const mutant = G.mutateGenome(parentA, 0.5, 0x123456789ABCDEF0n);
assert.ok(mutant.origin.Mutated);
assert.equal(mutant.seed_u64_hex, "0x123456789ABCDEF0");

const child = G.crossbreedGenomes(parentA, parentB, 0xFEDCBA9876543210n);
assert.ok(child.origin.Crossbred);
assert.ok(child.capabilities.length >= 2 && child.capabilities.length <= 4);

// 3. Bundle serialization preserves full 64-bit unsigned integer precision
const profile = G.createDefaultProfile(parentA, "Aetheris");
const bundle = G.createSpecimenBundle(parentA, profile);
const json = G.stringifyBundle(bundle);
assert.ok(json.includes('"seed": 9223372036854775809'));
const restored = G.parseBundleJson(json);
assert.equal(restored.genome.seed_u64_hex, "0x8000000000000001");
assert.equal(restored.profile.custom_name, "Aetheris");

// 4. Inherited DNA survives browser export/import; seed regeneration cannot recreate it.
for (const descendant of [mutant, child]) {
  descendant.morph.segments[0].width = 219;
  descendant.species_name = "Inherited specimen";
  const snapshot = G.createSpecimenBundle(descendant);
  const restoredDescendant = G.parseBundleJson(G.stringifyBundle(snapshot));
  assert.deepEqual(G.createSpecimenBundle(restoredDescendant.genome, snapshot.profile), snapshot);
  assert.equal(restoredDescendant.genome.morph.segments[0].width,219);
}

// 5. Full founding catalog respects morphology complexity and determinism budgets.
const shapes = new Set(), appendages = new Set();
for (let id=1;id<=G.FOUNDING_CATALOG_COUNT;id++) {
  const genome = G.generateFoundingGenome(id), m = genome.morph;
  assert.ok(m.segments.length >= 2 && m.segments.length <= 18);
  assert.ok(m.appendages.length <= 16);
  assert.ok(m.appendages.reduce((sum,a)=>sum+(a.side===2?2:1),0) <= 22);
  for(const [i,segment] of m.segments.entries()) {
    shapes.add(segment.outer);
    assert.ok(G.segmentColor(m,genome.palette,i).every((c)=>Number.isFinite(c) && c>=0 && c<=1));
  }
  for(const a of m.appendages) { appendages.add(a.kind); assert.ok(a.segment < m.segments.length); }
  assert.deepEqual(G.generateMorphology(BigInt(genome.seed_num_unsafe),genome.topology,genome.symmetry),m);
}
assert.equal(shapes.size,9);
assert.equal(appendages.size,12);

// Legacy bundles retain inherited traits when deterministic morphology is added.
const legacyBundle = G.createSpecimenBundle(mutant);
delete legacyBundle.genome.morph;
legacyBundle.generator_version = 2;
legacyBundle.genome.generator_version = 2;
legacyBundle.genome.palette.primary = [0.2,0.3,0.4];
const migrated = G.parseBundleJson(G.stringifyBundle(legacyBundle)).genome;
assert.deepEqual(migrated.palette.primary,[0.2,0.3,0.4]);
assert.equal(migrated.generator_version,3);
assert.equal(migrated.legacy_version,2);
assert.ok(migrated.morph.segments.length>=2);

// Real v0.4.0 browser-exported descendant, also used by the desktop migration test.
const historical=fs.readFileSync(path.join(repoRoot,"crates/noema-core/tests/fixtures/habitat-v0.4.0.noema.json"),"utf8");
const legacyRestored=G.parseBundleJson(historical);
assert.equal(legacyRestored.genome.seed_u64_hex,"0xBA9876543210FEDC");
assert.equal(legacyRestored.genome.origin.Mutated.parent_seed,"18364758544493064721");
assert.equal(legacyRestored.genome.species_name,"Mycellattice");
assert.equal(legacyRestored.genome.legacy_version,2);
assert.equal(legacyRestored.profile.custom_name,"Archive fixture");
assert.equal(legacyRestored.profile.memories[0].timestamp_unix,1765000000);
assert.equal(legacyRestored.profile.favorite,true);

// Unknown schemas and generators must not silently downconvert on import.
for (const edit of [
  (b)=>b.schema="noema.specimen.v3",
  (b)=>b.generator_version=99,
  (b)=>b.genome.generator_version=99,
]) {
  const future=structuredClone(bundle);
  edit(future);
  assert.throws(()=>G.parseBundleJson(G.stringifyBundle(future)),/Unsupported NOEMA specimen/);
}

// 6. Rust numeric lineage seeds remain exact when larger than JS safe integers.
const rawLineage = G.stringifyBundle(G.createSpecimenBundle(mutant)).replace('"parent_seed": "9223372036854775809"','"parent_seed": 9223372036854775809');
assert.equal(G.parseBundleJson(rawLineage).genome.origin.Mutated.parent_seed,"9223372036854775809");

// Reject malformed imported gene types; valid byte codes and counts are normalized.
for(const damage of [
  (b)=>b.genome.morph=null,
  (b)=>b.genome.morph.segments="segments",
  (b)=>b.genome.morph.appendages=[null],
  (b)=>b.genome.morph.segments[0].width=-1,
  (b)=>b.genome.morph.segments[0].outer=256,
  (b)=>b.genome.morph.segments[0].layers=1.5,
  (b)=>b.genome.morph.segments[0].hue="128",
  (b)=>delete b.genome.morph.segments[0].flex,
  (b)=>b.genome.palette.primary=[null,1,1],
  (b)=>b.genome.topology="Unknown",
  (b)=>b.genome.anatomy=null,
  (b)=>b.genome.seed="1",
]) {
  const damaged=structuredClone(bundle);damage(damaged);
  assert.throws(()=>G.parseBundleJson(JSON.stringify(damaged)),/Invalid|disagree/);
}
const excessive=structuredClone(bundle);
excessive.genome.morph.segments=Array.from({length:40},()=>({...bundle.genome.morph.segments[0],outer:255,layers:255,partition:255}));
excessive.genome.morph.appendages=Array.from({length:30},()=>({...parentA.morph.appendages[0],segment:255,side:2,joints:255}));
const bounded=G.parseBundleJson(JSON.stringify(excessive)).genome.morph;
assert.equal(bounded.segments.length,18);assert.equal(bounded.segments[0].outer,3);
assert.equal(bounded.segments[0].layers,4);assert.ok(bounded.appendages.length<=11);
assert.ok(bounded.appendages.every((a)=>a.joints===8 && a.segment<18));

// Morphological descendants actually vary appendages and mix parent anatomy.
const taggedA=structuredClone(parentA),taggedB=structuredClone(parentB);
for(const a of taggedA.morph.appendages)a.hue=11;
for(const a of taggedB.morph.appendages)a.hue=211;
const mutatedAppendages=G.mutateGenome(taggedA,1,12n).morph.appendages;
assert.ok(mutatedAppendages.some((a)=>a.hue!==11));
let mixed=false;
for(let seed=1n;seed<=32n;seed++) {
  const hues=new Set(G.crossbreedGenomes(taggedA,taggedB,seed).morph.appendages.map((a)=>a.hue));
  if(hues.has(11)&&hues.has(211))mixed=true;
}
assert.ok(mixed,"crossbreeding should combine appendages from both parents");

// 7. Execute the actual browser rig/update/draw code with a finite-coordinate canvas spy.
// This checks model integration without claiming a real browser visual smoke test.
const sandbox = { NoemaGenome:G, NoemaAudio:{WebSynthEngine:class {playNote() {}}}, innerWidth:1280,innerHeight:800 };
vm.createContext(sandbox);
vm.runInContext(fs.readFileSync(path.join(repoRoot,"extension/src/sim_overlay.js"),"utf8"),sandbox);
const controller=sandbox.__NOEMA_HABITAT__;
controller.mount=()=>{};
let drawCalls=0;
controller.ctx=new Proxy({}, {get:(_target,key)=> (...args)=> {
  drawCalls++;
  for(const arg of args) if(typeof arg === "number")assert.ok(Number.isFinite(arg),`nonfinite canvas ${String(key)}`);
}});
for(let id=1;id<=48;id++) {
  const genome=G.generateFoundingGenome(id);
  controller.organisms=[];
  controller.releaseOrganism(genome);
  const rig=controller.organisms[0].rig;
  const physical=genome.morph.appendages.reduce((n,a)=>n+(a.side===2?2:1),0);
  assert.equal(rig.limbs.length+rig.tendrils.length+rig.flaps.length,physical);
  for(let frame=0;frame<40;frame++) {controller.update(1/60,frame*1000/60);controller.draw();}
  for(const node of rig.nodes)assert.ok([node.x,node.y,node.w,node.l].every(Number.isFinite));
}
assert.ok(drawCalls>10000);

// Popup seed entry restores current and collected descendants instead of regenerating them.
const popupElements=new Map();
const popupContext=new Proxy({}, {get:()=> (...args)=> {for(const n of args)if(typeof n==="number")assert.ok(Number.isFinite(n));}});
function popupElement() { return {style:{},value:"",textContent:"",innerHTML:"",width:360,height:140,listeners:{},append(){},appendChild(){},addEventListener(type,fn){this.listeners[type]=fn;},getContext(){return popupContext;}}; }
const activeSnapshot=G.createSpecimenBundle(mutant,G.createDefaultProfile(mutant,"Current descendant"));
const collectionSnapshot=G.createSpecimenBundle(child,G.createDefaultProfile(child,"Collected descendant"));
let popupSaved;
const popupSandbox={window:{NoemaGenome:G},document:{getElementById(id){if(!popupElements.has(id))popupElements.set(id,popupElement());return popupElements.get(id);},createElement:popupElement},chrome:{storage:{local:{get(_keys,callback){callback({noema_habitat_state_v2:{activeJson:G.stringifyBundle(activeSnapshot),collection:[{seedHex:child.seed_u64_hex,name:"Collected descendant",topology:child.topology,rawJson:G.stringifyBundle(collectionSnapshot)}]}});},set(value){popupSaved=value.noema_habitat_state_v2;}}}}};
vm.createContext(popupSandbox);
vm.runInContext(fs.readFileSync(path.join(repoRoot,"extension/popup.js"),"utf8"),popupSandbox);
for(const expected of [activeSnapshot,collectionSnapshot]) {
  popupElements.get("seed-input").value=expected.seed_hex;
  popupElements.get("btn-load-seed").listeners.click();
  const recalled=G.parseBundleJson(popupSaved.activeJson);
  assert.deepEqual(G.createSpecimenBundle(recalled.genome,recalled.profile),expected);
  assert.match(popupElements.get("status-bar").textContent,/Restored saved DNA/);
}

// Opening an older popup must not autosave a fallback over newer browser DNA.
const future=structuredClone(activeSnapshot);
future.schema="noema.specimen.v3";
const futureStorage={activeJson:G.stringifyBundle(future),collection:[],muted:true,volume:0.3};
const originalStorage=JSON.stringify(futureStorage);
let futureWrites=0;
const safeElements=new Map();
const futurePopup={
  window:{NoemaGenome:G},
  document:{
    getElementById(id){if(!safeElements.has(id))safeElements.set(id,popupElement());return safeElements.get(id);},
    createElement:popupElement,
  },
  chrome:{storage:{local:{
    get(_keys, callback){callback({noema_habitat_state_v2:futureStorage});},
    set(){futureWrites++;},
  }}},
};
vm.createContext(futurePopup);
vm.runInContext(fs.readFileSync(path.join(repoRoot,"extension/popup.js"),"utf8"),futurePopup);
assert.match(safeElements.get("status-bar").textContent,/Saved data kept unchanged.*Unsupported/);
safeElements.get("name-input").value="Temporary name";
safeElements.get("btn-rename").listeners.click();
assert.equal(futureWrites,0);
assert.equal(JSON.stringify(futureStorage),originalStorage);
assert.match(safeElements.get("status-bar").textContent,/This session is not saving/);

console.log("PASS: Extension genome bundle, seed parsing, mutation, and crossbreeding tests passed.");
