# NOEMA · Open Circuits
A native anatomy study reviewed and approved for preview integration.

## Inspiration and original implementation

**Artistic inspiration:** Slava Rybin, [Crawlers](https://opensea.io/collection/crawlers-by-slava-rybin/overview), presented by [The Daily Program](https://x.com/dailydotxyz) and OpenSea. See [Rybin's launch demonstration](https://x.com/rybinfx/status/2115793230533103837), [The Daily Program teaser](https://x.com/dailydotxyz/status/2114095861080990075), and [CATALOGUE's coverage](https://catalogue.gallery/stories/slava-rybin-crawlers-wikipedia-creatures/). Reference observations: articulated, color-coded bodies visibly follow the pointer one limb at a time rather than translating rigidly; marks on the page become contact material, sound follows movement and interaction, and accumulated writing becomes more habitat. The [public project conversation](https://spkeep.com/space/1lJQRWOwbPkxE) describes inspiration from spiders, phase-driven coordination and a deliberately small language predictor. No external specimen, artwork, or code was copied into NOEMA.

NOEMA's in-house references are its [Genesis release](https://github.com/ShamelesAbyss/Noema/releases/tag/v0.3.0), Metamorphosis source checkpoint d51ef6b, and original [gameplay demonstration](https://github.com/ShamelesAbyss/Noema/blob/main/assets/demo.mp4). Genesis keeps an empty body readable by defining the chamber perimeter, the inner core, and joints with different light levels. Metamorphosis adds explicit body genes, nested layers and internal partitions. Open Circuits keeps those priorities rather than using a faceted opaque hull.

## Implemented in the study

- Authored and procedural Rust geometry only: neon shell contours, counter-rotating chambers, smaller phosphor resonators, crossing seams, thin double-rail limbs and transparent vein networks.
- Eight arthropod-inspired developmental grammars, with seed-dependent proportions, shape codes, articulated assemblies, foil count/placement, optional physical asymmetry, and existing locomotion. The ten review portraits include additional variants of two grammars.
- Current desktop native hit testing uses the same animated organ/wing coordinates as the renderer. New subcells, ankle switches and wing contacts are assigned FM events in addition to the existing body, foot and antenna triggers. The study verifies software mapping; physical audio output is not claimed.
- The specimens keep normal v2 DNA files; the historical assets and permanent dedication are untouched.

Run `cargo run --locked -- --capture-wireframe <folder>` on a graphical desktop to regenerate the ten native stills and their DNA. The bundled WAV exercises the same native pointer-to-FM code on selected organs and wing contacts. It is a software render, not a recording of a physical device. The anatomy preview is separate from official publication.

The new chamber contacts are voiced as short synthetic tuned keys and brighter digital ticks, alongside the legacy chamber colors; the wings have their own airy FM decay. Old contact, gait, encounter, and ambient voices are retained. The review's brush recording uses the live pointer-to-note mapping on real specimen geometry.
