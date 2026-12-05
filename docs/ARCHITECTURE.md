# NOEMA Architecture

## Workspace structure

NOEMA is organized as a multi-crate Rust workspace:

- `crates/noema-core`: Pure, zero-UI, zero-network simulation and genome core.
  - `rng.rs`: Portable `SplitMix64` PRNG using fixed-width 64-bit integer arithmetic and 24-bit mantissa float scaling so native x64 and browser JavaScript produce deterministic parity.
  - `genome.rs`: Versioned compositional genome (`GENOME_VERSION = 2`) spanning 8 structural topologies (`ArthropodChain`, `SerpentineRibbon`, `RadialMedusa`, `BranchingDendrite`, `AsymmetricAutomaton`, `FractalLattice`, `PolyCoreColony`, `TensegrityWeb`), 10 internal chamber geometries, 9 head morphologies, 7 dorsal structures, 5 material appearances, 8 locomotion modes, 9 modular composable capabilities, harmonic palettes, and 6 sonic timbre families. Supports deterministic generation from `0x...` 64-bit hex seeds, the preserved 1,111-entry Founding Catalog (`#1`–`#1111`), controlled mutation, and crossbreeding.
  - `anatomy.rs`: Multi-topology live articulated `BodyRig` kinematics (2- and 3-segment IK limbs, Verlet tendrils, radial pulsation, dendritic branching, elastic colony/tensegrity struts and tendons, and pose trails).
  - `profile.rs`: Mutable personal companion state (`OrganismProfile` with custom names, favorites, growth stage, personality drift, visited habitats, absorbed vocabulary, and bounded memory journals) and portable `SpecimenBundle` (`noema.specimen.v2` JSON).
- `src/` (root `noema` desktop crate):
  - `main.rs`: Macroquad desktop Sanctuary frame loop supporting multiple coexisting organisms, focal selection, prominent hex seed badge, seed entry/copy, mutation/crossbreeding, minimal observation mode (`H`), inspection view (`V`), gallery drawer (`L`), and settings overlay (`F2`).
  - `creature.rs`: Wraps `Genome`, `OrganismProfile`, and `BodyRig` with modular capability execution and peer-to-peer spatial/symbiotic interactions.
  - `render.rs`: Topology-aware double-pass wireframe/translucent chamber rendering, silk strands, symbiotic filaments, carried concept proxies, and Sanctuary overlays scaled by `QualityPreset`.
  - `persistence.rs`: Disk persistence under the platform app-data directory (`collection.json`, `settings.json`, `exports/<seed>.noema.json`) and cross-platform clipboard helpers.
  - `web.rs`: Asynchronous English Wikipedia MediaWiki API bridge and interactive article canvas.
  - `lexicon.rs`: Bounded live Markov/trigram language model fed by article text and harvested words.
  - `audio.rs`: Custom stereo `rodio::Source` 48-voice FM synthesizer with 12 harmonic/modal scales, 6 timbre families, master volume, mute, and graceful fallback when audio output is unavailable.

## Data and source boundaries

- Wikipedia article extracts and link titles come from the English MediaWiki API. The active article title is displayed, and **O** opens its source page.
- First-launch placeholder text is explicitly labeled `SYNTHETIC SEED • NOT WIKIPEDIA` until a fetched extract replaces it.
- Mutated words, procedural organisms, silk/symbiotic visuals, and lexicon compositions are NOEMA-generated and are never attributed to Wikipedia.
- Saved collections, organism profiles/memories, settings, and `.noema.json` exports are stored locally on disk; no telemetry or browsing history is transmitted externally.

## Build and test boundaries

`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --all-targets`, and `cargo build --locked --release` verify both `noema-core` and the desktop binary. Linux builds require ALSA development headers (`libasound2-dev`); Windows x64 is built natively.
