//! Analytic organ poses. The renderer and pointer hit-test call this same
//! deterministic geometry, rather than using invisible approximations.
use crate::{
    morph::{AppendageGene, SegmentGene},
    BodyNode, Vec2,
};

pub const MAX_ORGANS: usize = 6;
pub const MAX_WING_PARTS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resonator {
    pub at: Vec2,
    pub radius: f32,
    pub angle: f32,
    pub sides: u8,
    pub pitch: usize,
    pub voice: usize,
    pub beat: f32,
}

pub fn chambers(
    node: &BodyNode,
    gene: &SegmentGene,
    index: usize,
    phase: f32,
) -> ([Resonator; MAX_ORGANS], usize) {
    let count = usize::from(gene.organelle).clamp(2, MAX_ORGANS);
    let axis = Vec2::from_angle(node.angle);
    let normal = axis.perp();
    let shift = f32::from(gene.osc_phase) * 0.02464;
    let ring = usize::from(gene.inner) % 4;
    let phase = if phase.is_finite() { phase } else { 0.0 };
    let result = std::array::from_fn(|i| {
        let n = i as f32;
        let rank = n / (count - 1) as f32;
        let speed = 0.49 + n * 0.18 + f32::from(gene.flex) / 420.0;
        let angle = phase * speed + n * 1.33 + shift;
        let hand = if i % 2 == 0 { 1.0 } else { -1.0 };
        let theta = rank * std::f32::consts::TAU + angle * 0.24 * hand;
        let (x, y) = match ring {
            0 => ((rank - 0.5) * 0.65, theta.sin() * 0.20),
            1 => (theta.cos() * 0.30, theta.sin() * 0.29),
            2 => ((rank - 0.5) * 0.61, hand * (0.15 + angle.sin() * 0.055)),
            _ => (theta.cos() * 0.29, (theta * 2.0).sin() * 0.23),
        };
        let beat = angle.sin() * 0.5 + 0.5;
        Resonator {
            at: node.pos + axis * node.length * x + normal * node.width * y,
            radius: (node.width.min(node.length) * (0.085 + beat * 0.056)).max(1.7),
            angle: node.angle + hand * angle,
            sides: 3 + ((usize::from(gene.inner) + i * 3 + usize::from(gene.membrane)) % 6) as u8,
            pitch: (index * 3 + i * 5 + usize::from(gene.inner)) % 24,
            voice: (ring + i + usize::from(gene.membrane)) % 3,
            beat,
        }
    });
    (result, count)
}

/// Signed wing stroke from the same oscillator used by flight thrust.
pub fn wing_stroke(gene: &AppendageGene, phase: f32) -> f32 {
    wing_phase(gene, phase).sin()
}

pub fn wing_phase(gene: &AppendageGene, phase: f32) -> f32 {
    phase * (1.45 + f32::from(gene.speed) / 98.0) + f32::from(gene.phase) / 30.0
}

/// One physical foil. Front/back wing geometry remains attached to the same
/// segment the gene uses for propulsive surface area.
pub fn foil(
    node: &BodyNode,
    gene: &AppendageGene,
    phase: f32,
    left: bool,
    aspect: f32,
) -> [Vec2; MAX_WING_PARTS] {
    let axis = Vec2::from_angle(node.angle);
    let across = axis.perp() * if left { -1.0 } else { 1.0 };
    let dip = wing_stroke(gene, phase);
    let span = gene.length_px() * (0.78 + 0.20 * dip);
    let sweep = 0.19 * dip;

    let arc = 0.11 + aspect * 0.23;
    let taper = (f32::from(gene.curl) - 128.0) / 255.0;
    let root = node.pos + across * node.width * 0.30;
    let leading = root + across * span * 0.46 + axis * span * (arc + taper * 0.09 + sweep * 0.54);
    let tip = root + across * span + axis * span * (0.14 + sweep - taper * 0.11);
    let aft = root + across * span * (0.42 + 0.09 * dip) - axis * span * (0.14 + aspect * 0.27);
    [root, leading, tip, aft]
}

