//! Seeded shelter geometry and its reversible local environmental motion field.
use super::{Region, World};
use crate::{SplitMix64, Vec2};

pub const MAX_SHADE_DRAG: f32 = 0.26;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canopy {
    pub center: Vec2,
    pub span: Vec2,
    pub heading: f32,
}
impl Canopy {
    /// The translucent perimeter and the support of the field are identical.
    pub fn point(self, angle: f32, fraction: f32) -> Vec2 {
        let (s, c) = angle.sin_cos();
        let (hs, hc) = self.heading.sin_cos();
        let (x, y) = (self.span.x * c * fraction, self.span.y * s * fraction);
        self.center + Vec2::new(x * hc - y * hs, x * hs + y * hc)
    }
    pub fn cover(self, p: Vec2) -> f32 {
        let (s, c) = self.heading.sin_cos();
        let d = p - self.center;
        let (x, y) = (
            (d.x * c + d.y * s) / self.span.x,
            (-d.x * s + d.y * c) / self.span.y,
        );
        let t = (1. - x * x - y * y).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shelters {
    pub canopies: [Canopy; 7],
    focus: Vec2,
}
impl Shelters {
    pub fn new(world: World) -> Self {
        let focus = world.landmark(Region::Grove);
        let mut rng = SplitMix64::new(world.seed ^ 0x5A7E_C410_DA75_4122);
        let canopies = std::array::from_fn(|i| {
            let theta = (i as f32 - 1.) * std::f32::consts::TAU / 6. + rng.range_f32(-0.14, 0.14);
            let (s, c) = theta.sin_cos();
            let radius = if i == 0 {
                0.
            } else {
                rng.range_f32(315., 440.)
            };
            Canopy {
                center: focus + Vec2::new(c * radius, s * radius * 0.73),
                span: if i == 0 {
                    Vec2::new(154., 106.)
                } else {
                    Vec2::new(rng.range_f32(94., 128.), rng.range_f32(65., 89.))
                },
                heading: rng.range_f32(-0.85, 0.85),
            }
        });
        Self { canopies, focus }
    }
    pub fn cover(&self, p: Vec2) -> f32 {
        if !p.is_finite() || (p - self.focus).length_squared() >= 600. * 600. {
            return 0.;
        }
        self.canopies
            .iter()
            .map(|roof| roof.cover(p))
            .fold(0., f32::max)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct MotionField {
    pub flow: Vec2,
    pub shade: f32,
}
impl MotionField {
    pub const fn open(flow: Vec2) -> Self {
        Self { flow, shade: 0. }
    }
    pub fn sample(world: World, shelters: &Shelters, p: Vec2, time: f32, enabled: bool) -> Self {
        if !enabled {
            return Self::open(Vec2::ZERO);
        }
        Self {
            flow: world.flow(p, time),
            shade: shelters.cover(p),
        }
    }
    pub fn transport(self, motor: Vec2) -> Vec2 {
        let shade = if self.shade.is_finite() {
            self.shade.clamp(0., 1.)
        } else {
            0.
        };
        let motor = if motor.is_finite() { motor } else { Vec2::ZERO };
        let flow = if self.flow.is_finite() {
            self.flow
        } else {
            Vec2::ZERO
        };
        motor * (1. - MAX_SHADE_DRAG * shade) + flow
    }
}

/// Matched anatomical rigs with identical genes, motor input and timesteps;
/// only the environment switch changes. Not a long-running ecology simulation.
pub fn measure(world: World, shelters: &Shelters) -> [[f32; 2]; 3] {
    use crate::{microfauna::Form, BodyRig};
    let start = [
        shelters.canopies[0].center,
        world.landmark(Region::Expanse),
        world.landmark(Region::River),
    ];
    let g = Form::Ant.generate(412);
    start.map(|p| {
        [true, false].map(|enabled| {
            let mut rig = BodyRig::from_genome(&g, p, 1.);
            let mut contacts = Vec::new();
            for i in 0..60 {
                let t = i as f32 / 60.;
                let field = MotionField::sample(world, shelters, rig.nodes[0].pos, t, enabled);
                rig.update_kinematics_into(
                    &g,
                    1. / 60.,
                    t * 6.,
                    field.transport(Vec2::new(58., 0.)),
                    1.,
                    &mut contacts,
                );
            }
            rig.nodes[0].pos.x - p.x
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aetherium::DEFAULT_SEED;
    #[test]
    fn seeded_footprints_preserve_clearings_and_match_the_visual_perimeter() {
        for seed in 0..80 {
            let w = World::new(seed);
            let grove = Shelters::new(w);
            assert_eq!(grove.canopies, Shelters::new(w).canopies);
            for roof in grove.canopies {
                assert_eq!(w.region(roof.center), Region::Grove);
                assert_eq!(grove.cover(roof.center), 1.);
                for angle in [0., 0.2, 1.8, 3.9] {
                    assert!(roof.cover(roof.point(angle, 0.999)) < 0.001);
                    assert_eq!(roof.cover(roof.point(angle, 1.01)), 0.);
                    assert!(roof.cover(roof.point(angle, 0.5)) > 0.8);
                }
            }
        }
    }
    #[test]
    fn rigs_change_displacement_only_with_an_enabled_local_field() {
        let w = World::new(DEFAULT_SEED);
        let grove = Shelters::new(w);
        assert_eq!(grove.cover(Vec2::new(f32::NAN, 0.)), 0.);
        let [[roof, roof_off], [plain, plain_off], [river, river_off]] = measure(w, &grove);
        assert_eq!(plain, plain_off);
        assert!(roof < roof_off - 8. && roof > roof_off * 0.72);
        assert!(river > river_off + 14. && river < river_off + 31.);
        assert_eq!(
            MotionField {
                flow: Vec2::new(f32::NAN, 0.),
                shade: f32::NAN
            }
            .transport(Vec2::ZERO),
            Vec2::ZERO
        );
    }
}
