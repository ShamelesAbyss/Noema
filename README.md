# NOEMA // Genesis

[![NOEMA CI](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml) [![MIT License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

NOEMA is an open-source, experimental Rust ecosystem where procedurally generated geometric lifeforms inhabit human knowledge and interact with living typography. It combines a deterministic compositional genome (`GENOME_VERSION = 2`), eight distinct anatomical topologies, modular composable capabilities, persistent digital companionship, live Wikipedia exploration, Markov-style text mutation, and a custom 48-voice FM synthesizer.

**Current release:** [v0.3.0 — Genesis](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.3.0)

**Repository:** [github.com/ShamelesAbyss/Noema](https://github.com/ShamelesAbyss/Noema)

## Watch & Preview NOEMA

[![Watch the NOEMA gameplay and audio demo](https://img.shields.io/badge/Watch-gameplay%20%2B%20audio%20demo-7b61ff?style=for-the-badge)](assets/demo.mp4)

| Sanctuary Multi-Organism Habitat | Anatomical Specimen Inspector |
| --- | --- |
| ![NOEMA v0.3.0 Sanctuary](assets/screenshots/v0.3.0-sanctuary.png) | ![NOEMA v0.3.0 Inspector](assets/screenshots/v0.3.0-inspector.png) |

| Sanctuary & Collection Drawer | Multi-Topology Emergence |
| --- | --- |
| ![NOEMA v0.3.0 Gallery](assets/screenshots/v0.3.0-gallery.png) | ![NOEMA v0.3.0 Emergence](assets/screenshots/v0.3.0-emergence.png) |

The repository also includes an earlier recorded gameplay and FM-audio demonstration at [`assets/demo.mp4`](assets/demo.mp4).

## What is implemented in v0.3.0

- **Compositional Procedural Genome (`crates/noema-core`).** Abandons fixed archetypes in favor of a deterministic, versioned genome (`GENOME_VERSION = 2`) backed by a portable `SplitMix64` PRNG. Organisms combine 8 structural body topologies (`ArthropodChain`, `SerpentineRibbon`, `RadialMedusa`, `BranchingDendrite`, `AsymmetricAutomaton`, `FractalLattice`, `PolyCoreColony`, `TensegrityWeb`), 10 chamber geometries, 9 head morphologies, 7 dorsal structures, 5 material appearances, 8 locomotion modes, harmonic palettes, and 2–4 modular capabilities (`WordPlucker`, `OrbitalAttractor`, `SilkWeaver`, `ArcResonator`, `CymaticSculptor`, `ImageCarrier`, `ThermalEtcher`, `HyperlinkExplorer`, `SymbioticCommunicator`).
- **Hexadecimal Genetic Seeds & Founding 1,111 Catalog.** Every specimen displays a prominent `0x...` 64-bit hex seed (`0x7E9C4A1F82B6D305`). Copy seeds (`C`), enter any hex seed or `#1`–`#1111` Founding ID (`G`) to regenerate the exact creature, generate unrestricted new organisms (`R` / `Space`), mutate descendants (`U`), or crossbreed coexisting companions (`X`) without destroying the parents.
- **Personal Digital Companions & Persistence.** Name organisms (`N`), save favorites (`B`), maintain a personal collection across restarts (`collection.json`), inspect personality drift and discovery memory journals (`V`), and export/import portable `noema.specimen.v2` `.noema.json` files (`E` / `I`).
- **Multi-Organism Desktop Sanctuary.** Run multiple coexisting organisms (`+` / `-`), click any creature to focus it, watch peer-to-peer symbiotic filaments and harmonic duets, or enter Minimal Observation Mode (`H`) to watch organisms without HUD clutter.
- **Evolved 48-Voice FM Synthesizer.** Features 12 harmonic/modal scales, 6 `TimbreFamily` profiles (`GlassBell`, `ChitinPercussion`, `HarmonicPad`, `CrystallinePluck`, `SubResonator`, `WindFilament`), spatial panning, master volume (`[` / `]`), muting (`M`), and graceful silent fallback when no audio device is present.
- **Live Wikipedia Habitat.** Retrieves plain-text extracts and source link titles from the English Wikipedia MediaWiki API asynchronously, keeping NOEMA-generated mutations, synthesis text, and visuals strictly distinct from source content.

## Controls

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

## Download a desktop build

Open the [GitHub Releases page](https://github.com/ShamelesAbyss/Noema/releases) and download the package for Windows x64 or Linux x64. Each release archive includes the compiled executable, `README.md`, `LICENSE`, `CHANGELOG.md`, and a `.sha256` checksum file.

## Build from source

Install a current stable Rust toolchain and clone the repository:

```sh
git clone https://github.com/ShamelesAbyss/Noema.git
cd Noema
cargo run --release
```

On Debian/Ubuntu Linux, install the ALSA development package before building:

```sh
sudo apt-get install build-essential pkg-config libasound2-dev
```

## Current limitations

- Real-webpage browser habitation via a Chromium extension is planned for the next milestone (`v0.4.0 — Habitat`).
- Wikipedia article extracts are not cached across launches, so article navigation requires connectivity (the synthetic startup seed still runs offline).
- Automated CI validates formatting, Clippy, unit/integration tests, and compilation; physical GPU/audio verification has been performed on Windows 11 x64 (`i9-14900HX`, `RTX 4070 Laptop GPU`) and remains recommended when running on other hardware.

See [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), [the architecture notes](docs/ARCHITECTURE.md), and [CONTRIBUTING.md](CONTRIBUTING.md) for more.

## In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
