//! Select locomotor mechanics from anatomy, not the origin or save version.
use crate::{microfauna::Form, morph::AppendageClass, BodyTopology, Genome, LocomotionStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gait {
    Airborne,
    Alternating,
    Traveling,
    Retained,
}

impl Gait {
    pub(crate) fn from_genome(genome: &Genome, form: Option<Form>) -> Self {
        if let Some(form) = form {
            return match form {
                Form::Moth | Form::Dragonfly | Form::Gnat => Self::Airborne,
                Form::Centipede => Self::Traveling,
                _ => Self::Alternating,
            };
        }
        let has_wings = genome
            .morph
            .appendages
            .iter()
            .any(|g| g.kind == 10 && g.class() == AppendageClass::Flap);
        let has_feet = genome
            .morph
            .appendages
            .iter()
            .any(|g| g.class() == AppendageClass::Limb);
        if has_wings && genome.locomotion == LocomotionStyle::GyroscopicGlide {
            return Self::Airborne;
        }
        if has_feet {
            if genome.topology == BodyTopology::SerpentineRibbon {
                return Self::Traveling;
            }
            if genome.topology == BodyTopology::ArthropodChain
                || genome.locomotion == LocomotionStyle::ArticulatedGait
            {
                return Self::Alternating;
            }
        }
        Self::Retained
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{propulsion::Propulsion, BodyRig, SpecimenBundle, Vec2};

    #[test]
    fn offspring_and_legacy_select_motion_by_their_actual_articulations() {
        let p = Form::Ant.generate(71);
        let other = Form::Ant.generate(122);
        let mixed = Genome::crossbreed(&p, &other, 905);
        let descendant = mixed.mutate(0.27, 9904);
        for g in [p, other, mixed, descendant] {
            assert_eq!(Gait::from_genome(&g, Form::identify(&g)), Gait::Alternating);
            let mut rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.0);
            let mut step_hits = 0;
            for frame in 0..200 {
                step_hits += rig
                    .update_kinematics(&g, 1. / 60., frame as f32 * 0.06, Vec2::new(63., 0.), 1.)
                    .len();
            }
            assert!(step_hits > 12);
        }
        let raw = include_str!("../tests/fixtures/habitat-v0.4.0.noema.json");
        let historic = SpecimenBundle::from_json_str(raw).expect("historical DNA imports");
        let stored = historic.to_json_pretty().unwrap();
        let g = &historic.genome;
        let mut rig = BodyRig::from_genome(g, Vec2::ZERO, 1.0);
        for i in 0..120 {
            rig.update_kinematics(g, 1. / 60., i as f32 * 0.09, Vec2::new(42., 18.), 1.);
        }
        assert!(rig.nodes.iter().all(|n| n.pos.is_finite()));
        assert_eq!(historic.to_json_pretty().unwrap(), stored);
    }

    #[test]
    fn unmarked_winged_descendant_glides_without_faking_footsteps() {
        let mut g = Form::Dragonfly.generate(112);
        g.glyph_tag = "unmarked".into();
        g.locomotion = LocomotionStyle::GyroscopicGlide;
        assert!(Form::identify(&g).is_none());
        assert_eq!(Gait::from_genome(&g, None), Gait::Airborne);
        let drive = Propulsion::from_genome(&g);
        let mut rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.0);
        let attempts: Vec<_> = (0..120)
            .map(|i| {
                let phase = i as f32 * 0.1;
                assert!(rig
                    .update_kinematics(&g, 1. / 60., phase, Vec2::new(77., 0.), 1.)
                    .is_empty());
                drive.flight_effort(phase)
            })
            .collect();
        assert!(attempts.iter().any(|&v| v > 1.18) && attempts.iter().any(|&v| v < 1.04));
    }
}
