//! A bounded trace graph derived from existing segment genes. This is visual
//! anatomy only: pulses don't currently change behavior or produce audio.
use crate::{morph::SegmentGene, rng::SplitMix64, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Grid,
    Honeycomb,
    Orbital,
    Dendritic,
}

impl Pattern {
    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "rectilinear lattice",
            Self::Honeycomb => "hexagonal mesh",
            Self::Orbital => "concentric bus",
            Self::Dendritic => "branching traces",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trace {
    pub ends: [Vec2; 2],
    pub depth: u8,
    pub phase: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    pub pattern: Pattern,
    pub traces: Vec<Trace>,
}

impl Circuit {
    pub fn generate(seed: u64, segment: usize, gene: &SegmentGene) -> Self {
        let mut rng = SplitMix64::new(
            seed ^ SplitMix64::mix_u64(segment as u64 ^ (u64::from(gene.osc_phase) << 24)),
        );
        let pattern = [
            Pattern::Grid,
            Pattern::Honeycomb,
            Pattern::Orbital,
            Pattern::Dendritic,
        ][(usize::from(gene.inner)
            + usize::from(gene.partition)
            + segment
            + rng.range_u32(0, 4) as usize)
            % 4];
        let mut traces = Vec::with_capacity(128);
        let mut trace = |a: Vec2, b: Vec2, depth: u8| {
            if a.length_squared() <= 0.80 && b.length_squared() <= 0.80 {
                traces.push(Trace {
                    ends: [a, b],
                    depth,
                    phase: rng.next_f32(),
                });
            }
        };
        let vx = Vec2::new;
        let offset = (f32::from(gene.osc_phase) - 127.5) / 127.5 * 0.047;
        match pattern {
            Pattern::Grid => {
                let spacing = 0.21 - f32::from(gene.density.min(6)) * 0.009;
                for row in -4_i32..=4 {
                    for col in -5_i32..=4 {
                        let p = vx(col as f32 * spacing + offset, row as f32 * spacing);
                        let depth = if row == 0 || col == 0 {
                            0
                        } else {
                            1 + ((row + col).unsigned_abs() % 2) as u8
                        };
                        trace(p, p + vx(spacing, 0.0), depth);
                        if (row + col) % 2 == 0 || col == 0 {
                            trace(p, p + vx(0.0, spacing), depth);
                        }
                    }
                }
            }
            Pattern::Honeycomb => {
                let radius = 0.14 + f32::from(gene.density.min(6)) * 0.008;
                for row in -3_i32..=3 {
                    for col in -3_i32..=3 {
                        let center = vx(
                            col as f32 * radius * 1.5 + offset,
                            (row as f32 + 0.5 * col.rem_euclid(2) as f32) * radius * 3_f32.sqrt(),
                        );
                        for side in 0..3 {
                            let at = |i| {
                                center
                                    + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 6.0)
                                        * radius
                            };
                            trace(
                                at(side),
                                at(side + 1),
                                ((row + col + side).unsigned_abs() % 3) as u8,
                            );
                        }
                    }
                }
            }
            Pattern::Orbital => {
                let spokes = 8 + usize::from(gene.inner % 5);
                let at = |ring: usize, spoke: usize| {
                    Vec2::from_angle(
                        spoke as f32 * std::f32::consts::TAU / spokes as f32 + offset * 4.0,
                    ) * (ring as f32 * 0.15)
                };
                for ring in 1..=5 {
                    for spoke in 0..spokes {
                        let depth = if ring <= 2 {
                            0
                        } else if ring <= 4 {
                            1
                        } else {
                            2
                        };
                        trace(at(ring, spoke), at(ring, spoke + 1), depth);
                        if (spoke + ring) % 3 != 0 {
                            trace(at(ring - 1, spoke), at(ring, spoke), depth);
                        }
                    }
                }
            }
            Pattern::Dendritic => {
                for direction in [-1.0, 1.0] {
                    trace(Vec2::ZERO, vx(direction * 0.83, offset), 0);
                    for rank in 0..5 {
                        let x = direction * (0.1 + rank as f32 * 0.138);
                        for side in [-1.0, 1.0] {
                            let mid = vx(
                                x + direction * 0.073,
                                offset + side * (0.42 - x.abs() * 0.34),
                            );
                            let end = mid + vx(direction * 0.068, side * (0.17 - x.abs() * 0.11));
                            trace(vx(x, offset), mid, 0);
                            trace(mid, end, 1);
                            trace(end, end + vx(direction * 0.069, -side * 0.094), 2);
                        }
                    }
                }
            }
        }
        Self { pattern, traces }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microfauna::Form;

    #[test]
    fn layouts_are_repeatable_varied_and_bounded_inside_each_chamber() {
        let mut classes = [false; 4];
        for (form, seed) in Form::PRISM
            .into_iter()
            .flat_map(|form| (610..622).map(move |seed| (form, seed)))
        {
            let genome = form.generate(seed);
            for (i, gene) in genome.morph.segments.iter().enumerate() {
                let circuit = Circuit::generate(genome.seed, i, gene);
                assert_eq!(circuit, Circuit::generate(genome.seed, i, gene));
                assert_ne!(circuit, Circuit::generate(genome.seed ^ 1, i, gene));
                classes[circuit.pattern as usize] = true;
                assert!((16..=150).contains(&circuit.traces.len()));
                assert!(circuit.traces.iter().any(|t| t.depth == 2));
                for edge in circuit.traces {
                    assert_ne!(edge.ends[0], edge.ends[1]);
                    assert!(edge
                        .ends
                        .iter()
                        .all(|p| p.is_finite() && p.length_squared() <= 0.80));
                }
            }
        }
        assert!(classes.into_iter().all(|x| x));
    }
}
