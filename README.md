<div align="center">

<img src="assets/branding/noema-aetherium.svg" alt="NOEMA AETHERIUM — Synthetic Natural History" width="100%">

[![Stable release](https://img.shields.io/github/v/release/ShamelesAbyss/Noema?label=STABLE&color=a88be8&style=flat-square)](https://github.com/ShamelesAbyss/Noema/releases/latest)
[![CI](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ShamelesAbyss/Noema/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/ENGINE-Rust-8bc9cf?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Platforms](https://img.shields.io/badge/PLATFORMS-Android%20%7C%20Windows%20%7C%20Linux%20%7C%20Chromium-687dba?style=flat-square)](#enter-the-world)
[![License](https://img.shields.io/badge/LICENSE-MIT-b69add?style=flat-square)](LICENSE)

**A world of geometric life, where bodies make music and encounters leave traces.**

[Enter the world](#enter-the-world) · [AETERNA](#aeterna--the-moonlit-garden) · [AETHERIUM](#aetherium--the-living-world) · [Living systems](#the-anatomy-of-noema) · [Research](#the-observatory) · [Field manual](docs/FIELD-MANUAL.md)

</div>

---

## Synthetic natural history

NOEMA is an experimental, local-first artificial-life environment written in Rust. Its mathematical organisms inhabit knowledge, explore their surroundings, play their own anatomical instruments, exchange three-note signals, and develop individual histories. Their bodies are generated from inherited genomes; their behavior is shaped by small neural controllers and bounded experience-dependent mechanisms.

AETHERIUM is home: a connected landscape where a creature can drift with a river, sound a crystalline waystone, rest under a canopy, or encounter another musical organism. The original Wikipedia Sanctuary remains as the optional Knowledge Archive. The browser habitat brings related procedural companions to ordinary webpages.

**This is computational life as an artistic and scientific experiment, not a claim of biological life or subjective experience.**

| Founding catalog | Structural topologies | Microfauna families | Musical palette | World regions |
| :---: | :---: | :---: | :---: | :---: |
| **1,111** | **8** | **8** | **48 voices · 12 scales · 6 timbres** | **5** |

## Enter the world

**Wilds Adaptive for Android** puts eleven EIDOLITH-backed biomes in one native, local world. Creatures learn from real meals and remember recent forage sites; offspring inherit feeding traits, not memories. The in-world atlas, steady inspector, and focused listening let you follow a creature without leaving the simulation. Install the ARM64 APK from the [latest release](https://github.com/ShamelesAbyss/Noema/releases/latest). It installs alongside earlier Android testers and keeps their worlds separate. [Android field guide](android/README.md).

**Frontier Wayledger** lets you return to the last world you saved without losing the districts you mapped. Start with `noema --create-frontier-journal-v1 41 ./wayledger-41` in a new local directory, then use `--open-frontier-journal-v1` with the same seed and folder. **F5** saves, up to 31 times. [Launch instructions and limits](docs/frontier-expedition-journal-prototype.md).

![The Frontier scout reopened in Far Reach, with one district surveyed and visible gates to Origin and Outer Reach](assets/screenshots/v0.24.0-frontier-wayledger.png)

*Native Linux capture of a fresh seed-41 reopen from [Windows and Linux qualification](https://github.com/ShamelesAbyss/Noema/actions/runs/51134806820).*

**Frontier Inheritance** lets you observe small digital families in the terrain your scout is actually exploring. In an isolated Frontier expedition, press **L** to open ecology and **I** to inspect a resident’s generation, parents, and modeled habitat preferences. The anchored canopy and shore figures mark residents; they are not freely roaming actors. The observer starts off, runs locally, and keeps families only in this session. [Observer controls and limits](docs/frontier-life-observer.md).

![A geometric scout and an eight-resident digital group, with the selected descendant and its parents shown in the observer panel](assets/screenshots/v0.23.0-frontier-inheritance.png)

*Native seed-41 Linux capture from [Windows and Linux qualification](https://github.com/ShamelesAbyss/Noema/actions/runs/51121830331), not concept art.*

**Threefold Frontier** connects three seeded worlds with violet gates. Start with `noema --network-frontier-v1 41 ./frontier-network-41` and a directory that does not already exist. Guide the scout into a ring and press **E** to cross. Each world tracks its own discoveries for the session. **M** opts into terrain-shaped procedural sound; Frontier starts silent. [Controls and profile isolation](docs/noema-frontier-v1.md).

![Geometric NOEMA scout at the violet gate to Far Reach on a textured windward ridge](assets/screenshots/v0.22.0-threefold-frontier.png)

*Native Linux software-rendered capture, seed 41, from [Windows and Linux qualification](https://github.com/ShamelesAbyss/Noema/actions/runs/51106920948).*

**Frontier Expedition** turns the seeded [Frontier survey](docs/noema-frontier-v1.md) into a separate top-down desktop mode. Guide a mathematical scout across the same terrain that shapes river currents, cover, and district boundaries. Start it with `noema --explore-frontier-v1 41 ./frontier-41` using a directory that does not already exist. This does not open your normal profile. The survey is saved; expedition progress is not.

![Native NOEMA Frontier Expedition capture showing a neon geometric scout at a seed-41 shoreline](assets/screenshots/v0.21.0-frontier-expedition.png)

*Actual Linux software-rendered desktop frame from [qualification](https://github.com/ShamelesAbyss/Noema/actions/runs/51095454858), seed 41. Not concept art.*

**Frontier Atlas** keeps AETHERIUM's seeded climate atlas preparation off the rendering thread. The original headless command still exports the Frontier map and district catalog without opening a window.


**Stillwater** moves routine desktop autosaves off the animation thread. Manual saves still wait for older work, and normal window close finishes any save already underway. [What changed and how it was tested](.github/releases/v0.14.2.md).

**Riverglass** makes Aetherium's river-width shader agree with the simulation on both sides of its wave. It keeps the fine terrain detail and adds a native rendering check. [Riverglass notes](.github/releases/v0.14.3.md).

**[Download the latest stable release](https://github.com/ShamelesAbyss/Noema/releases/latest)**

| Platform | Package |
| :--- | :--- |
| Windows x64 | **Portable ZIP** includes the application and field kit. Standalone EXE is the smaller app-only download. |
| Linux x64 | **TAR.GZ** includes the application and field kit. |
| Chromium | **Extension ZIP** remains separate. |
| Verification | Use the matching SHA-256 checksum beside each release asset. The embedded field kit has its own checksum list. |

Extract the Windows portable ZIP and run `noema.exe`, or run `./noema` from the extracted Linux archive in a graphical session with OpenGL and ALSA. The `field-kit/` folder sits alongside the application, with **both** platforms' native screenshots, synthetic WAVs, and verification records. The browser package is loaded unpacked in Developer Mode; see the [extension guide](extension/README.md).

[Thresholds field notes and attribution](docs/THRESHOLDS.md) · [Waymarks experiment and controls](docs/WAYMARKS.md) · [Aftertones field study](docs/AFTERTONES.md)

**Aftertones** lets shelter and current shape how an individual remembers a stone. Those experiences can change which stone it revisits and can be seen in the ring and heard in the encounter note. The portable Field Kit includes native comparisons and their checksums.

**Waystone Chorus** lets an individual sound a three-note invitation after a favorable return. A nearby creature only considers the invitation if it independently had a favorable experience at the same stone. [Native sound and receipt study](docs/WAYSTONE-CHORUS.md).

**Desktop opens offline in AETHERIUM.** **F10** opens Thresholds, a keyboard- and pointer-accessible directory for Aetherium, the Moonlit Garden, text-free Pelagic Waters, and the Knowledge Archive. **End** opens the atlas, **F** follows a companion, **Z** visits the Moonlit Garden, and **Alt+N** toggles the regional score (on for fresh installs; existing sound preferences are kept). **Shift+F10** returns directly to AETHERIUM and restores its camera for the current session. **Tab** opens Wikipedia search and **P** requests a featured topic. **F2** shows audio output status; **M** mutes/unmutes and **Ctrl+M** reconnects if necessary and plays a test tone without overriding mute or master volume.

## AETERNA · The Moonlit Garden

<img src="assets/screenshots/v0.10.0-moonlit-garden.png" alt="Native NOEMA Moonlit Garden with a violet crescent, roses and daffodils" width="100%">

*Actual native software-rendered capture. No private records appear in the image.*

<kbd>Z</kbd> opens a quiet celestial garden with a crescent moon, violet starlight, roses and daffodils. <kbd>Esc</kbd> returns to the same place in the living world. Motion and atmosphere are adjustable. Music is off until you turn it on; the three original soundscapes are synthesized by NOEMA without recordings or voice models.

With music enabled, <kbd>Shift</kbd>+<kbd>N</kbd> cycles the original Garden ambience, rain, wind and night. Watch silver raindrops and ripples, slow wind currents, or violet night lights. <kbd>N</kbd> turns the selected texture off. The field kit includes native renders and recordings over the same score, with a dry comparison.

Open the **Listening Room** with <kbd>F2</kbd> for on-screen controls. Use <kbd>Shift</kbd>+<kbd>Space</kbd> to hear the weather without music; <kbd>Esc</kbd> closes the panel without leaving the garden.

In the garden, <kbd>I</kbd> opens a separate local space for your own writings and photographs or recordings you choose. It never posts, plays, or sends anything on your behalf. [Controls, storage limits, and privacy details](docs/AETERNA.md).

## AETHERIUM · The living world

<img src="assets/screenshots/v0.19.0-harmonic-river.webp" alt="Three geometric companions cross a luminous river in the native NOEMA app at twilight." width="100%">

*Harmonic Rivers at twilight. Native Linux OpenGL capture with a verified EIDOLITH atlas and staged companions in a synthetic world. [Capture evidence](https://github.com/ShamelesAbyss/Noema/actions/runs/51061861172/artifacts/17548692832).*

**First Canopy** brings EIDOLITH v0.3.0 into AETHERIUM's terrain shading and waystone acoustics. Three original ambient species appear in seeded habitats. An optional grove nursery uses NOEMA's existing crossbreeding and saves its families in a separate data directory: `noema --symbiogenesis-nursery <nursery-directory>`. Regular launch uses the same world and save formats as before. [Release notes](.github/releases/v0.19.0.md)


<img src="assets/branding/aetherium-biomes.svg" alt="Original illustrated biome emblems for the five regions" width="100%">

*Illustrated region identities, not screenshots. Authentic v0.9.0 native renderer captures are included in the [field kit](https://github.com/ShamelesAbyss/Noema/releases/download/v0.9.0/NOEMA-0.9.0-aetherium-field-kit.zip).*

<kbd>Alt</kbd>+<kbd>N</kbd> opts in to Aeterna Intervals. The focused companion's location leads a quiet synthetic score; looking around with the camera does not change it. The paired examples are in `field-kit/<platform>/regional/` inside the portable desktop archive.

Open the **Listening Atlas** with <kbd>End</kbd> to see which region is shaping the music and where your companion is settling. Use <kbd>,</kbd> and <kbd>.</kbd> to set its level independently and <kbd>/</kbd> for nature textures. Native atlas captures are in the field kit.

Five regions share one seeded landscape and a four-minute simulated light cycle. The atlas records actual companion stays, not camera movement; world persistence is independent of creature DNA.

| Region | Landscape and implemented behavior |
| :--- | :--- |
| **01 · Mnemonic Forest** | Emerald fractal branches and crystalline waystones. Cached Wikipedia entries supply real inscriptions; a companion must stay close enough to survey a stone before its extract opens offline. Its first survey plays a note using that companion’s own timbre. |
| **02 · Harmonic River** | Sapphire ribbons follow the same bounded local flow field that nudges a companion's motion. |
| **03 · Genesis Groves** | Translucent seeded crystal canopies. Shade reduces voluntary movement locally by up to 26%; it is not yet a breeding or nesting system. |
| **04 · Obsidian Expanse** | Crimson fissures and angular crystals. Ominous but safe to cross: damage and survival hazards are not implemented. |
| **05 · Resonance Cathedral** | Nine pylons shape a synthetic chime with up to three delayed stereo reflections. Actual modeled paths light up separately from ambient decoration. |

**Explore:** Page Down selects a Forest waystone; Enter guides your companion. Y toggles terrain fields. T strikes the Cathedral chime; Shift+T plays its dry control. The atlas retains up to 24 observed stays (at least 1.75 simulated seconds).

[World guide & measurement protocol](docs/AETHERIUM.md) · [Download the ten native captures, wet/dry WAVs and measurement reports](https://github.com/ShamelesAbyss/Noema/releases/download/v0.9.0/NOEMA-0.9.0-aetherium-field-kit.zip)

## The anatomy of NOEMA

<table>
<tr><td width="50%">

### ANIMA · Form & motion

Eight structural topologies, eight arthropod-inspired families, nested membranes, independently playable organs, articulated limbs and inherited gaits. The same DNA informs the body rig and its rendering. Add an ant, beetle, centipede, spider, gnat, mantis, moth or dragonfly with **J**.

[Development ledger](docs/ANIMA.md) · [Open Circuits study](docs/OPEN-CIRCUITS-STUDY.md)

</td><td width="50%">

### SYMPHONOGENESIS · Body & voice

Tiny Brain uses a genome-derived 12-input, six-hidden-unit, eight-output controller with additional auditory and vocal pathways. Chamber activity responds to actual foot contacts and received signals, influencing gait and FM sound. Three-note pitch cues carry greetings, invitations and settling signals; cadence can adapt with exposure.

[Neural and acoustic research](docs/SYMPHONOGENESIS.md)

</td></tr>
<tr><td>

### VINCULUM · Memory & kinship

Signet separates individual identity from DNA. Refrain preserves directed familiarity; Witness evaluates distinct call outcomes; Harbor and Breathing Room regulate mutual approach. Marginalia adapts route choice from observed novelty and Counterpoint reserves distinct survey targets. These are bounded, measurable mechanisms, not subjective emotions.

[Relationship and learning experiments](docs/SYMPHONOGENESIS.md#vinculum-review-checkpoint)

</td><td>

### CANTUS · Inheritance & individuality

Standard crossbreeding recombines parental genome traits. An optional compatible-family cross links two existing cadence loci so a child can inherit a parent's inborn rhythm without copying learned preferences or memories. Full v2 DNA remains portable; a founder seed alone cannot reconstruct a crossbred descendant.

[Inheritance mechanism](crates/noema-core/src/rhythm.rs)

</td></tr>
</table>

### Follow the signal

```mermaid
flowchart LR
  A["Inherited anatomy"] --> B["Sensors and contacts"]
  B --> C["Chamber activity / Tiny Brain"]
  C --> D["Movement and FM calls"]
  D --> E["Observed encounters"]
  E --> F["Bounded experience / reliability"]
  F --> C
  G["AETHERIUM fields"] --> D
  H["Parental genomes"] --> A
```

The chamber network advances independently of display and audio timing at 30 Hz. Auditory experience influences controller inputs and behavioral choices; acquired synaptic weight training and explicit neural-network crossover remain research goals.

## The specimen gallery

<img src="assets/screenshots/v0.5.0-emergence.png" alt="Authentic v0.5.0 native capture of multiple intricate geometric organisms in the original text Sanctuary" width="100%">

| Anatomical inspection | Companion collection |
| :---: | :---: |
| ![Native v0.5.0 inspector](assets/screenshots/v0.5.0-inspector.png) | ![Native v0.5.0 gallery](assets/screenshots/v0.5.0-gallery.png) |
| **Structure revealed** | **Inherited individuality** |

*Historical native v0.5.0 captures, preserved to show NOEMA's visual evolution. For current AETHERIUM scenes, download the [v0.9.0 field kit](https://github.com/ShamelesAbyss/Noema/releases/download/v0.9.0/NOEMA-0.9.0-aetherium-field-kit.zip). The [original browser habitat](assets/screenshots/v0.4.0-web-habitat.png) and [early video](assets/demo.mp4) remain available.*

## The observatory

Inspect the mechanisms behind the artwork instead of inferring intelligence from visual effects.

| Instrument | Purpose |
| :--- | :--- |
| **Inspector · V** | Examine the selected specimen, behavioral choice, neural activity and inherited traits. |
| **Circuit Scope · K** | Zoom into chambers, inspect actual topology and activity, play contacts, export the circuit atlas. |
| **Sound Scope · Shift+V** | Inspect conversational reservations and reciprocal approach links. |
| **Palimpsest · Shift+F5 / Shift+I / Shift+Enter** | Export, inspect and audition bounded recorded observations without applying them as live memory. |
| **Descent Atlas · F11** | Inspect recorded genetic ancestry without inventing missing parents. |
| **Mnemonic Constellation · F12** | Distinguish returned article links from recorded exploration paths. |
| **World Atlas · End** | Explore the world map and actual companion stays. |
| **Multiverse · noema-lab** | Run bounded, reproducible headless experiments across independent seeded scenarios. |

### Evidence, not mythology

| Controlled study | Reported result | Boundary |
| :--- | :--- | :--- |
| Glass Ear | 18/18 familiar calls matched; 18/18 distinct unfamiliar calls rejected | Known pitch/onset marks; an unlisted acoustic twin can fool it. |
| Counterpoint | Two distinct sites inspected versus one without reservations | Staged travel; not a free-roaming efficiency result. |
| Cantus | 32/32 linked crosses express one parent's inborn cadence | Two linked genetic loci, not full neural recombination. |
| Spatial Counterpoint | At ten listeners: 181 valid and 164 false arrivals with evidence filtering, versus 186 and 176 with memory alone | Scripted task; tradeoffs remain. |
| AETHERIUM | Native fixed-scene render assays and matched terrain/audio controls | Software-rendered CI; no physical GPU or sound-card claim. |

[Full experiment ledger](docs/SYMPHONOGENESIS.md) · [World qualification](docs/AETHERIUM.md#world-qualification-and-performance) · [Field kit](https://github.com/ShamelesAbyss/Noema/releases/download/v0.9.0/NOEMA-0.9.0-aetherium-field-kit.zip)

## Field controls

| Action | Controls |
| :--- | :--- |
| Explore and follow | Shift+F10, End, F, F10; Ctrl+wheel to zoom |
| Focus / guide / play | Click a creature / click empty space / brush joints |
| Generate / mutate | J, Shift+J / U |
| Breed | F4 selects parent DNA, focus mate, X; Ctrl+X links cadence in compatible crosses |
| Save / import / snapshot | F5 / I / F3 |
| Inspect / gallery / quiet observation | V / L / H |
| Cached knowledge / chart | F9 / F12 |
| Settings / text size / screenshot | F2 / F6 & F7 / Shift+F12 |
| Audio | M mute, [ and ] volume |

[Complete field manual](docs/FIELD-MANUAL.md)

Save the full **.noema.json** bundle before moving a descendant between environments. Use F3 for an independent Sanctuary snapshot. Local data lives under `%APPDATA%\NOEMA` or `~/.local/share/noema`; `--data-dir <directory>` opens a portable instance. The desktop world has separate versioned persistence and a previous-checkpoint fallback.

## Two habitats · one genome

The native desktop runs the world, neural behavior, anatomy, audio, and research instruments. The Chromium Manifest V3 extension activates a removable Shadow DOM overlay on ordinary webpages with visible text, links and image proxies. It excludes form, password and editable fields, requests no persistent broad host permissions, and uses Web Audio after a user gesture.

Full v2 DNA is interchangeable between Rust and JavaScript. The two renderers and physics implementations are separate; advanced desktop relationship, world and laboratory features are not implemented in the browser.

[Browser installation](extension/README.md) · [Architecture](docs/ARCHITECTURE.md)

## Build the observatory

Native Rust · Macroquad/OpenGL · Rodio FM synthesis · Serde · shared procedural core.

```sh
git clone https://github.com/ShamelesAbyss/Noema.git
cd Noema
cargo run --locked --release --bin noema
```

On Debian/Ubuntu install `build-essential pkg-config libasound2-dev` before building.

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
cargo build --locked --release
node scripts/test_genome_parity.mjs
node scripts/test_extension_bundle.mjs
```

[CI](https://github.com/ShamelesAbyss/Noema/actions) · [Contributing](CONTRIBUTING.md) · [License](LICENSE)

## The evolving universe

| Epoch | Milestone |
| :--- | :--- |
| [Genesis · 0.3.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.3.0) | Compositional genomes and Sanctuary |
| [Habitat · 0.4.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.4.0) | Chromium and cross-runtime DNA |
| Metamorphosis · 0.5.0 | Richer inherited anatomy |
| [Open Circuits · 0.6.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.6.0) | Transparent arthropod-inspired forms |
| [Luminous Atlas · 0.7.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.7.0) | Playable chamber circuitry |
| [VINCULUM · 0.8.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.8.0) | Embodied signals, relationships and cadence inheritance |
| [AETHERIUM · 0.9.0](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.9.0) | Five-region connected world, environmental fields and atlas |

**Next horizons (research, not shipped):** richer environmental ecology, adaptive synaptic parameters, explicit compatible neural-module inheritance, autonomous reproduction, parental care, protective behavior, persistent family structures and multigenerational musical culture.

Current boundaries: AETHERIUM has no resource economy, damage system, territory ownership or construction; its modeled chime reflections do not simulate acoustic propagation between creatures. Automatic decoding of arbitrary polyphonic native FM audio remains unresolved. Offline cached articles are available; generated language is not factual source content. The browser is distributed unpacked, and cross-origin images can appear as geometric proxies.

[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [All releases](https://github.com/ShamelesAbyss/Noema/releases)

## Artistic lineage

NOEMA is an independent work inspired by [Crawlers by Slava Rybin](https://opensea.io/collection/crawlers-by-slava-rybin/overview), presented by [The Daily Program](https://x.com/dailydotxyz) and OpenSea. Its own procedural artwork, experiments and software continue in that spirit of exploration.

<div align="center">
<img src="assets/branding/noema-sigil.svg" alt="NOEMA observatory sigil" width="80">
<p><em>Mathematics takes form. Memory finds a voice. Music inhabits a world.</em></p>
</div>

---

## In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
