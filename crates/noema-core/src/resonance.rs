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
    let tick = phase * (1.45 + f32::from(gene.speed) / 98.0) + f32::from(gene.phase) / 30.0;
    let dip = tick.sin();
    let span = gene.length_px() * (0.67 + 0.30 * dip.abs());
    let arc = 0.11 + aspect * 0.23;
    let taper = (f32::from(gene.curl) - 128.0) / 255.0;
    let root = node.pos + across * node.width * 0.30;
    let leading = root + across * span * 0.46 + axis * span * (arc + taper * 0.09);
    let tip = root + across * span + axis * span * (0.14 + dip * 0.085 - taper * 0.11);
    let aft = root + across * span * (0.42 + 0.09 * dip) - axis * span * (0.14 + aspect * 0.27);
    [root, leading, tip, aft]
}

pub fn wing_notes(frame: [Vec2; MAX_WING_PARTS]) -> [Vec2; 3] {
    let [r, lead, tip, aft] = frame;
    [r.lerp(lead, 0.58), r.lerp(tip, 0.65), aft.lerp(tip, 0.39)]
}

pub fn chamber_hit(organs: &[Resonator], pointer: Vec2) -> Option<usize> {
    organs
        .iter()
        .enumerate()
        .filter_map(|(i, organ)| {
            let range = (organ.radius * 0.76).max(2.6);
            let distance = pointer.distance(organ.at);
            (distance < range).then_some((i, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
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
                assert_eq!(chamber_hit(&a[..n], organ.at), Some(i));
                assert!(a[..i].iter().all(|other| other.pitch != organ.pitch));
            }
        }
    }
}
