# AETHERIUM // The Living World

The first AETHERIUM checkpoint opens a connected, opt-in world on native
desktop. Press **Shift+F10** to enter, **End** to open its clickable atlas,
**F** to follow the focused creature, and **F10** to return to the existing
Sanctuary. Ctrl+wheel zooms; drag with the middle or right mouse button to
pan. The old text and Pelagic modes are unchanged. **H** turns off the HUD.

A deterministic seed places the five neighboring regions. The river bends
through the middle of the map; terrain colors fade between regions instead
of switching at an edge. Fractal vegetation, crystal shelters, crimson
fissures, and the Cathedral's rings share one coordinate system. The same
world-space river centerline and width inform the renderer and a bounded
physical drift along the river tangent. Dry ground contributes no river
force. The shapes fade with a four-minute simulated light cycle. The Cathedral’s ambient light is decorative; the optional chime
draws separate traces for actual scheduled echoes. No damage or inaccessible crossings are imposed.

Seed, atmospheric clock and the five surveyed-region flags live in a small,
versioned `aetherium-v1.json` file. The flags represent companion presence,
not camera travel. Existing state is staged atomically and unreadable or
unsupported data is not overwritten. F3 includes the last saved world state
if present. Companion DNA, the 1,111 founders, Wikipedia provenance, and the
browser extension are independent of this file.

`noema --capture-aetherium NEW_DIR` captures ten views using the actual
desktop renderer, with three staged companions in each. It never overwrites
a previous capture. These are camera fixtures, not proof of long-term
free-roaming behavior. CI uses software OpenGL; physical GPU timings are
not claimed. Terrain uses one shader pass and a bounded grid of rooted
features; the coarse view draws a subset of the same placements.

Resource history, breeding shelters, territory and construction are not simulated in this release.

## Glass Index: Mnemonic Forest waystones

**Page Down** pans to the next waystone from anywhere in AETHERIUM.
Click its base or press **Enter** to guide the focused companion. A cached
waystone becomes surveyed only after a companion stays within its local
field (58 world units for 0.65 seconds). Camera travel alone does not count.
Once surveyed, **Enter** returns to Sanctuary and reads the existing cached
Wikipedia extract offline, with its original attribution. **Escape** clears
selection. Right/middle drag and Ctrl+wheel still pan and zoom. Visiting a
waystone never fetches an article or subscribes to anything.

Waystone positions combine the world seed and a stable provider/title key
(normalizing spaces/underscores). Cached articles whose identity could have
been clipped by the old title limit are omitted. If no usable cache exists,
uninscribed waystones remain explorable; they are not represented as article
discoveries. Showing a cached title is not an assertion that a live article
still has the same text. Survey history holds at most 24 IDs without copying
article text into the world file. Older v1 saves load with empty survey
history and remain independent of DNA and the Wikipedia cache.

The capture command now adds a seventh native view, **Glass Index**, using
explicitly illustrative waystones. It never reads a personal article cache.

## Understory: Genesis Groves and measured terrain

Six seeded canopies surround a larger central shelter, with open paths between them. Their folded crystal
sails and open paths use the same tilted ellipses as the ground simulation.
Cover falls smoothly to zero at each rim. With fields on, shade reduces the
companion's voluntary travel speed by up to 26% locally, without blocking
routes, changing DNA, or imposing damage. Harmonic River ribbons point
along the actual sampled flow, and the simulated tide wraps seamlessly at
the world-clock boundary. Ribbons illustrate local direction and relative
strength, not trajectories of persistent water particles.

**Y** toggles river drift and canopy drag together while in AETHERIUM.
The independent world file remembers this setting; the old Sanctuary is
unchanged. The HUD meters shade and flow where the focused companion's
head actually is, not where the camera is pointed. With fields off, the
terrain remains visible and the ordinary soft map-edge return still applies.

