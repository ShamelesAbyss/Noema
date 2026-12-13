# Operation Anima · Development ledger

## Baseline

Source: `d51ef6b8b47bcabe2ca0cd2aca6c155013883d38`, the Metamorphosis 0.5.0 tree. The local Git tag inventory ends at v0.4.0; artwork and screenshots found in 0.5.0 are not evidence that a v0.5.0 stable release was published. All 26 locked Rust tests, Rust formatting, and strict Clippy passed on the x86-64 Debian cloud baseline. Extension bundle checks passed; Rust/JavaScript parity checked 20 seeded genomes and a descendant transfer. This is not a physical Windows or GPU baseline.

- **Genome and anatomy:** eight topology builders already exist, with quantized segment and appendage traits and real recombination; save/import relies on generator v3 and a v2 JSON envelope. Avoid schema changes until tested in both languages.
- **Mechanics and behavior:** IK and Verlet act on the rig. Before Anima all topologies shared one desktop steering law; the body's main translation could not distinguish a pulse swimmer from a jointed walker. Existing profile journals, touch, word harvesting, and social encounters remain in place.
- **Rendering and scaling:** Macroquad draws per-specimen layers and per-frame world widgets. Word-shadow interaction performs a body-node by word scan; several paths allocate per frame. Profile real frame/workload data before replacing the renderer or introducing a GPU solver.
- **Sound:** a 48-voice synth was already present. Gait sounds relied on a percussion-heavy transient path, mood shimmer had no synthesis effect, and an unbounded event channel fed the audio callback.
- **Knowledge:** legacy startup made a Wikipedia request without user action. This branch starts from labeled local text; deliberate Tab, P or wiki-link actions still retrieve actual Wikipedia content. The article links map does not yet build a persistent graph.
- **Preservation:** the legacy main path could replace a focal companion on full import, silently ignore bad collection files, truncate a collection or overwrite same-seed exports. App/browser bundle semantics are not always identical; the browser page sampler also needs ancestor-sensitive visibility verification.
- **Distribution:** tag-only stable publishing remains unchanged. Anima work is staged separately for approval; branch CI and temporary build artifacts are not a release.

## First workstream · Tidal Anatomy

- Eight actuators apply different phase envelopes. Stored segment area, flex and density derive normalized inertia, while inherited foot/chain/flap reach changes force coefficients. The browser wire format and genome math remain unchanged.
- Still Glass, Vesper Gyre and Lantern Tide are selectable with F8. The same bounded field gives both world-line curvature and body advection. The gyre uses v = 76 Jd / (1 + |d|²) with d in normalized coordinates; peak drift occurs at |d| = 1.
- Actual foot contacts trigger inherited scale signatures alongside the original FM percussion; the audio queue is bounded.
- Collection intake and export aim for non-clobber behavior, with a sibling exact-byte recovery backup for the previous collection. A review capture uses its own directory.
- Gate: locked Ubuntu and Windows build and executable capture, extension parity, byte-exact README dedication, and branch artifacts with verified SHA-256. Record actual results here as they come in.

## Continue after this checkpoint

1. Grow persistent organs (articulated structure and membranes that affect both movement and silhouette); test sampled developmental trajectories and inheritance across topologies.
2. Build a provenance-preserving knowledge trail with bounded offline caching and a visible distinction between source links and artistic associations.
3. Extend gallery into lineage, snapshots, and portable backups; harden browser field exclusions and migration.
4. Measure motion, rendering, and scaling on reproducible workloads; benchmark changes, collect real screenshots, inspect both platform packages. Prepare stable review notes and wait for explicit authorization before any stable tag or publication.

## Second workstream · Memory Reef

Authorized Wikipedia fetches now retain up to 24 distinct retrieved extracts in a versioned local file. F9 reopens cached discoveries without network access and labels them as cached Wikipedia extracts. The prior visited article is recorded as a journey step, not a verified source relationship. API-returned links remain separate and explicit clicks still fetch. Startup contact is disabled, O opens an original article only if one was loaded, and malformed cache files are not overwritten. Unit tests cover bounded replay, Unicode truncation, provenance and refusing unsupported versions. Next: make the archive a spatial graph, add attribution and build out browser visibility regression coverage.

