# AETHERIUM // RIVERGLASS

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
force. The shapes fade with a four-minute simulated light cycle. The
Cathedral's light is currently environmental animation, not an acoustic
measurement. No damage or inaccessible crossings are imposed.

Seed, atmospheric clock and the five surveyed-region flags live in a small,
versioned `aetherium-v1.json` file. The flags represent companion presence,
not camera travel. Existing state is staged atomically and unreadable or
unsupported data is not overwritten. F3 includes the last saved world state
if present. Companion DNA, the 1,111 founders, Wikipedia provenance, and the
browser extension are independent of this file.

`noema --capture-aetherium NEW_DIR` captures six views using the actual
desktop renderer, with three staged companions in each. It never overwrites
a previous capture. These are camera fixtures, not proof of long-term
free-roaming behavior. CI uses software OpenGL; physical GPU timings are
not claimed. Terrain uses one shader pass and a bounded grid of rooted
features; the coarse view draws a subset of the same placements.

**Next:** make the Cathedral’s acoustic response measurable. Resource history, breeding shelters, atmospheric
particles, territory and construction are not yet simulated.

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
