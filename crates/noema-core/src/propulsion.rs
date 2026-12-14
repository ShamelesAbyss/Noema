//! Stateless movement actuators derived from stored morphology.
//! Units are visual simulation pixels and seconds, not physical measurements.
use crate::{expression::Expression, morph::AppendageClass, Genome, LocomotionStyle, Vec2};

/// Phenotype measured once when a specimen enters the Sanctuary.
/// Neither the old genome nor its serialized representation is rewritten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Propulsion {
    style: LocomotionStyle,
    inertia: f32,
    traction: f32,
    thrust: f32,
    sweep: f32,
    bias: f32,
    wings: [Option<crate::morph::AppendageGene>; 4],
}

impl Propulsion {
    pub fn from_genome(genome: &Genome) -> Self {
        let mut area = 0.0_f32;
        let mut load = 0.0_f32;
        let mut flexibility = 0.0_f32;
        for segment in &genome.morph.segments {
            let surface = segment.width_px() * segment.length_px();
            area += surface;
            load += surface * (0.25 + 0.75 * f32::from(segment.density.min(3)) / 3.0);
            flexibility += surface * f32::from(segment.flex) / 255.0;
        }
        let normalizer = area.max(1.0);
        let inertia = if area > 0.0 {
            (load / normalizer).clamp(0.25, 1.0)
        } else {
            0.5
        };
        let bend = flexibility / normalizer;
        let mut total = 0.0_f32;
        let mut feet = 0.0_f32;
        let mut flaps = 0.0_f32;
        let mut chains = 0.0_f32;
        let mut sided = 0.0_f32;
        for gene in &genome.morph.appendages {
            let reach = gene.length_px() * gene.physical_count() as f32;
            total += reach;
            match gene.class() {
                AppendageClass::Limb => feet += reach,
                AppendageClass::Flap => flaps += reach * Expression::from_gene(gene).surface(),
                AppendageClass::Chain => chains += reach,
            }
            sided += match gene.side % 4 {
                0 => -reach,
                1 => reach,
                _ => 0.0,
            };
        }
        let norm = total.max(1.0);
        let mut wings = [None; 4];
        if crate::gait::Gait::from_genome(genome, crate::microfauna::Form::identify(genome))
            == crate::gait::Gait::Airborne
        {
            for (slot, gene) in wings.iter_mut().zip(
                genome
                    .morph
                    .appendages
                    .iter()
                    .filter(|a| a.class() == AppendageClass::Flap && a.kind == 10),
            ) {
                *slot = Some(*gene);
            }
        }
        Self {
            style: genome.locomotion,
            inertia,
            traction: 0.6 + 0.5 * feet / norm,
            thrust: 0.75 + 0.45 * flaps / norm,
            sweep: 0.35 + 0.35 * bend + 0.30 * chains / norm,
            bias: 0.18 * sided / norm,
            wings,
        }
    }

    pub fn inertia(self) -> f32 {
        self.inertia
    }

    /// Visual flight effort, synchronized to the inherited moving wing foils.
    pub fn flight_effort(self, phase: f32) -> f32 {
        if !phase.is_finite() {
            return 1.0;
        }
        let (drive, mass) =
            self.wings
                .iter()
                .flatten()
                .fold((0.0_f32, 0.0_f32), |(drive, mass), gene| {
                    let area = gene.length_px() * gene.physical_count() as f32;
                    let stroke = crate::resonance::wing_stroke(gene, phase);
                    (
                        drive + area * (1.0 + 0.33 * (-stroke).max(0.0)),
                        mass + area,
                    )
                });
        if mass > 0.0 {
            drive / mass
        } else {
            1.0
        }
    }

