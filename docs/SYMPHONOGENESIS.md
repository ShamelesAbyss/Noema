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

## Selective Chorus · observation before trust

Hearing a familiar voice is not evidence that staying with it is useful.
Each receiver now estimates the reliability of **invite** and **settle**
separately for up to eight nearby voices over a session. For two seconds
after valid decoding, an observer tracks that speaker's displacement from
the initial observed position. Invite predicts the singer remains within
95 world units; settle predicts the smaller 38-unit excursion. These are
operational movement proxies, not intentions or a promise of collaboration.

A bounded, recency-weighted Beta-style estimate starts at 0.5, updates only
from completed observations, and can recover from historical failures when
a speaker changes its behavior. Missing or grossly invalid observations
are discarded. No result uses the listener's own compliance as the target.
Repeated copies of the same pending claim cannot count twice. New evidence
tempers only decision weight and peer selection: a familiar creature's
pitch, recognition and musical timing retain the existing behavior. There
is no inheritance or disk persistence of these observations.

**V** shows the last voice's separate estimates and sample counts. **K**
opens a frozen-pose scope with a running 30 Hz chamber circuit. Play a
contact with **Enter** or **Shift-click** to supply a real chamber impulse.
Mint arrows show the latest potential gradients on anatomical links.
The existing manual trace traversal remains a separate topology animation,
not a record of the physical current. A frozen body does not move,
socialize, or perform network actions while the scope is open.

### Spatial Counterpoint · realized coordination

`cargo run --locked -p noema-core --example group_lab` (optional bounded JSON
config: seed, repeats, epochs) compares four arms in paired scripted
five-second epochs: silence, signals alone, auditory memory, and memory
filtered by evidence. Production propulsion advances actual listener
positions with local avoidance; arrival means 15 consecutive in-zone steps.
The two stations alternate whether they can host rendezvous. In this assay
an agent learns the inviting station's availability only after inspecting it
physically. This is the same trust model as the Sanctuary, **not** the same
observation target (fixed-site outcome versus moving-speaker excursion).

In the default 48 paired epochs, four listeners recorded **47/51/75/70**
valid arrivals and **51/50/77/68** false arrivals in arm order. Ten listeners
recorded **136/149/186/181** valid arrivals and **134/135/176/164** false
arrivals. Evidence cut false arrivals against unfiltered memory by 9 and 12
respectively, at the cost of five true arrivals in each density and slightly
longer paths. It did not restore the lower false-arrival counts of plain
signals. These are descriptive counts from a scripted task, not a generalized
improvement claim or evidence for a population-wide dialect.

## Palimpsest · keep an experience without changing the genome

The last 24 locally observed calls and completed movement checks can now be
exported to a separate, versioned archive (**Shift+F5**). The full genome
and seed bind the archive to the intended kind of specimen. Each export
gets a new file in the local `experience/` folder. An old or damaged copy
is not replaced. **Shift+I** previews the newest numbered archive for the
active genome; **Shift+Enter** auditions its last motif through the active
creature's synth at the original pitches and spacing. Standard DNA import
and export keys are unchanged.

The archive contains no profile name, learned words, account identifiers,
microphone audio, or URLs. Voice indices belong to the recording session;
even a byte-identical clone cannot identify the original singer. This is
inspectable observation history, not a way to restore live trust, nervous
state, or a whole Sanctuary. Audition never sends a social call or applies
learned data. Descendants start with a fresh journal. The preview includes an
actual capture that exports, opens and synthesizes a previously decoded motif.

## Rhythm Weave · one meaning, different timing

An inherited pacing preference uses existing chamber and appendage gene
values. Three audible launch shapes (quick-start, even, late-start) are
represented by **two actual note intervals**, not a rhythm label. The
receiver classifies the normalized timing imbalance and ignores weak or
ambiguous patterns. Timing shapes can change with repeated exposure, using
bounded session-only adaptation. Live FM note delays, chamber flashes
and archive replay use the same computed offsets. Changing timing does
not change the pitch ratios, overall phrase length, or the decoded cue.
A voiced cadence is not inherited by a child: only its genomic bias is.

