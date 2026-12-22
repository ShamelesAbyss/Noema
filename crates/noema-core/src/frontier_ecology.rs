//! Experimental digital ecology for isolated Frontier surveys.
//! This model does not read or write profiles, collections, or app settings.
use crate::{Genome, LocomotionStyle, PersonalityVector, SplitMix64};

pub const MAX_RESIDENTS: usize = 8;
const FOUNDERS: usize = 4;
const TRIALS: u64 = 6;
const MATURITY_STEPS: u16 = 3;
const BREED_INTERVAL: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Habitat {
    Open,
    Canopy,
    Channel,
    DeepWater,
    Crystal,
    Thermal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DistrictKey {
    pub seed: u64,
    pub district: u16,
    pub habitat: Habitat,
}

impl DistrictKey {
    fn seed_for(self, index: u8, trial: u64) -> u64 {
        let place = SplitMix64::mix_u64(self.seed ^ 0x875c_3400_79ae_dc17)
            ^ SplitMix64::mix_u64(u64::from(self.district) << 8 | self.habitat as u64);
        SplitMix64::mix_u64(place ^ (u64::from(index) << 32) ^ trial)
    }
}

/// Identity is structural, independent of the generated phenotype or its seed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResidentId {
    pub district: DistrictKey,
    pub ordinal: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditions {
    /// 0 = exposed, 255 = fully sheltered.
    pub shade: u8,
    /// 0 = still, 255 = strong transport.
    pub current: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preference {
    pub shade: u8,
    pub current: u8,
}

impl Preference {
    pub fn from_genome(genome: &Genome) -> Self {
        let personality = PersonalityVector::from_seed_bits(genome.seed);
        let base_shade = (255. * personality.contemplation).round() as u8;
        let base_current = (255. * personality.boldness).round() as u8;
        match genome.locomotion {
            LocomotionStyle::DendriticReach => Self {
                shade: base_shade.saturating_add(67),
                current: base_current / 3,
            },
            LocomotionStyle::SerpentineUndulation | LocomotionStyle::MedusaPulse => Self {
                shade: base_shade,
                current: base_current.saturating_add(69),
            },
            LocomotionStyle::GyroscopicGlide => Self {
                shade: base_shade / 2,
                current: base_current.saturating_add(27),
            },
            _ => Self {
                shade: base_shade,
                current: base_current / 2,
            },
        }
    }

    pub fn fit(self, conditions: Conditions) -> u16 {
        510 - u16::from(self.shade.abs_diff(conditions.shade))
            - u16::from(self.current.abs_diff(conditions.current))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resident {
    pub id: ResidentId,
    pub parents: Option<[ResidentId; 2]>,
    pub generation: u8,
    pub genome: Genome,
    pub preference: Preference,
    born_at: u16,
    ancestors: u8,
}

impl Resident {
    fn related(&self, other: &Self) -> bool {
        let own_bit = 1 << self.id.ordinal;
        let other_bit = 1 << other.id.ordinal;
        self.id == other.id
            || self.ancestors & (other.ancestors | other_bit) != 0
            || other.ancestors & own_bit != 0
    }
}

pub struct Colony {
    key: DistrictKey,
    date: u16,
    residents: Vec<Resident>,
}

impl Colony {
    pub fn new(key: DistrictKey, conditions: Conditions) -> Self {
        let mut residents = Vec::with_capacity(MAX_RESIDENTS);
        for ordinal in 0..FOUNDERS as u8 {
            let genome = (0..TRIALS)
                .map(|trial| Genome::from_seed(key.seed_for(ordinal, trial)))
                .max_by_key(|g| Preference::from_genome(g).fit(conditions))
                .expect("at least one founding trial");
            let preference = Preference::from_genome(&genome);
            residents.push(Resident {
                id: ResidentId {
                    district: key,
                    ordinal,
                },
                parents: None,
                generation: 0,
                genome,
                preference,
                born_at: 0,
                ancestors: 0,
            });
        }
        Self {
            key,
            date: 0,
            residents,
        }
    }

    pub fn residents(&self) -> &[Resident] {
        &self.residents
    }

    /// Observe one caller-controlled step. No wall clock, I/O, actor creation,
    /// or hidden catch-up. Returns at most one newly appended resident ID.
    pub fn observe(&mut self, conditions: Conditions) -> Option<ResidentId> {
        self.date = self.date.saturating_add(1);
        if self.residents.len() >= MAX_RESIDENTS || !self.date.is_multiple_of(BREED_INTERVAL) {
            return None;
        }
        let ready = |r: &Resident| {
            self.date - r.born_at >= MATURITY_STEPS && r.preference.fit(conditions) >= 290
        };
        let mut pair = None;
        for (i, a) in self.residents.iter().enumerate().filter(|(_, a)| ready(a)) {
            for b in self.residents.iter().skip(i + 1).filter(|b| ready(b)) {
                let ids = [a.id, b.id];
                if a.related(b) || self.residents.iter().any(|r| r.parents == Some(ids)) {
                    continue;
                }
                let rank = (
                    a.generation.max(b.generation),
                    a.preference.fit(conditions) + b.preference.fit(conditions),
                );
                if pair.as_ref().is_none_or(|(best, _, _)| rank > *best) {
                    pair = Some((rank, a, b));
                }
            }
        }
        let (_, a, b) = pair?;
        let ordinal = self.residents.len() as u8;
        let id = ResidentId {
            district: self.key,
            ordinal,
        };
        let genome = Genome::crossbreed(&a.genome, &b.genome, self.key.seed_for(ordinal, 8));
        let preference = Preference::from_genome(&genome);
        self.residents.push(Resident {
            id,
            parents: Some([a.id, b.id]),
            generation: a.generation.max(b.generation) + 1,
            genome,
            preference,
            born_at: self.date,
            ancestors: a.ancestors | b.ancestors | (1 << a.id.ordinal) | (1 << b.id.ordinal),
        });
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GenomeOrigin;

    const CANOPY: Conditions = Conditions {
        shade: 190,
        current: 44,
    };
    const KEY: DistrictKey = DistrictKey {
        seed: 190909,
        district: 42,
        habitat: Habitat::Canopy,
    };

    #[test]
    fn deterministic_replay_has_bounded_population_and_checked_parent_ids() {
        let mut a = Colony::new(KEY, CANOPY);
        let mut b = Colony::new(KEY, CANOPY);
        for _ in 0..300 {
            assert_eq!(a.observe(CANOPY), b.observe(CANOPY));
        }
        assert_eq!(a.residents(), b.residents());
        assert!(a.residents().len() <= MAX_RESIDENTS);
        assert!(a.residents().iter().any(|r| r.generation >= 2));
        for (i, r) in a.residents().iter().enumerate() {
            assert_eq!(r.id.ordinal as usize, i);
            if let Some([p, q]) = r.parents {
                let first = &a.residents()[usize::from(p.ordinal)];
                let second = &a.residents()[usize::from(q.ordinal)];
                assert_eq!((first.id, second.id), (p, q));
                assert!(!first.related(second));
                assert!(usize::from(q.ordinal) < i);
                assert_eq!(
                    r.genome.origin,
                    GenomeOrigin::Crossbred {
                        parent_a: first.genome.seed,
                        parent_b: second.genome.seed,
                    }
                );
            }
        }
    }

    #[test]
    fn seed_district_and_habitat_each_change_founding_genomes() {
        let a = Colony::new(KEY, CANOPY);
        let seed = a.residents()[0].genome.seed;
        for key in [
            DistrictKey { seed: 71, ..KEY },
            DistrictKey {
                district: 43,
                ..KEY
            },
            DistrictKey {
                habitat: Habitat::Crystal,
                ..KEY
            },
        ] {
            let b = Colony::new(key, CANOPY);
            assert_ne!(b.residents()[0].id, a.residents()[0].id);
            assert_ne!(b.residents()[0].genome.seed, seed);
        }
    }

    #[test]
    fn parent_selection_changes_with_conditions_instead_of_rewriting_genomes() {
        let mut good = Colony::new(KEY, CANOPY);
        let mut harsh = Colony::new(KEY, CANOPY);
        let contrast = Conditions {
            shade: 0,
            current: 255,
        };
        assert!(good
            .residents()
            .iter()
            .any(|r| r.preference.fit(CANOPY) != r.preference.fit(contrast)));
        let founder_genomes: Vec<_> = good.residents().iter().map(|r| r.genome.clone()).collect();
        for _ in 0..9 {
            good.observe(CANOPY);
            harsh.observe(contrast);
        }
        assert!(good.residents().len() > harsh.residents().len());
        for (i, genome) in founder_genomes.iter().enumerate() {
            assert_eq!(&good.residents()[i].genome, genome);
            assert_eq!(&harsh.residents()[i].genome, genome);
        }
    }
}
