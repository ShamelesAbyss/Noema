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

**Next:** give Mnemonic Forest real, provenance-preserving knowledge sites;
then deepen the river, shade and shelter feedback and the Cathedral’s
acoustic response. Resource history, breeding shelters, atmospheric
particles, territory and construction are not yet simulated.