The included controlled audition runs 32 matched genomes under early-vs-late
exposure and an unexposed control. The paired recording uses the same
pitches and timbre for both voices, letting the offset of the middle note
carry the timing contrast. This is learned timing under imposed exposure,
not invented semantics, a spontaneous dialect, or a waveform onset detector.
The existing segmented pitch decoder remains separate. Palimpsest v1
archives lacking the optional timing adjustment still play evenly.

## Multiverse · controlled studies in parallel

The native portable preview includes a program named `noema-lab`
(`noema-lab.exe` on Windows). It runs many independent spatial studies without
a window, audio device, Sanctuary files, or web access. It writes a stable JSON
report to standard output; use `--timing` to send execution time separately
to standard error. Example configuration:
`{"initial_seed":1907,"scenarios":12,"workers":4,"repeats":6,"epochs":12}`.

The input is capped at 4 KiB, 128 scenarios, eight workers and 2,048 total
scenario × repeat × epoch combinations. Seeds, scenario ordering and
summed metrics do not depend on thread count. The packaged executable is
tested by comparing its one-worker and four-worker reports byte for byte.

On one cloud host (nine logical CPUs visible, 12 copied-study runs), the
1/2/4/8-worker medians were 0.552/0.369/0.187/0.146 seconds for the example
above, holding the report bytes fixed. This is a small same-host benchmark,
not a claim about the owner's hardware or portability of floating-point
results across architectures.

### Pulse Observatory · estimate starts, not just frequencies

`noema-lab --listen RATE CLIP.pcm` accepts at most two seconds of s16le mono
samples (8–96 kHz). It finds three separated active bursts using a short
energy gate, measures their onset gaps, and runs the existing frequency
decoder on the detected windows. JSON reports estimated onsets, cue,
spectral concentration, and cadence if the independent timing classifier
accepts it. Silence and ambiguous cases yield a null cue instead of a guess.

In the seeded research fixture the worst onset error over 216 measured
onsets was 2 ms. Tested extra and merged pulses were declined. An important
negative result: three controlled excerpts from the app's native FM
recording were all rejected. Its measured active spans were about 26–42 ms
and the current method needs roughly 44 ms and clear gaps. This is an
isolated research listener, neither a general FM demixer nor a microphone
feature. The companion's efficient internal signal representation still
drives live communication.

## Wayfinder · a place can carry a meaning

An audible Invite does not carry a word identifier or URL. If a receiver
actually watches that source hold its position long enough, its neural
controller can spend a short-lived lead while choosing to explore. It
resolves the observed point against nearby words in the already-open habitat.
There is no hidden payload, explicit factual claim or automatic article
navigation. A changed page layout, an expired lead, a distant source,
unavailable local words, and explicit user steering all prevent the shortcut.
The renderer marks the chosen waypoint rather than inventing a trace.

This prototype does not claim the source intended a specific word, or that
a group shares semantic knowledge. It joins an audible social cue, observed
movement evidence and visible information without altering the retrieved
article or sending any new network request. The staged screenshot uses a
clearly labeled synthetic habitat and exercises the actual native selection
and rendering paths.

## Pulse Borrowing · a call can change the next stride

A listener can now borrow a small amount of the timing it hears. The
auditory path reads the same two actual note gaps as the musical renderer,
compares twice the phrase duration against the natural speed-dependent
stride period, and applies a bounded adjustment to the existing gait
oscillator. Heard signal strength, evidence and inherited appendage speed
set the sensitivity. The effect has a brief hold, fades, and is discarded
under manual guidance. Weak or ambiguous timing is ignored. The meter in
the Inspector separates the overall gait multiplier from the small
auditory contribution.

Matched 60 Hz trajectories replay the same ant, centipede and dragonfly
under silence, a short phrase and a long phrase, with fixed velocity and
pose clock. Both ground bodies change their actual contact frames. The
dragonfly never generates planted contacts. Joint-length error and emitted
contact samples are recorded in the attached JSON. These are rate
changes, not synchronized phases, faster real-world movement, or a
physical-device performance claim.

