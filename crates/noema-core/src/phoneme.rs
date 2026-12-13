//! Three relative-pitch signals exchanged only inside the Sanctuary.
//! The listener decodes numerical frequencies, never the microphone.
use crate::{behavior::Intent, Genome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Greet,
    Invite,
    Settle,
}

impl Cue {
    pub const ALL: [Self; 3] = [Self::Greet, Self::Invite, Self::Settle];
    pub fn index(self) -> usize {
        match self {
            Self::Greet => 0,
            Self::Invite => 1,
            Self::Settle => 2,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Greet => "greet",
            Self::Invite => "invite",
            Self::Settle => "settle",
        }
    }
    fn intervals(self) -> [f32; 3] {
        match self {
            Self::Greet => [0., 4., 7.],
            Self::Invite => [0., 7., 12.],
            Self::Settle => [0., -3., -7.],
        }
    }
    pub fn encode(self, root: f32) -> [f32; 3] {
        let base = if root.is_finite() {
            root.clamp(145., 440.)
        } else {
            220.
        };
        self.intervals().map(|d| base * 2_f32.powf(d / 12.))
    }
}

pub fn decode(notes: [f32; 3]) -> Option<Cue> {
    if !notes.into_iter().all(|n| (80.0..=900.0).contains(&n)) {
        return None;
    }
    let ratios = notes.map(|n| 12.0 * (n / notes[0]).log2());
    Cue::ALL.into_iter().find(|c| {
        c.intervals()
            .into_iter()
            .zip(ratios)
            .all(|(expected, heard)| (expected - heard).abs() < 0.38)
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phrase {
    pub notes: [f32; 3],
    pub spacing_ms: u16,
    pub swing_ms: i8,
    pub chamber: usize,
}

impl Phrase {
    pub fn with_cadence(mut self, style: crate::rhythm::Cadence) -> Self {
        self.swing_ms = (f32::from(self.spacing_ms.clamp(72, 184)) * style.balance()).round() as i8;
        self
    }

    pub fn offset_ms(self, note: usize) -> u16 {
        let span = self.spacing_ms.clamp(72, 184);
        match note {
            0 => 0,
            1 => (i32::from(span) + i32::from(self.swing_ms)).clamp(48, i32::from(span) * 2 - 48)
                as u16,
            _ => span * 2,
        }
    }

    /// Leave space for the outgoing call to finish before the answer begins.
    pub fn response_start_ms(self) -> u16 {
        self.offset_ms(2).saturating_add(225)
    }

    pub fn gaps(self) -> [u16; 2] {
        let first = self.offset_ms(1);
        [first, self.offset_ms(2) - first]
    }
}

pub fn compose(genome: &Genome, cue: Cue, activation: f32) -> Phrase {
    let hue = genome
        .morph
        .segments
        .iter()
        .fold(0_u32, |a, s| a + u32::from(s.hue));
    let chambers = genome.morph.segments.len().max(1);
    let lift = if activation.is_finite() {
        activation.clamp(-1., 1.)
    } else {
        0.
    };
    let chamber =
        ((genome.seed as usize) ^ hue as usize ^ cue.index() ^ ((lift + 1.) * 9.) as usize)
            % chambers;
    let gene = genome.morph.segments.get(chamber);
    let base = (if genome.sonic.root_freq.is_finite() {
        genome.sonic.root_freq
    } else {
        220.
    }) * (0.94 + gene.map_or(0.15, |g| f32::from(g.inner) * 0.046));
    let body = gene.map_or(0.5, |g| f32::from(g.flex) / 255.);
    let rhythm = if genome.sonic.rhythm_density.is_finite() {
        genome.sonic.rhythm_density.clamp(0., 1.)
    } else {
        0.5
    };
    Phrase {
        notes: cue.encode(base),
        spacing_ms: (118.0 + body * 43.0 - rhythm * 27.0 - lift * 13.0).clamp(72., 184.) as u16,
        swing_ms: 0,
        chamber,
    }
}

/// Short-lived, attenuated context. It can bias a choice, never create a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub cue: Cue,
    pub strength: f32,
}

impl Heard {
    pub fn from_notes(notes: [f32; 3], distance: f32) -> Option<Self> {
        if !distance.is_finite() || !(0.0..=240.0).contains(&distance) {
            return None;
        }
        let strength = 1.0 - distance / 240.;
        if strength < 0.14 {
            return None;
        }
        Some(Self {
            cue: decode(notes)?,
            strength,
        })
    }
    pub fn channels(self) -> [f32; 3] {
        let mut inputs = [0.; 3];
        inputs[self.cue.index()] = if self.strength.is_finite() {
            self.strength.clamp(0., 1.)
        } else {
            0.
        };
        inputs
    }
    pub(crate) fn biases(self) -> [f32; 5] {
        let [greet, invite, settle] = self.channels();
        [
            -0.08 * settle,
            0.24 * invite,
            0.03 * invite,
            0.21 * greet + 0.14 * invite,
            0.35 * settle,
        ]
    }
}

pub fn answer(heard: Heard, intent: Intent, activation: f32) -> Option<Cue> {
    if heard.strength < 0.19 || !activation.is_finite() {
        return None;
    }
    Some(match (heard.cue, intent) {
        (Cue::Settle, _) | (_, Intent::Rest) => Cue::Settle,
        (Cue::Invite, Intent::Explore | Intent::Revisit) => Cue::Invite,
        (Cue::Invite, _) | (_, Intent::Socialize) => Cue::Greet,
        _ if activation > 0.28 => Cue::Invite,
        _ => Cue::Greet,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signals_survive_transposition_and_reject_unrelated_pitches() {
        for note in Cue::ALL {
            for root in [145., 170., 220., 370., 440.] {
                let pitches = note.encode(root);
                assert_eq!(decode(pitches), Some(note));
                assert_eq!(
                    decode([pitches[0], pitches[1] * 1.006, pitches[2] * 0.995]),
                    Some(note)
                );
                assert!(Heard::from_notes(pitches, 241.).is_none());
            }
        }
        assert_eq!(decode([f32::NAN, 300., 390.]), None);
        assert_eq!(decode([211., 211., 211.]), None);
    }

    #[test]
    fn same_message_uses_inherited_pitch_spacing_and_a_real_body_chamber() {
        let g = crate::microfauna::Form::Moth.generate(96);
        let mut b = g.clone();
        b.sonic.root_freq = g.sonic.root_freq * 1.7;
        for s in &mut b.morph.segments {
            s.flex = 255 - s.flex;
        }
        let p = compose(&g, Cue::Invite, -0.25);
        let q = compose(&b, Cue::Invite, -0.25);
        assert!(g.morph.segments.get(p.chamber).is_some());
        assert_eq!(p, compose(&g, Cue::Invite, -0.25));
        assert_ne!(p.notes, q.notes);
        assert_eq!(decode(q.notes), Some(Cue::Invite));
        let h = Heard::from_notes(q.notes, 28.).unwrap();
        assert_eq!(answer(h, Intent::Rest, 0.41), Some(Cue::Settle));
        assert_eq!(answer(h, Intent::Explore, 0.41), Some(Cue::Invite));
    }
}
