# Aeterna engineering ledger

Baseline source: 37f43fef (AETHERIUM branding over v0.9.0). Record measurements only after the corresponding build and workload run. Existing companion, world, study, and browser formats remain unchanged.

| Boundary reviewed | Preserve and build on | Aeterna development gate |
| --- | --- | --- |
| Genome, morphology, and gait | Founding 1,111 catalog, inherited grammars, physical contact and camera zoom | Browser/Rust fixture parity and existing articulated motion probes |
| Nervous system, context, and trust | Motor feedback, directed evidence, learned histories separate from inheritance | Matched controls; never count decorative pulses or a camera visit as organism behavior |
| Dialogue and synthesis | Bounded priority queues, original tactile FM, real tone probes, optional reverb | Exact inactive-mix comparison; new cue transitions, limiter and mute tests |
| Terrain and companion observation | Seeded atlas, drift, shelter and recorded stays | Optional garden must not contribute time, movement or data to a companion or study |
| Rendering and input | Native renderer, camera and input handling; no replacement graphics runtime | Actual software-renderer capture and a reduced-motion path, then measured costs |
| Knowledge and browser | Explicit retrieval, local cache provenance, limited browser activation | Preserve restricted permissions and fixture parity; no memorial content in web code or payload |
| Persistence and archives | Legacy DNA, world checkpoints, collection portability | Separate opt-in storage and additive preferences; verify no mutation and no-clobber |
| Release | Previous tags and working multi-platform packages | Compile and test locked; inspect real executables, not only a successful compiler exit |

## First proofs

- Before the garden is active, the old and new production mixer rendered the same seven-second founder encounter to byte-identical stereo WAV (1,234,844 bytes; SHA-256 c12f438481c59c514a3b41603bd8605dedcac51f24693939aab0bfb7b4ae0fea). This is a fixed fixture, not a universal claim.
- The three garden excerpts are original 44.1 kHz stereo PCM. Tested the fades, clipping bounds, repeatability, independent weather setting and mute telemetry. No physical audio device was evaluated in the cloud.
- Local synthetic CPU kernel benchmark: on a cloud AMD EPYC 9V74, nine runs each of 441,000 stereo frames took a median 4.00 ms inactive and 42.92 ms active while exercising three cues with nature enabled. The same standalone synthesis kernel, compiler profile and workload were used within each case, excluding setup. This is not end-to-end app CPU, a physical-device audio measurement or a battery claim.
- The first source checkpoint passed 160 locked local tests (one pre-existing ignored), strict Clippy and the Linux debug build. The native Windows/Linux smoke artifacts are checked separately.
- There is no PrivateMemories content in synthetic audio or screenshot fixtures. Tests create their own text, temporary paths and PCM.

## Next engineering questions

1. Can transition rendering and audio move together without pausing or resetting saved world time? Verify with bounded clock tests and actual screenshots.
2. Can region-driven *optional* sound cues augment AETHERIUM while preserving existing creature conversation headroom? Compare matched fixed movement and tone tracks rather than making sound pressure a behavior input by accident.
3. Where does the native view spend work at different geometry levels? Use the existing assay and a dedicated deterministic garden workload before restructuring the renderer.
4. Can the private room support comfortable, explicit review of originals without enlarging its trust boundary? Keep opaque storage and safe export as the baseline; require type, size, decoder and no-autoplay checks for any preview.

## Still garden rendering experiment (not shipped)

The Listening Room renderer remains the interactive reference. On the first
isolated single-sample cache experiment, the same reduced-motion rain workload
gave these steady host-wall medians after warmup:

| Hosted software renderer | Reference | Cache |
| --- | ---: | ---: |
| Linux, 1480 × 940 | 23.85 ms | 6.30 ms |
| Windows, 1028 × 749 | 44.20 ms | 13.58 ms |

Fine ripples and rain edges visibly changed; maximizing throughput alone is
not a passing result. The first cached frames took 156.94 ms and 435.92 ms,
respectively, without a matched reference. Do not interpret these as added
latency, physical-device frame rates, or evidence of energy savings.
Independent byte comparison of the first experiment's reference evidence
against v0.14.0 matched all 20 PNG/WAV files per platform.

