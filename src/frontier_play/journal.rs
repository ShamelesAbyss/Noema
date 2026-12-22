//! Linux/Windows qualification uses synthetic profiles only.
use super::{run_mode, Network, Surface};
use crate::frontier_expedition_journal::{Durability, Expedition, Identity, Journal, GENERATION};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Create,
    Reopen,
}

impl Phase {
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            Self::Create => "Frontier journal create refused",
            Self::Reopen => "Frontier journal reopen refused",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Reopen => "reopen",
        }
    }
}

pub(crate) struct Session {
    journal: Option<Journal>,
    identity: Identity,
    pub(super) native_fixture: Option<Phase>,
    pub(super) status: &'static str,
}

pub(crate) fn require_separate_profile(dir: &Path) -> io::Result<PathBuf> {
    let candidate = crate::frontier_expedition_journal::absolute_clean(dir)?;
    // Compare names only: never open, scan or create a normal profile.
    let normal = std::path::absolute(crate::persistence::default_data_dir())?;
    if overlaps(&candidate, &normal) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "choose a journal directory outside the normal NOEMA data directory",
        ));
    }
    let parent = candidate
        .parent()
        .ok_or_else(|| io::Error::other("directory has no parent"))?;
    crate::frontier_expedition_journal::require_directory(parent)?;
    Ok(candidate)
}

pub(crate) fn overlaps(a: &Path, b: &Path) -> bool {
    fn within(candidate: &Path, root: &Path) -> bool {
        #[cfg(not(windows))]
        {
            candidate.starts_with(root)
        }
        #[cfg(windows)]
        {
            let mut candidate = candidate.components();
            root.components().all(|part| {
                candidate.next().is_some_and(|candidate| {
                    candidate.as_os_str().to_string_lossy().to_lowercase()
                        == part.as_os_str().to_string_lossy().to_lowercase()
                })
            })
        }
    }
    within(a, b) || within(b, a)
}

impl Session {
    pub(crate) fn start(
        seed: u64,
        dir: &Path,
        phase: Phase,
        native_fixture: bool,
    ) -> io::Result<(Self, Network)> {
        let dir = require_separate_profile(dir)?;
        let identity = Identity::from_generated(
            seed,
            GENERATION,
            Network::seeds(seed).map(|world_seed| Surface::new(world_seed).district_anchor_ids()),
        )?;
        let (journal, state, status) = match phase {
            Phase::Create => {
                let state = Expedition::empty(identity);
                let (journal, durability) = Journal::create(&dir, &state)?;
                let status = match durability {
                    Durability::Confirmed => "F5: save expedition",
                    Durability::FileOnly => "F5: save (directory durability unconfirmed)",
                };
                (journal, state, status)
            }
            Phase::Reopen => {
                let (journal, state) = Journal::open(&dir, identity)?;
                (journal, state, "F5: save expedition")
            }
        };
        let (journal, status) = if journal.is_full() {
            (None, "Journal full; prior snapshots kept")
        } else {
            (Some(journal), status)
        };
        Ok((
            Self {
                journal,
                identity,
                native_fixture: native_fixture.then_some(phase),
                status,
            },
            Network::from_journal(seed, &state),
        ))
    }

    pub(super) fn save(&mut self, network: &Network) -> io::Result<Durability> {
        if self.journal.is_none() {
            return Err(io::Error::other(self.status));
        }
        match self.save_snapshot(network) {
            Ok(durability) => {
                self.status = if self.journal.as_ref().is_some_and(Journal::is_full) {
                    self.journal = None;
                    "Journal full; prior snapshots kept"
                } else {
                    match durability {
                        Durability::Confirmed => "Expedition saved. F5: save again",
                        Durability::FileOnly => "Saved; directory durability unconfirmed",
                    }
                };
                Ok(durability)
            }
            Err(error) => {
                self.journal = None;
                self.status = "Save refused. Journal read-only; relaunch to retry";
                Err(error)
            }
        }
    }
    fn save_snapshot(&mut self, network: &Network) -> io::Result<Durability> {
        let journal = self
            .journal
            .as_mut()
            .ok_or_else(|| io::Error::other("journal is read-only"))?;
        let mut state = Expedition::empty(self.identity);
        for (world, districts) in network.ledgers().iter().enumerate() {
            for &district in districts {
                state.enter(world as u8, district)?;
            }
        }
        state.settle(network.index() as u8)?;
        journal.save(&state)
    }
}

pub(crate) async fn launch(
    seed: u64,
    evidence: Option<PathBuf>,
    network: Network,
    journal: Session,
) {
    run_mode(seed, evidence, Some(network), false, false, Some(journal)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_session_reopens_current_world_and_exact_visits() {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("noema-journal-adapter-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut fixture = Cleanup(root);
        let dir = fixture.0.join("new-journal");
        let unrelated = fixture.0.join("aetherium-v1.json");
        std::fs::write(&unrelated, b"synthetic canary").unwrap();
        let seed = u64::MAX - 11;
        let (mut session, mut network) = Session::start(seed, &dir, Phase::Create, false).unwrap();
        let surface = Surface::new(network.seed());
        let [x, y] = surface.spawn();
        network.visit(surface.sample(x, y).unwrap().district);
        let departure = network.gates().next().unwrap().position;
        let [x, y] = network.cross(departure).unwrap();
        let away = Surface::new(network.seed());
        network.visit(away.sample(x, y).unwrap().district);
        let expected = network.ledgers().clone();
        session.save(&network).unwrap();
        drop(session);
        let (mut session, reopened) = Session::start(seed, &dir, Phase::Reopen, false).unwrap();
        assert_eq!(reopened.index(), 1);
        assert_eq!(reopened.seed(), network.seed());
        assert_eq!(reopened.ledgers(), &expected);
        assert!(Session::start(seed - 1, &dir, Phase::Reopen, false).is_err());
        assert!(Session::start(seed, &dir, Phase::Create, false).is_err());
        std::fs::write(dir.join("unexpected.txt"), b"new evidence").unwrap();
        assert!(session.save(&reopened).is_err());
        std::fs::remove_file(dir.join("unexpected.txt")).unwrap();
        assert!(
            session.save(&reopened).is_err(),
            "error must latch read-only"
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        assert_eq!(std::fs::read(unrelated).unwrap(), b"synthetic canary");
        fixture.remove();
    }

    struct Cleanup(PathBuf);
    impl Cleanup {
        fn remove(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
            self.0.clear();
        }
    }
    impl Drop for Cleanup {
        fn drop(&mut self) {
            if !self.0.as_os_str().is_empty() {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
