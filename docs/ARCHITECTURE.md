# NOEMA Architecture

## Shared genome and morphology

`crates/noema-core` contains UI-free, network-free genome and simulation code. `rng.rs` implements portable SplitMix64 arithmetic. `genome.rs` preserves the eight compositional body topologies, founding catalog, palettes, capabilities, locomotion, and sonic traits while generator 3 adds hierarchical morphology.

`morph.rs` defines quantized `u8` segment and appendage genes. A segment encodes dimensions, silhouette, inner structure, layers, partition, organelle, ornament, sensory layout, transparency, hue, angle, flexibility, oscillation, attachment, density, and membrane traits. An appendage records its kind, attachment segment, side/mirroring, joint count, dimensions, branching, node appearance, speed, curl, phase, and hue. Six patterns assign segment pigmentation.

Validation clamps code ranges and enforces 2–18 segments, at most 16 appendage genes, and at most 22 expanded physical appendages. Binary field helpers use fixed-size arrays; portable companion interchange uses JSON rather than a separate binary DNA file.

`anatomy.rs` retains the existing topology builders, elastic links, articulated IK limbs, Verlet tendrils, and trail state. Segment dimensions alter the generated rig. Appendage genes expand onto the established IK/chain solvers; membrane flaps are animated by the renderer. Named appendage kinds do not each have an independent biomechanics engine.

## Identity, inheritance, and persistence

A seed deterministically generates a founder. Mutation and crossbreeding instead inherit and recombine stored genes, so regenerating from a descendant's seed alone cannot reconstruct that descendant. `Genome` stores its inherited morphology, generation, and bounded parent history. Legacy fields deserialize with defaults, and morphology migration fills missing anatomy while existing stored morphology is retained.

`profile.rs` holds names, favorites, personality, growth, vocabulary, habitats, and bounded memory journals. `SpecimenBundle` stores both the complete genome and profile using the existing `noema.specimen.v2` JSON envelope. Generator version and bundle schema version are separate concepts. Desktop F5/E exports the full `.noema.json`; I imports the latest export. The extension imports and exports the same envelope using portable 64-bit seed representations.

`persistence.rs` stores desktop collections, active Sanctuary, settings, screenshots, and exports locally. New `ui_scale` settings default to 1.2 when absent and load within 0.8–1.8. The HUD renders through a separate logical-coordinate camera; world physics and world pointer coordinates keep their own camera.

## Desktop and browser

The root `src/` app combines the Sanctuary loop (`main.rs`), organism behavior (`creature.rs`), rendering (`render.rs`), Wikipedia habitat (`web.rs`), lexical mutation (`lexicon.rs`), and FM audio (`audio.rs`). Deliberate breeding snapshots parent DNA with F4, then creates an offspring with X or Shift+X. Capacity checks preserve both parents. The selected snapshot is session state; born companions persist through the existing collection workflow.

The Chromium Manifest V3 extension provides:

- `src/genome.js`: BigInt SplitMix64 and portable genome generation, with Rust golden-vector parity checks.
- `src/dom_habitat.js`: Visible word, heading, link, and image geometry scanning that excludes form/password/editable regions.
- `src/sim_overlay.js`: Removable Shadow-DOM canvas habitat with its own rendering and simulation.
- `src/audio_web.js`: Gesture-activated Web Audio FM synthesis.
- `popup.html`, `popup.css`, `popup.js`: Preview, seed and inheritance tools, local collection, and bundle transfer.

Genome compatibility does not imply identical renderer output or identical physics across environments.

## Data and source boundaries

Desktop article extracts and navigable article titles come from the English Wikipedia MediaWiki API. Generated mutations, synthesis text, and visual structures remain distinct from source content. HTTP work runs asynchronously; article extracts remain session-only.

The extension activates on an explicit release action using `activeTab`, `scripting`, and `storage`. Habitat visuals use an overlay rather than rewriting remote page text. Saved state remains in desktop application data or `chrome.storage.local`; NOEMA does not need a hosted genome service.

## Validation and delivery

Release gates run formatting, workspace Clippy, workspace tests, optimized builds, Rust/JavaScript genome parity, and extension bundle tests. Morphology tests cover deterministic diversity, count/code bounds, fixed-byte roundtrips, inherited bundle identity, and physical rig dimensions. Settings tests cover legacy migration and scale bounds.

`.github/workflows/release.yml` compiles Windows x64 and Linux x64 independently, packages the extension, verifies SHA-256 sidecars, checks tag/package version agreement and `main` ancestry, and publishes only after its dependent gates succeed. Local compilation alone is not evidence that Linux packaging or public publication succeeded.

## Aeterna boundary

The Moonlit Garden is an optional native draw and input scope. The original camera, cached Wikipedia world, creature population, and Aetherium state are held in memory and do not advance while the garden is open. Capture enters the renderer before initializing user data. Scene and cue changes travel through the existing bounded audio mood channel. The realtime engine has no filesystem operations or external synthesis; a sampled audio envelope travels back through a lock-free meter.

The optional memory room starts a bounded disk worker only on explicit entry. It uses a separate local storage root and never enters creature state, web access, exported companion collections, screenshots, or release artifacts. See [Aeterna](AETERNA.md) for privacy limits.
