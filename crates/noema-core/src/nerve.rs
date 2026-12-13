//! A bounded chamber network advanced independently of display and audio cadence.
use crate::{anatomy::ElasticLink, morph::MAX_SEGMENTS};

const STEP: f32 = 1.0 / 30.0;

pub struct ChamberNerve {
    nodes: [f32; MAX_SEGMENTS],
    previous: [f32; MAX_SEGMENTS],
    pending: [f32; MAX_SEGMENTS],
    phase: f32,
}

impl Default for ChamberNerve {
    fn default() -> Self {
        Self {
            nodes: [0.; MAX_SEGMENTS],
            previous: [0.; MAX_SEGMENTS],
            pending: [0.; MAX_SEGMENTS],
            phase: 0.,
        }
    }
}

impl ChamberNerve {
    pub fn impulse(&mut self, chamber: usize, strength: f32) {
        if let Some(input) = self
            .pending
            .get_mut(chamber)
            .filter(|_| strength.is_finite())
        {
            *input = (*input + strength.clamp(0., 1.)).min(1.);
        }
    }

    pub fn level(&self, chamber: usize) -> f32 {
        self.nodes.get(chamber).copied().unwrap_or(0.)
    }

    /// Positive values indicate the current moving from a toward b.
    pub fn route(&self, a: usize, b: usize) -> f32 {
        let old = |i| self.previous.get(i).copied().unwrap_or(0.);
        old(a) - old(b)
    }

    pub fn motor_gain(&self) -> f32 {
        1.0 + self.level(0) * 0.12
    }

    pub fn advance(&mut self, dt: f32, count: usize, links: &[ElasticLink], central: f32) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        self.phase += dt.min(0.1);
        let count = count.min(MAX_SEGMENTS);
        let central = if central.is_finite() {
            central.clamp(-1., 1.)
        } else {
            0.
        };
        while self.phase + 1.0e-6 >= STEP {
            self.phase = (self.phase - STEP).max(0.);
            self.previous = self.nodes;
            let mut currents = [0.; MAX_SEGMENTS];
            let mut degree = [0.; MAX_SEGMENTS];
            for link in links {
                if link.a >= count
                    || link.b >= count
                    || link.a == link.b
                    || !link.stiffness.is_finite()
                {
                    continue;
                }
                let gain = 0.15 + 0.20 * link.stiffness.clamp(0., 1.);
                let flux = gain * (self.previous[link.a] - self.previous[link.b]);
                currents[link.a] -= flux;
                currents[link.b] += flux;
                degree[link.a] += 1.;
                degree[link.b] += 1.;
            }
            for i in 0..count {
                let modulation = if i == 0 { central.max(0.) * 0.024 } else { 0. };
                let diffusion = currents[i] / (1.0_f32 + degree[i] * 0.35);
                self.nodes[i] =
                    (self.previous[i] * 0.87 + diffusion + self.pending[i] * 0.68 + modulation)
                        .clamp(0., 1.);
            }
            self.pending.fill(0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anatomy::LinkKind;

    fn link(a: usize, b: usize) -> ElasticLink {
        ElasticLink {
            a,
            b,
            rest_len: 12.,
            stiffness: 0.65,
            kind: LinkKind::Strut,
        }
    }

    #[test]
    fn a_contact_propagates_one_hop_per_tick_and_changes_central_motor_gain() {
        let links = [link(0, 1), link(1, 2)];
        let mut nerve = ChamberNerve::default();
        let baseline = nerve.motor_gain();
        nerve.impulse(2, 0.8);
        nerve.advance(STEP, 4, &links, 0.);
        assert!(nerve.level(2) > 0.5);
        assert_eq!(nerve.level(1), 0.);
        nerve.advance(STEP, 4, &links, 0.);
        assert!(nerve.route(1, 2) < 0.);
        assert!(nerve.level(1) > 0.);
        assert_eq!(nerve.level(0), 0.);
        nerve.advance(STEP, 4, &links, 0.);
        assert!(nerve.motor_gain() > baseline);
        assert_eq!(nerve.level(3), 0.);
        for _ in 0..80 {
            nerve.advance(STEP, 4, &links, 0.);
        }
        assert!(nerve.level(2) < 0.001);
    }

    #[test]
    fn fixed_ticks_match_across_frame_splits_and_reject_invalid_observations() {
        let links = [link(0, 1), link(1, usize::MAX)];
        let mut a = ChamberNerve::default();
        let mut b = ChamberNerve::default();
        for body in [&mut a, &mut b] {
            body.impulse(1, 0.6);
            body.impulse(3, f32::NAN);
            body.advance(f32::INFINITY, 4, &links, 0.4);
        }
        for _ in 0..15 {
            a.advance(1. / 60., 4, &links, 0.4);
        }
        for _ in 0..30 {
            b.advance(1. / 120., 4, &links, 0.4);
        }
        assert_eq!(a.nodes, b.nodes);
        assert_eq!(a.level(3), 0.);
        assert!(a.nodes.iter().all(|v| (0.0..=1.0).contains(v)));
    }
}
