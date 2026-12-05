# NOEMA // Habitat

[![NOEMA CI](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml) [![MIT License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

NOEMA is an open-source digital art ecosystem where procedurally generated geometric lifeforms inhabit human knowledge and interact with the visual fabric of the Internet. It pairs a native Rust desktop Sanctuary with a Chromium-compatible browser extension sharing a deterministic compositional genome (`GENOME_VERSION = 2`), portable companion files (`.noema.json`), and generative FM sound.

**Current release:** [v0.4.0 — Habitat](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.4.0)

**Repository:** [github.com/ShamelesAbyss/Noema](https://github.com/ShamelesAbyss/Noema)

## Preview NOEMA

| Native Desktop Sanctuary | Live Webpage Habitat Extension |
| --- | --- |
| ![NOEMA Sanctuary](assets/screenshots/v0.3.0-emergence.png) | ![NOEMA Web Habitat](assets/screenshots/v0.4.0-web-habitat.png) |

| Anatomical Specimen Inspector | Browser Extension Popup |
| --- | --- |
| ![NOEMA Inspector](assets/screenshots/v0.3.0-inspector.png) | ![NOEMA Extension Popup](assets/screenshots/v0.4.0-extension-popup.png) |

The repository also includes an earlier gameplay and FM-audio demonstration recording at [`assets/demo.mp4`](assets/demo.mp4).

## What is implemented

- **Compositional Procedural Genome (`crates/noema-core` + `extension/src/genome.js`).** Deterministic `SplitMix64` generator (`GENOME_VERSION = 2`) with verified Rust-vs-JavaScript parity (`scripts/test_genome_parity.mjs`). Organisms combine 8 body topologies (`ArthropodChain`, `SerpentineRibbon`, `RadialMedusa`, `BranchingDendrite`, `AsymmetricAutomaton`, `FractalLattice`, `PolyCoreColony`, `TensegrityWeb`), 10 chamber geometries, 9 head morphologies, 7 dorsal structures, 5 material appearances, 8 locomotion styles, harmonic palettes, and 2–4 modular capabilities (`WordPlucker`, `OrbitalAttractor`, `SilkWeaver`, `ArcResonator`, `CymaticSculptor`, `ImageCarrier`, `ThermalEtcher`, `HyperlinkExplorer`, `SymbioticCommunicator`).
- **Hexadecimal Genetic Seeds & Founding 1,111 Catalog.** Every specimen displays a prominent `0x...` 64-bit hex seed (`0x7E9C4A1F82B6D305`). Copy seeds, enter any hex seed or `#1`–`#1111` Founding ID to regenerate the exact creature, spawn unrestricted procedural organisms, mutate descendants, or crossbreed companions without destroying parents.
- **The Internet as a Habitat (Chromium Browser Extension, `extension/`).** Manifest V3 extension using explicit user-activated permissions (`activeTab`, `scripting`, `storage`). Release organisms onto standard `http://` or `https://` webpages (Wikipedia, articles, documentation, galleries) in an isolated Shadow-DOM canvas overlay: organisms traverse visible headings and paragraphs, pluck and orbit words, weave luminous silk threads, carry translucent image proxies, respond to pointer movement with Web Audio FM synthesis, and recall cleanly without ever modifying remote websites or scanning sensitive inputs (`input[type="password"]`, forms, `[contenteditable]`).
- **Personal Digital Companions & Portable Bundles.** Name companions, save favorites, maintain persistent collections and memory journals (`collection.json` on desktop, `chrome.storage.local` in browser), and transfer specimens seamlessly between desktop and browser using `.noema.json` (`noema.specimen.v2`).
- **Native Desktop Sanctuary & Evolved 48-Voice FM Synthesizer.** Multi-organism simulation (`+` / `-`), peer symbiotic filaments, 12 harmonic/modal scales, 6 `TimbreFamily` voices, quality presets (`Low`, `Balanced`, `High`, `Ultra`), volume/mute controls, Minimal Observation Mode (`H`), Anatomical Inspector (`V`), Gallery (`L`), and native PNG screenshots (`F12`).
- **Live Wikipedia Habitat.** Retrieves plain-text extracts and source link titles asynchronously from the English Wikipedia MediaWiki API, keeping NOEMA-generated mutations, synthesis text, and visuals strictly distinct from source content.

## Browser Extension Installation (Unpacked Developer Mode)

NOEMA's Chromium extension is distributed via source and GitHub Releases (`NOEMA-<version>-chromium-extension.zip`). **It is not currently published on the Chrome Web Store.**

1. Download and extract `NOEMA-0.4.0-chromium-extension.zip` from the [GitHub Releases page](https://github.com/ShamelesAbyss/Noema/releases), or use the [`extension/`](extension/README.md) directory directly from this repository.
2. Open `chrome://extensions` (or `edge://extensions` / `brave://extensions`) and enable **Developer mode**.
3. Click **Load unpacked** and select the extracted extension directory.
4. Visit any standard `http://` or `https://` webpage, open **NOEMA // Habitat** from the toolbar, and click **Release on Page**. Restricted browser pages (`chrome://`, Chrome Web Store, `edge://`) fail gracefully.

## Desktop Controls

| Input | Action |
| --- | --- |
| **Left-click empty canvas** | Set focal organism's waypoint |
| **Left-click an organism** | Switch focus to that companion |
| **Left-click an article link** | Load the linked Wikipedia article (`Ctrl + click` also opens in browser) |
| **Mouse brush over organism** | Trigger FM timbre chimes and tactile joint response |
| **Mouse wheel / W, S / Up, Down** | Scroll the article canvas (`Right/Middle drag` pans) |
| **R or Space** | Generate a new procedural organism (`Shift + R` spawns alongside) |
| **C / G** | Copy active `0x...` hex seed / Enter hex seed or `#1`–`#1111` ID |
| **U / X** | Mutate descendant / Crossbreed with another Sanctuary organism |
| **N / B** | Rename companion / Save & favorite to Personal Collection |
| **E / I** | Export `.noema.json` bundle / Import latest `.noema.json` export |
| **+ / -** | Add or remove a Sanctuary organism |
| **A / D or Left / Right** | Browse the preserved 1,111 Founding Catalog (`Shift` jumps by 17) |
| **1–6 / 7–9** | Summon signature Founding specimens / top 3 saved companions |
| **V / L / H / F2 / F12** | Anatomical Inspector / Gallery / Pure Observation / Settings / Screenshot |
| **Tab / P / O** | Search Wikipedia / Cycle featured topic / Open active article in browser |
| **M / [ / ]** | Mute audio / Decrease or increase master volume |

## Download a build

Open the [GitHub Releases page](https://github.com/ShamelesAbyss/Noema/releases) to download:
- `NOEMA-<version>-windows-x64.zip` (native Windows x64 executable)
- `NOEMA-<version>-linux-x64.tar.gz` (Linux x64 executable)
- `NOEMA-<version>-chromium-extension.zip` (unpacked Chromium Manifest V3 extension)

Each archive includes a `.sha256` checksum sidecar.

## Build & verify from source

```sh
git clone https://github.com/ShamelesAbyss/Noema.git
cd Noema
cargo run --release
node scripts/test_genome_parity.mjs
```

On Debian/Ubuntu Linux, install ALSA development headers before building:

```sh
sudo apt-get install build-essential pkg-config libasound2-dev
```

## Current limitations

- The Chromium extension is loaded via Developer Mode (`Load unpacked`) and does not claim Chrome Web Store review or approval.
- Cross-origin webpage images (`<img>` without CORS headers) render as luminous geometric frame proxies rather than pixel clones due to browser canvas tainting rules.
- Desktop Wikipedia extracts remain session-only and are not cached offline across launches.

See [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), [the architecture notes](docs/ARCHITECTURE.md), and [CONTRIBUTING.md](CONTRIBUTING.md) for more.

## In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
