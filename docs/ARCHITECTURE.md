# NOEMA Architecture

## Runtime flow

`src/main.rs` owns the Macroquad window and frame loop. It handles keyboard/mouse input, camera movement, source-link clicks, specimen selection, simulation updates, audio updates, and drawing. A frame's elapsed time is capped before physics updates to reduce instability after stalls.

`src/creature.rs` defines the 1,111-entry deterministic specimen catalog. Catalog IDs seed `StdRng`, which produces a repeatable phenotype: colors, behavior, skeleton, limbs, and tentacles. Each frame the active crawler updates its motion, inverse-kinematics legs, tethers, interactions, and rendering.

`src/web.rs` owns the article canvas and MediaWiki bridge. A background worker uses a bounded HTTP timeout; results return over channels and are polled from the frame loop. Request IDs prevent a late response from replacing a more recently requested article, while queued requests are coalesced before another fetch. API text and link titles are kept separate from NOEMA-generated seed content and mutation effects. The panel and link map use only titles supplied by a fetched article.

`src/lexicon.rs` ingests article text into single-token and trigram chains. Specimen interactions contribute harvested terms to a bounded history and evolving composition. The language model is procedural; its output is not attributed to Wikipedia.

`src/audio.rs` provides the custom stereo `rodio::Source` with a fixed 48-voice pool, envelope-driven FM synthesis, bounded feedback delay, panning, and drone controls. The audio stream and command channel are optional so a missing output device does not prevent the visual application from starting.

## Data and source boundaries

- Wikipedia article extracts and link titles come from the English MediaWiki API. The current article title is displayed, and **O** opens its original Wikipedia page.
- The first-launch placeholder is synthetic and labeled `SYNTHETIC SEED • NOT WIKIPEDIA` until a fetched extract replaces it.
- Mutated words, procedural organisms, the animated phenotype schematic, and UI decoration are NOEMA-generated. They are not scientific assertions or Wikipedia source content.
- The active session currently has no persistent disk cache, history, settings, or save file.

## Build and test boundaries

The crate is a single executable. `cargo test --all-targets` runs unit tests embedded with the modules. `cargo fmt` and Clippy are CI gates. Linux builds require ALSA development headers; Windows x64 is built natively by GitHub Actions. Release packaging includes the compiled executable, README, MIT license, changelog, and SHA-256 sidecar. A successful build is not equivalent to interactive verification on every GPU/audio device.
