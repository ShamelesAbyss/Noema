//! Sanctuary decision layer. Inputs are saved traits and simulation observations.
use crate::{PersonalityVector, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Drift,
    Explore,
    Revisit,
    Socialize,
    Rest,
    Guided,
}

impl Intent {
    pub fn label(self) -> &'static str {
        match self {
            Self::Drift => "Drifting",
            Self::Explore => "Exploring words",
            Self::Revisit => "Revisiting something familiar",
            Self::Socialize => "Seeking company",
            Self::Rest => "Resting",
            Self::Guided => "Following a waypoint",
        }
    }

    pub fn dwell_seconds(self) -> f32 {
        match self {
            Self::Rest => 2.0,
            Self::Explore | Self::Revisit => 4.5,
            Self::Socialize => 3.5,
            Self::Drift => 5.0,
            Self::Guided => 2.2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Opportunity {
    pub words: bool,
    pub familiar: bool,
    pub familiar_landmark: bool,
    pub neighbor_distance: Option<f32>,
    pub current_speed: f32,
}

pub fn choose(seed: u64, age: f64, personality: PersonalityVector, scene: Opportunity) -> Intent {
    choose_shaped(seed, age, personality, scene, [0.0; 5])
}

pub(crate) fn choose_shaped(
    seed: u64,
    age: f64,
    personality: PersonalityVector,
    scene: Opportunity,
    bias: [f32; 5],
) -> Intent {
    let safe = |x: f32| {
        if x.is_finite() {
            x.clamp(0.0, 1.0)
        } else {
            0.5
        }
    };
    let PersonalityVector {
        curiosity,
        boldness,
        sociability,
        playfulness,
        contemplation,
    } = personality;
    let pace = 17.0 + (seed & 0xf) as f64 * 0.8;
    let offset = ((seed >> 32) & 0xff) as f64 / 256.0;
    let age = if age.is_finite() { age.max(0.0) } else { 0.0 };
    let cycle = ((age / pace + offset) % 1.0) as f32;
    let night = ((cycle - 0.5).abs() * 2.0).powi(3);
    let calm = if scene.current_speed.is_finite() {
        1.0 - (scene.current_speed / 38.0).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let peer = scene
        .neighbor_distance
        .filter(|d| d.is_finite() && *d >= 0.0 && *d <= 460.0);
    let signals = [
        (
            Intent::Drift,
            0.39 + 0.27 * safe(boldness) + 0.18 * safe(playfulness),
        ),
        (
            Intent::Explore,
            if scene.words {
                0.25 + 0.63 * safe(curiosity) + 0.10 * (1.0 - night)
            } else {
                -1.0
            },
        ),
        (
            Intent::Revisit,
            if (scene.words && scene.familiar) || scene.familiar_landmark {
                0.36 + 0.54 * safe(contemplation) + 0.08 * calm
            } else {
                -1.0
            },
        ),
        (
            Intent::Socialize,
            if let Some(d) = peer {
                0.18 + 0.74 * safe(sociability) + 0.07 * (1.0 - d / 460.0)
            } else {
                -1.0
            },
        ),
        (
            Intent::Rest,
            0.07 + 0.29 * safe(contemplation) + night * (0.42 + 0.20 * calm),
        ),
    ];
    signals
        .into_iter()
        .zip(bias)
        .filter_map(|((intent, base), bias)| (base >= 0.0).then_some((intent, base + bias)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(Intent::Drift, |x| x.0)
}

/// Keep company without targeting the exact center of a neighboring body.
pub fn approach_edge(own: Vec2, peer: Vec2, seed: u64) -> Vec2 {
    let normal = (own - peer).normalize_or_zero();
    let normal = if normal == Vec2::ZERO {
        let heading = (seed & 0xff) as f32 * std::f32::consts::TAU / 256.0;
        Vec2::from_angle(heading)
    } else {
        normal
    };
    peer + normal * 102.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_landmark_allows_a_revisit_without_inventing_a_page() {
        let p = PersonalityVector {
            curiosity: 0.05,
            boldness: 0.05,
            sociability: 0.05,
            playfulness: 0.05,
            contemplation: 1.0,
        };
        let alone = Opportunity::default();
        assert_eq!(choose(0, 8.5, p, alone), Intent::Drift);
        assert_eq!(
            choose(
                0,
                8.5,
                p,
                Opportunity {
                    familiar_landmark: true,
                    ..alone
                }
            ),
            Intent::Revisit
        );
    }

    fn neutral() -> PersonalityVector {
        PersonalityVector {
            curiosity: 0.1,
            boldness: 0.1,
            sociability: 0.1,
            playfulness: 0.1,
            contemplation: 0.1,
        }
    }

    #[test]
    fn different_profiles_make_different_choices_in_the_same_habitat() {
        let scene = Opportunity {
            words: true,
            familiar: true,
            familiar_landmark: false,
            neighbor_distance: Some(80.0),
            current_speed: 4.0,
        };
        let seed = 0;
        let time = 8.5;
        assert_eq!(
            choose(
                seed,
                time,
                PersonalityVector {
                    curiosity: 0.98,
                    ..neutral()
                },
                scene
            ),
            Intent::Explore
        );
        assert_eq!(
            choose(
                seed,
                time,
                PersonalityVector {
                    sociability: 0.98,
                    ..neutral()
                },
                scene
            ),
            Intent::Socialize
        );
        assert_eq!(
            choose(
                seed,
                time,
                PersonalityVector {
                    contemplation: 0.90,
                    ..neutral()
                },
                scene
            ),
            Intent::Revisit
        );
    }

    #[test]
    fn age_creates_rest_windows_and_unavailable_targets_are_never_selected() {
        let p = PersonalityVector {
            contemplation: 0.8,
            ..neutral()
        };
        let env = Opportunity {
            familiar: true,
            neighbor_distance: Some(f32::NAN),
            ..Opportunity::default()
        };
        assert_eq!(choose(0, 0.0, p, env), Intent::Rest);
        assert_eq!(choose(0, 8.5, p, env), Intent::Drift);
        assert_eq!(choose(0, 17.0, p, env), Intent::Rest);
        let safe = choose(
            0,
            f64::NAN,
            PersonalityVector {
                curiosity: f32::NAN,
                ..p
            },
            env,
        );
        assert!(matches!(safe, Intent::Drift | Intent::Rest));
    }

    #[test]
    fn coincident_peers_still_get_bounded_separate_waypoints() {
        let peer = Vec2::new(30.0, -20.0);
        for own in [peer, Vec2::ZERO, Vec2::new(150.0, 90.0)] {
            assert!((approach_edge(own, peer, 71).distance(peer) - 102.0).abs() < 0.001);
        }
    }
}
