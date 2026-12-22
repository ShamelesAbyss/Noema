//! Explicit, bounded Frontier-only expedition journal.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAGIC: &[u8; 8] = b"NOEMAEX1";
const WORLDS: usize = 3;
pub const GENERATION: u32 = 1;
const WORDS: usize = 48; // Frontier v1: 64 x 48, at most one district per cell.
const LIMIT: u8 = 32;
const SIZE: usize = 8 + 8 + 4 + 2 * WORLDS + 2 + WORLDS * WORDS * 8 + 4;
static NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub seed: u64,
    pub generation: u32,
    maxima: [u16; WORLDS],
    generated: [[u64; WORDS]; WORLDS],
}

impl Identity {
    pub fn from_generated(seed: u64, generation: u32, ids: [Vec<u16>; WORLDS]) -> io::Result<Self> {
        if generation != GENERATION {
            return Err(invalid("unsupported Frontier generation"));
        }
        let mut maxima = [0; WORLDS];
        let mut generated = [[0; WORDS]; WORLDS];
        for (index, ids) in ids.into_iter().enumerate() {
            for id in ids {
                let (word, bit) =
                    district_slot(id).ok_or_else(|| invalid("generated district outside map"))?;
                maxima[index] = maxima[index].max(id);
                generated[index][word] |= bit;
            }
            if maxima[index] == 0 {
                return Err(invalid("generated world has no districts"));
            }
        }
        Ok(Self {
            seed,
            generation,
            maxima,
            generated,
        })
    }
}

