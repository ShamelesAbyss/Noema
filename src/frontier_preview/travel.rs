//! Three seed-backed expeditions with deliberately crossed, symmetric bridges.
//! Visitation belongs to each world separately and remains session-local.
use super::{
    surface::{PITCH, SIZE},
    write_preview,
};
use std::{collections::BTreeSet, fs, io, path::Path};

pub(crate) const COUNT: usize = 3;
const MASKS: [u64; COUNT] = [0, 0x4841_5242_4f52_5345, 0x5550_4c41_4e44_5332];
const RADIUS: f32 = PITCH * 1.5;
const WORLD_NAMES: [&str; COUNT] = ["Origin", "Far Reach", "Outer Reach"];

#[derive(Debug, Clone, Copy)]
pub(crate) struct Gate {
    pub to: usize,
    pub position: [f32; 2],
    arrival: [f32; 2],
}

pub(crate) struct Network {
    seed: u64,
    active: usize,
    visits: [BTreeSet<u16>; COUNT],
}

impl Network {
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            seed,
            active: 0,
            visits: std::array::from_fn(|_| BTreeSet::new()),
        }
    }

    pub(crate) fn from_journal(
        seed: u64,
        journal: &crate::frontier_expedition_journal::Expedition,
    ) -> Self {
        Self {
            seed,
            active: usize::from(journal.settled_world()),
            visits: std::array::from_fn(|world| journal.district_ids(world).collect()),
        }
    }

    pub(crate) fn seeds(seed: u64) -> [u64; COUNT] {
        MASKS.map(|mask| seed ^ mask)
    }

    pub(crate) fn ledgers(&self) -> &[BTreeSet<u16>; COUNT] {
        &self.visits
    }

    pub(crate) fn index(&self) -> usize {
        self.active
    }

    pub(crate) fn seed(&self) -> u64 {
        self.seed ^ MASKS[self.active]
    }

    pub(crate) fn name(&self) -> &'static str {
        WORLD_NAMES[self.active]
    }

    pub(crate) fn gate_name(gate: Gate) -> &'static str {
        WORLD_NAMES[gate.to]
    }

    pub(crate) fn visit(&mut self, district: u16) {
        if (1..=SIZE[0] * SIZE[1]).contains(&usize::from(district)) {
            self.visits[self.active].insert(district);
        }
    }

    pub(crate) fn local_count(&self) -> usize {
        self.visits[self.active].len()
    }

    pub(crate) fn local_districts(&self) -> &BTreeSet<u16> {
        &self.visits[self.active]
    }

    pub(crate) fn gates(&self) -> impl Iterator<Item = Gate> {
        let x = SIZE[0] as f32 * PITCH;
        let y = SIZE[1] as f32 * PITCH * 0.5;
        let left = [x * 0.36, y];
        let right = [x * 0.64, y];
        [
            self.active.checked_sub(1).map(|to| Gate {
                to,
                position: left,
                arrival: right,
            }),
            (self.active + 1 < COUNT).then_some(Gate {
                to: self.active + 1,
                position: right,
                arrival: left,
            }),
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn reachable(&self, at: [f32; 2]) -> Option<Gate> {
        self.gates().find(|gate| {
            let dx = gate.position[0] - at[0];
            let dy = gate.position[1] - at[1];
            dx * dx + dy * dy <= RADIUS * RADIUS
        })
    }

    /// A reachable gate has no effect until the user explicitly asks to cross.
    pub(crate) fn cross(&mut self, at: [f32; 2]) -> Option<[f32; 2]> {
        let gate = self.reachable(at)?;
        self.active = gate.to;
        Some(gate.arrival)
    }
}

pub(crate) fn write_network_preview(dir: &Path, seed: u64) -> io::Result<()> {
    fs::create_dir(dir)?;
    for (index, mask) in MASKS.iter().enumerate() {
        write_preview(&dir.join(format!("world-{index}")), seed ^ mask)?;
    }
    fs::write(
        dir.join("network.txt"),
        format!(
            "profile=noema.frontier.network.v1\nseed={seed}\ncount={COUNT}\nadjacency=0-1,1-2\npersistence=surveys_only\n"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::super::surface::Surface;
    use super::*;

    #[test]
    fn crossing_is_deliberate_bounded_and_reversible() {
        let mut n = Network::new(u64::MAX);
        let home = n.seed();
        assert!(n.cross([0., 0.]).is_none());
        assert!(n.cross([f32::NAN, 0.]).is_none());
        let departure = n.gates().next().unwrap().position;
        assert!(n.reachable(departure).is_some());
        assert_eq!(n.seed(), home);
        let returned = n.cross(departure).unwrap();
        assert_ne!(n.seed(), home);
        assert_eq!(n.gates().count(), 2);
        assert_eq!(n.cross(returned), Some(departure));
        assert_eq!(n.seed(), home);
    }

    #[test]
    fn same_district_numbers_are_not_shared_across_worlds() {
        let mut n = Network::new(41);
        n.visit(15);
        n.visit(15);
        n.visit(0);
        n.visit(u16::MAX);
        let departure = n.gates().next().unwrap().position;
        let here = n.cross(departure).unwrap();
        assert_eq!(n.local_count(), 0);
        n.visit(15);
        n.visit(19);
        assert_eq!(n.local_count(), 2);
        n.cross(here).unwrap();
        assert_eq!(n.local_count(), 1);
        n.cross(departure).unwrap();
        assert_eq!(n.local_count(), 2);
    }

    #[test]
    fn exports_are_isolated_and_existing_profiles_are_not_opened() {
        let dir =
            std::env::temp_dir().join(format!("noema-frontier-network-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let classic = dir.join("aetherium-v1.json");
        fs::write(&classic, b"classic data must remain untouched").unwrap();
        assert_eq!(
            write_network_preview(&dir, 41).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let destination = dir.join("new-frontier");
        write_network_preview(&destination, 41).unwrap();
        assert_eq!(
            fs::read(&classic).unwrap(),
            b"classic data must remain untouched"
        );
        for (index, mask) in MASKS.into_iter().enumerate() {
            let world = destination.join(format!("world-{index}"));
            assert!(world.join("frontier.svg").is_file());
            assert!(fs::read_to_string(world.join("manifest.txt"))
                .unwrap()
                .contains(&format!("seed={}\n", 41 ^ mask)));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn successor_seeds_generate_distinct_revisitable_maps() {
        let mut n = Network::new(41);
        let first = Surface::new(n.seed());
        let [a] = n
            .gates()
            .map(|g| g.position)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let back = n.cross(a).unwrap();
        let second = Surface::new(n.seed());
        let forward = n.gates().find(|g| g.to == COUNT - 1).unwrap();
        let middle = n.cross(forward.position).unwrap();
        let third = Surface::new(n.seed());
        assert!(!first.same_topology(&second));
        assert!(!second.same_topology(&third));
        assert!(!first.same_topology(&third));
        assert_eq!(n.gates().count(), 1);
        assert_eq!(n.cross(middle), Some(forward.position));
        assert!(Surface::new(n.seed()).same_topology(&second));
        assert_eq!(n.cross(back), Some(a));
        assert!(Surface::new(n.seed()).same_topology(&first));
    }
}
