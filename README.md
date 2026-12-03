# NOEMA // Awakening

[![NOEMA CI](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml) [![MIT License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

NOEMA is an experimental Rust desktop environment where procedural arthropod-like lifeforms roam a typographic knowledge canvas. It combines deterministic specimen generation, live Wikipedia exploration, word-level interactions, Markov-style text mutation, and a custom 48-voice FM sound engine. It is an artful exploratory instrument—not a taxonomy database or a scientific visualization tool.

**Current release:** [v0.2.0 — Awakening](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.2.0)

**Repository:** [github.com/ShamelesAbyss/Noema](https://github.com/ShamelesAbyss/Noema)

## Watch NOEMA

[![Watch the NOEMA gameplay and audio demo](https://img.shields.io/badge/Watch-gameplay%20%2B%20audio%20demo-7b61ff?style=for-the-badge)](assets/demo.mp4)

The repository includes a recorded gameplay and FM-audio demonstration at [`assets/demo.mp4`](assets/demo.mp4). It is a demonstration recording, not a live web build.

## What is implemented

- **A 1,111-entry procedural specimen catalog.** Specimens are generated deterministically from their catalog IDs and combine articulated spines, procedural limbs, tentacles, palette variation, and six behavioral archetypes.
- **An evolving article canvas.** NOEMA retrieves plain-text extracts and article links from the English Wikipedia MediaWiki API on a background thread. Search fallback, request timeouts, visible failure status, latest-request handling, and safe URL encoding are implemented.
- **Source-linked navigation.** Article words route only when the Wikipedia API identified the title as a link. The side panel and lower link map show returned article links; they are not represented as scientific classification or phylogeny. Press **O** to open the active article at Wikipedia.
- **Procedural interaction.** Creatures move autonomously or toward user-set waypoints and interact with text through beams, tethers, word fragments, and shockwaves. Text altered by NOEMA is an interaction effect, not quoted Wikipedia text.
- **Generative audio.** A custom 48-voice FM synthesizer creates the ambient drone and interaction sounds, with spatial panning and bounded output. If an output stream cannot be opened, the visual simulation remains usable without audio.
- **A compact live lexicon.** Retrieved article text seeds a Markov-style language model; words absorbed by a specimen feed the on-canvas composition.

When the first Wikipedia request is pending or unavailable, NOEMA displays a short **synthetic seed** explicitly labeled as not Wikipedia content. Generated specimen schematics are also NOEMA artwork, not source-provided scientific diagrams. NOEMA does not fabricate citation numbers, taxonomic ranks, or species counts.

## Controls

| Input | Action |
| --- | --- |
| **Left-click empty canvas** | Set the active specimen's waypoint |
| **Left-click an article link** | Load the Wikipedia article named by that source link |
| **Ctrl + left-click an article link** | Load the linked article and open it in the system browser |
| **Mouse brush over the specimen** | Trigger FM sound and tactile motion |
| **Mouse wheel / W, S / Up, Down** | Move through the article canvas |
| **Right- or middle-click + drag** | Pan the camera |
| **A / D or Left / Right** | Cycle through the 1,111 specimen IDs; hold Shift to jump by 17 |
| **1–6** | Select the six behavior archetype specimens |
| **R** | Select a random catalog specimen |
| **Tab**, type a topic, **Enter** | Search Wikipedia for a topic |
| **P** | Load the next featured topic |
| **O** | Open the current Wikipedia article in the system browser |
| **M** | Mute or unmute generated audio |
| **Escape** or **Tab** in search | Close search without submitting |

## Download a desktop build

Open the [GitHub Releases page](https://github.com/ShamelesAbyss/Noema/releases) and download the platform package. The `v0.2.0` release is built for Windows x64 and Linux x64 by the tag-triggered workflow. Each package includes the executable, this README, the MIT license, and a SHA-256 checksum file. Verify a download with the platform's SHA-256 tool before running it.

The Windows package is a native x64 executable. Linux packages are built on Ubuntu and require the usual system graphics and ALSA runtime libraries. No separate NOEMA data directory is currently needed; the demo video is not required to run the application.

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

Windows builds use the standard MSVC Rust target and Visual Studio C++ build tools. NOEMA requests Wikipedia content over the network; the visual experience can start without a successful request, but article navigation requires connectivity.

## Current limitations

- Article responses are not cached across launches, so offline article reading is not yet available.
- Specimen discoveries, browsing history, preferences, and simulation state are not yet saved between sessions.
- The current user-facing settings are intentionally limited; graphics quality, population, simulation speed, and dedicated volume controls are planned rather than implemented.
- NOEMA currently shows one active specimen at a time; broader emergent interactions among multiple organisms are future work.
- Automated builds and tests do not replace interactive testing across the full range of Windows graphics and audio hardware.

See [CHANGELOG.md](CHANGELOG.md), [ROADMAP.md](ROADMAP.md), [the architecture notes](docs/ARCHITECTURE.md), and [CONTRIBUTING.md](CONTRIBUTING.md) for more.

## In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