## Browser workstream · Shadeglass

The extension retains the same user-activated overlay and permissions. Scans now exclude sensitive and hidden ancestors, including transparent and inert containers. Structural headings and links keep geometry, not unscreened text; image alt text is not extracted. Carried images are checked again before display, and per-scan node, text, range and result budgets limit the work. A real HTML fixture checks hidden and visible content in Chromium; bundle and golden-genome fixtures remain separate gates.

## Developmental workstream · Delayed Bloom

The desktop rig now expresses inherited anatomy over the organism's existing word-driven maturity. Flexibility and branch depth delay distal structures; chamber size, IK reach and chain spacing grow continuously rather than swapping the body or regenerating DNA. Core consumers that do not request desktop development retain the previous full-trait proportions, and saved bundles keep their original fields and identity. The desktop loop reuses the foot-contact event buffer. No new genes or browser format changes. Tests cover late distal expression, same-body growth, bounded contact storage and the previous anatomical mappings.

## First controlled CPU reference

Run `cargo run --locked --release -p noema-core --example measure_rig`. This exercises the inherited rigs, not desktop rendering, the knowledge map, hardware audio, or the GPU. Each binary warms up once per population, then runs nine 600-step trials. Three paired rounds alternated order between Metamorphosis and Shadeglass (before Delayed Bloom), with an identical harness on the same x86-64 AMD EPYC 9V74 cloud host. Median of the three round medians, in milliseconds:

| Rigs | Metamorphosis | Shadeglass | End-state centroid sum (both) |
| ---: | ---: | ---: | ---: |
| 2 | 1.186 | 1.191 | 746.38770 |
| 8 | 6.531 | 6.644 | 3302.14111 |
| 32 | 23.552 | 24.351 | 14099.73047 |
| 128 | 98.227 | 102.166 | 76275.95312 |

128-rig p95 varied widely (102.185–170.893 ms baseline; 105.850–153.280 ms branch). No speedup claim. No physical Legion or RTX result. Add production-scene timing and allocation measurements before an optimization claim.

## Observation workstream · Pelagic Glass

F10 enters a camera-ready animal view with the knowledge panel and interaction scans suspended, while tactile response, currents and sound remain. F10 again restores the same knowledge habitat. Inherited membrane codes now drive surface breathing; layered fill and moving color bands make anatomy easier to distinguish from its wireframe. The density code's actual 0–3 range is used in the inertia calculation, so valid inherited differences affect movement as intended.

The first Linux runner built and launched the extracted package under Xvfb software OpenGL; all four captured panels and the isolated DNA export were present. An independent download passed both the GitHub outer archive digest and packaged checksum, and the 1480×940 emergence frame was inspected. The first Windows job compiled and tested but its runtime lacked `WGL_ARB_pixel_format`; use pinned, digest-verified per-app Mesa 25.2.7 for CI only, not in the distributed archive. The first Chromium fixture failed because a source-less image had no usable geometry; the corrected fixture passed locally in Chrome for Testing 159.0.8154.59 with no external requests from the fixture. Recheck both gates on the new commit.

## Archive workstream · Keepsake Vault

F3 saves a fresh portable data folder: current collection and active organisms, settings, Wikipedia trail, and exact copies of existing DNA exports. The archive is completed in a separate staged directory and never overwrites the running Sanctuary. Open it later with `--data-dir`. Malformed source saves or a resource-budget failure leave the live data alone. Screenshots and filesystem contents outside NOEMA's own recognized files are not part of the snapshot. The package smoke now creates and checks a real snapshot in its isolated data directory; unit coverage reopens it and compares the original data.

## Lineage workstream · Descent Atlas

F11 opens a bounded ancestry view of the selected companion. Edges come from the stored mutation or crossbreeding origin; resolve them against active and saved DNA, not regenerated lookalikes. Missing parents are labeled. Same-line breeding collapses duplicate parent edges, while shared ancestors and cycles cannot grow the traversal indefinitely. The native capture scenario now breeds a real fixture descendant and checks its exported generation and snapshot; desktop users can inspect the captured lineage panel.