### Field Ledger · portable copies of lab studies

Run `noema-lab config.json --archive experiment.noema-study` to keep the
canonical study design and exact JSON report in one bounded archive. This
is off unless an explicit path is supplied. `--inspect-study PATH` prints
the verified report without rerunning the simulation; `--inspect-design
PATH` prints its seed and experiment parameters. Worker count is not part
of the design, so changing it does not change report or archive bytes.

Staged publication refuses to replace existing files, even with simultaneous
writers. The supported destination must permit same-directory hard links
(e.g. ordinary NTFS or Linux-native local storage); otherwise the export
fails without publishing a partial destination. Frame lengths, a SHA-256
digest and design consistency are verified at inspect time. The digest is
an integrity check, not a signature. Archives contain scripted simulation
data, not your Sanctuary, browser, or personal files.

## Aural Field · the ear has a shape

Live signal delivery now samples the listener's solved antenna axes and
tip positions at the source bearing. Basic range rejection still happens
before directional sensitivity. In-range reception varies with orientation
and proximity; the strongest tip supplies the visible excitation, strength
of the auditory input and the parent chamber receiving the impulse. Moth
head branches count as antennae; bodies without physical antennae keep
ordinary head reception. The underlying pitch meaning is not changed. The
Inspector names the receiving chain and the measured gain.

The native capture probes 32 equal-distance sources around the same
moth and plots the actual response. A separate rotation test changes only
tip geometry and reverses which source is stronger. This is a simulated
directional sensor term, not microphone processing, real acoustic
propagation or an inferred precise bearing for unobserved sources.

### Mixer timing correction

The original generic voice delay ceiling, 300 ms, truncated the last
note of the slowest calls and collapsed parts of some delayed answers
onto the same frame. The mixer now allows up to 1,000 ms of delay, which
covers a complete 368 ms + 225 ms + 368 ms exchange. Audio and simulation
share one reply-start calculation. The mixer still has 48 voices and a
bounded command queue. A sample-level regression renders all six notes
and verifies the slow answer's individually scheduled onsets (first reply
593 ms, final reply 961 ms) on the native source.

### Kernel Observatory · measure the loop before tuning

`noema-lab --bench-body [configuration.json]` separates the solved rig,
the standalone nerve/motor update, and the coupled contact-to-nerve-to-motion
kernel. Matched seeded fixtures at populations 1, 8 and 32 use 90 warmup
steps and 300 timed steps over nine trials by default. Fixed workload caps,
topology and footfall witnesses, and repeat checks prevent a timing score
from silently omitting the work. The packaged binary writes a real report
on both hosted operating systems. The verifier checks invariants, not
a speed threshold tied to particular hardware.

One optimized Linux cloud baseline at 32 creatures: solved rig 45.4 µs
median, isolated nerve+motor 0.61 µs, coupled body 46.7 µs per whole-world
step (coupled p95 74.8 µs). With nine trials a nearest-rank p95 is the maximum;
this is a small shared-host kernel baseline, not whole-app frame time,
GPU performance, or a result from the owner's desktop.

### Carrier assay · match the actual FM recording

`noema-lab --match-fm RATE CLIP.pcm ONSET1 ONSET2 ONSET3` reads a bounded
mono s16le excerpt and three onset *sample indices* supplied independently.
It scores transposed pitch-interval candidates across short marked windows.
This technique is distinct from the automatic isolated-pulse onset gate.

With verified scheduler marks supplied, the corrected native recording
decoded **all three outgoing calls and all three replies** in a controlled
six-phrase excerpt. Moving the middle mark 45 ms later rejected every one
of those six trials. The decoder received samples and times only, not
speaker IDs or expected cue labels. The package contains the measurements.
Separate deterministic controls reject tested competing voices, silence and
unknown intervals. This is a known-onset research assay: it does not
automatically separate arbitrary timbres or polyphonic mixes.

## Countervoice · protect musical turns under load

