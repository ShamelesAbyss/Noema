//! NOEMA's timing layer: audible cadence, orthogonal to the three pitch meanings.
use crate::Genome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    QuickStart,
    Even,
    LateStart,
}
impl Cadence {
    pub const ALL: [Self; 3] = [Self::QuickStart, Self::Even, Self::LateStart];
    pub fn balance(self) -> f32 {
        match self {
            Self::QuickStart => -0.24,
            Self::Even => 0.,
            Self::LateStart => 0.24,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::QuickStart => "quick-start",
            Self::Even => "even",
            Self::LateStart => "late-start",
        }
    }
}

pub fn classify(gaps: [u16; 2]) -> Option<Cadence> {
    if !gaps.into_iter().all(|ms| (48..=230).contains(&ms)) {
        return None;
    }
    let [first, second] = gaps.map(f32::from);
    let balance = (first - second) / (first + second);
    Cadence::ALL
        .into_iter()
        .find(|c| (c.balance() - balance).abs() <= 0.075)
}

#[derive(Default)]
pub struct Listening {
    balance: f32,
    weight: f32,
}

impl Listening {
    pub fn observe(&mut self, gaps: [u16; 2], strength: f32) {
        let Some(c) = classify(gaps) else {
            return;
        };
        if !strength.is_finite() || !(0.15..=1.0).contains(&strength) {
            return;
        }
        let step = 0.28 * strength;
        self.balance += (c.balance() - self.balance) * step;
        self.weight += (1. - self.weight) * step;
    }

    pub fn inherited(genome: &Genome) -> Cadence {
        let flex = genome.morph.segments.first().map_or(127, |g| g.flex);
        let motion = genome.morph.appendages.first().map_or(127, |a| a.speed);
        let mix = u16::from(flex) + u16::from(motion);
        if mix < 190 {
            Cadence::QuickStart
        } else if mix > 310 {
            Cadence::LateStart
        } else {
            Cadence::Even
        }
    }
    pub fn choose(&self, genome: &Genome) -> Cadence {
        let inherited = Self::inherited(genome).balance();
        let blend = inherited * (1. - 0.9 * self.weight) + self.balance * 0.9;
        Cadence::ALL
            .into_iter()
            .min_by(|a, b| {
                (a.balance() - blend)
                    .abs()
                    .total_cmp(&(b.balance() - blend).abs())
            })
            .unwrap_or(Cadence::Even)
    }
}

/// Optional alternative to ordinary crossbreeding: keep the two existing
/// cadence loci together from one parent, rather than shuffling them
/// independently. The loci also affect physical articulation, so transfer
/// only between matching anatomical roles. No new DNA fields are needed.
pub fn crossbreed_linked_cadence(a: &Genome, b: &Genome, seed: u64) -> Option<Genome> {
    use crate::{microfauna::Form, rng::SplitMix64};
    let form = Form::identify(a)?;
    if Form::identify(b) != Some(form) || a.topology != b.topology {
        return None;
    }
    let role = |g: &Genome| {
        let p = g.morph.appendages.first()?;
        Some((p.kind, p.segment, p.side))
    };
    let loci = |g: &Genome| {
        Some((
            g.morph.segments.first()?.flex,
            g.morph.appendages.first()?.speed,
        ))
    };
    let required_role = role(a)?;
    if role(b)? != required_role {
        return None;
    }
    let (early, late) = (loci(a)?, loci(b)?);
    let (first, second) = if (a.seed, early) <= (b.seed, late) {
        (early, late)
    } else {
        (late, early)
    };
    let inherited = if SplitMix64::mix_u64(seed ^ 0x4341_4E54_5553_0001).is_multiple_of(2) {
        first
    } else {
        second
    };
    let mut child = Genome::crossbreed(a, b, seed);
    if Form::identify(&child) != Some(form) || role(&child)? != required_role {
        return None;
    }
    child.morph.segments.first_mut()?.flex = inherited.0;
    child.morph.appendages.first_mut()?.speed = inherited.1;
    Some(child)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        microfauna::Form,
        phoneme::{self, Cue},
    };
    #[test]
    fn notes_and_mean_duration_survive_all_styles_and_tempo_changes() {
        for nominal in [72, 94, 125, 184] {
            for style in Cadence::ALL {
                let g = Form::Moth.generate(4);
                let mut phrase = phoneme::compose(&g, Cue::Invite, 0.);
                phrase.spacing_ms = nominal;
                let played = phrase.with_cadence(style);
                assert_eq!(played.offset_ms(2), 2 * nominal);
                assert_eq!(classify(played.gaps()), Some(style));
                assert_eq!(played.notes, phrase.notes);
                assert_eq!(phoneme::decode(played.notes), Some(Cue::Invite));
            }
        }
        assert!(classify([90, 113]).is_none());
        assert!(classify([4, 135]).is_none());
    }

    #[test]
    fn identical_genomes_learn_opposite_pacing_without_inheriting_exposure() {
        let g = Form::Ant.generate(311);
        let mut early = Listening::default();
        let mut late = Listening::default();
        let before = Listening::inherited(&g);
        for _ in 0..13 {
            early.observe([76, 124], 0.92);
            late.observe([124, 76], 0.92);
        }
        assert_eq!(early.choose(&g), Cadence::QuickStart);
        assert_eq!(late.choose(&g), Cadence::LateStart);
        assert_eq!(Listening::default().choose(&g), before);
    }
}