## Behavior workstream · Tidal Temperaments

Saved curiosity, sociability, contemplation, playfulness and boldness now steer bounded decisions rather than relying on the same random wander for every animal. Creatures seek reachable neighbors from a position snapshot, revisit learned words when available, rest as their own cycles turn, or explore elsewhere. The Inspector exposes the current decision. A directed pointer waypoint temporarily outranks autonomous choices. This is simulation state, not a claim of awareness; save and browser formats are unchanged.

Both Descent Atlas runner jobs launched their exact Windows and Linux packages, rendered all five panels, and verified a first-generation creature export and Sanctuary archive. Independent download confirmed the executable hashes, but the Windows ZIP's README used checkout-generated CRLF line endings, so it did not pass the byte-for-byte dedication guard. The new verification packages the raw committed README and checks the bytes inside the archive. The source dedication itself never changed.

## Knowledge workstream · Mnemonic Constellation

F12 opens an offline chart of saved discoveries. Keyboard and mouse share the same node geometry; Enter reopens a selected extract locally. Directed cyan arrows represent actually returned Wikipedia links between two cached articles. Violet arrows represent the travel step recorded in the local cache; a pair may have both kinds. Neither a missing node nor a truncated title becomes an inferred link. The chart focuses on the selected node's connections to keep up to 24 discoveries readable. The native capture fixture is labeled synthetic, kept out of the user's cache and never contacted over the network.

Prior Tidal Temperaments run 49050362746 passed both native software-display launches. An independent download matched both GitHub digests and each packaged SHA-256; both archive README dedications match the baseline byte-for-byte. The Windows standalone file exactly matches the x64 PE in the ZIP; Linux is x64 ELF. Those are developer preview artifacts, not a stable release or physical-hardware test.

## Compatibility workstream · Amber Vault

The Rust desktop and Chromium popup explicitly recognize the published v2 specimen envelope and supported generators. Unknown future formats are rejected rather than interpreted as older DNA. The desktop checks its existing collection before autosave; the popup disables storage writes for a session if its saved active companion cannot be read. Both leave the original data available to a newer build. A fixture exported with the original v0.4.0 browser code verifies migration of an actual descendant, including its large unsigned parent seed, name, favorite flag and journal. Changes do not introduce a new schema or regenerate known saved descendants from their seed.

## Sonic workstream · The Between Choir

Spatial encounters now cue two inherited FM voices, not one generic chime. The creature with the lower seed calls; its partner answers 85–205 ms later depending on its own rhythm density and proximity. The pitch selector compares candidate notes from each creature's own scale to a small set of just intervals; it picks a close pair without tuning either creature to the other's scale. The same encounter filament combines both glow pigments. The event occupies one bounded queue slot and the fixed-size mixer does the sample-accurate delay. Existing contact notes, drone, mute, level, and clipping bounds stay in place. Browser audio was not changed.

The package capture renders a seven-second stereo WAV through the native mixer using three preset fixture encounters; this is an offline synthesis sample, not recorded physical speaker output. CI validates format, length, headroom, audible stereo separation and fade boundaries, and includes the WAV checksum next to the package checksums.

## Navigation workstream · Drift Camera

Miniquad sends a normal Windows wheel detent as a raw signed delta of 120, while X11 sends one. Previously NOEMA multiplied both by 70 and clamped the result to the article bounds, so a single Windows notch could jump directly to the top or bottom. Native desktop input is now normalized before a bounded, frame-rate-independent camera ease. High-resolution deltas keep their fractional input and bursts cannot bank an entire-page jump. Ctrl+wheel zooms about the cursor; F follows the focused companion until manual navigation, and Home resets. Camera movement no longer counts as brushing with the pointer. Shift+F12 preserves screenshot capture while plain F12 opens the article chart.

## Anatomy workstream · Branchborne

