//! Bounded observed outcomes for a specific claim by a persistent specimen.
//! Not a social bond, acoustic identity detector, or inheritable trait.
use crate::individual::IndividualId;
use noema_core::trust::Claim;
use serde::{Deserialize, Serialize};

const LIMIT: usize = 8;
pub(crate) const RETENTION: f64 = 600.;
const WINDOW: u8 = 8;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Samples {
    count: u8,
    pass_bits: u8,
    last_age: f64,
}

impl Samples {
    fn valid(self, age: f64) -> bool {
        (1..=WINDOW).contains(&self.count)
            && (u16::from(self.pass_bits) >> self.count) == 0
            && (0. ..=age).contains(&self.last_age)
    }

    fn weight(self, age: f64) -> Option<f32> {
        let elapsed = age - self.last_age;
        (0. ..RETENTION)
            .contains(&elapsed)
            .then_some((1. - elapsed / RETENTION) as f32)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    who: IndividualId,
    claims: [Option<Samples>; 2],
}

impl Source {
    fn latest(self) -> f64 {
        self.claims
            .into_iter()
            .flatten()
            .map(|x| x.last_age)
            .fold(0., f64::max)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witness {
    sources: [Option<Source>; LIMIT],
}

fn index(claim: Claim) -> usize {
    match claim {
        Claim::Invite => 0,
        Claim::Settle => 1,
    }
}

impl Witness {
    pub(crate) fn is_empty(&self) -> bool {
        self.sources.iter().all(Option::is_none)
    }

    pub(crate) fn validate(&self, owner: Option<IndividualId>, age: f64) -> bool {
        self.sources.iter().enumerate().all(|(i, src)| {
            src.is_none_or(|src| {
                src.who.valid()
                    && owner.is_some_and(|o| o != src.who)
                    && src.claims.iter().any(Option::is_some)
                    && src.claims.iter().flatten().all(|x| x.valid(age))
                    && self.sources[..i].iter().flatten().all(|x| x.who != src.who)
            })
        })
    }

    pub(crate) fn remember(
        &mut self,
        owner: IndividualId,
        who: IndividualId,
        claim: Claim,
        pass: bool,
        age: f64,
    ) {
        if who == owner || !who.valid() || !age.is_finite() || age < 0. {
            return;
        }
        let slot = self
            .sources
            .iter()
            .position(|src| src.is_some_and(|src| src.who == who))
            .or_else(|| self.sources.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                self.sources
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| a.unwrap().latest().total_cmp(&b.unwrap().latest()))
                    .unwrap()
                    .0
            });
        if self.sources[slot].is_some_and(|src| src.latest() > age) {
            return;
        }
        if !self.sources[slot].is_some_and(|src| src.who == who) {
            self.sources[slot] = Some(Source {
                who,
                claims: [None; 2],
            });
        }
        let samples = &mut self.sources[slot].as_mut().unwrap().claims[index(claim)];
        let previous = samples.filter(|s| s.weight(age).is_some());
        *samples = Some(Samples {
            count: previous.map_or(1, |s| (s.count + 1).min(WINDOW)),
            pass_bits: (previous.map_or(0, |s| s.pass_bits) << 1) | u8::from(pass),
            last_age: age,
        });
    }

    pub(crate) fn estimate(&self, who: IndividualId, claim: Claim, age: f64) -> Option<(f32, u8)> {
        let src = self.sources.iter().flatten().find(|s| s.who == who)?;
        let samples = src.claims[index(claim)]?;
        let weight = samples.weight(age)?;
        let confidence =
            (1. + samples.pass_bits.count_ones() as f32) / (2. + f32::from(samples.count));
        Some((0.5 + (confidence - 0.5) * weight, samples.count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rolling_evidence_can_reverse_and_is_separate_and_bounded() {
        let owner = IndividualId::fresh();
        let peer = IndividualId::fresh();
        let mut w = Witness::default();
        for t in 0..9 {
            w.remember(owner, peer, Claim::Invite, false, f64::from(t));
        }
        w.remember(owner, peer, Claim::Settle, true, 8.);
        let (p, n) = w.estimate(peer, Claim::Invite, 8.).unwrap();
        assert!(n == 8 && (p - 0.1).abs() < 1e-6);
        assert!(w.estimate(peer, Claim::Settle, 8.).unwrap().0 > 0.6);
        for t in 9..17 {
            w.remember(owner, peer, Claim::Invite, true, f64::from(t));
        }
        let (p, n) = w.estimate(peer, Claim::Invite, 16.).unwrap();
        assert!(n == 8 && (p - 0.9).abs() < 1e-6);
        assert_eq!(w.estimate(peer, Claim::Invite, 616.), None);
        for t in 20..29 {
            w.remember(
                owner,
                IndividualId::fresh(),
                Claim::Invite,
                true,
                f64::from(t),
            );
        }
        assert_eq!(w.sources.iter().flatten().count(), LIMIT);
        assert_eq!(w.estimate(peer, Claim::Settle, 29.), None);
        assert!(w.validate(Some(owner), 29.));
        assert!(!w.validate(Some(owner), 0.));
    }
}
