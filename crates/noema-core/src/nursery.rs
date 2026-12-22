//! Bounded local nursery for synthetic Aetherium organisms.
//!
//! This deliberately stores no save data. The caller records a successful birth through
//! NOEMA's existing specimen/lineage paths and does not simulate while paused.
pub mod home;

use crate::{Genome, Vec2};

pub const MAX_RESIDENTS: usize = 8;
pub const NEST_RADIUS: f32 = 86.;
const PAIR_RADIUS: f32 = 115.;
const NEST_DWELL: f32 = 9.;
const RECOVERY: f32 = 90.;
const MIN_AGE: f64 = 30.;

pub struct Resident<'a, Id> {
    pub id: Id,
    pub genome: &'a Genome,
    pub head: Vec2,
    pub age_seconds: f64,
    pub vitality: f32,
    pub sociability: f32,
}

impl<Id> Resident<'_, Id> {
    fn ready(&self) -> bool {
        self.head.is_finite()
            && self.age_seconds.is_finite()
            && self.age_seconds >= MIN_AGE
            && self.vitality.is_finite()
            && self.vitality >= 0.3
            && self.sociability.is_finite()
            && self.sociability >= 0.25
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nest<Id> {
    pub parents: [Id; 2],
    pub site: Vec2,
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Birth<Id> {
    pub parents: [Id; 2],
    pub site: Vec2,
}

#[derive(Debug)]
pub struct Nursery<Id> {
    nest: Option<Nest<Id>>,
    recovery: f32,
}

impl<Id> Default for Nursery<Id> {
    fn default() -> Self {
        Self {
            nest: None,
            recovery: 0.,
        }
    }
}

impl<Id: Copy + Ord> Nursery<Id> {
    pub fn nest(&self) -> Option<Nest<Id>> {
        self.nest
    }

    pub fn pause(&mut self) {
        self.nest = None;
    }

    /// At most eight residents and seven sheltered sites, with deterministic
    /// candidate ordering and one pending nest. No allocations in the scan.
    pub fn observe(
        &mut self,
        dt: f32,
        residents: &[Resident<'_, Id>],
        sites: &[Vec2],
        capacity: usize,
    ) -> Option<Birth<Id>> {
        if !dt.is_finite() || dt <= 0. {
            return None;
        }
        // Hidden/minimized time cannot be credited as observed courtship.
        let dt = dt.min(0.35);
        self.recovery = (self.recovery - dt).max(0.);
        if self.recovery > 0. || residents.len() >= capacity.min(MAX_RESIDENTS) {
            self.pause();
            return None;
        }

        let mut selected = None::<([Id; 2], Vec2)>;
        for &site in sites.iter().take(7).filter(|p| p.is_finite()) {
            for (i, a) in residents.iter().enumerate() {
                if !a.ready() || (a.head - site).length_squared() > NEST_RADIUS * NEST_RADIUS {
                    continue;
                }
                for b in residents.iter().skip(i + 1) {
                    if !b.ready()
                        || a.id == b.id
                        || (b.head - site).length_squared() > NEST_RADIUS * NEST_RADIUS
                        || (a.head - b.head).length_squared() > PAIR_RADIUS * PAIR_RADIUS
                        || related(a.genome, b.genome)
                    {
                        continue;
                    }
                    let parents = if a.id < b.id {
                        [a.id, b.id]
                    } else {
                        [b.id, a.id]
                    };
                    if self
                        .nest
                        .is_some_and(|n| n.site == site && n.parents == parents)
                    {
                        return self.advance(parents, site, dt);
                    }
                    if selected.is_none_or(|(best, _)| parents < best) {
                        selected = Some((parents, site));
                    }
                }
            }
        }

        self.nest = None;
        let (parents, site) = selected?;
        self.advance(parents, site, dt)
    }

    fn advance(&mut self, parents: [Id; 2], site: Vec2, dt: f32) -> Option<Birth<Id>> {
        let seconds = self.nest.map_or(0., |n| n.seconds) + dt;
        if seconds >= NEST_DWELL {
            self.recovery = RECOVERY;
            self.nest = None;
            Some(Birth { parents, site })
        } else {
            self.nest = Some(Nest {
                parents,
                site,
                seconds,
            });
            None
        }
    }
}

fn related(a: &Genome, b: &Genome) -> bool {
    let [ap, bp] = [crate::lineage::parents(a), crate::lineage::parents(b)];
    a.seed == b.seed
        || ap.contains(&Some(b.seed))
        || bp.contains(&Some(a.seed))
        || ap.iter().flatten().any(|p| bp.contains(&Some(*p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u64, genome: &Genome, x: f32) -> Resident<'_, u64> {
        Resident {
            id,
            genome,
            head: Vec2::new(x, 0.),
            age_seconds: 55.,
            vitality: 0.8,
            sociability: 0.8,
        }
    }

    #[test]
    fn deterministic_shared_nest_and_bounded_cooldown() {
        let [a, b, c] = [1, 2, 3].map(Genome::from_seed);
        let residents = [sample(3, &c, 4.), sample(2, &b, 8.), sample(1, &a, 12.)];
        let mut n = Nursery::default();
        for _ in 0..35 {
            assert!(n.observe(0.25, &residents, &[Vec2::ZERO], 8).is_none());
        }
        assert_eq!(
            n.observe(0.25, &residents, &[Vec2::ZERO], 8),
            Some(Birth {
                parents: [1, 2],
                site: Vec2::ZERO,
            })
        );
        assert!(n.nest().is_none());
        for _ in 0..300 {
            assert!(n.observe(0.25, &residents, &[Vec2::ZERO], 8).is_none());
        }
    }

    #[test]
    fn movement_interruption_capacity_and_frame_hitches_cannot_skip_dwell() {
        let [a, b] = [10, 20].map(Genome::from_seed);
        let mut n = Nursery::default();
        let together = [sample(1, &a, 0.), sample(2, &b, 20.)];
        let away = [sample(1, &a, 0.), sample(2, &b, 220.)];
        assert!(n.observe(900., &together, &[Vec2::ZERO], 8).is_none());
        assert!(n.nest().unwrap().seconds < 1.);
        assert!(n.observe(0.25, &away, &[Vec2::ZERO], 8).is_none());
        assert!(n.nest().is_none());
        assert!(n.observe(0.25, &together, &[Vec2::ZERO], 2).is_none());
        assert!(n.nest().is_none());
        assert!(n.observe(f32::NAN, &together, &[Vec2::ZERO], 8).is_none());
        assert!(n.nest().is_none());
    }

    #[test]
    fn no_clones_parent_child_siblings_or_juveniles() {
        let [a, b] = [11, 12].map(Genome::from_seed);
        let c = Genome::crossbreed(&a, &b, 13);
        let sibling = Genome::crossbreed(&a, &b, 14);
        let mut juvenile = sample(5, &b, 20.);
        juvenile.age_seconds = 4.;
        for residents in [
            [sample(1, &a, 0.), sample(2, &a, 20.)],
            [sample(1, &a, 0.), sample(3, &c, 20.)],
            [sample(3, &c, 0.), sample(4, &sibling, 20.)],
            [sample(1, &a, 0.), juvenile],
        ] {
            let mut n = Nursery::default();
            assert!(n.observe(0.25, &residents, &[Vec2::ZERO], 8).is_none());
            assert!(n.nest().is_none());
        }
    }
}