A deterministic expression layer derives secondary joints and branches from each specimen's stored appendage genes. Antennae can fork into sensory crowns; a pincer closes around a central axis, and feet and pad supports end in different structures. Moving fins and wings have distinct ribbed geometry and different thrust coefficients. Appendage curl and speed change the desktop's actual chain rest pose, not just its drawing. Body membrane profiles warp the existing section geometry into separate domes, pleats, and flared keels. Structure is recomputed from the inherited genes and solved attachment points; no generated appendage data is written into v2 DNA. The deterministic test samples 400 genomes and checks finite, bounded branching graphs. The executable capture now includes a close-up of the actual fixture descendant.

Scope changed by the owner after the camera fix: this workstream now covers anatomy, its own mechanical and visual effects, and compatible review builds only. Other feature work is deferred.

Drift Camera verification: run 49053112932 launched both exact packages. Its packaged Win32 window received a raw -120 detent; camera Y eased from -120.0 to -90.15 in the recorded frame, still strictly inside the -600 to 1100 page range. Both downloads matched artifact and inner SHA-256 values, and both README memorials matched the baseline bytes. This was a runner input test, not a physical mouse or trackpad test.

## Anatomy workstream · Sutured Forms

Chambers take on cables, soft mantles, joint rings or cross-braced tissue according to both partners' inherited membrane codes. In desktop developmental rigs these same codes modulate elastic-link stiffness. The inherited attachment code now positions the actual kinematic limb and tendril sockets along a chamber. Anatomy in the Inspector identifies the first three appendage families and their physical counts. This does not alter the original topology count or rewrite specimen DNA.

## Anatomy workstream · Microfauna

An opt-in grammar generates readable ants, beetles, centipedes, spiders and gnats instead of switching only the existing palette. Each template defines characteristic segment proportions, wing placement and actual simulated limb count. A seed then varies proportions, reach, gait, pigment and sonic traits within those constraints. J adds the next family and Shift+J adds another of the same family; a full Sanctuary is not silently overwritten. Save the full specimen with F5. No legacy seed or save is changed, and the family is recorded in the existing v2 envelope. Desktop posing and hit-testing use the same rig: body chambers, leg joints, feet and antenna segments can still be played with the pointer. Browser transfer keeps the physical DNA but the bespoke solid-shell look is currently desktop-only.

The regression suite samples 1,000 creatures, verifies the physical leg counts, bounds and deterministic variation, and round-trips complete DNA from each family. The packaged capture shows five native specimens side by side.

## Anatomy workstream · Chitin Prism

Grounded silhouettes now use cut shell faces, tapered joint plates, diamond eyes and folded wings. Individual chamber markers and hinge highlights still sit on the same interactive nodes, and no tactile audio code was replaced. Facets are drawn by the actual native renderer. Native mutation and same-family breeding preserve the recognizable body plan while recombining length, width, curl, flex, joint reach, wing shape and other compatible traits. Breeding across families still uses NOEMA's existing unconstrained hybrid rules. The original browser generator stays intact; full child DNA remains portable.

## Anima 0.6.0 · Review package gate

The workspace, browser manifest and native binary identify the same version. The review workflow builds Windows x64 standalone and portable forms, a Linux x64 executable TAR.GZ with executable mode intact, and a Manifest V3 Chromium package. The packaged browser source is rechecked in Chromium. Each platform's manifest pins the commit, packaged assets, PNG and WAV evidence, SHA-256 values and the dedication digest. Windows runtime verification uses a known software OpenGL driver confined to the runner's extracted staging directory. No tag, merge or GitHub release is part of this gate.

## Anatomy workstream · Threaded Touch

Fast pointer strokes can now play small chamber and membrane contacts they pass between frames, not only the point where the pointer stops. Hit testing follows the animated, shared organ coordinates. The current endpoint has priority within each anatomy class, and chamber contacts retain priority over wing contacts. Long pointer jumps are treated as hover, not a swipe, and the stroke never adds more than one new chamber or wing event per creature per frame. Existing FM voices, legacy brush interactions and the Open Circuits renderer are preserved. The native capture uses cross-organ strokes; DNA and save formats are unchanged.

## Anatomy workstream · Sensory Loom

