# NOEMA // Operation Symphonogenesis

## Nervures · the body closes the loop

The desktop motor controller receives activity from a finite chamber circuit at
30 simulation updates per second. Real solved foot contacts excite their
attachment chambers in proportion to the inherited limb's reach. Decoded tones
enter where the first sensory chain attaches (or at the head on bodies without
one). Activity recurs, disperses along actual structural links, and fades.
Head activity can accelerate the existing gait clock by at most 12%, and can
bias Tiny Brain's next decision toward rest. Motor control never invents an
appendage or skips the original planted-contact solver. Excited footfalls
change the inherited FM voice's intensity and may pair with their chamber's
own note. Guided waypoints, mute, and existing synthesis limits still apply.

Aqua strokes use the sign and magnitude of the voltage gradient from the
previous neural update on real links of the focused creature. They are not a
decorative traveling texture or a tracing of arbitrary edges. **V** shows head
activity and gait multiplier. The packaged staged capture (locally driven
kinematics, not an autonomous field trial) shows an ant and centipede with
contacts and a dragonfly receiving a call without creating phantom footsteps.
The packaged recording uses the normal FM mixer and contact pathway.

## Interval Bench · waveform decoding

An offline feasibility experiment finds a dominant fundamental in each of
three **already segmented** 40–120 ms PCM windows using a finite Hann-weighted
Goertzel bank, then passes the measured pitch ratios to NOEMA's cue decoder.
It rejects tested competing peaks, noise, silence, and unrelated intervals.
It neither classifies arbitrary polyphony nor automatically segments the
native FM mix; heavy modulation can be rejected. No microphones, network
transport, or live audio-thread processing are involved.

Run:
`cargo run --locked -p noema-core --example wave_listen -- 44100 n1.pcm n2.pcm n3.pcm`.
Files are single-note windows of mono s16le samples at the supplied rate. A
rejected pattern yields a null cue; spectral concentration is not probability.

## Counterpoint Lab · paired controls

`cargo run --locked -p noema-core --example signal_lab` produces reproducible
JSON without a display or audio device. Optional path argument: JSON object
with `seed`, `pairs` (1–128) and `rounds` (1–24). The silent, live-signal, and
signal-plus-memory arms run the same seeded dyads and opportunities. The
delayed proxy removes the transient cue rather than extrapolating from it.

Default fixture, 288 trials per arm: **75** immediate intent matches if silent,
**109** with signals, **131** with signals plus memory. At the delayed decision
the counts were **80, 80, 114**. The same memory also increased false
rendezvous (**107** vs **70** for signals alone, immediate; **105** vs **76**,
delayed). Outcomes measure intent on programmed targets, not successful
navigation, learned semantics, or spontaneous dialects. Repeated trials of a
dyad are dependent; these counts are descriptive, not a significance test.

All three increments are desktop or headless Rust, with no DNA or profile
schema changes and no new browser permissions. Runtime neural and musical
traces are not saved by this checkpoint. Upcoming questions: can separate
acquired associations be archived safely; can reliability-weighted learning
reduce false rendezvous; and can net benefit survive a position-based group
study?

Background references: [Ijspeert's survey on rhythmic motor control](https://doi.org/10.1016/j.neunet.2008.03.014)
and the [ggwave design notes](https://github.com/ggerganov/ggwave).
NOEMA uses its own circuit and relative-pitch language, not a port of those
systems. Artistic inspiration remains **Crawlers by Slava Rybin**.
