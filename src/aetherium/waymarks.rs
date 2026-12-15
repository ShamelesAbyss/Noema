//! A compact, world-local record of which individual actually encountered a site.
//! No article contents, transient audio handles, or genome changes are stored.
use crate::individual::IndividualId;
use macroquad::prelude::Vec2;
use serde::{Deserialize, Serialize};

const MAX_MARKS: usize = 96;
const MAX_NEARBY: f32 = 420.;
const MIN_NEARBY: f32 = 88.;
const MAX_IMPRINT: i8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Encounter {
    Strain,
    #[default]
    Neutral,
    Ease,
}

impl Encounter {
    pub(crate) fn from_exposure(mean: f32) -> Self {
        if mean >= 0.15 {
            Self::Ease
        } else if mean <= -0.15 {
            Self::Strain
        } else {
            Self::Neutral
        }
    }

    pub(crate) fn sensation(shade: f32, flow: f32, contemplation: f32, boldness: f32) -> f32 {
        let unit = |n: f32| if n.is_finite() { n.clamp(0., 1.) } else { 0. };
        let calm = unit(contemplation);
        let bold = unit(boldness);
        (unit(shade) * (0.7 + 0.3 * calm) + unit(flow / 28.) * (0.7 * bold - 0.5 * calm - 0.2))
            .clamp(-1., 1.)
    }
}

