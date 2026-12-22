# Frontier Ecology Observer

In an isolated Frontier window (`--explore-frontier-v1` or `--network-frontier-v1`), press **L** to reveal a small group of resident creatures around the surveyed district cell. Press **I** to cycle the highlighted resident. The panel shows locomotion, generation, parent numbers, and environmental preferences. The preference bars are percentages of the model's range, not measured animal behavior.

The observer uses the actual generated district, habitat, shade, and water flow. Nearby residents are marked at positions within the sampled cell and use small canopy or shoreline art according to terrain. Local digital families advance in half-second steps only during observation. The colony uses the existing NOEMA Genome and crossbreed code; graphics are positional indicators, not individually navigated actors.

The observer is off by default. Pressing L again hides it and stops advancing local observation. A session holds at most nine plots across the existing worlds and eight residents per plot. A plot dropped from the FIFO cache can be regenerated from the same seed, but its previous observations are gone. No normal saves, collection, Garden, extension, or web service are opened by this feature.

## Synthetic desktop check

```text
noema --verify-frontier-life-v1 <new-evidence-directory>
```

The fixed seed fixture observes the generated spawn cell, advances actual family state, selects a descendant through the observer's inspection path, checks anchors against the unchanged terrain, checks resident-mark pixels in the captured frame, and emits `frontier-life.png` and `frontier-life.json`. Fixture audio is disabled. This does not replace cross-world travel or performance qualification.