    /// Advance filtered steering velocity. Different actuators have distinct
    /// force envelopes; no oscillator propels a specimen with no target.
    pub fn steer(self, current: Vec2, target_delta: Vec2, phase: f32, speed: f32, dt: f32) -> Vec2 {
        let current = if current.is_finite() {
            current
        } else {
            Vec2::ZERO
        };
        if !dt.is_finite() || dt <= 0.0 {
            return current;
        }
        let dt = dt.min(0.033);
        let distance = target_delta.length();
        if !distance.is_finite()
            || distance <= f32::EPSILON
            || !phase.is_finite()
            || !speed.is_finite()
        {
            return current * (-dt * 4.0).exp();
        }
        let direction = target_delta / distance;
        let p = phase.rem_euclid(std::f32::consts::TAU);
        let gait = match self.style {
            LocomotionStyle::ArticulatedGait => {
                (0.84 + 0.16 * (p * 2.0).cos(), 0.08 * p.sin(), 7.0)
            }
            LocomotionStyle::SerpentineUndulation => {
                (0.78 + 0.20 * p.sin().powi(2), 0.54 * p.sin(), 5.5)
            }
            LocomotionStyle::MedusaPulse => {
                (0.12 + 1.03 * p.sin().max(0.0).powi(3), 0.19 * p.cos(), 3.2)
            }
            LocomotionStyle::DendriticReach => {
                (0.20 + 0.90 * p.cos().max(0.0), 0.35 * (p * 2.0).sin(), 4.5)
            }
            LocomotionStyle::GyroscopicGlide => (0.94 + 0.06 * p.cos(), 0.17 * p.cos(), 2.8),
            LocomotionStyle::PeristalticTumble => (
                0.40 + 0.58 * (p * 2.0).sin().abs(),
                0.62 * (p * 2.0).sin(),
                4.1,
            ),
            LocomotionStyle::ColonySwarm => (
                0.76 + 0.15 * p.sin() + 0.08 * (3.0 * p).cos(),
                0.31 * (p.sin() + (3.0 * p).sin() * 0.4),
                6.0,
            ),
            LocomotionStyle::TensegrityRoll => (
                0.65 + 0.35 * (3.0 * p).cos().abs(),
                0.43 * (3.0 * p).sin(),
                6.6,
            ),
        };
        let speed = speed.clamp(0.2, 3.0);
        // Ease across the arrival region instead of hard-switching the motor
        // at 16 px. The old cutoff could turn gait thrust off on one frame
        // and back on the next as inertia and habitat currents crossed it.
        let approach = (distance / 40.0).clamp(0.0, 1.0);
        let arrival = approach * approach * (3.0 - 2.0 * approach);
        let drive = (distance * 1.9).min(195.0) * speed * arrival;
        let longitudinal = gait.0
            * match self.style {
                LocomotionStyle::ArticulatedGait | LocomotionStyle::TensegrityRoll => self.traction,
                LocomotionStyle::MedusaPulse | LocomotionStyle::GyroscopicGlide => self.thrust,
                _ => 0.85 + 0.3 * self.sweep,
            };
        let lateral = gait.1 * self.sweep + self.bias;
        let desired = (direction * (longitudinal * self.flight_effort(phase))
            + direction.perp() * lateral)
            * drive;
        let steering_rate = gait.2 / (0.7 + self.inertia);
        let response = 1.0 - (-dt * (4.0 + (steering_rate - 4.0) * arrival)).exp();
        current.lerp(desired, response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_styles_have_distinct_steering_and_finite_outputs() {
        let mut g = Genome::from_seed(218);
        let mut tracks = Vec::new();
        for style in LocomotionStyle::ALL {
            g.locomotion = style;
            let engine = Propulsion::from_genome(&g);
            let mut velocity = Vec2::ZERO;
            let mut pos = Vec2::ZERO;
            for frame in 0..600 {
                velocity = engine.steer(
                    velocity,
                    Vec2::new(1000.0, 100.0),
                    frame as f32 * 0.08,
                    1.0,
                    1.0 / 60.0,
                );
                pos += velocity * (1.0 / 60.0);
                assert!(velocity.is_finite() && velocity.length() < 250.0);
            }
            assert!(pos.x > 200.0);
            assert!(tracks.iter().all(|v: &Vec2| v.distance(pos) > 8.0));
            tracks.push(pos);
        }
    }

    #[test]
    fn mass_and_propulsive_surface_change_motion_without_changing_seed() {
        let mut g = Genome::from_seed(218);
        g.locomotion = LocomotionStyle::MedusaPulse;
        for gene in &mut g.morph.segments {
            gene.density = 0;
        }
        for gene in &mut g.morph.appendages {
            gene.kind = 8;
        }
        let light = Propulsion::from_genome(&g);
        for gene in &mut g.morph.segments {
            gene.density = 3;
        }
        for gene in &mut g.morph.appendages {
            gene.kind = 1;
        }
        let heavy = Propulsion::from_genome(&g);
        let v = |p: Propulsion| p.steer(Vec2::ZERO, Vec2::new(100.0, 0.0), 1.5, 1.0, 0.016);
        assert!(light.inertia() < heavy.inertia());
        assert!(v(light).x > v(heavy).x);
    }

    #[test]
    fn wings_and_fins_do_not_have_identical_thrust() {
        let mut genome = Genome::from_seed(55);
        genome.locomotion = LocomotionStyle::GyroscopicGlide;
        for gene in &mut genome.morph.appendages {
            gene.kind = 8;
        }
        let fin = Propulsion::from_genome(&genome);
        for gene in &mut genome.morph.appendages {
            gene.kind = 10;
        }
        let wing = Propulsion::from_genome(&genome);
        let speed = |p: Propulsion| {
            p.steer(Vec2::ZERO, Vec2::new(350.0, 0.0), 0.2, 1.0, 0.016)
                .x
        };
        assert!(speed(wing) > speed(fin));
    }

    #[test]
    fn invalid_inputs_recover_and_a_stopped_target_does_not_drift() {
        let p = Propulsion::from_genome(&Genome::from_seed(17));
        assert_eq!(
            p.steer(Vec2::new(f32::NAN, 0.0), Vec2::ZERO, 0.0, 1.0, 0.016),
            Vec2::ZERO
        );
        assert_eq!(p.steer(Vec2::ZERO, Vec2::ZERO, 1.0, 1.0, 0.016), Vec2::ZERO);
        let gentle = p.steer(Vec2::ZERO, Vec2::new(3.0, 4.0), 1.0, 1.0, 0.016);
        assert!(gentle.length() < 0.1);
    }

    #[test]
    fn every_gait_eases_through_the_previous_arrival_cutoff() {
        let mut genome = Genome::from_seed(17);
        let prior = Vec2::new(10.0, -4.0);
        for style in LocomotionStyle::ALL {
            genome.locomotion = style;
            let movement = Propulsion::from_genome(&genome);
            for i in 0..20 {
                let phase = std::f32::consts::TAU * i as f32 / 20.0;
                let velocity = |distance| {
                    movement.steer(prior, Vec2::new(distance, 0.0), phase, 1.8, 1.0 / 30.0)
                };
                assert!(
                    velocity(15.99).distance(velocity(16.01)) < 0.03,
                    "{style:?}"
                );
                assert!(velocity(0.00).distance(velocity(0.01)) < 0.002, "{style:?}");
                assert!(
                    velocity(39.99).distance(velocity(40.01)) < 0.03,
                    "{style:?}"
                );
            }
        }
    }
}
