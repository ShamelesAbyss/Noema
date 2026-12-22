//! Local dusk return cue for digitally simulated nursery descendants.
//! An imprint is an ordinary bounded profile memory, not a new save schema.
use crate::{
    aetherium::{shelter::Shelters, World},
    OrganismProfile, Vec2,
};

const KIND: &str = "grove_nursery";
const PREFIX: &str = "Born beneath Genesis Grove canopy ";
const MAX_LOOKBACK: usize = 32;
const OUTER_RADIUS: f32 = 375.;
const INNER_RADIUS: f32 = 105.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Imprint {
    world_seed: u64,
    canopy: usize,
}

impl Imprint {
    pub fn at(world: World, shelters: &Shelters, site: Vec2) -> Option<Self> {
        let canopy = shelters.canopies.iter().position(|c| c.center == site)?;
        Some(Self {
            world_seed: world.seed,
            canopy,
        })
    }

    pub fn remember(self, profile: &mut OrganismProfile, timestamp: u64) {
        profile.push_memory(
            timestamp,
            KIND,
            format!(
                "{PREFIX}{} (world {:016X})",
                self.canopy + 1,
                self.world_seed
            ),
        );
    }

    fn parse(detail: &str) -> Option<Self> {
        let (canopy, world) = detail.strip_prefix(PREFIX)?.split_once(" (world ")?;
        let canopy = canopy.parse::<usize>().ok()?.checked_sub(1)?;
        let world = world.strip_suffix(')')?;
        if canopy >= 7 || world.len() != 16 {
            return None;
        }
        Some(Self {
            world_seed: u64::from_str_radix(world, 16).ok()?,
            canopy,
        })
    }

    pub fn read(profile: &OrganismProfile) -> Option<Self> {
        profile
            .memories
            .iter()
            .rev()
            .take(MAX_LOOKBACK)
            .filter(|memory| memory.kind == KIND)
            .find_map(|memory| Self::parse(&memory.detail))
    }

    /// Give mature residents a nearby destination at dusk or night,
    /// but not while they are already under their own canopy.
    pub fn cue(
        self,
        world: World,
        shelters: &Shelters,
        current: Vec2,
        time: f32,
        age_seconds: f64,
    ) -> Option<Vec2> {
        if self.world_seed != world.seed
            || !time.is_finite()
            || !age_seconds.is_finite()
            || age_seconds < 30.
            || world.illumination(time) > 0.30
            || !current.is_finite()
        {
            return None;
        }
        let site = shelters.canopies.get(self.canopy)?.center;
        let distance2 = (site - current).length_squared();
        (INNER_RADIUS * INNER_RADIUS..=OUTER_RADIUS * OUTER_RADIUS)
            .contains(&distance2)
            .then_some(site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Genome, SpecimenBundle};

    #[test]
    fn imprint_reopens_on_same_seed_but_not_another_world() {
        let world = World::new(12);
        let shelters = Shelters::new(world);
        let site = shelters.canopies[1].center;
        let genome = Genome::from_seed(20);
        let mut profile = OrganismProfile::new_for_genome(&genome, 1);
        Imprint::at(world, &shelters, site)
            .unwrap()
            .remember(&mut profile, 2);
        let bundle = SpecimenBundle::new(genome, profile);
        let reopened = SpecimenBundle::from_json_str(&bundle.to_json_pretty().unwrap()).unwrap();
        let imprint = Imprint::read(&reopened.profile).unwrap();
        let near = site + Vec2::new(160., 0.);
        assert_eq!(imprint.cue(world, &shelters, near, 120., 40.), Some(site));
        let other = World::new(13);
        assert!(imprint
            .cue(other, &Shelters::new(other), near, 120., 40.)
            .is_none());
    }

    #[test]
    fn imprint_does_not_force_young_distant_or_daytime_residents() {
        let world = World::new(42);
        let shelters = Shelters::new(world);
        let site = shelters.canopies[0].center;
        let near = site + Vec2::new(160., 0.);
        let far = site + Vec2::new(1300., 0.);
        let imprint = Imprint::at(world, &shelters, site).unwrap();
        assert!(imprint.cue(world, &shelters, site, 120., 80.).is_none());
        assert!(imprint.cue(world, &shelters, far, 120., 80.).is_none());
        assert!(imprint.cue(world, &shelters, near, 120., 7.).is_none());
        assert!(imprint.cue(world, &shelters, near, 0., 80.).is_none());
        assert!(imprint.cue(world, &shelters, near, f32::NAN, 80.).is_none());
    }

    #[test]
    fn malformed_or_old_memory_is_inert() {
        let mut profile = OrganismProfile::new_for_genome(&Genome::from_seed(3), 1);
        for detail in [
            "Born under a Genesis Grove canopy",
            "Born beneath Genesis Grove canopy 0 (world 0000000000000001)",
            "Born beneath Genesis Grove canopy 8 (world 0000000000000001)",
            "Born beneath Genesis Grove canopy 4 (world 99999999999999999)",
        ] {
            profile.push_memory(2, KIND, detail.to_owned());
        }
        assert!(Imprint::read(&profile).is_none());
    }
}