A three- or six-note turn is reserved as a unit in the 48-voice mixer.
No more than 18 active slots can be protected, leaving capacity for
contacts and incidental voices. Once admitted, a late answer can't be
overwritten by a burst of touch or footfall events. If there isn't room
for the whole turn, the mixer skips it rather than playing only half a
message. This is audible scheduling, not guaranteed delivery of every
simulated encounter; the in-world receiver still works when sound is muted.

The included pressure audit sends over 500 transient starts into the
actual renderer synth and verifies six individually measured onsets
through 961 ms. A separate regression verifies the complete-turn
rejection rule and the independent one-slot mute/update lane. No synth
polyphony, queue, or audio gain limits increased.

### Negative Space · one conversation per nearby zone

The Sanctuary now lends an encounter a short local quiet interval. A
neighboring pair waits instead of talking over it, while up to three
distant zones may still sound at once. Contacts and ordinary habitat music
continue. A waiting pair does not spend its encounter cooldown until it
gets a turn; the floor has a fixed three-slot budget and never queues up
past calls. This deliberately conservative geometry is not an optimal or
fair global scheduler.

The native proof places eight specimens in matched pairs: three disjoint
pairs play first, while the near fourth pair waits until the first floor
expires. The WAV is the real peer mixer output. Timeout and range tests
keep the rule from permanently blocking either case; the 1.02 s hold is
slightly longer than the longest scheduled two-party exchange.

### Sound Scope · seeing the silence

Press **Shift+V** in Sanctuary to show the exact active turn reservations.
Each ring is centered on a reserved encounter midpoint; its bright arc
shrinks with the remaining hold. The ring is an admission boundary for
other encounter midpoints, not a model of hearing range, actual output
volume, or whether a device played any samples. This desktop-only overlay
does not change decisions, mixing, saves, or the browser habitat.

The native staged capture shows three simultaneous reservations and the
nearby deferred pair. The matching JSON carries the actual reservation
centers and remaining milliseconds for each recorded instant.

### Last Note · receipt takes place in the moving body

A delayed reply is still played on its scheduled beat, but the original
caller now resolves the replying specimen again at the final note. The
listener measures from its actual current head to the source's current
head and samples its current antenna pose. A source that has left the
Sanctuary or moved out of reception distance can leave sound in the
mixer without leaving a false memory or sensory impulse in the other
organism. This is spatially updated internal signal delivery, not
microphone listening or acoustic propagation simulation.

### Accord · when familiarity runs both ways

Three recently heard calls in each direction can now produce a temporary
reciprocal approach, but only when both specimens are already socializing,
are within the approach band, and favor each other. The nudge is small and
equal and opposite; it never overrides manual steering or pulls organisms
into the personal-space region. A closer unfamiliar creature does not
inherit a familiar voice's relationship, even with identical DNA.

Sound Scope shows the actual movement influence as a violet dotted link.
This is learned session-local familiarity, not a claim of emotion,
heritable memories, long-term pair bonding, or causal trust in a signal.
The regression exercises asymmetric exposure, matched exposure, a third
identical genome, manual guidance, and expiry through the actual movement
entry point.

### Signet · one genome, distinct individuals

Active desktop Sanctuary records now carry an opaque individual identity
separate from the genome seed and the live audio routing handle.
Identical-genome specimens receive different IDs; a true Sanctuary
restore keeps each ID, even after the records are reordered. The
inspector displays a short label, not a unique lookup key.

Legacy saves gain IDs in memory and keep their exact original bytes
until the next successful save and backup. Duplicate or invalid IDs
block automatic replacement rather than silently merging individuals.
Portable DNA, browser genomes, and the 1,111 founding genomes are
unchanged. Summoning a bare DNA bundle creates a new instance. Signet
does not yet persist relationships or learned neural state.

### Refrain · a reply survives the restart

An accepted final reply is now evidence about one specific partner.
Merely making sound, being nearby, or offering an unanswered invitation
does not earn it. Refrain stores at most eight partners per specimen
and eight remembered replies per partner, with a 600-second simulated
age horizon. Three completed replies in each direction can sustain a
small reciprocal Accord movement bias after restart, only while both
specimens independently choose to socialize. Missing answers, expired
answers, manual guidance, and lookalike genomes cannot activate it.

