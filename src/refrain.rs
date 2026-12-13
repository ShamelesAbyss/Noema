//! Bounded directed record of completed replies, separate from auditory cues and claim trust.
use crate::individual::IndividualId;
use serde::{Deserialize, Serialize};

const CAPACITY: usize = 8;
const MAX_REPLIES: u8 = 8;
pub(crate) const RETENTION: f64 = 600.;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trace {
    peer: IndividualId,
    last_age: f64,
    replies: u8,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refrain {
    traces: [Option<Trace>; CAPACITY],
}

impl Refrain {
    pub fn is_empty(&self) -> bool {
        self.traces.iter().all(Option::is_none)
    }

    pub fn validate(&self, owner: Option<IndividualId>, age: f64) -> bool {
        if self.is_empty() {
            return true;
        }
        let Some(owner) = owner else { return false };
        self.traces.iter().enumerate().all(|(i, slot)| {
            slot.is_none_or(|t| {
                t.peer.valid()
                    && t.peer != owner
                    && (1..=MAX_REPLIES).contains(&t.replies)
                    && (0. ..=age).contains(&t.last_age)
                    && self.traces[..i]
                        .iter()
                        .flatten()
                        .all(|earlier| earlier.peer != t.peer)
            })
        })
    }

    fn active(&self, peer: IndividualId, age: f64) -> Option<Trace> {
        self.traces
            .iter()
            .flatten()
            .find(|t| t.peer == peer && (0. ..RETENTION).contains(&(age - t.last_age)))
            .copied()
    }

    pub fn answered(&mut self, owner: IndividualId, peer: IndividualId, age: f64) {
        if owner == peer || !peer.valid() || !age.is_finite() || age < 0. {
            return;
        }
        let previous = self.active(peer, age);
        let index = self
            .traces
            .iter()
            .position(|slot| slot.is_some_and(|t| t.peer == peer))
            .or_else(|| self.traces.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                self.traces
                    .iter()
                    .enumerate()
                    .filter_map(|(i, slot)| slot.map(|t| (i, t.last_age)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(0, |(i, _)| i)
            });
        if self.traces[index].is_some_and(|t| t.last_age > age) {
            return;
        }
        self.traces[index] = Some(Trace {
            peer,
            last_age: age,
            replies: previous.map_or(1, |t| t.replies.saturating_add(1).min(MAX_REPLIES)),
        });
    }

    pub fn strength(&self, peer: IndividualId, age: f64) -> f32 {
        let Some(t) = self.active(peer, age).filter(|t| t.replies >= 3) else {
            return 0.;
        };
        let freshness = (1. - (age - t.last_age) / RETENTION) as f32;
        (f32::from(t.replies) * 0.12).min(0.48) * freshness
    }

    pub fn active_partners(&self, age: f64) -> usize {
        self.traces
            .iter()
            .flatten()
            .filter(|t| self.strength(t.peer, age) > 0.)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn evidence_is_bounded_asymmetric_ages_and_saturates() {
        let owner = IndividualId::fresh();
        let known = IndividualId::fresh();
        let mut ledger = Refrain::default();
        for i in 0..100 {
            ledger.answered(owner, known, f64::from(i));
        }
        assert_eq!(ledger.active(known, 99.).unwrap().replies, MAX_REPLIES);
        assert!(ledger.strength(known, 200.) < ledger.strength(known, 99.));
        assert_eq!(ledger.active_partners(699.), 0);
        ledger.answered(owner, known, 700.);
        assert_eq!(ledger.active(known, 700.).unwrap().replies, 1);
        for i in 1..=CAPACITY {
            ledger.answered(owner, IndividualId::fresh(), 700. + i as f64);
        }
        assert_eq!(ledger.traces.iter().flatten().count(), CAPACITY);
        assert!(ledger.active(known, 710.).is_none());
        assert!(ledger.validate(Some(owner), 710.));
        assert!(!ledger.validate(None, 710.));
        assert!(!ledger.validate(Some(owner), 600.));
    }
}