pub fn wing_notes(frame: [Vec2; MAX_WING_PARTS]) -> [Vec2; 3] {
    let [r, lead, tip, aft] = frame;
    [r.lerp(lead, 0.58), r.lerp(tip, 0.65), aft.lerp(tip, 0.39)]
}

/// Pointer segment in a common world coordinate frame. UI jumps and tab
/// refocus can teleport the pointer; those frames get ordinary hover only.
#[derive(Clone, Copy, Debug)]
pub struct BrushStroke {
    end: Vec2,
    delta: Vec2,
    inverse_len_sq: f32,
}

impl BrushStroke {
    pub fn new(from: Vec2, end: Vec2) -> Self {
        let delta = end - from;
        let len_sq = delta.length_squared();
        if (0.25..=96.0 * 96.0).contains(&len_sq) {
            Self {
                end,
                delta,
                inverse_len_sq: len_sq.recip(),
            }
        } else {
            Self {
                end,
                delta: Vec2::ZERO,
                inverse_len_sq: 0.0,
            }
        }
    }

    /// The current endpoint wins over a pass-through. Among crossed targets,
    /// favour the closest traversal, breaking equal distances toward the
    /// endpoint. One contact can win regardless of frame rate or path length.
    pub fn score(self, center: Vec2, radius: f32) -> Option<(bool, f32, f32)> {
        let offset = center - self.end;
        let end_sq = offset.length_squared();
        let limit = radius * radius;
        if end_sq < limit {
            return Some((false, end_sq, end_sq));
        }
        let t = (offset.dot(self.delta) * self.inverse_len_sq).clamp(-1.0, 0.0);
        let miss_sq = (offset - self.delta * t).length_squared();
        (miss_sq < limit).then_some((true, miss_sq, end_sq))
    }
}

pub fn better_contact(left: (bool, f32, f32), right: (bool, f32, f32)) -> bool {
    left.0
        .cmp(&right.0)
        .then(left.1.total_cmp(&right.1))
        .then(left.2.total_cmp(&right.2))
        .is_lt()
}

/// Physical chain order matches BodyRig. Mirrored appendages get independent
/// pitches and excitation by occupying two adjacent slots.
pub fn chain_genes(genome: &crate::Genome) -> impl Iterator<Item = &AppendageGene> {
    genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == crate::morph::AppendageClass::Chain)
        .flat_map(|g| std::iter::repeat_n(g, g.physical_count()))
}

pub fn sensory_crown(
    chain: &crate::anatomy::TendrilChain,
    gene: &AppendageGene,
    phase: f32,
) -> Option<crate::expression::Scaffolding> {
    let [.., prev, last] = chain.nodes.as_slice() else {
        return None;
    };
    Some(crate::expression::Expression::from_gene(gene).terminal(
        last.pos,
        last.pos - prev.pos,
        0.86,
        phase,
    ))
}

pub fn sensory_tip(
    edge: &crate::expression::Edge,
    gene: &AppendageGene,
    chain: usize,
    branch: usize,
    phase: f32,
) -> Option<Resonator> {
    if !edge.terminal {
        return None;
    }
    let angle =
        phase * (0.52 + (branch % 5) as f32 * 0.12) + f32::from(gene.phase) / 32.0 + branch as f32;
    Some(Resonator {
        at: edge.b,
        radius: (2.3 + edge.width * 0.45).clamp(2.5, 4.3),
        angle,
        sides: 3 + ((usize::from(gene.node_shape) + branch) % 5) as u8,
        pitch: (usize::from(gene.phase)
            + usize::from(gene.length) / 10
            + usize::from(gene.speed) / 16
            + usize::from(gene.curl) / 18
            + chain * 7
            + branch * 5)
            % 24,
        voice: (usize::from(gene.kind) + branch + chain) % 3,
        beat: angle.sin() * 0.5 + 0.5,
    })
}

