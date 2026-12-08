import { execSync } from "node:child_process";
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
