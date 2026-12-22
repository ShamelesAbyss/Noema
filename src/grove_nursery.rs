//! Opt-in desktop bridge. Never called by the Moonlit Garden or extension.
use crate::{creature::Crawler, individual::IndividualId, persistence::SavedCollection};
use macroquad::prelude::{draw_circle_lines, Color, Vec2};
use noema_core::{
    aetherium::{shelter::Shelters, World},
    nursery::{home::Imprint, Nursery, Resident, MAX_RESIDENTS},
};

const MARKER_NAME: &str = ".noema-grove-nursery";
const MARKER: &[u8] = b"noema.grove-nursery.sandbox.v1\n";

/// Refuse an existing generic directory, including normal NOEMA data.
/// A subsequent launch may reopen only a directory initialized by this route.
pub(crate) fn isolated_root(path: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
    use std::fs::{self, OpenOptions};
    use std::io::{Error, ErrorKind, Write};

    match fs::create_dir(path) {
        Ok(()) => {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path.join(MARKER_NAME))?
                .write_all(MARKER)?;
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            if !fs::symlink_metadata(path)?.file_type().is_dir()
                || !fs::symlink_metadata(path.join(MARKER_NAME))
                    .is_ok_and(|m| m.file_type().is_file() && m.len() == MARKER.len() as u64)
                || fs::read(path.join(MARKER_NAME))? != MARKER
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "Choose a new directory or an existing isolated grove nursery",
                ));
            }
        }
        Err(e) => return Err(e),
    }
    // Separate namespace and reject subdirectory symlinks on reopen.
    let root = path.join("nursery-data");
    match fs::create_dir(&root) {
        Ok(()) => {}
        Err(e)
            if e.kind() == ErrorKind::AlreadyExists
                && fs::symlink_metadata(&root)?.file_type().is_dir() => {}
        Err(e) => return Err(e),
    }
    Ok(root)
}

#[derive(Default)]
pub(crate) struct GroveNursery {
    ecology: Nursery<IndividualId>,
    elapsed: f32,
}

impl GroveNursery {
    pub(crate) fn pause(&mut self) {
        self.elapsed = 0.;
        self.ecology.pause();
    }

    pub(crate) fn observe(
        &mut self,
        dt: f32,
        crawlers: &[Crawler],
        world: World,
        shelters: &Shelters,
        capacity: usize,
        collection: &SavedCollection,
    ) -> Option<Crawler> {
        if !dt.is_finite() || dt <= 0. {
            return None;
        }
        self.elapsed += dt.min(0.1);
        if self.elapsed < 0.25 {
            return None;
        }
        let elapsed = std::mem::take(&mut self.elapsed);
        let count = crawlers.len().min(MAX_RESIDENTS);
        if count < 2 {
            self.pause();
            return None;
        }
        let residents: [_; MAX_RESIDENTS] = std::array::from_fn(|i| {
            let crawler = &crawlers[i.min(count - 1)];
            Resident {
                id: crawler.individual_id,
                genome: &crawler.genome,
                head: crate::creature::to_core(crawler.head_pos()),
                age_seconds: crawler.profile.age_seconds,
                vitality: crawler.mood_vitality(),
                sociability: crawler.profile.personality.sociability,
            }
        });
        let sites = shelters.canopies.map(|canopy| canopy.center);
        let birth = self
            .ecology
            .observe(elapsed, &residents[..count], &sites, capacity)?;
        let parent = residents.iter().find(|c| c.id == birth.parents[0])?.genome;
        let mate = residents.iter().find(|c| c.id == birth.parents[1])?.genome;
        let child_seed = std::iter::repeat_with(::rand::random::<u64>)
            .take(8)
            .find(|seed| {
                *seed != 0
                    && !crawlers.iter().any(|c| c.genome.seed == *seed)
                    && !collection.specimens.iter().any(|c| c.genome.seed == *seed)
            })?;
        let mut child = Crawler::descendant(
            parent,
            mate,
            child_seed,
            false,
            Vec2::new(birth.site.x + 13., birth.site.y - 9.),
        )?;
        if let Some(imprint) = Imprint::at(world, shelters, birth.site) {
            imprint.remember(&mut child.profile, crate::persistence::unix_timestamp_now());
        }
        Some(child)
    }