Refrain keeps separate directed records, not a universal friendship
score. It never restores audio handles, pending replies, current neural
state, claim trust, or web targets. This desktop record lives beside
the local individual identity, not in DNA, browser exports, or offspring.
No offline wall time is counted. The staged native witness verifies
unilateral, reciprocal, save-and-restore, expiry, and same-DNA controls.

### Glass Ear: marked acoustic resemblance, not proof of identity

`noema --audit-voiceprint NEW_PATH.json` runs an offline study and refuses to
overwrite existing output. The native event mixer renders enrollment and
held-out phrases. A small bank of templates at independently supplied pitches
and onsets estimates FM family and brightness from normalized 44.1 kHz PCM.
The comparison requires all three notes, an adequate fit, a minimum separation
between timbre families, and a unique nearby enrollment. No sender ID, seed,
position, gain, pan, or cue label is available to the recognition decision.

The controlled test changes pitch, timing, and panning relative to enrollment.
It includes unlisted brightness values, silence, an overlapping call, and
acoustically identical specimens. Two enrolled twins make the system abstain;
an **unlisted** acoustic twin can still be mistaken for the single enrolled twin.
That control is why this score must not replace provenance, trigger trust, or be
written into Refrain. Real worlds may have more collisions or mixtures. The
experiment does not estimate unknown pitch/onset marks, listen to a microphone,
or alter live Sanctuary behavior.

### Harbor: an invitation that leaves space

Accord still requires mutual encounter evidence, proximity, and two creatures
that are already socializing rather than following a user waypoint. Equal
evidence now breaks ties by persistent specimen identity rather than temporary
audio handles. Matching does not infer identity from Glass Ear or from DNA.

The pull uses the current relative velocity along the line between the solved
heads. It adds equal and opposite nudges, tapering near 128 world units; at
158 units, for example, its budget is 24 world units/second of relative closing
speed. It adds nothing if existing motion is already at or above that budget.
It never brakes existing motion, steers sideways, or guarantees collision
avoidance; terrain, movement, and the existing personal-space system can
independently change the next step.

`noema --capture-harbor NEW_DIR` uses an isolated synthetic save. Its test
reverses collection order, reloads with fresh audio handles, and verifies the
same partner is selected among identical-genome candidates with equal evidence.
It also measures the same force law at the closing-speed boundary without
claiming a full-trajectory benchmark.

### Breathing Room: familiar pairs leave space for a third creature

Before applying a Harbor nudge, Accord checks the nearest other solved head
against the **finite line segment** joining the two partners. The voluntary
pull fades smoothly as clearance drops below 96 world units and is suspended
at 24 or less. The line in Sound Scope dims with the same clearance factor.
This check changes only Accord's voluntary approach impulse. It neither
pushes the other creature nor reads its DNA, acoustic print, or social intent.
It does not forget either partner's history or avoid collisions for limbs,
terrain, or existing momentum. It does not compute a new route.

`noema --capture-breathing-room NEW_DIR` exercises the actual approach system
with the same pair and same-genome bystander, at four staged positions.
The report checks full pull, half pull, no pull, and restored full pull, with
the bystander's own motion untouched throughout. This is a controlled
counterfactual, not a measure of emergent group behavior.

### Witness: remember what a call actually predicted

A desktop specimen can retain the last eight completed trials per claim,
for up to eight observed callers. Invite and Settle are evaluated separately
against the caller's measured excursion, not whether the listener complies.
A missing or teleported caller cancels the trial; it is not a negative vote.
Only a currently resolved in-world speaker can use durable evidence in a new
call. Evidence tapers toward neutral and expires after 600 simulated seconds.
It does not establish affinity, identify an acoustic twin, or persist a
heard cue or waypoint. It is in the Sanctuary save, not in portable DNA.

`noema --capture-witness NEW_DIR` reopens an isolated save with new session
handles. The trusted-identity lookup reproduces opposite estimates for Invite
and Settle. An interrupted trial, an identical-DNA stranger, a portable copy,
and expired observations are controls. These estimates describe the specific
excursion criterion, not honesty or general intelligence.

