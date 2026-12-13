//! A temporary auditory input to the established planted-gait oscillator.
//! This changes rate, not phase or limb topology. It does not synchronize bodies.
use crate::rhythm;

const MAX_PULL: f32 = 0.065;
const HOLD_SECONDS: f32 = 2.4;

pub fn stride_hz(speed: f32) -> f32 {
    let speed = if speed.is_finite() {
        speed.max(0.0)
    } else {
        0.0
    };
    (1.1 + speed / 75.).clamp(1.1, 4.)
}

#[derive(Default)]
pub struct MotorPulse {
    period: f32,
    strength: f32,
    hold: f32,
    correction: f32,
}

impl MotorPulse {
    pub fn hear(&mut self, gaps: [u16; 2], strength: f32) -> bool {
        if rhythm::classify(gaps).is_none()
            || !strength.is_finite()
            || !(0.21..=1.).contains(&strength)
        {
            return false;
        }

        // Two complete three-note phrases per nominal stride target. Read
        // actual gaps rather than a sender's declared dialect or tempo label.
        self.period = f32::from(gaps[0] + gaps[1]) * 0.002;
        self.strength = strength;
        self.hold = HOLD_SECONDS;
        true
    }

    pub fn step(&mut self, dt: f32, speed: f32, sensitivity: f32, allowed: bool) -> f32 {
        if !allowed {
            self.hold = 0.;
            self.correction = 0.;
            return 1.;
        }
        if !dt.is_finite() || dt <= 0. {
            return self.gain();
        }
        let dt = dt.min(0.1);
        self.hold = (self.hold - dt).max(0.);
        let goal = if self.hold > 0. && speed.is_finite() && speed > 3. {
            let ratio = (1. / (self.period * stride_hz(speed)) - 1.).clamp(-0.5, 0.5);
            let sensitivity = if sensitivity.is_finite() {
                sensitivity.clamp(0., 1.)
            } else {
                0.
            };
            ratio
                * (MAX_PULL * 2.)
                * self.strength
                * sensitivity
                * (self.hold / HOLD_SECONDS).min(1.)
        } else {
            0.
        };
        self.correction += (goal - self.correction) * (1. - (-dt * 5.).exp());
        self.correction = self.correction.clamp(-MAX_PULL, MAX_PULL);
        self.gain()
    }

    pub fn gain(&self) -> f32 {
        1. + self.correction
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{microfauna::Form, BodyRig, Vec2};

    #[test]
    fn decoded_fast_and_slow_inputs_pull_in_opposite_directions_then_fade() {
        let mut quick = MotorPulse::default();
        let mut slow = MotorPulse::default();
        assert!(!quick.hear([90, 113], 0.9));
        assert!(!quick.hear([80, 80], 0.10));
        assert!(quick.hear([80, 80], 0.9));
        assert!(slow.hear([175, 175], 0.9));
        for _ in 0..30 {
            quick.step(1. / 60., 86., 1., true);
            slow.step(1. / 60., 86., 1., true);
        }
        assert!(quick.gain() > 1.015 && slow.gain() < 0.985);
        assert!(quick.gain() <= 1.065 && slow.gain() >= 0.935);
        assert_eq!(quick.step(1. / 60., 86., 1., false), 1.0);
        for _ in 0..420 {
            slow.step(1. / 60., 86., 1., true);
        }
        assert!((slow.gain() - 1.).abs() < 1e-5);
    }

    #[test]
    fn a_cloned_walker_changes_footfall_frames_but_a_flyer_does_not_fake_contacts() {
        for form in [Form::Ant, Form::Dragonfly] {
            let g = form.generate(82);
            let mut reference = BodyRig::from_genome(&g, Vec2::ZERO, 1.);
            let mut driven = reference.clone();
            let mut pulse = MotorPulse::default();
            let mut events: [Vec<_>; 2] = [Vec::new(), Vec::new()];
            let mut landed = Vec::new();
            let dt = 1. / 60.;
            for i in 0..340 {
                if i == 0 || i == 160 {
                    pulse.hear([80, 80], 1.);
                }
                driven.set_motor_gain(pulse.step(dt, 86., 1., true));
                for (index, rig) in [&mut reference, &mut driven].into_iter().enumerate() {
                    rig.update_kinematics_into(
                        &g,
                        dt,
                        i as f32 * 0.055,
                        Vec2::new(86., 0.),
                        1.,
                        &mut landed,
                    );
                    events[index].extend(landed.iter().map(|&limb| (i, limb)));
                    for l in &rig.limbs {
                        let reach = l.rest_reach.max(1.);
                        assert!((l.hip_pos.distance(l.knee_pos) - reach * 0.70).abs() < 0.015);
                        assert!((l.knee_pos.distance(l.ankle_pos) - reach * 0.61).abs() < 0.015);
                        assert!((l.ankle_pos.distance(l.foot_pos) - reach * 0.15).abs() < 0.015);
                    }
                }
            }
            if form == Form::Ant {
                assert!(!events[0].is_empty() && events[0] != events[1]);
            } else {
                assert!(events[0].is_empty() && events[1].is_empty());
            }
        }
    }
}
