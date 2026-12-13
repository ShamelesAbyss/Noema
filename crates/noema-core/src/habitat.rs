//! Analytic environments. Display tracers and motion sample the same field.
use crate::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Habitat {
    #[default]
    Glass,
    VesperGyre,
    LanternTide,
}

impl Habitat {
    pub fn next(self) -> Self {
        match self {
            Self::Glass => Self::VesperGyre,
            Self::VesperGyre => Self::LanternTide,
            Self::LanternTide => Self::Glass,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Glass => "Still Glass",
            Self::VesperGyre => "Vesper Gyre",
            Self::LanternTide => "Lantern Tide",
        }
    }

    /// Smooth, bounded ambient transport in pixels/second, independent of frame rate.
    pub fn flow(self, pos: Vec2, time: f32) -> Vec2 {
        if !pos.is_finite() || !time.is_finite() {
            return Vec2::ZERO;
        }
        match self {
            Self::Glass => Vec2::ZERO,
            Self::VesperGyre => {
                let center = Vec2::new(160.0 * (0.14 * time).cos(), -135.0);
                let d = (pos - center) / 440.0;
                let radius_sq = d.length_squared();
                if !radius_sq.is_finite() {
                    return Vec2::ZERO;
                }
                d.perp() * (76.0 / (1.0 + radius_sq))
            }
            Self::LanternTide => {
                let x = pos.x / 365.0;
                let y = (pos.y + 140.0) / 245.0;
                let phase = time * 0.7;
                Vec2::new(26.0 * (y - phase).cos(), 17.0 * (x + phase * 0.6).sin())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn habitat_currents_are_distinct_bounded_and_still_glass_is_inert() {
        let sample = Vec2::new(120.0, -5.0);
        assert_eq!(Habitat::Glass.flow(sample, 3.0), Vec2::ZERO);
        assert_ne!(
            Habitat::VesperGyre.flow(sample, 3.0),
            Habitat::LanternTide.flow(sample, 3.0)
        );
        assert_ne!(
            Habitat::LanternTide.flow(sample, 3.0),
            Habitat::LanternTide.flow(sample, 4.0)
        );
        for habitat in [Habitat::VesperGyre, Habitat::LanternTide] {
            for i in -100..=100 {
                let flow = habitat.flow(Vec2::new(i as f32 * 20.0, i as f32 * 16.0), 3.0);
                assert!(flow.is_finite() && flow.length() <= 38.01);
            }
        }
        assert_eq!(
            Habitat::VesperGyre.flow(Vec2::new(f32::NAN, 0.0), 0.0),
            Vec2::ZERO
        );
    }
}
