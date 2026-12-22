# Frontier world-plan preview

```sh
cargo run --locked --release -- --preview-frontier-v1 20261222 ./preview-20261222
```

Frontier v1 is an opt-in, headless survey for future NOEMA worlds, not a
playable Aetherium replacement. It does not open, change, or migrate existing
worlds, creature records, preferences, or Moonlit Garden data.

Supply a decimal unsigned 64-bit seed and an output directory that does not
exist. The command writes a top-down SVG, district and border TSVs, and finally
a manifest identifying the profile and engine commit.

Pinned EIDOLITH v0.3.0 Cosmogenesis plans and integer two-dimensional fields
drive the terrain, bedrock, and climate. Water flows to strictly lower ranks;
it accumulates at coastal outlets or closed basins. Zones reflect relief,
heat, moisture, bedrock, and runoff. The 64 × 48 survey is a planning artifact;
district adjacency does not certify playable traversal. This profile has no
live-world authority, save format, creature AI, or streaming.