    pub(crate) fn draw(&self) {
        if let Some(nest) = self.ecology.nest() {
            let strength = (nest.seconds / 9.).clamp(0., 1.);
            let [x, y] = [nest.site.x, nest.site.y];
            draw_circle_lines(
                x,
                y,
                33. + strength * 9.,
                1.7,
                Color::new(0.52, 0.88, 0.73, 0.55),
            );
            draw_circle_lines(
                x,
                y,
                22. + strength * 8.,
                1.,
                Color::new(0.94, 0.80, 0.56, 0.4),
            );
        }
    }
}

/// Keep the current parents and child in the isolated collection even after
/// they leave the active sanctuary. Never overwrite an archived parent profile.
pub(crate) fn retain_family(
    collection: &mut SavedCollection,
    residents: &[Crawler],
    child: &Crawler,
) {
    if let noema_core::GenomeOrigin::Crossbred { parent_a, parent_b } = child.genome.origin {
        for seed in [parent_a, parent_b] {
            if !collection.specimens.iter().any(|b| b.genome.seed == seed) {
                if let Some(parent) = residents.iter().find(|c| c.genome.seed == seed) {
                    collection.specimens.push(parent.to_bundle());
                }
            }
        }
        if !collection
            .specimens
            .iter()
            .any(|b| b.genome.seed == child.genome.seed)
        {
            collection.specimens.push(child.to_bundle());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::GenomeOrigin;

    #[test]
    fn nursery_reopens_its_own_store_but_refuses_unrelated_data() {
        let tmp = std::env::temp_dir().join(format!(
            "noema-grove-nursery-test-{:016x}",
            ::rand::random::<u64>()
        ));
        assert!(isolated_root(&std::env::temp_dir()).is_err());
        let store = isolated_root(&tmp).unwrap();
        assert_eq!(isolated_root(&tmp).unwrap(), store);
        std::fs::remove_dir_all(tmp).unwrap();
    }

    #[test]
    fn grove_birth_creates_real_lineage_and_uses_existing_bundle() {
        let world = World::new(31);
        let shelters = Shelters::new(world);
        let center = shelters.canopies[0].center;
        let at = Vec2::new(center.x, center.y);
        let mut crawlers = [Crawler::from_seed(123, at), Crawler::from_seed(456, at)];
        for crawler in &mut crawlers {
            crawler.profile.age_seconds = 65.;
            crawler.profile.personality.sociability = 0.85;
        }
        assert!(crawlers.iter().all(|c| c.mood_vitality() >= 0.3));
        let mut nursery = GroveNursery::default();
        let mut collection = SavedCollection::default();
        let child = (0..140)
            .find_map(|_| nursery.observe(0.1, &crawlers, world, &shelters, 8, &collection))
            .expect("two willing adults at a sheltered nest produce one descendant");
        let bundle = child.to_bundle();
        let GenomeOrigin::Crossbred { parent_a, parent_b } = bundle.genome.origin else {
            panic!("expected authoritative lineage")
        };
        let mut seeds = [parent_a, parent_b];
        seeds.sort_unstable();
        assert_eq!(seeds, [123, 456]);
        assert!(bundle
            .profile
            .memories
            .iter()
            .any(|m| m.kind == "grove_nursery"));
        retain_family(&mut collection, &crawlers, &child);
        retain_family(&mut collection, &crawlers, &child);
        assert_eq!(collection.specimens.len(), 3);
        collection.active_sanctuary = crawlers
            .iter()
            .chain([&child])
            .map(Crawler::to_active)
            .collect();
        let tmp = std::env::temp_dir().join(format!(
            "noema-grove-nursery-birth-test-{:016x}",
            ::rand::random::<u64>()
        ));
        let store = crate::persistence::PersistenceStore::with_root(isolated_root(&tmp).unwrap());
        store.save_collection(&collection).unwrap();
        let reopened = store.load_collection().unwrap();
        assert_eq!(reopened.specimens.len(), 3);
        assert_eq!(reopened.active_sanctuary.len(), 3);
        let reopened = &reopened.active_sanctuary[2];
        assert_eq!(Some(child.individual_id), reopened.individual_id);
        assert_eq!(bundle.genome, reopened.bundle.genome);
        assert_eq!(bundle.profile, reopened.bundle.profile);
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