pub fn foil_aspect(form: crate::microfauna::Form) -> f32 {
    use crate::microfauna::Form;
    match form {
        Form::Moth => 0.94,
        Form::Dragonfly => 0.22,
        _ => 0.49,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{microfauna::Form, BodyRig};

    #[test]
    fn subcells_move_independently_and_their_exact_centers_play_different_degrees() {
        for form in Form::PRISM {
            let g = form.generate(921);
            let rig = BodyRig::from_genome(&g, Vec2::ZERO, 1.1);
            let node = &rig.nodes[0];
            let (a, n) = chambers(node, &g.morph.segments[0], 0, 0.91);
            let (b, _) = chambers(node, &g.morph.segments[0], 0, 3.13);
            assert!((2..=MAX_ORGANS).contains(&n));
            assert_ne!(a, b);
            assert_eq!(a, chambers(node, &g.morph.segments[0], 0, 0.91).0);
            for (i, organ) in a.iter().take(n).enumerate() {
                assert!(organ.at.is_finite() && organ.radius > 0.0);
                assert_eq!(
                    BrushStroke::new(organ.at, organ.at).score(organ.at, organ.radius),
                    Some((false, 0.0, 0.0))
                );
                assert!(a[..i].iter().all(|other| other.pitch != organ.pitch));
            }
        }
    }

    #[test]
    fn stroke_brush_recovers_a_crossed_cell_and_keeps_endpoint_priority() {
        let sweep = BrushStroke::new(Vec2::new(-9.0, 0.0), Vec2::new(9.0, 0.0));
        let crossed = sweep.score(Vec2::ZERO, 2.6).unwrap();
        let trailing = sweep.score(Vec2::new(-3.0, 0.0), 2.6).unwrap();
        let hovered = sweep.score(Vec2::new(9.0, 0.75), 2.6).unwrap();
        assert_eq!(crossed, (true, 0.0, 81.0));
        assert!(better_contact(crossed, trailing));
        assert!(better_contact(hovered, crossed));
        assert!(sweep.score(Vec2::new(0.0, 2.61), 2.6).is_none());
        assert!(sweep.score(Vec2::new(-13.0, 0.0), 2.6).is_none());
        assert!(sweep.score(Vec2::new(13.0, 0.0), 2.6).is_none());
    }

    #[test]
    fn invalid_and_teleported_strokes_do_not_strum_the_habitat() {
        let end = Vec2::new(100.0, 0.0);
        for from in [Vec2::new(-100.0, 0.0), Vec2::new(f32::NAN, 0.0), end] {
            let sweep = BrushStroke::new(from, end);
            assert!(sweep.score(Vec2::ZERO, 2.6).is_none());
            assert_eq!(sweep.score(end, 2.6), Some((false, 0.0, 0.0)));
        }
        assert!(BrushStroke::new(Vec2::ZERO, Vec2::new(f32::INFINITY, 0.0))
            .score(Vec2::ZERO, 2.6)
            .is_none());
    }

    #[test]
    fn crown_tips_follow_the_solved_geometry_and_keep_inherited_tones_in_motion() {
        let mut terminals = 0;
        for form in Form::PRISM {
            for seed in 1..32 {
                let genome = form.generate(seed);
                let rig = BodyRig::from_genome(&genome, Vec2::ZERO, 1.0);
                assert_eq!(rig.tendrils.len(), chain_genes(&genome).count());
                for (i, (chain, gene)) in rig.tendrils.iter().zip(chain_genes(&genome)).enumerate()
                {
                    let crown = sensory_crown(chain, gene, 1.0).unwrap();
                    let moved = sensory_crown(chain, gene, 2.0).unwrap();
                    let mut pitches = [false; 24];
                    for (j, (edge, next)) in crown.edges().iter().zip(moved.edges()).enumerate() {
                        if let Some(tip) = sensory_tip(edge, gene, i, j, 1.0) {
                            let later = sensory_tip(next, gene, i, j, 2.0).unwrap();
                            assert_eq!(tip.at, edge.b);
                            assert!(tip.at.is_finite() && later.at.is_finite());
                            assert_eq!(tip.pitch, later.pitch);
                            assert_ne!(tip.angle, later.angle);
                            assert!(!pitches[tip.pitch]);
                            pitches[tip.pitch] = true;
                            assert!(BrushStroke::new(tip.at, tip.at)
                                .score(tip.at, tip.radius)
                                .is_some());
                            terminals += 1;
                        } else {
                            assert!(!edge.terminal);
                        }
                    }
                }
            }
        }
        assert!(terminals > 500);
    }
}