The antenna's inherited terminal scaffold is a playable extension of the same kinematic chain. Each terminal gets its own nested outline, independent rotation, complementary color, and genome-derived scale degree and FM voice. Rendering and brush hit testing share the exact branch endpoint; chamber and wing contacts keep priority, and tips have a per-node cooldown. Existing shaft sounds are preserved. No new genes or save-format fields are written. The native portrait capture's FM sample includes two live antenna contacts, with an assertion that an actual terminal fired.

## Anatomy workstream · Circuit Scope

Focus a companion and press **K** for an isolated inspection view. Use the wheel or **+ / −** to zoom, drag to pan, **Left / Right** to jump to neighboring chambers, **0** or **Home** to fit the full specimen, and **K** or **Esc** to return. The specimen's pose is held still while the circuit lights continue to move, and the Sanctuary camera is left where it was.

The native scope derives ground traces, branch traces and the finest interconnections from existing segment DNA. A chamber can expose an orthogonal lattice, honeycomb, concentric buses, or branching traces. Trace coordinates are local to the articulated chamber, and deeper layers reveal themselves at higher magnification. These paths and pulses are visual only, not simulations of electronics, signaling behavior, or sound. The normal view, saves and DNA exchange are unchanged. Package smoke tests capture a full specimen and two close-ups from the real renderer.

## Luminous Atlas 0.7.0 · Six post-scope milestones

1. **Chamber Atlas.** Select actual posed chambers by click or keyboard. Distinguish pan from a click and isolate just the selected chamber's traces.
2. **Trace Topology.** Weld matching chamber-local endpoints, preserve visible positions, validate route endpoints, and expose real counts in the Scope.
3. **Routed Light.** Inject pulses at a graph port. Breadth-first arrival respects disconnected components, deduplicates visited nodes, and stops at 64 hops.
4. **Contact Choir.** Shift-click or Enter drives the native FM mixer using a deterministic signature derived from the contact's coordinates. One note per gesture, with mute and volume preserved.
5. **Living Bridges.** Optional inter-chamber route ports correspond to actual rig links. The bridge toggle changes both visible routes and pulse connectivity.
6. **Specimen Register.** Export a versioned and reconstructible local atlas without modifying DNA or replacing existing snapshots. Capture and package native proof and software-mixed sound.

These build on Circuit Scope and Sensory Loom, not substitutes for the six milestones.

## Vesper Light · Rendering study

The default article habitat skips fully offscreen words and current traces before sending draw commands. It keeps moving words, visible home slots, and live tethers, including offscreen endpoints whose connecting line may cross the view. The arthropod renderer also skips fully offscreen posed bodies using joints and wing extents; sound, physics and touch continue. Compact / standard / full display detail reduces redundant halos, tendons and rings on small specimens; key joints, membranes and playable contacts remain. Polygon outlines reuse each computed vertex. Scope clips unrelated chamber detail and shows a magnification ruler.

Pelagic observation (**F10**) adds an animated, low-resolution atmosphere with interpolation on display, using a cached render target and a refresh cap tied to quality. Ultra also enables the gentler atmosphere in the article habitat. Low keeps the ordinary background. The optional **F1** meter reports rolling median and p95 wall-frame time, at most twice a second.

Reproduce the native workload with `noema --benchmark-visual path.json`. It alternates full-detail uncropped submission, tuned view, and tuned view with the optional atmosphere, using the same eight rigs, 2,302 text tokens and camera path. Both CPU submission and wall-frame quantiles are recorded. The reference is a switch in the same executable, not timing of the published executable. These are software-rendered Linux measurements and cannot predict the owner's Windows hardware. Frame pacing and graphics-driver results vary.

## Living Gait · Articulated motion

Native microfauna keep planted world-space feet during stance and lift them through an eased swing. Hexapods alternate tripod phases; spiders alternate leg groups; centipedes offset successive leg pairs into a traveling step wave. Hip offsets fan legs whose joints share a segment. Fixed-length femur and tibia plus a shorter tarsus keep the limb from stretching as the body moves. Sudden turns beyond reach can trigger repositioning.

