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