fn zero(value: &i8) -> bool {
    *value == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    individual: IndividualId,
    site: u64,
    visits: u16,
    #[serde(default, skip_serializing_if = "zero")]
    imprint: i8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Waymarks(Vec<Mark>);

impl Waymarks {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn valid(&self) -> bool {
        self.0.len() <= MAX_MARKS
            && self.0.iter().enumerate().all(|(index, mark)| {
                mark.individual.valid()
                    && mark.site != 0
                    && mark.visits != 0
                    && (-MAX_IMPRINT..=MAX_IMPRINT).contains(&mark.imprint)
                    && !self.0[..index].iter().any(|before| {
                        before.individual == mark.individual && before.site == mark.site
                    })
            })
    }

    pub fn visits(&self, id: IndividualId, site: u64) -> u16 {
        self.0
            .iter()
            .find(|m| m.individual == id && m.site == site)
            .map_or(0, |m| m.visits)
    }

    pub(crate) fn imprint(&self, id: IndividualId, site: u64) -> i8 {
        self.0
            .iter()
            .find(|m| m.individual == id && m.site == site)
            .map_or(0, |m| m.imprint)
    }

    pub(crate) fn record(&mut self, id: IndividualId, site: u64, experience: Encounter) -> u16 {
        if !id.valid() || site == 0 {
            return 0;
        }
        let (visits, imprint) = if let Some(i) = self
            .0
            .iter()
            .position(|m| m.individual == id && m.site == site)
        {
            let prior = self.0.remove(i);
            (prior.visits.saturating_add(1), prior.imprint)
        } else {
            if self.0.len() == MAX_MARKS {
                self.0.remove(0);
            }
            (1, 0)
        };
        let imprint = match experience {
            Encounter::Ease => imprint.saturating_add(1).min(MAX_IMPRINT),
            Encounter::Strain => imprint.saturating_sub(1).max(-MAX_IMPRINT),
            Encounter::Neutral => imprint,
        };
        self.0.push(Mark {
            individual: id,
            site,
            visits,
            imprint,
        });
        visits
    }

    pub fn nearby(
        &self,
        id: IndividualId,
        head: Vec2,
        locate: impl Fn(u64) -> Option<Vec2>,
    ) -> Option<(u64, Vec2)> {
        self.nearby_with_hint(id, head, locate, None)
    }

    pub(crate) fn nearby_with_hint(
        &self,
        id: IndividualId,
        head: Vec2,
        locate: impl Fn(u64) -> Option<Vec2>,
        hint: Option<u64>,
    ) -> Option<(u64, Vec2)> {
        self.0
            .iter()
            .rev()
            .filter(|m| m.individual == id)
            .filter_map(|m| {
                let p = locate(m.site)?;
                let d = p.distance_squared(head);
                (MIN_NEARBY.powi(2)..=MAX_NEARBY.powi(2))
                    .contains(&d)
                    .then_some((m.site, p, d, m.visits, m.imprint))
            })
            // Repetition alone cannot outweigh four contrary experiences.
            .min_by(|a, b| {
                let cost = |site, d: f32, visits: u16, imprint: i8| {
                    let signal = if hint == Some(site) && imprint > 0 {
                        super::chorus::SALIENCE
                    } else {
                        0.
                    };
                    d.sqrt() - 9. * f32::from(visits.min(4)) - 14. * f32::from(imprint) - signal
                };
                cost(a.0, a.2, a.3, a.4).total_cmp(&cost(b.0, b.2, b.3, b.4))
            })
            .map(|(site, position, _, _, _)| (site, position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familiarity_is_individual_local_bounded_and_round_trips() {
        let (a, b) = (IndividualId::fresh(), IndividualId::fresh());
        let mut book = Waymarks::default();
        assert_eq!(book.record(a, 11, Encounter::Neutral), 1);
        assert_eq!(book.record(a, 11, Encounter::Neutral), 2);
        assert_eq!(book.visits(b, 11), 0);
        let book_bytes = serde_json::to_vec(&book).unwrap();
        let mut reopened: Waymarks = serde_json::from_slice(&book_bytes).unwrap();
        assert!(reopened.valid());
        let locate = |site| (site == 11).then_some(Vec2::new(150., 0.));
        assert_eq!(reopened.nearby(a, Vec2::ZERO, locate).unwrap().0, 11);
        assert!(reopened.nearby(b, Vec2::ZERO, locate).is_none());
        assert!(reopened.nearby(a, Vec2::new(150., 0.), locate).is_none());
        assert!(reopened.nearby(a, Vec2::ZERO, |_| None).is_none());
        for site in 12..128 {
            reopened.record(b, site, Encounter::Neutral);
        }
        assert_eq!(reopened.0.len(), MAX_MARKS);
        assert_eq!(reopened.visits(a, 11), 0);
        assert!(reopened.valid());
    }

    #[test]
    fn equal_visit_counts_can_produce_different_route_choices() {
        let a = IndividualId::fresh();
        let mut book = Waymarks::default();
        let locate = |site| match site {
            11 => Some(Vec2::new(155., 0.)),
            12 => Some(Vec2::new(-155., 0.)),
            _ => None,
        };
        for _ in 0..8 {
            book.record(a, 11, Encounter::Ease);
            book.record(a, 12, Encounter::Strain);
        }
        assert_eq!((book.visits(a, 11), book.visits(a, 12)), (8, 8));
        assert_eq!((book.imprint(a, 11), book.imprint(a, 12)), (4, -4));
        assert_eq!(book.nearby(a, Vec2::ZERO, locate).unwrap().0, 11);
        let bytes = serde_json::to_vec(&book).unwrap();
        let restored: Waymarks = serde_json::from_slice(&bytes).unwrap();
        assert!(restored.valid());
        assert_eq!(restored.nearby(a, Vec2::ZERO, locate).unwrap().0, 11);
        for _ in 0..8 {
            book.record(a, 11, Encounter::Strain);
            book.record(a, 12, Encounter::Ease);
        }
        assert_eq!(book.nearby(a, Vec2::ZERO, locate).unwrap().0, 12);
    }

    #[test]
    fn same_current_is_not_same_experience() {
        let at = |calm, bold| Encounter::from_exposure(Encounter::sensation(0., 28., calm, bold));
        assert_eq!(at(1., 0.), Encounter::Strain);
        assert_eq!(at(0., 1.), Encounter::Ease);
        assert_eq!(
            Encounter::from_exposure(Encounter::sensation(f32::NAN, f32::INFINITY, 1., 0.)),
            Encounter::Neutral
        );
        assert_eq!(
            Encounter::from_exposure(Encounter::sensation(1., 0., 1., 0.)),
            Encounter::Ease
        );
    }

    #[test]
    fn legacy_mark_defaults_to_zero_without_rewriting_its_shape() {
        let who = IndividualId::fresh();
        let legacy = serde_json::json!([{"individual":who,"site":17,"visits":2}]);
        let mut book: Waymarks = serde_json::from_value(legacy.clone()).unwrap();
        assert!(book.valid());
        assert_eq!(book.imprint(who, 17), 0);
        assert_eq!(serde_json::to_value(&book).unwrap(), legacy);
        book.0[0].imprint = 5;
        assert!(!book.valid());
    }

    #[test]
    fn absent_book_preserves_existing_save_shape() {
        let mut value = serde_json::to_value(crate::aetherium::Memory::default()).unwrap();
        let previous = value.as_object_mut().unwrap();
        assert!(!previous.contains_key("waymarks"));
        let restored: crate::aetherium::Memory = serde_json::from_value(value).unwrap();
        assert!(restored.waymarks.is_empty());
        assert!(restored.valid());
    }
}
