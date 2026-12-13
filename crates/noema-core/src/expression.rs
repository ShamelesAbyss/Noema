//! Grown structures derived from existing, portable DNA. There are no extra
//! saved genes and no random draws at pose time.
use crate::{
    morph::{AppendageGene, SegmentGene},
    Vec2,
};

pub const TERMINAL_EDGE_CAPACITY: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndForm {
    Toe,
    Whisker,
    Grasper,
    Fork,
    Hand,
    Tendril,
    Crown,
    Suckers,
    Fin,
    Pincer,
    Wing,
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expression {
    pub form: EndForm,
    pub profile: f32,
    pub taper: f32,
    pub curl: f32,
    pub rate: f32,
    pub phase: f32,
    branches: u8,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Edge {
    pub a: Vec2,
    pub b: Vec2,
    pub width: f32,
    pub terminal: bool,
}

#[derive(Debug, PartialEq)]
pub struct Scaffolding {
    edges: [Edge; TERMINAL_EDGE_CAPACITY],
    count: usize,
}

impl Scaffolding {
    pub fn edges(&self) -> &[Edge] {
        &self.edges[..self.count]
    }

    fn push(&mut self, a: Vec2, b: Vec2, width: f32, terminal: bool) {
        if self.count < self.edges.len() {
            self.edges[self.count] = Edge {
                a,
                b,
                width,
                terminal,
            };
            self.count += 1;
        }
    }
}

impl Expression {
    pub fn from_gene(gene: &AppendageGene) -> Self {
        let form = match gene.kind % 12 {
            0 => EndForm::Toe,
            1 => EndForm::Whisker,
            2 => EndForm::Grasper,
            3 => EndForm::Fork,
            4 => EndForm::Hand,
            5 => EndForm::Tendril,
            6 => EndForm::Crown,
            7 => EndForm::Suckers,
            8 => EndForm::Fin,
            9 => EndForm::Pincer,
            10 => EndForm::Wing,
            _ => EndForm::Pad,
        };
        Self {
            form,
            profile: f32::from(gene.length) / 255.0,
            taper: f32::from(gene.taper) / 255.0,
            curl: (f32::from(gene.curl) - 127.5) / 127.5,
            rate: 0.55 + f32::from(gene.speed) * (1.65 / 255.0),
            phase: f32::from(gene.phase) * (std::f32::consts::TAU / 255.0),
            branches: gene.branch.min(3),
        }
    }

    /// Chain rest direction varies along its length. Whiskers stand forward
    /// more rigidly; crowns and tentacles flex and curl at different rates.
    pub fn chain_pose(self, phase: f32, fraction: f32) -> (f32, f32) {
        let frame = phase * self.rate + self.phase - fraction * 2.7;
        let (steer, flex, stiffness) = match self.form {
            EndForm::Whisker => (-0.48, 0.15, 0.82),
            EndForm::Crown => (0.12, 0.47, 0.57),
            EndForm::Suckers => (0.42, 0.69, 0.42),
            _ => (0.05, 0.44, 0.53),
        };
        (
            steer + fraction * (self.curl * 0.92 + flex * frame.sin()),
            stiffness,
        )
    }

    /// Relative effective surface area/lever arm for two very different kinds
    /// of swimming appendage. Only used in force coefficients, not as SI units.
    pub fn surface(self) -> f32 {
        let width = match self.form {
            EndForm::Wing => 1.35,
            EndForm::Fin => 0.85,
            _ => 1.0,
        };
        width * (0.82 + self.profile * 0.20 + f32::from(self.branches) * 0.055)
    }

    /// Two-level skeletal fan attached to the solved foot or chain endpoint.
    /// Descendant digits articulate relative to the moving primary bones.
    pub fn terminal(self, root: Vec2, tangent: Vec2, scale: f32, phase: f32) -> Scaffolding {
        let mut out = Scaffolding {
            edges: [Edge::default(); TERMINAL_EDGE_CAPACITY],
            count: 0,
        };
        if !root.is_finite() || !tangent.is_finite() || !scale.is_finite() || !phase.is_finite() {
            return out;
        }
        let axis = tangent.normalize_or_zero();
        if axis == Vec2::ZERO {
            return out;
        }
        let cross = axis.perp();
        let (rays, spread, extent, articulated) = match self.form {
            EndForm::Toe => (2 + self.branches.min(2), 0.58, 0.68, false),
            EndForm::Whisker => (1 + self.branches, 0.90, 1.13, true),
            EndForm::Grasper => (3, 0.65, 0.88, true),
            EndForm::Fork => (2, 0.80, 1.38, true),
            EndForm::Hand => (3 + self.branches.min(2), 1.02, 1.00, true),
            EndForm::Tendril => (1, 0.25, 1.35, true),
            EndForm::Crown => (3 + self.branches.min(2), 1.40, 1.05, true),
            EndForm::Suckers => (2 + self.branches, 0.62, 0.64, false),
            EndForm::Pincer => (2, 0.90, 1.06, true),
            EndForm::Pad => (3, 1.26, 0.42, false),
            EndForm::Fin | EndForm::Wing => return out,
        };
        let size = scale.clamp(0.28, 2.5) * (13.0 + 14.0 * self.profile) * extent;
        let width = (1.1 + (1.0 - self.taper) * 3.4) * scale.clamp(0.28, 2.5);
        let open = (phase * self.rate + self.phase).sin();
        for i in 0..rays {
            let centered = if rays > 1 {
                2.0 * f32::from(i) / f32::from(rays - 1) - 1.0
            } else {
                0.0
            };
            let angle = centered * spread * (1.0 + 0.20 * open) + self.curl * 0.25;
            let direction = axis * angle.cos() + cross * angle.sin();
            let length = size * (1.0 - 0.28 * centered.abs());
            let joint = root + direction * (length * if articulated { 0.54 } else { 1.0 });
            out.push(root, joint, width, !articulated);
            if !articulated {
                continue;
            }
            let pinch = if self.form == EndForm::Pincer {
                -centered * (0.72 + open * 0.25)
            } else {
                self.curl * 0.35
            };
            let flex = angle + pinch + open * (0.15 + 0.16 * centered);
            let out_dir = axis * flex.cos() + cross * flex.sin();
            let tip = joint + out_dir * (length * 0.52);
            out.push(joint, tip, width * 0.57, true);
            if self.branches > 1
                && matches!(self.form, EndForm::Whisker | EndForm::Crown | EndForm::Hand)
            {
                let twig = joint
                    + out_dir.rotate(0.59 * if i % 2 == 0 { 1.0 } else { -1.0 }) * (length * 0.38);
                out.push(joint, twig, width * 0.41, true);
            }
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suture {
    Cable,
    Mantle,
    Gimbal,
    Lattice,
}

impl Suture {
    /// Both neighbouring chambers contribute to the structure between them.
    pub fn between(a: &SegmentGene, b: &SegmentGene) -> Self {
        match (u16::from(a.membrane) + u16::from(b.membrane)) % 4 {
            0 => Self::Cable,
            1 => Self::Mantle,
            2 => Self::Gimbal,
            _ => Self::Lattice,
        }
    }

    pub fn stiffness(self) -> f32 {
        match self {
            Self::Cable => 0.84,
            Self::Mantle => 0.61,
            Self::Gimbal => 1.23,
            Self::Lattice => 1.04,
        }
    }

    pub fn span(self) -> f32 {
        match self {
            Self::Cable => 0.10,
            Self::Mantle => 0.42,
            Self::Gimbal => 0.24,
            Self::Lattice => 0.32,
        }
    }
}

pub fn socket_shift(gene: &SegmentGene, length: f32) -> f32 {
    // Attachment codes are inherited; the neutral code is the chamber midpoint.
    0.34 * ((f32::from(gene.attach) - 128.0) / 128.0) * length
}

/// Warp the normalized section without changing the original polygon family.
/// Four material architectures define different shoulders, keels and folds.
pub fn section_profile(gene: &SegmentGene, x: f32, y: f32, motion: f32) -> (f32, f32) {
    let taper = 0.14 * gene.local_angle() * x;
    let mid = (1.0 - x * x).max(0.0);
    let rib = (gene.partition.min(6) as f32 + 1.0) * x * 1.9;
    let movement = if motion.is_finite() {
        motion.sin()
    } else {
        0.0
    };
    let (shoulder, lift) = match gene.membrane % 4 {
        0 => (1.0 - 0.15 * x, 0.06 * mid * movement),
        1 => (0.90 + 0.47 * mid, -0.19 * mid),
        2 => (0.94 + 0.26 * rib.cos() * mid, 0.12 * mid * movement),
        _ => (0.85 + 0.52 * x.abs(), -0.18 * mid + 0.12 * x * movement),
    };
    (
        x + y * 0.10 * gene.local_angle(),
        y * (shoulder + taper) + lift,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Genome;
    use std::collections::HashSet;

    #[test]
    fn membranes_change_cross_sections_not_just_colour() {
        let mut gene = Genome::from_seed(10).morph.segments[0];
        let profiles: Vec<_> = (0..4)
            .map(|kind| {
                gene.membrane = kind;
                section_profile(&gene, 0.32, 0.72, 1.2)
            })
            .collect();
        for (i, shape) in profiles.iter().enumerate() {
            assert!(shape.0.is_finite() && shape.1.is_finite());
            assert!(!profiles[..i].contains(shape));
        }
    }

    #[test]
    fn preview_of_seeded_terminal_graphs_is_repeatable_finite_and_bounded() {
        let mut variants = HashSet::new();
        for seed in 1..=400 {
            let genome = Genome::from_seed(seed);
            for gene in &genome.morph.appendages {
                let expression = Expression::from_gene(gene);
                let root = Vec2::new(100.0, 25.0);
                let frame = expression.terminal(root, Vec2::new(1.0, 0.0), 1.1, 1.2);
                assert_eq!(
                    frame,
                    expression.terminal(root, Vec2::new(1.0, 0.0), 1.1, 1.2)
                );
                assert!(frame.edges().len() <= TERMINAL_EDGE_CAPACITY);
                for edge in frame.edges() {
                    assert!(edge.a.is_finite() && edge.b.is_finite());
                    assert!(edge.width > 0.0 && root.distance(edge.b) < 70.0);
                    variants.insert((
                        gene.kind,
                        ((edge.b.x - root.x) * 4.0) as i32,
                        ((edge.b.y - root.y) * 4.0) as i32,
                    ));
                }
            }
        }
        assert!(
            variants.len() > 800,
            "only {} binned endpoint variants",
            variants.len()
        );
    }

    #[test]
    fn crown_assembles_secondary_branches_and_pincer_changes_pose() {
        let mut gene = Genome::from_seed(19).morph.appendages[0];
        gene.kind = 6;
        gene.branch = 3;
        let crown =
            Expression::from_gene(&gene).terminal(Vec2::ZERO, Vec2::new(1.0, 0.0), 1.0, 0.0);
        assert_eq!(crown.edges().len(), 15);
        assert!(crown.edges().iter().any(|edge| !edge.terminal));
        gene.kind = 9;
        let pincer = Expression::from_gene(&gene);
        let axis = Vec2::new(1.0, 0.0);
        assert_ne!(
            pincer.terminal(Vec2::ZERO, axis, 1.0, 0.0),
            pincer.terminal(Vec2::ZERO, axis, 1.0, 1.0)
        );
    }
}
