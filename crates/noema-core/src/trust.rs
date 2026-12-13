//! Per-voice, per-claim evidence. Never inherits or assumes trust from familiarity.
use crate::{
    dialogue::Echo,
    phoneme::{Cue, Heard},
    Vec2,
};

const SLOTS: usize = 8;
const WINDOW: f32 = 2.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Claim {
    Invite,
    Settle,
}

impl Claim {
    pub fn from_cue(cue: Cue) -> Option<Self> {
        match cue {
            Cue::Greet => None,
            Cue::Invite => Some(Self::Invite),
            Cue::Settle => Some(Self::Settle),
        }
    }
    fn index(self) -> usize {
        if self == Self::Invite {
            0
        } else {
            1
        }
    }
    fn cue(self) -> Cue {
        if self == Self::Invite {
            Cue::Invite
        } else {
            Cue::Settle
        }
    }
    fn radius(self) -> f32 {
        if self == Self::Invite {
            95.
        } else {
            38.
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Evidence {
    passed: f32,
    failed: f32,
    samples: u8,
}

#[derive(Clone, Copy, Debug)]
struct Voice {
    id: u64,
    stamp: u64,
    values: [Evidence; 2],
}

#[derive(Default)]
pub struct VoiceTrust {
    voices: [Option<Voice>; SLOTS],
    stamp: u64,
}

impl VoiceTrust {
    pub fn record(&mut self, peer: u64, claim: Claim, pass: bool) {
        self.stamp = self.stamp.saturating_add(1);
        let i = self
            .voices
            .iter()
            .position(|row| row.is_some_and(|r| r.id == peer))
            .or_else(|| self.voices.iter().position(Option::is_none))
            .unwrap_or_else(|| {
                (0..SLOTS)
                    .min_by_key(|&i| self.voices[i].unwrap().stamp)
                    .unwrap_or(0)
            });
        let item = self.voices[i].get_or_insert(Voice {
            id: peer,
            stamp: self.stamp,
            values: [Evidence::default(); 2],
        });
        if item.id != peer {
            *item = Voice {
                id: peer,
                stamp: self.stamp,
                values: [Evidence::default(); 2],
            };
        }
        item.stamp = self.stamp;
        let evidence = &mut item.values[claim.index()];
        evidence.passed = evidence.passed * 0.84 + if pass { 1. } else { 0. };
        evidence.failed = evidence.failed * 0.84 + if pass { 0. } else { 1. };
        evidence.samples = evidence.samples.saturating_add(1);
    }

    fn evidence(&self, peer: u64, claim: Claim) -> Evidence {
        self.voices
            .iter()
            .flatten()
            .find(|row| row.id == peer)
            .map_or(Evidence::default(), |row| row.values[claim.index()])
    }

    pub fn samples(&self, peer: u64, claim: Claim) -> u8 {
        self.evidence(peer, claim).samples
    }

    pub fn estimate(&self, peer: u64, claim: Claim) -> f32 {
        let e = self.evidence(peer, claim);
        (1. + e.passed) / (2. + e.passed + e.failed)
    }

    /// Pitch still decodes identically. Evidence sets only its decision weight.
    pub fn weight(&self, peer: u64, claim: Claim) -> f32 {
        ((self.estimate(peer, claim) - 0.20) / 0.60).clamp(0.05, 1.)
    }

    pub fn temper(&self, peer: u64, heard: Heard) -> Heard {
        let mut heard = heard;
        if let Some(claim) = Claim::from_cue(heard.cue) {
            heard.strength *= self.weight(peer, claim);
        }
        heard
    }

    pub fn temper_echo(&self, peer: u64, mut echo: Echo) -> Echo {
        for claim in [Claim::Invite, Claim::Settle] {
            echo.channels[claim.cue().index()] *= self.weight(peer, claim);
        }
        // Recognizing a voice is not evidence for rendezvous. Familiarity
        // remains available to music and recognition, not as a blanket lure.
        echo.familiarity *= (self.estimate(peer, Claim::Invite) * 2. - 1.).max(0.);
        echo
    }
}

#[derive(Clone, Copy)]
pub struct VoiceTrial {
    pub speaker: u64,
    pub claim: Claim,
    elapsed: f32,
    anchor: Option<Vec2>,
    furthest: f32,
}

pub enum TrialStep {
    Pending,
    Cancelled,
    Measured(bool),
}

impl VoiceTrial {
    pub fn new(speaker: u64, claim: Claim) -> Self {
        Self {
            speaker,
            claim,
            elapsed: 0.,
            anchor: None,
            furthest: 0.,
        }
    }

    pub fn anchor(&self) -> Option<Vec2> {
        self.anchor
    }

    /// Follow the actual speaker's excursion, not the listener's compliance.
    /// Teleports/disappearances are not negative evidence.
    pub fn advance(&mut self, dt: f32, observed_speaker: Option<Vec2>) -> TrialStep {
        let Some(position) = observed_speaker.filter(|v| v.is_finite()) else {
            return TrialStep::Cancelled;
        };
        if !dt.is_finite() || !(0.0..=0.1).contains(&dt) {
            return TrialStep::Cancelled;
        }
        let anchor = *self.anchor.get_or_insert(position);
        let excursion = position.distance(anchor);
        if !excursion.is_finite() || excursion > 640. {
            return TrialStep::Cancelled;
        }
        self.furthest = self.furthest.max(excursion);
        self.elapsed += dt;
        if self.elapsed + 1e-5 >= WINDOW {
            TrialStep::Measured(self.furthest <= self.claim.radius())
        } else {
            TrialStep::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_meaning_reversal_and_bounded_memory_are_independent() {
        let mut book = VoiceTrust::default();
        assert_eq!(book.estimate(7, Claim::Invite), 0.5);
        for _ in 0..12 {
            book.record(7, Claim::Invite, false);
            book.record(7, Claim::Settle, true);
        }
        assert!(book.estimate(7, Claim::Invite) < 0.2);
        assert!(book.estimate(7, Claim::Settle) > 0.8);
        assert_eq!(book.estimate(8, Claim::Invite), 0.5);
        for _ in 0..16 {
            book.record(7, Claim::Invite, true);
        }
        assert!(book.estimate(7, Claim::Invite) > 0.72);
        for id in 8..16 {
            book.record(id, Claim::Invite, true);
        }
        assert_eq!(book.samples(7, Claim::Invite), 0);
    }

    #[test]
    fn returning_to_start_does_not_hide_an_excursion() {
        let mut trial = VoiceTrial::new(3, Claim::Settle);
        for i in 0..19 {
            let x = if i == 8 { 41. } else { 0. };
            assert!(matches!(
                trial.advance(0.1, Some(Vec2::new(x, 0.))),
                TrialStep::Pending
            ));
        }
        assert!(matches!(
            trial.advance(0.1, Some(Vec2::ZERO)),
            TrialStep::Measured(false)
        ));
        assert!(matches!(trial.advance(0.1, None), TrialStep::Cancelled));
    }

    #[test]
    fn same_movement_may_support_invite_but_not_settle() {
        for (claim, pass) in [(Claim::Invite, true), (Claim::Settle, false)] {
            let mut trial = VoiceTrial::new(9, claim);
            for i in 0..19 {
                assert!(matches!(
                    trial.advance(0.1, Some(Vec2::new(i as f32 * 3., 0.))),
                    TrialStep::Pending
                ));
            }
            assert!(
                matches!(trial.advance(0.1,Some(Vec2::new(57.,0.))), TrialStep::Measured(x) if x == pass)
            );
        }
    }
}
