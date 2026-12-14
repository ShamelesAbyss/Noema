//! A compact, world-local record of which individual actually encountered a site.
//! No article contents, transient audio handles, or genome changes are stored.
use crate::individual::IndividualId;
use macroquad::prelude::Vec2;
use serde::{Deserialize, Serialize};

const MAX_MARKS: usize = 96;
const MAX_NEARBY: f32 = 420.;
const MIN_NEARBY: f32 = 88.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    individual: IndividualId,
    site: u64,
    visits: u16,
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

    pub fn record(&mut self, id: IndividualId, site: u64) -> u16 {
        if !id.valid() || site == 0 {
            return 0;
        }
        let visits = if let Some(i) = self
            .0
            .iter()
            .position(|m| m.individual == id && m.site == site)
        {
            self.0.remove(i).visits.saturating_add(1)
        } else {
            if self.0.len() == MAX_MARKS {
                self.0.remove(0);
            }
            1
        };
        self.0.push(Mark {
            individual: id,
            site,
            visits,
        });
        visits
    }

    pub fn nearby(
        &self,
        id: IndividualId,
        head: Vec2,
        locate: impl Fn(u64) -> Option<Vec2>,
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
                    .then_some((m.site, p, d, m.visits))
            })
            // Repeated visits modestly favor a stone over an equally near alternative.
            .min_by(|a, b| {
                let cost = |d: f32, visits: u16| d.sqrt() - 9. * f32::from(visits.min(4));
                cost(a.2, a.3).total_cmp(&cost(b.2, b.3))
            })
            .map(|(site, position, _, _)| (site, position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familiarity_is_individual_local_bounded_and_round_trips() {
        let (a, b) = (IndividualId::fresh(), IndividualId::fresh());
        let mut book = Waymarks::default();
        assert_eq!(book.record(a, 11), 1);
        assert_eq!(book.record(a, 11), 2);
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
            reopened.record(b, site);
        }
        assert_eq!(reopened.0.len(), MAX_MARKS);
        assert_eq!(reopened.visits(a, 11), 0);
        assert!(reopened.valid());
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
