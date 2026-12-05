# Changelog

All notable NOEMA changes are recorded here. Versions follow Semantic Versioning.

## [0.3.0] — Genesis — 2026-12-05

### Added
- **`crates/noema-core` shared genome & anatomy workspace crate:** Deterministic `SplitMix64` PRNG, `GENOME_VERSION = 2` compositional genomes, 8 distinct body topologies (`ArthropodChain`, `SerpentineRibbon`, `RadialMedusa`, `BranchingDendrite`, `AsymmetricAutomaton`, `FractalLattice`, `PolyCoreColony`, `TensegrityWeb`), 10 chamber geometries, 9 head morphologies, 7 dorsal structures, 5 material appearances, 8 locomotion styles, and 9 modular composable capabilities.
- **Hexadecimal Genetic Seeds & Lineage:** Prominent `0x...` 64-bit seed HUD display, clipboard copy (`C`), seed/catalog entry (`G`), unrestricted procedural emergence (`R`/`Space`), controlled mutation (`U`), and crossbreeding (`X`), alongside the preserved 1,111 Founding Catalog (`#1`–`#1111`).
- **Personal Companionship & Disk Persistence:** Persistent `collection.json`, `active_sanctuary`, `settings.json`, custom companion naming (`N`), favorites (`B`), personality drift, discovery memory journals, and portable `noema.specimen.v2` `.noema.json` export/import (`E`/`I`).
- **Multi-Organism Desktop Sanctuary & UI Modes:** Multiple coexisting organisms (`+`/`-`), peer-to-peer symbiotic filaments and harmonic encounters, Anatomical Inspection overlay (`V`), Sanctuary Gallery (`L`), Minimal Observation Mode (`H`), Quality & Audio Settings (`F2`, `[`/`]`), and native GPU framebuffer screenshots (`F12`).

### Changed
- Evolved `src/audio.rs` from 8 scales to 12 harmonic/modal scales, 6 `TimbreFamily` synthesizer shapings, master volume control, and `SymbioticChime` encounters.
- Replaced the fixed 6-archetype behavior enum in `src/creature.rs` with modular capability execution driven by `Genome.capabilities`.
- Updated CI and release workflows to verify and test the full Rust workspace (`--workspace --all-targets`).

### Known limitations
- Browser extension for inhabiting arbitrary webpages is scheduled for `v0.4.0 — Habitat`.
- Wikipedia article extracts remain session-only and are not cached offline across launches.

## [0.2.0] — Awakening — 2026-12-03

### Added
- Versioned GitHub Actions gates for formatting, Clippy, automated tests, and Linux/Windows x64 compilation.
- Tag-triggered packaging and GitHub Releases with real desktop binaries and SHA-256 checksums.
- Regression tests for Wikipedia URL encoding and response parsing, lexicon bounds, procedural specimen determinism, and FM output/muting.
- Project architecture, release-process, roadmap, and contributor documentation.

### Changed
- Wikipedia article and search URLs now encode reserved and Unicode characters safely.
- The MediaWiki bridge now reports transport, parsing, and missing-article errors, coalesces queued navigation, and discards stale responses.
- Only article links returned by the Wikipedia API are navigable from article text.
- Replaced invented taxonomic ranks, authorities, diversity counts, pseudo-citations, generated list entries, and corrupt sample article prose with a clearly labeled synthetic startup seed and source-backed article-link views.
- Muted audio now advances voice envelopes silently instead of freezing notes; FM ratios use standard mathematical constants.
- Fixed startup cursor-velocity impulses, stale tether indices after article changes, stale link/hitbox metadata after text mutation, and fixed-range scrolling on longer articles.

### Known limitations
- No persistent Wikipedia article cache or offline reading yet.
- No saved settings, discovery journal, or session restoration yet.
- Interactive smoke testing on physical Windows and Linux desktop hardware remains important; the release build and test workflows do not certify every device or GPU.
- The taxonomy-style visualization from earlier versions is now an explicitly source-linked article explorer, not a taxonomy or phylogenetic diagram.
