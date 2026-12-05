# NOEMA Architecture

## Cross-environment structure

NOEMA spans three coordinated layers:

- `crates/noema-core`: Pure, zero-UI, zero-network simulation and genome core.
  - `rng.rs`: Portable `SplitMix64` PRNG using fixed-width 64-bit integer arithmetic and 24-bit mantissa float scaling so native x64 and browser JavaScript produce deterministic parity.
  - `genome.rs`: Versioned compositional genome (`GENOME_VERSION = 2`) spanning 8 structural topologies (`ArthropodChain`, `SerpentineRibbon`, `RadialMedusa`, `BranchingDendrite`, `AsymmetricAutomaton`, `FractalLattice`, `PolyCoreColony`, `TensegrityWeb`), 10 internal chamber geometries, 9 head morphologies, 7 dorsal structures, 5 material appearances, 8 locomotion modes, 9 modular composable capabilities, harmonic palettes, and 6 sonic timbre families. Supports deterministic generation from `0x...` 64-bit hex seeds, the preserved 1,111-entry Founding Catalog (`#1`–`#1111`), controlled mutation, and crossbreeding.
  - `anatomy.rs`: Multi-topology live articulated `BodyRig` kinematics (2- and 3-segment IK limbs, Verlet tendrils, radial pulsation, dendritic branching, elastic colony/tensegrity struts and tendons, and pose trails).
  - `profile.rs`: Mutable personal companion state (`OrganismProfile` with custom names, favorites, growth stage, personality drift, visited habitats, absorbed vocabulary, and bounded memory journals) and portable `SpecimenBundle` (`noema.specimen.v2` JSON).
- `src/` (root `noema` desktop Sanctuary):
  - `main.rs`, `creature.rs`, `render.rs`, `persistence.rs`, `web.rs`, `lexicon.rs`, `audio.rs`.
- `extension/` (Chromium Manifest V3 Browser Extension):
  - `src/genome.js`: BigInt `SplitMix64` port of `noema-core` verified against Rust golden vectors (`scripts/test_genome_parity.mjs`).
  - `src/dom_habitat.js`: Non-destructive visible DOM scanner extracting word `Range` rects, headings, hyperlinks, and image descriptors while excluding sensitive form/password/editable elements.
  - `src/audio_web.js`: Web Audio API 12-scale / 6-timbre FM synthesizer with explicit gesture activation, volume control, and mute.
  - `src/sim_overlay.js`: Isolated Shadow-DOM canvas overlay rendering all 8 topologies, word plucking/orbiting, silk strands, image proxy transport, pointer responsiveness, and complete **Recall & Restore**.
  - `popup.html`, `popup.css`, `popup.js`: Companion studio, `0x...` hex seed tools, `chrome.storage.local` collection, and `.noema.json` import/export.

## Data, privacy, and source boundaries

- Wikipedia article extracts and link titles in the desktop app come from the English MediaWiki API; NOEMA-generated mutations, synthesis text, and visuals are labeled separately.
- The browser extension activates only when the user clicks **Release on Page** (`activeTab` + `scripting`), never alters remote website DOM text, never triggers page actions, excludes password/form inputs, and transmits zero browsing data off-device.
- Saved collections, organism profiles/memories, and settings remain local (`%APPDATA%\NOEMA` / `~/.local/share/noema` on desktop; `chrome.storage.local` in browser).

## Build and test boundaries

`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets`, `cargo build --locked --release`, `node scripts/test_genome_parity.mjs`, and `node scripts/test_extension_bundle.mjs` are automated CI/release gates.