fn district_slot(id: u16) -> Option<(usize, u64)> {
    let bit = usize::from(id.checked_sub(1)?);
    (bit < WORDS * 64).then(|| (bit / 64, 1 << (bit % 64)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expedition {
    identity: Identity,
    world: u8,
    visited: [[u64; WORDS]; WORLDS],
}

impl Expedition {
    pub fn empty(identity: Identity) -> Self {
        Self {
            identity,
            world: 0,
            visited: [[0; WORDS]; WORLDS],
        }
    }

    pub fn enter(&mut self, world: u8, district: u16) -> io::Result<()> {
        let (word, bit) = self.district_bit(world, district)?;
        self.world = world;
        self.visited[usize::from(world)][word] |= bit;
        Ok(())
    }

    pub fn visited(&self, world: u8, district: u16) -> io::Result<bool> {
        let (word, bit) = self.district_bit(world, district)?;
        Ok(self.visited[usize::from(world)][word] & bit != 0)
    }

    pub fn district_ids(&self, world: usize) -> impl Iterator<Item = u16> + '_ {
        let world = u8::try_from(world)
            .ok()
            .filter(|&world| usize::from(world) < WORLDS);
        (1..=world.map_or(0, |world| self.identity.maxima[usize::from(world)])).filter(move |&id| {
            self.visited(world.expect("range is empty without a world"), id)
                .unwrap_or(false)
        })
    }

    pub fn settle(&mut self, world: u8) -> io::Result<()> {
        if usize::from(world) >= WORLDS {
            return Err(invalid("unknown active world"));
        }
        self.world = world;
        Ok(())
    }

    pub fn settled_world(&self) -> u8 {
        self.world
    }

    fn district_bit(&self, world: u8, district: u16) -> io::Result<(usize, u64)> {
        let (word, bit) =
            district_slot(district).ok_or_else(|| invalid("district not present in this world"))?;
        if self
            .identity
            .generated
            .get(usize::from(world))
            .is_some_and(|mask| mask[word] & bit != 0)
        {
            Ok((word, bit))
        } else {
            Err(invalid("district not present in this world"))
        }
    }

    fn encode(&self, sequence: u8) -> [u8; SIZE] {
        let mut out = [0; SIZE];
        out[..8].copy_from_slice(MAGIC);
        out[8..16].copy_from_slice(&self.identity.seed.to_le_bytes());
        out[16..20].copy_from_slice(&self.identity.generation.to_le_bytes());
        for (i, maximum) in self.identity.maxima.iter().enumerate() {
            out[20 + i * 2..22 + i * 2].copy_from_slice(&maximum.to_le_bytes());
        }
        out[26] = sequence;
        out[27] = self.world;
        for (target, value) in out[28..SIZE - 4]
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .zip(self.visited.iter().flatten())
        {
            *target = value.to_le_bytes();
        }
        let checksum = crc(&out[..SIZE - 4]).to_le_bytes();
        out[SIZE - 4..].copy_from_slice(&checksum);
        out
    }

    fn decode(bytes: &[u8; SIZE], expected: Identity, sequence: u8) -> io::Result<Self> {
        let mut state = Self::empty(expected);
        let head = state.encode(sequence);
        if bytes[..27] != head[..27]
            || usize::from(bytes[27]) >= WORLDS
            || bytes[SIZE - 4..] != crc(&bytes[..SIZE - 4]).to_le_bytes()
        {
            return Err(invalid(
                "wrong expedition, unsupported format or damaged snapshot",
            ));
        }
        state.world = bytes[27];
        for (word, bits) in state
            .visited
            .iter_mut()
            .flatten()
            .zip(bytes[28..SIZE - 4].as_chunks::<8>().0)
        {
            *word = u64::from_le_bytes(*bits);
        }
        for (words, mask) in state.visited.iter().zip(expected.generated) {
            if words
                .iter()
                .zip(mask)
                .any(|(word, allowed)| word & !allowed != 0)
            {
                return Err(invalid("snapshot contains an ungenerated district"));
            }
        }
        Ok(state)
    }
}

/// CRC-32 detects accidental damage, not deliberate alteration.
fn crc(bytes: &[u8]) -> u32 {
    let mut value = !0_u32;
    for &byte in bytes {
        value ^= u32::from(byte);
        for _ in 0..8 {
            value = (value >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(value & 1)));
        }
    }
    !value
}

#[derive(Debug, PartialEq, Eq)]
pub enum Durability {
    /// File contents and both directory links (profile parent and slot) synced.
    Confirmed,
    /// Publication succeeded, but directory-link durability could not be confirmed.
    FileOnly,
}

pub struct Journal {
    dir: PathBuf,
    identity: Identity,
    next: u8,
}

impl Journal {
    /// Creates a *new* explicit directory and the first snapshot. No default path.
    pub fn create(dir: &Path, state: &Expedition) -> io::Result<(Self, Durability)> {
        let dir = absolute_clean(dir)?;
        let parent = dir
            .parent()
            .ok_or_else(|| invalid("profile has no parent"))?;
        require_directory(parent)?;
        fs::create_dir(&dir)?; // existing directories/aliases are never used
        let mut journal = Self {
            dir,
            identity: state.identity,
            next: 0,
        };
        let durability = journal.save(state)?;
        Ok((journal, durability))
    }

    /// Reads only the explicit existing prototype profile, after all entries agree
    /// with its format and a contiguous sequence of snapshots.
    pub fn open(dir: &Path, identity: Identity) -> io::Result<(Self, Expedition)> {
        let dir = absolute_clean(dir)?;
        require_directory(&dir)?;
        let mut slots = [false; LIMIT as usize];
        for (i, entry) in fs::read_dir(&dir)?.enumerate() {
            if i >= LIMIT as usize * 2 {
                return Err(invalid("too many profile entries"));
            }
            let entry = entry?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or_else(|| invalid("unknown profile entry"))?;
            if !entry.file_type()?.is_file() {
                return Err(invalid("profile entry is not a plain file"));
            }
            if let Some(slot) = slot_number(name) {
                slots[usize::from(slot)] = true;
            } else if !is_our_temp(name) {
                return Err(invalid("unknown profile entry"));
            }
        }
        let mut latest = None;
        let mut next = 0;
        for (idx, present) in slots.into_iter().enumerate() {
            if !present {
                continue;
            }
            if idx != usize::from(next) {
                return Err(invalid("snapshot sequence is not contiguous"));
            }
            let mut bytes = [0; SIZE];
            let path = dir.join(slot_name(next));
            if !fs::symlink_metadata(&path)?.is_file() {
                return Err(invalid("snapshot is not a plain file"));
            }
            let mut file = File::open(path)?;
            file.read_exact(&mut bytes)?;
            if file.read(&mut [0])? != 0 {
                return Err(invalid("snapshot length is invalid"));
            }
            latest = Some(Expedition::decode(&bytes, identity, next)?);
            next += 1;
        }
        let state = latest.ok_or_else(|| invalid("no complete expedition snapshot"))?;
        Ok((
            Self {
                dir,
                identity,
                next,
            },
            state,
        ))
    }

    pub fn is_full(&self) -> bool {
        self.next == LIMIT
    }

    /// Publish without replacing any existing name, even for stale simultaneous
    /// journal handles. A successful slot is never deleted by this journal.
    pub fn save(&mut self, state: &Expedition) -> io::Result<Durability> {
        if self.identity != state.identity {
            return Err(invalid("wrong expedition"));
        }
        if self.is_full() {
            return Err(invalid("journal full; prior snapshots kept"));
        }
        require_directory(&self.dir)?;
        if self.next != 0 {
            let (current, _) = Self::open(&self.dir, self.identity)?;
            if current.next != self.next {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "reopen before saving",
                ));
            }
        }
        let slot = self.dir.join(slot_name(self.next));
        let temp = self.dir.join(format!(
            ".expedition-{:08x}-{:016x}.tmp",
            std::process::id(),
            NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let result = file
            .write_all(&state.encode(self.next))
            .and_then(|()| file.sync_all());
        drop(file);
        let result = result.and_then(|()| fs::hard_link(&temp, &slot));
        // Remove only the temp pathname we created, never a previous slot.
        let _ = fs::remove_file(&temp);
        result?;
        self.next += 1;
        let parent = self
            .dir
            .parent()
            .expect("paths validated before construction");
        if sync_directory(&self.dir).is_ok() && sync_directory(parent).is_ok() {
            Ok(Durability::Confirmed)
        } else {
            Ok(Durability::FileOnly)
        }
    }
}

pub(crate) fn absolute_clean(dir: &Path) -> io::Result<PathBuf> {
    if !matches!(dir.components().next_back(), Some(Component::Normal(_)))
        || dir.components().any(|p| p == Component::ParentDir)
    {
        return Err(invalid(
            "explicit profile path must not use parent traversal",
        ));
    }
    std::path::absolute(dir)
}

pub(crate) fn require_directory(path: &Path) -> io::Result<()> {
    // Reject existing symlink/reparse aliases in every component. This is not a
    // filesystem sandbox: no guarantee against concurrent hostile path swaps.
    for ancestor in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        let meta = fs::symlink_metadata(ancestor)?;
        if !meta.is_dir() {
            return Err(invalid(
                "profile ancestry contains a non-directory or symlink",
            ));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(invalid("profile ancestry contains a reparse point"));
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "directory sync is not implemented",
    ))
}

