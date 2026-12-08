# NOEMA // METAMORPHOSIS

![NOEMA Metamorphosis](assets/noema-metamorphosis.svg)

[![NOEMA CI](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml) [![MIT License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Procedural life inhabits human knowledge. NOEMA pairs a native Rust desktop Sanctuary with a Chromium browser habitat: geometric companions explore words, respond to touch, and turn movement into generative FM sound.

**Metamorphosis v0.5.0** adds inherited segment anatomy, varied appendages, deliberate breeding, portable DNA saves, and a larger adjustable HUD. [Published builds and checksums](https://github.com/ShamelesAbyss/Noema/releases) · [Version-specific notes](.github/releases/v0.5.0.md) · [Development progress](METAMORPHOSIS_PROGRESS.md)

## A living genome

- **Shape at every segment.** Generator 3 extends the existing eight body topologies with quantized segment dimensions, nine outer-shape codes, nested membranes, partitions, organelles, sensors, and six pigmentation patterns. Segment dimensions reach the desktop physics rig; the renderer reads the inherited anatomy directly.
- **Appendages with structure.** Twelve appendage kinds combine attachment segments, mirrored or individual sides, joint counts, length, taper, curl, and phase. Existing IK limbs, flexible Verlet chains, and animated membrane plates bring them into the desktop simulation.
- **Descendants retain their DNA.** Mutation varies inherited anatomy; crossbreeding recombines parental segments and records lineage. A seed reproduces a generated founder, but a descendant's exact inherited traits require its full `.noema.json` bundle. Save DNA with **F5** before transferring or archiving a companion.
- **Companionship beyond appearance.** Names, favorites, personality drift, growth, visited habitats, vocabulary, and memory journals persist locally. Multiple organisms coexist, exchange harmonic encounters, and share the Sanctuary.
- **Sound and language.** A 48-voice desktop FM synthesizer combines 12 scales and six timbre families. Wikipedia extracts and returned article links form an explorable canvas; generated mutations remain distinct from source content.

Morphology is bounded to 18 segments, 16 appendage genes, and 22 expanded physical appendages per specimen. Complexity limits keep generated and imported anatomy manageable; they are not a measured frame-rate guarantee.

## Desktop: enter the Sanctuary

Download and extract `NOEMA-<version>-windows-x64.zip` or `NOEMA-<version>-linux-x64.tar.gz` from [Releases](https://github.com/ShamelesAbyss/Noema/releases). Run `noema.exe` on Windows or `./noema` on Linux. Each archive has a SHA-256 sidecar. A standalone `NOEMA-0.5.0-windows-x64.exe` and matching checksum are also published.

Linux builds use the system audio and windowing stack. Debian/Ubuntu needs ALSA runtime support (`libasound2`, or the distribution's replacement package), a graphical session, and working OpenGL drivers. Source builds also need the development packages listed below.

| Input | Action |
| --- | --- |
| Click companion / empty canvas | Focus companion / set its waypoint |
| Mouse brush | Touch joints and trigger FM chimes |
| Wheel, W/S, Up/Down | Scroll the habitat; right/middle drag pans |
| R or Space / Shift+R | Generate a companion / spawn alongside |
| C / G | Copy seed / enter hex seed or founding ID `#1`–`#1111` |
| U | Create a mutated descendant |
| F4, then click another companion, then X | Select parent DNA and crossbreed deliberately |
| Shift+X | Create same-line offspring from the focused companion |
| F5 or E / I | Save full DNA bundle / import latest export |
| N / B | Name / toggle favorite and save to the collection |
| + / - | Add or remove an organism; in Settings, adjust population limit |
| A/D or Left/Right | Browse the founding catalog; Shift jumps by 17 |
| 1–6 / 7–9 | Summon signature founders / first three saved companions |
| V / L / H | Inspector / Gallery / Pure Observation |
| F2 / F6 / F7 / F12 | Settings / smaller UI / larger UI / screenshot |
| Tab / P / O | Search Wikipedia / featured topic / open article in browser |
| M / [ / ] | Mute / decrease or increase volume |

Breeding adds a child and preserves its parents. If the Sanctuary is full, raise the limit in **F2** or remove a companion first. The UI defaults to 120% and saves adjustments from 80–180%. The selected F4 parent is a DNA snapshot retained for the current session. Mutation also preserves its parent and requires an available slot.

Collections, settings, and DNA exports stay in `%APPDATA%\NOEMA` on Windows or `~/.local/share/noema` on Linux. Exports are in the `exports` subdirectory. Use `--data-dir <directory>` to carry settings and companions in a chosen portable directory. F5 also adds the saved DNA to your collection; entering a known saved seed restores its inherited genome. **A copied seed is not a substitute for an inherited companion's DNA file.**

## Browser: inhabit a webpage

The Manifest V3 extension uses `activeTab`, `scripting`, and `storage` when activated. Companions traverse visible words, headings, links, and image proxies inside a removable Shadow-DOM canvas overlay. Web Audio synthesis requires a user gesture. Form, password, and editable fields are excluded from the habitat scan.

1. Extract `NOEMA-<version>-chromium-extension.zip` from [Releases](https://github.com/ShamelesAbyss/Noema/releases), or use this repository's `extension/` directory.
2. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`) and enable **Developer mode**.
3. Select **Load unpacked**, then select the extracted extension directory.
4. Visit a standard HTTP(S) webpage, open NOEMA from the toolbar, and choose **Release on Page**. Use **Recall & Restore** to remove the overlay.

The popup provides seed tools, mutation, crossbreeding, naming, a local collection, and `.noema.json` import/export. The shared Rust/JavaScript generator is checked for deterministic parity; browser and desktop rendering and physics are separate implementations. See the [extension guide](extension/README.md).

## Metamorphosis in motion

![NOEMA v0.5.0 — four companions with inherited segment anatomy in the neon Wikipedia habitat](assets/screenshots/v0.5.0-emergence.png)

| Anatomy inspector | Companion gallery |
| --- | --- |
| ![v0.5.0 anatomy inspector](assets/screenshots/v0.5.0-inspector.png) | ![v0.5.0 companion gallery](assets/screenshots/v0.5.0-gallery.png) |

These are captures from the compiled Windows v0.5.0 app. The [browser habitat preview from v0.4.0](assets/screenshots/v0.4.0-web-habitat.png) and [earlier audio demonstration](assets/demo.mp4) remain available as historical references.

## Build and validate

```sh
git clone https://github.com/ShamelesAbyss/Noema.git
cd Noema
cargo run --release
```

On Debian/Ubuntu, install build dependencies first:

```sh
sudo apt-get install build-essential pkg-config libasound2-dev
```

Release checks:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo build --locked --release
node scripts/test_genome_parity.mjs
node scripts/test_extension_bundle.mjs
```

The tag-triggered release workflow builds Windows and Linux separately, packages the browser extension, and verifies every archive's SHA-256 before publishing. Downloadable source archives do not replace compiled executable packages.

## Boundaries and next steps

- The extension is distributed for unpacked Developer Mode; it is not on the Chrome Web Store. Restricted browser pages cannot host it.
- Cross-origin images without CORS headers appear as geometric proxies.
- Wikipedia extracts are session-only; persistent offline article caching is still planned.
- Appendage families reuse IK, Verlet, and membrane animation solvers rather than individual biomechanical simulations for every named kind.
- Seed-only regeneration does not recreate a descendant's inherited genome. Transfer its complete DNA bundle.

See the [changelog](CHANGELOG.md), [roadmap](ROADMAP.md), [architecture](docs/ARCHITECTURE.md), and [contributor guide](CONTRIBUTING.md).

## In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
