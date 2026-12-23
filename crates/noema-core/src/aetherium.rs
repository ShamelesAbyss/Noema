//! Deterministic geography shared by the desktop renderer and locomotion.
pub mod echo;
pub mod shelter;
use crate::{SplitMix64, Vec2};

pub const DEFAULT_SEED: u64 = 0xA37E_231B_4650_CEDA;
pub const RADIUS: f32 = 3600.;
pub const DAY_SECONDS: f32 = 240.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Region {
    Forest,
    River,
    Grove,
    Expanse,
    Cathedral,
}
impl Region {
    pub const ALL: [Self; 5] = [
        Self::Forest,
        Self::River,
        Self::Grove,
        Self::Expanse,
        Self::Cathedral,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Forest => "Mnemonic Forest",
            Self::River => "Harmonic Rivers",
            Self::Grove => "Genesis Groves",
            Self::Expanse => "Obsidian Expanse",
            Self::Cathedral => "Resonance Cathedral",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct World {
    pub seed: u64,
    pub offset: Vec2,
    pub phase: f32,
    channel: [f32; 4],
    width: [f32; 2],
    landmarks: [Vec2; 4],
    lakes: [[f32; 4]; 2],
}
impl World {
    pub fn new(seed: u64) -> Self {
        let mut r = SplitMix64::new(seed);
        Self {
            seed,
            offset: Vec2::new(r.range_f32(-270., 270.), r.range_f32(-270., 270.)),
            phase: r.range_f32(0., std::f32::consts::TAU),
            channel: [420., 0.00115, 135., 0.0031],
            width: [138., 58.],
            lakes: [[0.; 4]; 2],
            landmarks: [
                Vec2::new(-1410., -1140.),
                Vec2::new(-1060., 1130.),
                Vec2::new(1320., 1240.),
                Vec2::new(1450., -1100.),
            ],
        }
    }
    /// Seeded geography for new Living ecosystems. Classic Aetherium keeps its map.
    pub fn living(seed: u64) -> Self {
        let mut world = Self::new(seed);
        let mut rng = SplitMix64::new(seed ^ 0x4c49_5649_4e47_4745);
        world.channel = [
            rng.range_f32(220., 575.),
            rng.range_f32(0.0008, 0.00155),
            rng.range_f32(54., 185.),
            rng.range_f32(0.0025, 0.0042),
        ];
        world.width = [rng.range_f32(72., 220.), rng.range_f32(26., 109.)];
        for landmark in &mut world.landmarks {
            *landmark += Vec2::new(rng.range_f32(-420., 420.), rng.range_f32(-310., 310.));
        }
        // Some basins have no lake, some have a broad inland lake with a
        // dry island; on other seeds an oxbow touches the main river.
        for (i, lake) in world.lakes.iter_mut().enumerate() {
            let shape = SplitMix64::mix_u64(seed ^ ((i as u64 + 1) * 0x2d71_5a9c));
            let enabled = shape & 3 != 0;
            if enabled {
                let x = if i == 0 { -1450. } else { 1380. } + rng.range_f32(-500., 500.);
                let y = if i == 0 { -400. } else { 380. } + rng.range_f32(-600., 600.);
                let outer = rng.range_f32(245., 540.);
                let island = if shape & 4 == 0 {
                    0.
                } else {
                    outer * rng.range_f32(0.14, 0.30)
                };
                *lake = [x + world.offset.x, y + world.offset.y, outer, island];
            }
        }
        world
    }

    /// The terrain shader uses these same coefficients as locomotion.
    pub fn channel_profile(self) -> ([f32; 4], [f32; 2]) {
        (self.channel, self.width)
    }

    pub fn habitat_anchors(self) -> [Vec2; 4] {
        self.landmarks
    }

    pub fn river(self, x: f32) -> f32 {
        let t = x - self.offset.x;
        let [wide, long, tight, short] = self.channel;
        self.offset.y + wide * (t * long + self.phase).sin() + tight * (t * short).sin()
    }
    pub fn river_width(self, x: f32) -> f32 {
        self.width[0] + self.width[1] * (x * 0.0021 + self.phase).cos().powi(2)
    }
    pub fn landmark(self, region: Region) -> Vec2 {
        let ix = match region {
            Region::Forest => 0,
            Region::Grove => 1,
            Region::Expanse => 2,
            Region::Cathedral => 3,
            Region::River => return Vec2::new(self.offset.x, self.river(self.offset.x)),
        };
        self.landmarks[ix] + self.offset
    }
    pub fn lakes(self) -> [[f32; 4]; 2] {
        self.lakes
    }

    /// Signed-safe relative width: below one is water. Island interiors
    /// remain land even when surrounded by an inland lake.
    pub fn water_ratio(self, p: Vec2) -> f32 {
        let mut wet = (p.y - self.river(p.x)).abs() / self.river_width(p.x);
        for [x, y, outer, island] in self.lakes {
            if outer > 0. {
                let r = (p - Vec2::new(x, y)).length();
                let ratio = (r / outer).max(if island > 0. {
                    island / r.max(0.01)
                } else {
                    0.
                });
                wet = wet.min(ratio);
            }
        }
        wet
    }

    pub fn region(self, p: Vec2) -> Region {
        if self.water_ratio(p) < 1. {
            return Region::River;
        }
        [
            Region::Forest,
            Region::Grove,
            Region::Expanse,
            Region::Cathedral,
        ]
        .into_iter()
        .min_by(|a, b| {
            (self.landmark(*a) - p)
                .length_squared()
                .total_cmp(&(self.landmark(*b) - p).length_squared())
        })
        .unwrap_or(Region::Forest)
    }

    /// The visible channel is the same corridor that applies a continuous,
    /// bypassable drift. No barrier, harm, or resource changes.
    pub fn flow(self, p: Vec2, seconds: f32) -> Vec2 {
        if !p.x.is_finite() || !p.y.is_finite() || !seconds.is_finite() {
            return Vec2::ZERO;
        }
        let x = p.x - self.offset.x;
        let [wide, long, tight, short] = self.channel;
        let derivative =
            wide * long * (x * long + self.phase).cos() + tight * short * (x * short).cos();
        let center = (p.y - self.river(p.x)).abs() / self.river_width(p.x);
        if center >= 1. {
            for [lx, ly, radius, island] in self.lakes {
                let delta = p - Vec2::new(lx, ly);
                let d = delta.length();
                if d > island && d < radius && d > 0.1 {
                    return Vec2::new(-delta.y, delta.x) * ((1. - d / radius) * 5. / d);
                }
            }
        }
        let wet = (1. - center).clamp(0., 1.);
        let strength = (21. + 6. * (seconds.rem_euclid(60.) * (std::f32::consts::TAU / 60.)).sin())
            * wet
            * wet;
        Vec2::new(strength, strength * derivative)
    }
    pub fn illumination(self, seconds: f32) -> f32 {
        if !seconds.is_finite() {
            return 0.;
        }
        0.5 + 0.5 * (seconds.rem_euclid(DAY_SECONDS) / DAY_SECONDS * std::f32::consts::TAU).cos()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn living_map_changes_topology_parameters_and_keeps_real_water_flow() {
        let base = World::new(41);
        let living = World::living(41);
        let other = World::living(771);
        assert_ne!(base.habitat_anchors(), living.habitat_anchors());
        assert_ne!(living.habitat_anchors(), other.habitat_anchors());
        assert_ne!(living.channel_profile(), other.channel_profile());
        assert_eq!(
            living.channel_profile(),
            World::living(41).channel_profile()
        );
        for seed in 0..32 {
            let world = World::living(seed);
            for x in [-3000_f32, -900., 0., 1000., 3000.] {
                let y = world.river(x);
                let actual = world.flow(Vec2::new(x, y), 9.);
                let slope = (world.river(x + 2.) - world.river(x - 2.)) / 4.;
                assert_eq!(world.region(Vec2::new(x, y)), Region::River);
                assert!((actual.y / actual.x - slope).abs() < 0.001);
                let bank = Vec2::new(x, y + world.river_width(x) + 2.);
                if world.water_ratio(bank) >= 1. {
                    assert_eq!(world.flow(bank, 9.), Vec2::ZERO);
                }
                assert!(world.flow(bank, 9.).length() <= 5.);
            }
        }
    }

    #[test]
    fn generated_lakes_and_islands_change_wet_terrain_without_affecting_classic() {
        assert_eq!(World::new(41).lakes(), [[0.; 4]; 2]);
        let count = |seed| {
            World::living(seed)
                .lakes()
                .iter()
                .filter(|v| v[2] > 0.)
                .count()
        };
        assert_eq!([count(39), count(0), count(1)], [0, 1, 2]);
        let w = World::living(1);
        assert_eq!(w.lakes(), World::living(1).lakes());
        for [x, y, r, island] in w.lakes().into_iter().filter(|p| p[2] > 0.) {
            let shore = Vec2::new(x + (r + island) * 0.5, y);
            assert_eq!(w.region(shore), Region::River);
            assert!(w.water_ratio(shore) < 1.);
            if island > 0. && (y - w.river(x)).abs() >= w.river_width(x) {
                assert!(w.water_ratio(Vec2::new(x, y)) >= 1.);
            }
        }
    }

    #[test]
    fn seeded_landmarks_and_connected_water() {
        let w = World::new(DEFAULT_SEED);
        let other = World::new(41);
        assert_ne!(w.offset, other.offset);
        assert_eq!(w.offset, World::new(DEFAULT_SEED).offset);
        for b in Region::ALL {
            assert_eq!(w.region(w.landmark(b)), b);
        }
        for x in (-3000..=3000).step_by(12).map(|x| x as f32) {
            let y = w.river(x);
            assert!(w.flow(Vec2::new(x, y), 4.).x > 20.);
            assert_eq!(w.flow(Vec2::new(x, y - 210.), 4.), Vec2::ZERO);
            let slope = (w.river(x + 1.) - w.river(x - 1.)) * 0.5;
            let tangent = w.flow(Vec2::new(x, y), 4.);
            assert!((tangent.y / tangent.x - slope).abs() < 0.0002);
            assert!((w.river(x + 12.) - y).abs() < 12.);
        }
        assert_eq!(w.flow(Vec2::new(f32::NAN, 0.), 4.), Vec2::ZERO);
        assert_eq!(w.illumination(0.), w.illumination(DAY_SECONDS));
        assert!(w.illumination(120.) < 0.001);
        let at = w.landmark(Region::River);
        assert_eq!(w.flow(at, 0.), w.flow(at, DAY_SECONDS));
        assert!((w.flow(at, DAY_SECONDS - 0.001) - w.flow(at, 0.)).length() < 0.005);
    }
}
