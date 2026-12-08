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
legacyBundle.genome.generator_version = 2;
legacyBundle.genome.palette.primary = [0.2,0.3,0.4];
const migrated = G.parseBundleJson(G.stringifyBundle(legacyBundle)).genome;
assert.deepEqual(migrated.palette.primary,[0.2,0.3,0.4]);
assert.equal(migrated.generator_version,3);
assert.equal(migrated.legacy_version,2);
assert.ok(migrated.morph.segments.length>=2);

// 6. Rust numeric lineage seeds remain exact when larger than JS safe integers.
const rawLineage = G.stringifyBundle(G.createSpecimenBundle(mutant)).replace('"parent_seed": "9223372036854775809"','"parent_seed": 9223372036854775809');
assert.equal(G.parseBundleJson(rawLineage).genome.origin.Mutated.parent_seed,"9223372036854775809");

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

console.log("PASS: Extension genome bundle, seed parsing, mutation, and crossbreeding tests passed.");
