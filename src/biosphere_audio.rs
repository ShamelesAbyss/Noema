//! Audible, actual Wilds events through the existing routed native stream and
//! EIDOLITH RESONANCE. This is a small event mixer, not another audio device.
use crate::audio::{NodeSoundKind, SoundEngine};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{shelter::Shelters, World},
    genome::SonicGenome,
};

const AUDIBLE_RADIUS: f32 = 440.;
const GLOBAL_GAP: f32 = 0.32;
const MAX_PULSES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Graze,
    Strike,
    Scavenge,
    Hatch,
}

impl Kind {
    fn shape(self) -> (NodeSoundKind, usize, f32, f32, usize) {
        // One sound owns one cue: low impact, bright hatch bell, soft forage
        // textures. Pitch and timbre still derive from the real actor's DNA.
        match self {
            Self::Graze => (NodeSoundKind::SpineChamber, 2, 0.42, 0.60, 0),
            Self::Strike => (NodeSoundKind::WordShatter, 0, 0.74, 0.66, 1),
            Self::Scavenge => (NodeSoundKind::TentacleBead, 1, 0.32, 0.78, 2),
            Self::Hatch => (NodeSoundKind::ResonantKey, 4, 0.61, 1.0, 3),
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Graze | Self::Scavenge => 0,
            Self::Strike => 1,
            Self::Hatch => 2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pulse {
    pub(crate) kind: Kind,
    pub(crate) at: Vec2,
    pub(crate) sonic: SonicGenome,
    /// Actual quantity normalized by the event producer; a sighting alone
    /// must not produce a successful feeding / strike sound.
    pub(crate) strength: f32,
}

#[derive(Default)]
pub(crate) struct Mixer {
    global_gap: f32,
    lane_gap: [f32; 4],
}

struct Audible {
    pulse: Pulse,
    intensity: f32,
    pan: f32,
}

fn audibility(pulse: Pulse, center: Vec2, half_view: Vec2) -> Option<Audible> {
    if !pulse.at.is_finite()
        || !center.is_finite()
        || !half_view.is_finite()
        || half_view.min_element() <= 0.
        || !pulse.strength.is_finite()
        || pulse.strength <= 0.
    {
        return None;
    }
    let delta = pulse.at - center;
    let relative = delta / half_view;
    let distance = delta.length();
    if relative.abs().max_element() > 1. || distance >= AUDIBLE_RADIUS {
        return None;
    }
    let fade = (1. - distance / AUDIBLE_RADIUS).powi(2);
    let intensity = pulse.kind.shape().2 * pulse.strength.clamp(0., 1.).sqrt() * fade;
    // SoundEngine has a low velocity floor. Drop faint notes before that
    // floor rather than amplifying unrelated events on the distant edge.
    if intensity < 0.15 {
        return None;
    }
    Some(Audible {
        pulse,
        intensity,
        pan: relative.x.clamp(-0.95, 0.95),
    })
}

impl Mixer {
    fn step(&mut self, dt: f32) {
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.125)
        } else {
            0.
        };
        self.global_gap = (self.global_gap - dt).max(0.);
        for gap in &mut self.lane_gap {
            *gap = (*gap - dt).max(0.);
        }
    }

    fn select(
        &mut self,
        center: Vec2,
        half_view: Vec2,
        pulses: impl IntoIterator<Item = Pulse>,
    ) -> Option<Audible> {
        if self.global_gap > 0. {
            return None;
        }
        let chosen = pulses
            .into_iter()
            .take(MAX_PULSES)
            .filter(|pulse| self.lane_gap[pulse.kind.shape().4] == 0.)
            .filter_map(|pulse| audibility(pulse, center, half_view))
            .max_by(|a, b| {
                a.pulse
                    .kind
                    .priority()
                    .cmp(&b.pulse.kind.priority())
                    .then(a.intensity.total_cmp(&b.intensity))
            })?;
        let (_, _, _, gap, lane) = chosen.pulse.kind.shape();
        self.lane_gap[lane] = gap;
        self.global_gap = GLOBAL_GAP;
        Some(chosen)
    }

    pub(crate) fn play_frame(
        &mut self,
        audio: &SoundEngine,
        habitat: (World, &Shelters),
        center: Vec2,
        half_view: Vec2,
        dt: f32,
        pulses: impl IntoIterator<Item = Pulse>,
    ) {
        self.step(dt);
        if !audio.output_available() {
            // Do not retain events during focus loss, pause, or device change.
            return;
        }
        if let Some(note) = self.select(center, half_view, pulses) {
            let to_core = |p: Vec2| noema_core::Vec2::new(p.x, p.y);
            let path = crate::terrain_acoustics::waystone_path(
                habitat.0,
                habitat.1,
                to_core(note.pulse.at),
                to_core(center),
            );
            let (voice, pitch, _, _, _) = note.pulse.kind.shape();
            audio.play_spatial_waystone(
                voice,
                &note.pulse.sonic,
                pitch,
                note.pan,
                note.intensity,
                path,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::microfauna::Form;

    fn pulse(kind: Kind, at: Vec2, strength: f32) -> Pulse {
        Pulse {
            kind,
            at,
            sonic: Form::Moth.generate(117).sonic,
            strength,
        }
    }

    #[test]
    fn offscreen_inaudible_invalid_and_unrealized_events_cannot_sound() {
        let center = Vec2::ZERO;
        let view = vec2(320., 150.);
        for (at, strength) in [
            (vec2(10., 153.), 1.),
            (vec2(322., 0.), 1.),
            (vec2(f32::NAN, 0.), 1.),
            (Vec2::ZERO, f32::INFINITY),
            (Vec2::ZERO, 0.),
        ] {
            assert!(audibility(pulse(Kind::Strike, at, strength), center, view).is_none());
        }
        let close = audibility(pulse(Kind::Strike, vec2(30., 0.), 0.9), center, view).unwrap();
        let farther = audibility(pulse(Kind::Strike, vec2(-150., 0.), 0.9), center, view).unwrap();
        assert!(close.intensity > farther.intensity);
        assert!(close.pan > 0. && farther.pan < 0.);
    }

    #[test]
    fn bounded_mixer_prioritizes_rare_events_without_replaying_them() {
        let mut mixer = Mixer::default();
        let (center, view) = (Vec2::ZERO, Vec2::splat(250.));
        let events = [
            pulse(Kind::Graze, center, 0.8),
            pulse(Kind::Strike, center, 0.8),
            pulse(Kind::Scavenge, center, 0.8),
            pulse(Kind::Hatch, center, 0.8),
        ];
        assert_eq!(
            mixer.select(center, view, events).unwrap().pulse.kind,
            Kind::Hatch
        );
        assert!(mixer.select(center, view, events).is_none());
        for _ in 0..3 {
            mixer.step(0.125);
        }
        assert!(mixer.select(center, view, []).is_none());
        assert_eq!(
            mixer.select(center, view, events).unwrap().pulse.kind,
            Kind::Strike
        );
        for _ in 0..10 {
            mixer.step(0.125);
        }
        assert_eq!(
            mixer.select(center, view, events).unwrap().pulse.kind,
            Kind::Hatch
        );
    }
}
