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

For the isolated native survey expedition:
```sh
cargo run --locked --release -- --explore-frontier-v1 20261222 ./expedition-20261222
```
Guide the synthetic scout with left click; WASD pans, wheel zooms, F follows,
and Escape exits. The same map cells shade movement and carry flow into the
NOEMA scout's kinematics. District discoveries last for the session only.
No Aetherium save, network provider, or Moonlit Garden is opened.

The new output directory receives the same planner files as the headless
preview. Use a new directory each run. The expedition does not persist the
scout, its position, or district discoveries. The floating scout can cross
water; the current moves it and deep water or canopy cover slows propulsion
rather than acting as a solid wall. This experimental route is silent.

For native automated qualification (requires a graphics context):
```sh
noema --verify-frontier-v1 ./synthetic-frontier-evidence
```
The fixed seed-41 route writes `frontier.png` from the real framebuffer and
`frontier.json` with actual displacement, generated flow exposure and the
number of distinct districts crossed. This fixture does not involve edits,
migration, or reopen.

### Three adjacent worlds (experimental)

```sh
noema --network-frontier-v1 20261222 ./network-surveys
```

A new directory receives the three deterministic map exports and a network
manifest. Guide the floating scout to a violet ring, then press **E** to cross.
The bridge is deliberate and reciprocal: Origin ↔ Far Reach ↔ Outer Reach.
Arrival is at the matching ring. The same original seed always selects the
same three worlds. Each world's district tally is retained separately during
the session, including when you leave and return, and none of these transient
observations change the exported surveys or your saves. The synthetic scout
uses the same seeded specimen form at each arrival; its transient body pose
and movement are reset. Only one live world and map texture are held at once.

Network worlds keep the same movement lattice and add a palette and animated
detail derived from visible geography. Press **M** in a regular expedition to
try optional local habitat sound; it starts disabled and neither synthetic
qualification route opens an audio device.
```sh
noema --verify-frontier-network-v1 ./synthetic-network-evidence
```
The seed-41 native fixture approaches the first gate, crosses using the same
transition as gameplay, and returns from Far Reach. It checks separate
district tallies and exact Origin topology, waits for the returning detailed
atlas, and emits `frontier-network.png` and `frontier-network.json`.