### Marginalia: route preferences learned by inspection

While exploring a text habitat, a creature can learn which side of its current
position offers nearby novel words. A survey earns one observation only when
the creature reaches the selected token. It distinguishes a still-visible word
not among the creature's harvested favorites from a familiar or no-longer-visible
token. An inspection neither harvests nor rewrites the word. The recent visited
ring and lane values are bounded. The learned preference is local to the page
and session, samples unbiased routes periodically, and does not override manual
guidance or a verified Wayfinder lead. It is not stored or inherited.

`noema --capture-marginalia NEW_DIR` stages arrivals with synthetic words and
compares held-out route choices with and without the learned bias. Reversing
which lane offers novelty reverses its choice; a page change clears the effect.
This is a controlled choice test, not a population or free-roaming efficiency claim.

### Counterpoint: neighboring explorers divide a shared survey

During autonomous Explore on the visible text page, nearby creatures signal
which word site they intend to inspect. This is an internal route reservation,
not an acoustic message. A bounded snapshot (up to eight creatures) keeps
decisions independent of collection update order. New reservations avoid
locally occupied sites; if two creatures choose the same site in one frame,
the lower stable individual ID keeps it and the other can pick a different
site without rerunning its neural controller. The range is 260 world units.
A survey releases its reservation on arrival, after eight simulated seconds,
when the site becomes unavailable, on a page change, or when manual guidance
or another intent overrides it. No shared word history, learning, DNA or
save data is written. The policy is local, not collision avoidance, and
does not promise equal access under sustained contention.

`noema --capture-counterpoint NEW_DIR` compares identical paired routes with
and without reservations. The no-sharing control inspects one distinct site;
the sharing trial inspects two, even after reversing update order. Distant
creatures match the no-sharing control. The fixture exercises real waypoint
selection and arrival accounting but stages travel; it is not a claim about
free-roaming efficiency or emergent communication.

### Cantus: link the birth cadence without copying a memory

In the desktop Sanctuary, select a parent with **F4**, focus a mate,
then use **Ctrl+X** to link two existing cadence traits. Standard **X**
crossbreeding is unchanged. This option takes the front chamber flexibility
and the first appendage speed together from one seeded parent instead of
recombining them separately. Those physical traits already determine the
unexposed short/long spacing of a creature's three-note calls. The pitch-based
meaning is unchanged. Both parents and the resulting child must have the
same detected body family, topology-compatible parents, and matching first
appendage roles. Unsupported crosses leave both parents and the collection
untouched and can still use ordinary crossbreeding.

The offspring has its own identity, profile, and empty acquired experience.
Only two already-defined DNA bytes differ from an otherwise identical
standard cross; neither the parent's learned rhythm nor its familiarity,
trust, history, or discoveries are copied. Incoming calls can still change
the offspring's preference through its own experience. There is no browser
control for linked crossing, but the resulting DNA is still portable v2.

`noema --capture-cantus NEW_DIR` uses matched seeds and parents with opposite
learned and inherited cadence. It measures the actual outgoing note spacing,
checks that the meaning survives, verifies new identities and empty experience,
round-trips the descendants, and checks that normal crossbreeding remains
available for incompatible families. This is a linked inheritance experiment,
not evidence that real populations have developed an inherited language.

### VINCULUM review checkpoint

This preview collects Signet, Refrain, Glass Ear, Harbor, Breathing Room,
Witness, Marginalia, Counterpoint, and Cantus on the development branch.
It does not replace the public stable release.

For a hands-on check, back up the Sanctuary with **F3**, then watch two
creatures exploring a text page. In the Sanctuary, select two creatures of
the same body family with **F4** and focus, then compare **X** with
**Ctrl+X**. In Sound Scope, listen for the shift in the middle note's timing;
not every cross produces a contrast. In Circuit Scope, view the live
chamber activity rather than inferring a thought from the decorative glow.
Temporary studies can run in new output directories without replacing a save.
The packaged JSON records the exact controlled runs; the software-rendered
smoke tests do not measure physical GPU performance or audio hardware.
