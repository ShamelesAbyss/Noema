import { createRequire } from "node:module";
import assert from "node:assert/strict";
import path from "node:path";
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

console.log("PASS: Extension genome bundle, seed parsing, mutation, and crossbreeding tests passed.");