The eighth native capture, **Understory**, frames a canopy and three
specimens. Its report includes a matched one-second anatomical rig trial
at the Grove, open ground, and river (same motor input with the field on
and off). This measures travel, not preference or ecological adaptation.
No reproduction, territory, or energy model is implied.

## Vesper Echo: Resonance Cathedral

Fly to the Cathedral from the atlas. **T** strikes its chime; **Shift+T**
plays the same source without Cathedral reflections. The camera acts as
the listening point. The chime uses the focused companion's synthetic
timbre, but is not a creature call and does not enter its communication
protocol. The existing mixer and ordinary ambience are the same on both
settings. Presses are limited to one strike at a time; mute remains in force.

Up to three quieter stereo taps are derived from paths via the nine visible
crystal pylons. The excess path over the direct route determines delay in
simulation units, not physical meters. Long paths lose gain, left and right
returns follow each pylon's position, and nearly coincident taps are
deduplicated. Outside the Cathedral's local radius the chime will not fire.
The moving, labeled traces show exactly which paths were selected, even
if audio is muted or unavailable. The slow architectural rings remain art,
not waveform measurements.

The ninth native capture, **Vesper Echo**, shows a strike trace. The preview
also includes **cathedral-dry.wav** and **cathedral-wet.wav**, generated by
the production synthesizer with the same start sample and source. CI checks
when the actual PCM starts to differ and bounds the peak. This verifies
software audio, not physical playback or room acoustics.

## Atlas of Stays

Open the atlas with **End**. Diamonds are places a companion's head has
occupied for at least 1.75 simulated seconds without leaving its region.
Dots show the companions' current positions. Camera travel never records a
stay. A brief boundary crossing neither counts nor rearms a return to the
same region. Newly observed companions begin with no recorded location.

The most recent 24 observations survive a restart. Their positions are
rounded to 16 world units, and their timestamps are the AETHERIUM day and
simulated second, not real time. No creature identity, coordinates outside
this world, or complete paths are saved. Old region survey flags still load,
but they are not converted into invented history. The atlas fixture in the
preview uses staged positions with the real recorder.

A verified previous AETHERIUM checkpoint is retained as
`aetherium-v1.previous.json`. If the primary is missing or unreadable, the
previous checkpoint opens read-only and neither file is overwritten. To
restore it permanently, quit NOEMA, preserve the broken file under a new
name if present, and copy the previous checkpoint to `aetherium-v1.json`.
This never modifies the original Sanctuary or companion saves.

Desktop autosaves run one background batch at a time; a busy batch never
queues another snapshot. Explicit saves and Sanctuary archives wait for an
older batch to finish, and normal window close drains work already in flight.
This does not guarantee a save after forced termination or suddenly lost power.
These are independent durable files, not a transaction across the world,
companion collection, and preferences.

## World qualification and performance

On an extracted native package, run `noema --benchmark-aetherium NEW.json`
(or `noema.exe --benchmark-aetherium NEW.json` on Windows) from an interactive
graphical session. It refuses to overwrite an existing output. Report OS,
GPU/driver, viewport, and build when comparing results.

The assay uses the production world renderer with fixed Forest, River, and
Cathedral camera tracks and the same seeded genomes at three and eight
staged companions. It repeats Low and High in ABBA order, excludes 12
warmup frames per repeat, and reports median and nearest-rank p95 over 80
samples per case. The world clock advances by 1/60 simulated second per
frame, independent of output rate. CPU draw timings end before the frame
yield; wall times additionally include graphics execution, presentation and
scheduling. Requested vsync off is not proof that the driver honored it.
It does not measure locomotion, audio, atlas rendering, or full live gameplay.

A manual hardware pass should enter the world through **Shift+F10**, visit all
five regions via **End**, test wheel zoom and follow, toggle **Y**, compare the
two Cathedral chimes with headphones, and relaunch from a copy of a data
directory to verify atlas history, then return to Sanctuary with **F10**.
Use the assay separately if reporting metrics; do not infer hardware results
from the Linux or Windows software-rendered workflow.
