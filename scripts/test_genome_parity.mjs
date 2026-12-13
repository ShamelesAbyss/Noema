import { execSync, execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");

const NoemaGenome = require(path.join(repoRoot, "extension", "src", "genome.js"));

const rawJson = execSync("cargo run --quiet -p noema-core --example dump_golden_genomes", {
  cwd: repoRoot,
  encoding: "utf8",
});

// Preserve exact 64-bit integer seeds before JSON.parse
const safeJson = rawJson.replace(/"seed"\s*:\s*(\d+)/g, '"seed":"$1"');
const golden = JSON.parse(safeJson);

function approxEq(a, b, eps = 2e-5) {
  return Math.abs(a - b) <= Math.max(eps, Math.abs(a) * 1e-6);
}

function assertVec3Eq(a, b, label, ctx) {
  for (let i = 0; i < 3; i++) {
    if (!approxEq(a[i], b[i], 1e-4)) {
      throw new Error(`${ctx} ${label}[${i}] mismatch: rust=${a[i]} js=${b[i]}`);
    }
  }
}

for (const rustG of golden) {
  const seedBig = BigInt(rustG.seed);
  const jsG = NoemaGenome.generateGenomeFromSeed(seedBig);
  if (JSON.stringify(rustG.morph) !== JSON.stringify(jsG.morph)) {
    throw new Error(`Morphology mismatch for ${rustG.seed}: rust=${JSON.stringify(rustG.morph)} js=${JSON.stringify(jsG.morph)}`);
  }
  const ctx = `Seed ${NoemaGenome.formatHexSeed(seedBig)} (${rustG.species_name})`;

  const exactFields = [
    "generator_version",
    "species_name",
    "glyph_tag",
    "topology",
    "primary_chamber",
    "secondary_chamber",
    "head_morphology",
    "dorsal_structure",
    "material",
    "locomotion",
  ];

  for (const field of exactFields) {
    if (rustG[field] !== jsG[field]) {
      throw new Error(`${ctx} field ${field} mismatch: rust=${rustG[field]} js=${jsG[field]}`);
    }
  }

  if (JSON.stringify(rustG.symmetry) !== JSON.stringify(jsG.symmetry)) {
    throw new Error(
      `${ctx} symmetry mismatch: rust=${JSON.stringify(rustG.symmetry)} js=${JSON.stringify(jsG.symmetry)}`
    );
  }

  if (!approxEq(rustG.speed_mul, jsG.speed_mul)) {
    throw new Error(`${ctx} speed_mul mismatch: rust=${rustG.speed_mul} js=${jsG.speed_mul}`);
  }

  const anatomyExact = [
    "segment_count",
    "taper_profile",
    "limb_pairs",
    "limb_segments",
    "tendril_count",
    "tendril_nodes",
    "branch_depth",
    "colony_cores",
  ];
  for (const k of anatomyExact) {
    if (rustG.anatomy[k] !== jsG.anatomy[k]) {
      throw new Error(`${ctx} anatomy.${k} mismatch: rust=${rustG.anatomy[k]} js=${jsG.anatomy[k]}`);
    }
  }

  for (const k of ["base_scale", "limb_reach", "asymmetry_bias", "oscillation_freq", "bioluminescence"]) {
    if (!approxEq(rustG.anatomy[k], jsG.anatomy[k])) {
      throw new Error(`${ctx} anatomy.${k} mismatch: rust=${rustG.anatomy[k]} js=${jsG.anatomy[k]}`);
    }
  }

  assertVec3Eq(rustG.palette.primary, jsG.palette.primary, "palette.primary", ctx);
  assertVec3Eq(rustG.palette.secondary, jsG.palette.secondary, "palette.secondary", ctx);
  assertVec3Eq(rustG.palette.accent, jsG.palette.accent, "palette.accent", ctx);
  assertVec3Eq(rustG.palette.glow, jsG.palette.glow, "palette.glow", ctx);

  if (rustG.capabilities.length !== jsG.capabilities.length) {
    throw new Error(`${ctx} capabilities length mismatch`);
  }
  for (let i = 0; i < rustG.capabilities.length; i++) {
    if (
      rustG.capabilities[i].kind !== jsG.capabilities[i].kind ||
      !approxEq(rustG.capabilities[i].affinity, jsG.capabilities[i].affinity)
    ) {
      throw new Error(`${ctx} capability[${i}] mismatch`);
    }
  }

  if (
    rustG.sonic.scale_id !== jsG.sonic.scale_id ||
    rustG.sonic.timbre !== jsG.sonic.timbre ||
    !approxEq(rustG.sonic.root_freq, jsG.sonic.root_freq, 1e-3) ||
    !approxEq(rustG.sonic.fm_ratio, jsG.sonic.fm_ratio) ||
    !approxEq(rustG.sonic.fm_brightness, jsG.sonic.fm_brightness) ||
    !approxEq(rustG.sonic.rhythm_density, jsG.sonic.rhythm_density) ||
    !approxEq(rustG.sonic.chord_interval, jsG.sonic.chord_interval)
  ) {
    throw new Error(`${ctx} sonic mismatch: rust=${JSON.stringify(rustG.sonic)} js=${JSON.stringify(jsG.sonic)}`);
  }
}

console.log(`PASS: ${golden.length}/${golden.length} golden genomes match 100% between Rust noema-core and JS extension.`);

// Real JS -> Rust -> JS transfer for descendants, including altered inherited DNA.
const transferParents=[NoemaGenome.generateGenomeFromSeed(0x8000000000000001n),NoemaGenome.generateFoundingGenome(15)];
const descendants=[NoemaGenome.mutateGenome(transferParents[0],.6,0xffffffffffffffffn),NoemaGenome.crossbreedGenomes(...transferParents,0xfffffffffffffffen)];
function assertTransferEqual(a,b,label) {
  if(typeof a==="number" && typeof b==="number") {
    if(!approxEq(a,b))throw new Error(`${label}: transfer changed number ${a} -> ${b}`);
  } else if(a && typeof a==="object") {
    if(!b || JSON.stringify(Object.keys(a))!==JSON.stringify(Object.keys(b)))throw new Error(`${label}: transfer changed fields`);
    for(const key of Object.keys(a))assertTransferEqual(a[key],b[key],`${label}.${key}`);
  } else if(a!==b)throw new Error(`${label}: transfer changed ${a} -> ${b}`);
}
for(const descendant of descendants) {
  descendant.morph.segments[0].width=219;
  descendant.species_name="Inherited transfer fixture";
  const profile=NoemaGenome.createDefaultProfile(descendant,"Transfer test");
  const original=NoemaGenome.createSpecimenBundle(descendant,profile);
  const rustOutput=execFileSync("cargo",["run","--quiet","-p","noema-core","--example","roundtrip_bundle"],{cwd:repoRoot,input:NoemaGenome.stringifyBundle(original),encoding:"utf8"});
  const returned=NoemaGenome.parseBundleJson(rustOutput);
  const finalBundle=NoemaGenome.createSpecimenBundle(returned.genome,returned.profile);
  assertTransferEqual(original,finalBundle,"descendant");
}
console.log("PASS: Descendant bundles survive actual JS -> Rust -> JS transfer.");

const roundtripArgs=["run","--quiet","--locked","-p","noema-core","--example","roundtrip_bundle"];
const catalog=execFileSync("cargo",[...roundtripArgs,"--","--microfauna"],{cwd:repoRoot,encoding:"utf8"}).trim().split("\n");
if(catalog.length!==8)throw new Error("The microfauna fixture must cover all eight body plans");
for(const entry of catalog) {
  const initial=NoemaGenome.parseBundleJson(entry);
  const browser=NoemaGenome.createSpecimenBundle(initial.genome,initial.profile);
  const native=execFileSync("cargo",roundtripArgs,{cwd:repoRoot,input:NoemaGenome.stringifyBundle(browser),encoding:"utf8"});
  const restored=NoemaGenome.parseBundleJson(native);
  assertTransferEqual(browser,NoemaGenome.createSpecimenBundle(restored.genome,restored.profile),"microfauna");
  if(!restored.genome.glyph_tag.startsWith("MICRO:"))throw new Error("Microfauna family lost");
}
console.log("PASS: All eight microfauna body plans survive actual Rust -> JS -> Rust -> JS DNA transfer.");