The next probe adds four-sample offscreen rendering only when the driver
exposes color resolve and one target fits its estimated 32 MiB color budget.
It rotates reference and cache measurements on the same native build after
warming the driver. It measures steady frames, a fresh target, a change in
weather on the same target, and reflow at a smaller **scene viewport** (not an
OS window resize). The harness also checks that resuming motion drops the
target and that returning to reduced motion rebuilds it. Render timings and
pixel differences are evidence for review, not performance guarantees.

### Why the texture experiment stays out of the interactive Garden

[Exact patched native run](https://github.com/ShamelesAbyss/Noema/actions/runs/49229478573), hosted software GL, shared warmup and matched rotating trial order. Numbers are host-wall medians in milliseconds. The independent archive SHA-256 checks passed on both platforms. Visual comparison was made against native framebuffer captures, not a fixed concept image.

| Host / path | Steady p50 | Fresh target p50 | Weather change p50 | Scene reflow p50 | Pixels with max RGB error >32 |
|---|---:|---:|---:|---:|---:|
| Linux reference | 18.42 | 18.04 | 18.09 | 15.20 | 0 / 1,391,200 |
| Linux single sample | 6.35 | 23.08 | 22.58 | 19.48 | 1,762 / 1,391,200 |
| Linux four samples | 6.19 | 142.95 | 143.35 | 111.72 | 5,967 / 1,391,200 |
| Windows reference | 40.95 | 41.08 | 40.60 | 37.25 | 0 / 769,972 |
| Windows single sample | 11.61 | 31.56 | 31.30 | 28.82 | 3,278 / 769,972 |
| Windows four samples | 11.71 | 100.11 | 91.89 | 80.14 | 1,773 / 769,972 |

The four-sample fresh target p95 reached 274.21 ms on Linux and 245.94 ms on Windows, versus reference p95 of 18.68 and 41.91 ms. Four samples restored some Windows ripple continuity, but pixels still differed on both hosts. Keep both texture variants experimental. These timings include hosted presentation; they are not cold-process timing, physical-device frame rate or energy measurements.

### Direct geometry follow-up

Instead of raster caching, the next isolated benchmark caches only the public nebula's CPU vertices, not any pixels. It submits all original triangles in the same order to the same framebuffer, leaving text, animation, weather, trails and audio live. One reusable three-plume mesh (5,184 vertices total) invalidates only when width, horizon or intensity changes. Compare full-frame RGBA, steady and rebuild-frame timings for still rain, animated wind and a new scene viewport/intensity. Current interactive drawing remains the reference until that experiment qualifies.

## First Light: time a live world before changing its renderer

[Native two-companion baseline](https://github.com/ShamelesAbyss/Noema/actions/runs/49248072825),
first-light content and a bounded opt-in trace: 24 warmup frames, 240 observed
frames and five synthetic real saves. Both runner artifact digests verified
independently. Time is in milliseconds. Whole-frame values measure host
presentation, not GPU completion or physical-device FPS.

| Hosted software renderer | Ordinary wall p50/p95 | Ordinary CPU submit p50/p95 | First save CPU | Four subsequent saves CPU | Simulation time clipped |
| --- | ---: | ---: | ---: | ---: | ---: |
| Linux 1480 × 940 | 32.68 / 38.48 | 5.28 / 5.52 | 2.88 | 4.23–6.06 | 84 of 240 frames |
| Windows 1028 × 749 | 28.89 / 29.30 | 5.17 / 5.93 | 1.91 | 2.78–3.18 | 0 of 240 frames |

On this Windows fixture, later save frames took 31.85–32.26 ms wall and
ordinary frames reached 31.41 ms at worst. These synchronous writes add
cost, but do not explain all motion trouble. Linux also had slower ordinary
frames. Do not infer behavior on the owner's hardware or weaken save
durability for a benchmark.

The next bounded probe holds the scene and durable world/collection saves fixed.
It compares writing byte-identical preferences against leaving the exact same
durable checkpoint in place. Two initialization checkpoints are excluded;
four samples per policy rotate AB/BA within the same running process. The
trace reports actual settings replacements as well as elapsed settings/save
time. Changes still use the existing atomic staging, sync and rename path.

### Separating save work from frame work

In the [paired first-light trace](https://github.com/ShamelesAbyss/Noema/actions/runs/49252216434),
skipping an identical preferences file cut median settings time from 0.453
to 0.067 ms on Windows and 0.850 to 0.024 ms on Linux. It did not eliminate
hitches. One Windows frame took 110.154 ms to reach the next update, with
81.397 ms on the synchronous save path but only 0.076 ms in preferences.
The trace did not identify which other operation was slow.

The next fixture runs with both 2 and 8 synthetic creatures and records
432 frames per fixture, after 24 warmup frames. It separates the durable world
checkpoint, in-memory companion snapshot, durable collection checkpoint, and
preferences. It also times CPU draw submission before and during creature
drawing; these are not measurements of when GPU work finishes. It repeats
eight settings comparisons per policy and checks both primary and prior
checkpoints afterward. It does not write to real player saves or alter live
simulation/fps policies.

### Native live-frame study v3: checkpoint tails vs. ordinary pacing

Exact draft `23b4f858b0d07d583f417e5e0b4dc34d62858806`, CI run `49257524220`, five green jobs. Both ZIP digests were verified before reading the four native traces (432 frames each, 18 controlled checkpoints per trace). On the hosted Linux runs, the worst two- and eight-companion frames took 393.023 and 286.211 ms, of which world checkpoint I/O took 360.710 and 247.887 ms. The eight-companion second-worst frame also coincided with 120.386 ms in that stage. On hosted Windows, world I/O explained a 52.545 ms two-companion checkpoint only in part (14.605 ms world I/O). The worst eight-companion Windows frame took 56.816 ms without any save, with 12.150 ms before submission and 44.667 ms remaining until the next update. Ordinary Windows p95 was 36.896 ms with two and 47.518 ms with eight; both cohorts hit the 33 ms simulation clamp in all sampled updates. These are runner measurements, not hardware FPS or evidence that saves explain all stutter.

The v4 probe compares the existing inline path with a single in-flight world-save worker on the same native entry point at both populations. It preserves the exact existing validation, atomic writes and backup rotation; only the world checkpoint moves in the candidate, and the final pending write is joined before evidence checks. The worker is selected only inside the isolated probe, not in a normal user session. Preferences and collection saves remain inline. Candidate timing and production integration are not yet qualified.

### Native study v4: isolating world writes did not remove all save stalls

Exact draft `b78b1cb7ba976e955ddeb805ba55459c763dddf3`, CI run `49263166931`, five green jobs. Both artifact ZIP digests were independently verified. Hosted Windows two-companion world on-frame maximum went from 406.614 ms inline to 0.107 ms for dispatch; the largest save frame went from 435.979 to 56.712 ms in the separate test sessions. At eight companions the maximum ordinary frame still hit 84.581 ms without a save. Hosted Linux eight-companion world dispatch reduced the corresponding measured call maximum from 210.451 to 0.056 ms, but the worker cohort hit a 404.623 ms save frame, 372.657 ms of it in the still-inline collection write. The Linux two-companion worker cohort also saw 141.491 ms in a forced preferences write. The runs do not establish whether foreground and background disk operations competed. The world-only worker is not a production candidate.

The v5 native study instead compares the same whole serial save in both modes: world checkpoint, then collection, then preferences, using the same tested durability and paired preferences controls. Worker mode separates frame-thread dispatch from proof that all three durable operations ran; CI checks every completion, the final exact world and previous checkpoints, and the companion counts. This experiment remains isolated from user data and changes no normal persistence behavior.

### Native study v5: a whole serial checkpoint moved off the frame loop

Exact `21751c746e7d8ba54d96d2635a47da453ca9f37b`, CI run `49268393043` five green. Both native ZIPs passed independent SHA-256 and schema/readback checks. On Windows two-companion runs, median dispatch was 2.390 ms inline versus 0.080 ms on the worker and the worst measured save frame was 197.317 versus 21.615 ms; ordinary p95 was 21.811 versus 21.403 ms. At eight companions, median dispatch went from 2.626 to 0.075 ms and worst save frame from 30.490 to 27.555 ms; p95 over frames 1–8 after a save changed from 27.529 to 27.853 ms. Hosted Linux save-frame maxima were 27.267→24.853 ms (two) and 31.464→29.064 ms (eight). One Linux worker still spent 24.706 ms in storage; it did not appear as a matching on-frame pause. These are separate hosted sessions, not hardware frame rates or proof that every stutter is fixed. Across both platforms, all 18 durable checkpoint completions per cohort matched dispatched indices and recovered final/previous clocks.

The production candidate now uses one bounded autosave job per session with the established per-file backup and durability paths. The store drains an older job before explicit shared-file access; a busy autosave tick retries from current state rather than queuing stale snapshots. On normal close it waits for in-flight work; forced termination is not covered. World failures remain independent of collection writes, and collection failures still prevent preferences from being overwritten. The packaged first-launch smoke exercises the real scheduling path and reads back all three files in a fresh synthetic directory.

Native-close qualification exposed an X11 harness issue in CI run
`49278796998`: Windows processed the requested close and verified both
saves; Linux reached frame 30 but timed out before processing the
programmatic quit flag. Miniquad's X11 backend checks that flag when it
dispatches a window event, and an idle Xvfb session can send none. The Linux
test now resizes its isolated window after taking the final screenshot to
generate a native event. The user-session close path and release checks are
unchanged.

The next exact run (`49283586207`) confirmed the Linux native close
callback fired, one update later than on Windows. The fixture previously
advanced a 31st frame before the callback and rejected its own valid close.
After sealing frame 30, it now waits without advancing the world or
scheduling another save. The test still requires the native callback and
exact newest/prior save readback on both platforms.

### Presentation study: baseline without saves

Exact draft `aaab1064840ebe731a20bad6a93b90c833dd8aa8`, CI
`49295097318`. Both ZIP digests and four live traces per OS were checked
independently, at fixed per-platform viewports with unchanged world rendering
and no checkpoint I/O. With eight companions, requested 4×→1× changed the
Windows frame p95/p99 from 52.027/72.638 to 46.983/48.604 ms, but the median
only from 46.203 to 45.765 ms and all 432 updates still reached the 33 ms
creature timestep cap. Linux eight-companion p95 instead went from 22.145
to 23.445 ms. These were separate hosted sessions; the first study did not
query how many samples each backend actually used. The Windows 8-companion
warmup screenshots both showed complete neon structures; different poses
make them qualitative rather than pixel-matched. No default change is
justified.

The next study queries the [bound draw framebuffer state](https://registry.khronos.org/OpenGL/specs/gl/glspec46.core.pdf#page=677)
once during warmup and reverses case order in a second replication. Equal
or unknown actual sample counts do not support an antialiasing inference.
Post-submit wall time includes both platform and driver work, not just GPU time.

The replicated no-save study (draft
`01f7860ae71c94abfe6ab5dd99c11dce8e47e9ce`, run `49301235218`) was
green. Both artifact checksums, 16 previews, and 16 traces of 432 frames
were verified. The actual bound default framebuffer was identical across
requests: Windows used four samples in **all** eight cases; Linux used
zero multisample buffers in **all** eight cases. This was not a valid
sample-count comparison. The eight-companion Windows runs still had
p50 near 45.4–45.6 ms with 432/432 clamped motion updates. Linux clamped
none. No change to antialiasing defaults follows from these data.

The separate `gait_clock_lab` example replays the recorded, no-save
frame-time tape plus stable and interrupted controls. It compares the
legacy 33 ms cap, a bounded integration candidate (up to four substeps
and 66.7 ms accepted in one call), and a 120 Hz numerical reference under
the same deterministic steering curve. Metrics are rig-space position
and contact proxies, not subjective motion quality, actual display
pacing, cognition, or shader behavior. The example exercises all eight
modern faunal grammars and three preserved catalog genomes. No runtime
clock, save, asset, or rendering policy changes.

### Gait clock: better simulated-time agreement is not smoother displayed motion

The single-rig replay study at draft
`9b81f2f11a51869eafa6fac18a1afa5087cd6de2` passed all five jobs in
[run 49306555001](https://github.com/ShamelesAbyss/Noema/actions/runs/49306555001).
On the verified Windows trial `1-4-8` tape the elapsed time was 19.6655 s;
the legacy rig advanced 14.256 s and the bounded candidate 19.6655 s.
Across eleven specimens, the median mean body-relative node error against
the 120 Hz reference fell from 27.006 to 0.375 px, but the median peak
hip-relative foot distance between displayed samples **increased** from
48.302 to 61.149 px (reference 60.531 px). The equivalent Linux tape did
not hit the clamp. These findings do not justify a production clock switch.

The optimized, renderer-free timing mode runs the same eleven rigs in
frame order, excludes setup and position diagnostics from timing, warms
both modes, and records eight alternating pairs with actual update and
contact counts. On the Linux x64 cloud host (not the user's Windows PC),
the Windows tape cost 4,752 versus 14,267 rig updates. The median paired
wall-time ratio was 2.77× (individual-mode median totals 6.83 and
22.50 ms over 432 frames). The synthetic irregular control was 3.14×;
the steady, Linux and isolated pause controls were approximately 1×.
These measure only the rig work for a replay, not absolute CPU time,
audio, draw calls, or full app frame times. Raw per-pair values are
printed for direct inspection:

```sh
cargo run --release --locked -p noema-core --example gait_clock_lab -- --timing
cargo run --release --locked -p noema-core --example gait_clock_lab -- --timing /path/to/presentation-study.json
```

In that specific hosted Windows eight-creature trace, median frame wall
time was 45.46 ms, of which the app spent 11.56 ms before submitting.
Median creature and environment submission timings were 0.80 and
0.68 ms. The remaining 33.92 ms median after submission can include
driver, scheduling and display work; it is not a measured GPU time.
Isolate this boundary before removing detail or spending three times as
much work advancing the rigs.

### Present-boundary experiment: profiling without changing release defaults

The next isolated desktop fixture tests natural presentation, an explicit
Macroquad batch flush, and that same flush followed by blocking GL
completion. It requests the same sampling for all three, queries the
actual framebuffer, repeats in opposite order, and records the wait
inside CPU wall time separately from what remains until the next update.
A forced completion changes CPU/GPU overlap; none of these durations is
a GPU timer or direct swap measurement. Comparing a flush-only control to
the completion mode keeps moving the command submission itself from being
mistaken for a completion effect. No default draw, motion, or save path is
changed. This study is not a performance improvement until native results
support an independently tested production change.

The exact native present-boundary experiment (`31f79f3`,
[run 49319068367](https://github.com/ShamelesAbyss/Noema/actions/runs/49319068367))
passed all five jobs; both original artifact SHA-256 digests and all
5,184 timed frames plus the twelve warmup PNGs were verified. Each OS
had a single viewport and sample configuration across all six sessions.
On hosted Windows, blocking completion took a median 17.96–18.10 ms
and moved the ordinary ~22 ms tail down to ~3.9 ms, with total frame
medians still near 30 ms. On hosted Linux, the equivalent wait was
31.04 ms, the ~32 ms tail dropped to ~1 ms, and total medians stayed
near 38.6 ms. Flush-only added no measurable median wait. This supports
testing rendering work instead of shipping the completion call or
changing motion timing. It does not prove a physical GPU bottleneck or
establish that the tail of every natural frame has the same cause.
Absolute host frame rates varied substantially from earlier runs.

Next, a replicated isolated native fixture changes only the costly
nine-neighbor procedural vein layer inside the full-screen terrain
shader. It requires the shader to load and keeps flora, silhouettes,
camera, samples, simulation, and sound configuration the same.
Disabling an effect here is a controlled measurement, not a release
default or a judgment that the visual detail should be removed.

The isolated terrain-veins ablation (draft `4dae87c`,
[run 49325852313](https://github.com/ShamelesAbyss/Noema/actions/runs/49325852313))
passed all five jobs. Both ZIP hashes, all eight previews and 3,456
frame rows were independently checked. With matched viewport and actual
default framebuffer samples within each OS, disabling veins lowered the
median hosted Windows frame from 33.924→32.405 ms and 34.171→32.574 ms
in opposite-order rounds. Windows p95 moved 35.010→33.707 and
35.537→34.934 ms. Hosted Linux medians were 26.687→23.865 and
26.624→24.742 ms; p95 was 30.897→24.822 and 30.333→26.811 ms.
Veins are not the entire cost. No removal of that layer is recommended:
the effect is part of the visual identity and these are hosted runs.

While inspecting the shader, we found a correctness issue independent
of frame timing: the river width used `pow(cos(...), 2)`, whose negative
base is [undefined in GLSL](https://registry.khronos.org/OpenGL/specs/gl/GLSLangSpec.1.10.pdf#page=58).
The current draft gives both comparison arms a defined signed square
for the same width formula, and keeps veins on in both. It also
compares a separate compile-time shader variant replacing four remaining
fixed positive integer powers with multiplication chains for relief,
ripples and river streaks. These have the same mathematical shapes
over their nonnegative domain. Any actual improvement is driver-specific
and must be demonstrated independently; equal performance is plausible.
No full-detail change has been deployed and the screenshots are not
pixel-matched (real elapsed motion in each session).