fn slot_name(slot: u8) -> String {
    format!("expedition-{slot:02}.v1")
}

fn slot_number(name: &str) -> Option<u8> {
    let n: u8 = name
        .strip_prefix("expedition-")?
        .strip_suffix(".v1")?
        .parse()
        .ok()?;
    (n < LIMIT && name == slot_name(n)).then_some(n)
}

fn is_our_temp(name: &str) -> bool {
    let Some((pid, nonce)) = name
        .strip_prefix(".expedition-")
        .and_then(|s| s.strip_suffix(".tmp"))
        .and_then(|s| s.split_once('-'))
    else {
        return false;
    };
    pid.len() == 8
        && nonce.len() == 16
        && pid
            .bytes()
            .chain(nonce.bytes())
            .all(|b| b.is_ascii_hexdigit())
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Identity {
        Identity::from_generated(
            u64::MAX - 17,
            GENERATION,
            [vec![1, 3], vec![1, 3, 37, 65, 67], vec![1, 17, 3072]],
        )
        .unwrap()
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root = fs::canonicalize(std::env::temp_dir())
                .unwrap()
                .join(format!(
                    "noema-expedition-{}-{}",
                    std::process::id(),
                    NONCE.fetch_add(1, Ordering::Relaxed)
                ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn profile(&self) -> PathBuf {
            self.0.join("profile")
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn explicit_reopen_preserves_unsigned_seed_and_namespaced_districts() {
        let fixture = Fixture::new();
        let mut state = Expedition::empty(identity());
        state.enter(0, 3).unwrap();
        let (mut journal, _) = Journal::create(&fixture.profile(), &state).unwrap();
        state.enter(2, 3072).unwrap();
        state.enter(1, 65).unwrap();
        journal.save(&state).unwrap();
        drop(journal);
        let (_, reopened) = Journal::open(&fixture.profile(), identity()).unwrap();
        assert_eq!(state, reopened);
        assert_eq!(reopened.settled_world(), 1);
        assert!(reopened.visited(0, 3).unwrap());
        assert!(!reopened.visited(1, 3).unwrap());
        assert!(reopened.visited(1, 65).unwrap());
        assert!(reopened.visited(2, 3072).unwrap());
        assert!(state.enter(1, 68).is_err());
        assert!(state.enter(3, 1).is_err());
        assert_eq!(state, reopened);
        assert_eq!(
            fs::metadata(fixture.profile().join(slot_name(1)))
                .unwrap()
                .len() as usize,
            SIZE
        );
    }

    #[test]
    fn sparse_anchor_ids_roundtrip_but_a_crc_valid_hole_is_rejected() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let mut state = Expedition::empty(identity());
        assert!(state.enter(0, 2).is_err());
        state.enter(2, 3072).unwrap(); // 3 districts, highest anchor is 3072.
        Journal::create(&profile, &state).unwrap();
        let (_, reopened) = Journal::open(&profile, identity()).unwrap();
        assert_eq!(reopened.district_ids(2).collect::<Vec<_>>(), vec![3072]);
        let slot = profile.join(slot_name(0));
        let mut forged = state.encode(0);
        forged[28] |= 0b10; // Below max=3, but district 2 is not generated.
        let checksum = crc(&forged[..SIZE - 4]).to_le_bytes();
        forged[SIZE - 4..].copy_from_slice(&checksum);
        fs::write(&slot, forged).unwrap();
        assert!(Journal::open(&profile, identity()).is_err());
        assert_eq!(fs::read(slot).unwrap(), forged);
    }

    #[test]
    fn broken_sequence_and_different_identity_never_mutate_disk() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let state = Expedition::empty(identity());
        let (mut journal, _) = Journal::create(&profile, &state).unwrap();
        journal.save(&state).unwrap();
        let slot = profile.join(slot_name(0));
        let other = profile.join(slot_name(1));
        let intact = fs::read(&other).unwrap();
        for wrong in [
            Identity {
                seed: 9,
                ..identity()
            },
            Identity {
                generation: 2,
                ..identity()
            },
            Identity {
                maxima: [4, 67, 3072],
                ..identity()
            },
        ] {
            assert!(Journal::open(&profile, wrong).is_err());
        }
        fs::remove_file(&slot).unwrap();
        assert!(Journal::open(&profile, identity()).is_err());
        assert!(journal.save(&state).is_err());
        assert!(!profile.join(slot_name(2)).exists());
        assert_eq!(intact, fs::read(&other).unwrap());
    }

    #[test]
    fn checksum_and_payload_validation_reject_truncation_and_unknown_district() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let state = Expedition::empty(identity());
        Journal::create(&profile, &state).unwrap();
        let slot = profile.join(slot_name(0));
        let new_crc = |bytes: &mut [u8; SIZE]| {
            let checksum = crc(&bytes[..SIZE - 4]).to_le_bytes();
            bytes[SIZE - 4..].copy_from_slice(&checksum);
        };
        let mut broken = state.encode(0);
        broken[28] = 0x80;
        new_crc(&mut broken);
        assert!(Expedition::decode(&broken, identity(), 0).is_err());
        broken = state.encode(0);
        broken[27] = 3;
        new_crc(&mut broken);
        assert!(Expedition::decode(&broken, identity(), 0).is_err());
        for payload in [&broken[..], &broken[..25], &state.encode(0)[..SIZE - 1]] {
            fs::write(&slot, payload).unwrap();
            assert!(Journal::open(&profile, identity()).is_err());
            assert_eq!(fs::read(&slot).unwrap(), payload);
        }
        let mut bad_crc = state.encode(0).to_vec();
        bad_crc[28] ^= 1;
        fs::write(&slot, &bad_crc).unwrap();
        assert!(Journal::open(&profile, identity()).is_err());
        let mut excessive = state.encode(0).to_vec();
        excessive.push(0);
        fs::write(slot, excessive).unwrap();
        assert!(Journal::open(&profile, identity()).is_err());
    }

    #[test]
    fn stale_writer_collides_without_replacing_existing_slot() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let mut state = Expedition::empty(identity());
        let (mut first, _) = Journal::create(&profile, &state).unwrap();
        let (mut stale, _) = Journal::open(&profile, identity()).unwrap();
        state.enter(2, 17).unwrap();
        first.save(&state).unwrap();
        let slot = profile.join(slot_name(1));
        let first_bytes = fs::read(&slot).unwrap();
        state.enter(1, 37).unwrap();
        assert_eq!(
            stale.save(&state).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(&slot).unwrap(), first_bytes);
    }

    #[test]
    fn bounded_archival_no_cleanups_and_abandoned_temp_has_no_authority() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let state = Expedition::empty(identity());
        let (mut journal, _) = Journal::create(&profile, &state).unwrap();
        let abandoned = profile.join(".expedition-00000000-0000000000000000.tmp");
        fs::write(&abandoned, b"partial unrelated bytes").unwrap();
        for _ in 1..LIMIT {
            journal.save(&state).unwrap();
        }
        assert!(journal.save(&state).is_err());
        assert_eq!(Journal::open(&profile, identity()).unwrap().1, state);
        assert_eq!(fs::read(&abandoned).unwrap(), b"partial unrelated bytes");
        assert_eq!(
            fs::read_dir(profile).unwrap().count(),
            usize::from(LIMIT) + 1
        );
    }

    #[test]
    fn existing_non_journal_and_legacy_canaries_are_unmodified() {
        let fixture = Fixture::new();
        let profile = fixture.profile();
        let state = Expedition::empty(identity());
        fs::create_dir(&profile).unwrap();
        let canary = profile.join("aetherium-v1.json");
        fs::write(&canary, b"synthetic classic").unwrap();
        assert!(Journal::create(&profile, &state).is_err());
        assert!(Journal::open(&profile, identity()).is_err());
        assert_eq!(fs::read(&canary).unwrap(), b"synthetic classic");
        let safe = fixture.0.join("new-expedition");
        Journal::create(&safe, &state).unwrap();
        assert_eq!(fs::read(&canary).unwrap(), b"synthetic classic");
    }

    #[cfg(unix)]
    #[test]
    fn existing_symlink_directories_and_slots_are_rejected_untouched() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let state = Expedition::empty(identity());
        let alias = fixture.0.join("alias");
        let real = fixture.0.join("real");
        fs::create_dir(&real).unwrap();
        symlink(&real, &alias).unwrap();
        assert!(Journal::create(&alias.join("profile"), &state).is_err());
        assert!(Journal::open(&alias, identity()).is_err());
        assert!(!real.join("profile").exists());
        let profile = fixture.profile();
        let (mut journal, _) = Journal::create(&profile, &state).unwrap();
        let canary = real.join("canary");
        fs::write(&canary, b"synthetic unrelated").unwrap();
        symlink(&canary, profile.join(slot_name(1))).unwrap();
        assert!(Journal::open(&profile, identity()).is_err());
        assert!(journal.save(&state).is_err());
        assert_eq!(fs::read(canary).unwrap(), b"synthetic unrelated");
    }
}