Flying microfauna fold their feet back rather than generating phantom footsteps. A signed, gene-dependent stroke drives the form's visible foils and modulates its thrust from the same oscillator. This is insect-inspired kinematics in a top-down artistic simulation, not a species-level biomechanics claim, and it changes no DNA bytes or browser behavior. The developer capture can be run with `noema --capture-motion <folder> [frames]`; the CI motion audit records planted samples, landed feet, distinct step patterns and changing wing excursion from the same native rig.

### Inherited motion

Motion selection follows the specimen's actual anatomy and locomotion genes, not its save version or a display label. A winged glider without a standard family marker still folds its feet and receives wing-driven effort; leg-bearing serpentine rigs recover the traveling gait and articulated crawlers use alternating planting. Other older morphologies retain their motion family while declared three-joint limbs use bounded lengths. Imported historical DNA is not rewritten. Tests exercise a historical imported bundle, parents and two descendant generations, and a glider without a family marker.
## Tiny Brain · Inherited decisions

Every native companion gets a bounded, deterministic 12-input / six-hidden-node / eight-output network derived from existing DNA. The weights are mostly tied to inherited morphology with a smaller seed-specific term. The network reads simulated personality, word/familiar-word availability, peer distance, current, activity cycle and recent behavior. It nudges the existing valid intent scores, drift heading, and how long the creature sticks with a choice. It cannot select a missing target. Click-to-guide suspends autonomous choices during the manual waypoint interval.

**V** exposes the live hidden activations and the real weights feeding the current intent. Brightness follows activation and weight; violet and cyan distinguish signs. This is a tiny generated controller, not training or consciousness. It sends no data externally and requires no changed DNA/save format; the same imported genome generates the same network.

## Spectral Weave · Close-range rendering

Primary wing veins, joints and outline topology stay visible while secondary veins, tendons, nested organ rings, and optical halos fade in continuously with projected size. In close views, moving wing foils carry thin angle-dependent cyan/violet/amber glints. Their stroke is the same oscillator used for Living Gait, and contact coordinates still match the underlying wing. The body contours gain direction-based rim highlights, with no opaque surface or changes to DNA. Compact views avoid the additional panes. F1 reports wall-frame pacing; the benchmark uses the same controlled moving-camera scene and separately times the optional atmosphere.

## Harmonic Signals · A tiny audible vocabulary

Companions can encode three local signals as interval patterns: a greeting, an invitation to investigate, and a settling sound. The receiver decodes actual relative tone frequencies, not the sender's intended label. Distance weakens reception; valid short-lived signals add three acoustic inputs to Tiny Brain and can bias its next choice. Three added voice outputs choose a call to suit its intent and hidden state. An answer may echo or respond differently; a faraway neighbor may not answer at all. These are simulated signals, not speech, microphone input, network traffic or an external AI protocol.

Existing sonic DNA and the selected body chamber vary the register, timing and FM color. Calls light the actual chamber and its playable points; the answering body pulses in time with its scheduled notes. Each phrase is bounded to three notes and both speakers use one audio queue entry, respecting mute and volume. The existing native duets still occur between certain encounters. Sound and light are coupled to the behavior; muting only the audio does not prevent the creatures from hearing each other internally. Manual waypoints still win. No new DNA/save fields or browser permissions.

Use `noema --capture-tone-exchange <file.wav>` to capture the production contact route with three handoff situations. The software fixture verifies that heard cues match encoded tones and that a resting listener answers with a settling cue.

### Resonant Memory

A call immediately changes the listener's hidden activations, and its voice
projection uses that fresh state when deciding how to respond. Valid calls
leave up to four session-local traces. Repeated calls from the same creature
reinforce familiarity and preserve the recent mix of call types and the
partner's pulse. Traces fade over 32 simulated seconds; memory does not
identify two identical genomes as the same individual.

Familiarity can shift a social waypoint toward the caller instead of a nearer
stranger, but only while the caller is in range. Remembered invites or settling
tones can also influence the next feasible intent. A reply can adopt part of a
familiar partner's rhythm while retaining its own pitch intervals, timbre and
body chamber. Inspector (V) shows the latest remembered voice's call count,
current familiarity and learned spacing. Manual guidance stays in charge.
This is bounded simulated memory, not training, human speech or a network
protocol. No saved-DNA format changes.
