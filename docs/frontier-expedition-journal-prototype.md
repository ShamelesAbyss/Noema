# Frontier expedition journal prototype

An isolated experimental desktop mode based on NOEMA v0.23.0
(`e59385f9230af89f57625d8bdbfc5cee3a1a7397`). It does not change existing
Frontier commands, migration, normal-profile I/O, or network behavior.
Reserve a dedicated directory inside a trusted location outside normal NOEMA data.

```text
noema --create-frontier-journal-v1 41 PATH_TO_NEW_DIRECTORY
noema --open-frontier-journal-v1 41 PATH_TO_EXISTING_DIRECTORY
```

Create writes one initial empty snapshot; **F5** is the only subsequent saving
action. Esc and shutdown never autosave. A failed write latches read-only play for
the rest of the session. Reopening restores your settled world and the three
district ledgers, not the previous scout position, ecology, or creature state.
Night/weather/creature runtime is still the same synthetic network experience.

- One version-1 file is exactly 1,184 bytes, little-endian: magic (8), full
  unsigned seed (8), generation version (4), three largest district anchor IDs (6),
  sequence (1), active world index (1), three 3,072-bit district ledgers
  (1,152), CRC-32 (4). Maximum 32 snapshots (37,888 bytes of payload);
  one occupied slot at initialization (31 manual saves remain). A full
  journal stays readable and displays “Journal full; prior snapshots kept.” Slot indices are zero-based.
- District identity is the world index plus a sparse, one-based district anchor cell ID in the
  **exact** version-1 generated map. Generation rules, world order, and indexing
  changes must use a new generation version. The maxima are only header bounds: each
  saved bit must refer to an actual generated district, not an ID in a gap. No positions, entities, generalized inventory, notes,
  or world mutations are persisted.
- Read-only reopen validates the complete contiguous history from slot 0,
  exact identities, byte lengths, reserved district bits, and CRC. Unknown
  names and non-files are rejected. An abandoned convention-named temp file
  is ignored, never interpreted as a save. CRC detects accidental corruption,
  not deliberate tampering or rollback.
- Explicit save writes and syncs a new sibling temp, then atomically publishes a
  hard link without overwriting any existing slot (including stale-writer
  collisions). It removes only the newly created temp file. Hard links are
  required; no copy/replace fallback. Unsupported filesystems, wrong profiles,
  malformed slots, gaps, and full journals fail without altering prior slots.
  Unix attempts both directory and parent sync; failure, and all current Windows
  saves, return `FileOnly` (a successful publication whose directory-link power
  loss durability is not confirmed). No physical power-cut or Windows test was
  performed in the isolated prototype. The native CI command below qualifies
  ordinary save and fresh-process reopen on Windows/Linux, not power-cut durability.
- Existing directory symlinks, Windows ancestor reparse points and symlink slots
  are rejected; publication never follows the target name or opens an existing
  temp. This is standard filesystem I/O in a trusted parent directory, not
  defense against a concurrent hostile process swapping paths or using hard
  links. An integration requiring that guarantee needs directory-relative,
  no-follow OS APIs and Windows-specific qualification.
- Rollback removes only the new opt-in commands and module; preserve dedicated journals. Keep
  Classic untouched and retain older journal schema readers; copy a dedicated
  profile before forensic recovery. This prototype never silently falls back to
  an older slot or prunes old snapshots. No save runs in a render/update loop.

Standalone synthetic test command (Rust 2024 edition, no dependencies):

```sh
rustc --edition 2024 --test -D warnings src/frontier_expedition_journal.rs -o /tmp/noema-journal-tests
/tmp/noema-journal-tests
```

Synthetic cross-process runtime proof (dedicated fixture directories; no audio, network, or ordinary store):

```text
noema --verify-frontier-journal-v1 create JOURNAL NEW_CREATE_EVIDENCE_DIR
noema --verify-frontier-journal-v1 reopen JOURNAL NEW_REOPEN_EVIDENCE_DIR
```

Create takes the real Origin → Far Reach crossing and invokes the explicit save
handler. A fresh process restores the same active world and both ledgers before
any new district can be sampled. Both write a rendered screenshot and receipt
outside the journal. This proof is separate from normal Frontier screenshots.
