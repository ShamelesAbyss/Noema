//! Bounded projection of the pinned EIDOLITH Cosmogenesis plans into Aetherium.
//! This is read-only suitability, not a second food store or terrain authority.
//! NOEMA's real channel/lakes still decide where land exists; the same canonical
//! habitat stock grid owns what creatures actually eat and save.
use eidolith::{
    genesis::Size,
    worldforge::cosmogenesis::{
        descriptor::lattice_noise, ModifierFlags, SubsurfaceHabitat, WorldDescriptor, WorldPlan,
        DOMAIN_CLIMATE, DOMAIN_HABITAT, DOMAIN_UPLIFT,
    },
};
use noema_core::{
    aetherium::{World, RADIUS},
    Vec2,
};

pub(crate) const SIDE: usize = 32;
const AXIS_SALT: u64 = 0x4174_6865_7269_756d; // Same orthogonal climate axes as LUMEN atlas.
const STOCK_MAX: u16 = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum BiomeKind {
    OpenWater,
    Reedbank,
    PearlFen,
    LanternCanopy,
    Sporewood,
    GlassMeadow,
    PrismBarrens,
    BasaltWastes,
    EmberSteppe,
    FrostScree,
    TwilightHeath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlantKind {
    None,
    Reed,
    Fern,
    Moss,
    Fungus,
    Grass,
    Lichen,
    Succulent,
}

#[derive(Clone, Copy)]
struct Spec {
    kind: BiomeKind,
    plant: PlantKind,
    palette: [u8; 3],
    // Moisture, warmth and relief targets in the engine's q12 scale.
    niche: [i32; 3],
    fertility: i32,
    canopy: i32,
    warmth_bias: i32,
    favored_rock: Option<SubsurfaceHabitat>,
}

const SPECS: [Spec; 10] = [
    Spec {
        kind: BiomeKind::Reedbank,
        plant: PlantKind::Reed,
        palette: [106, 206, 169],
        niche: [3300, 2450, 1650],
        fertility: 3200,
        canopy: 1180,
        warmth_bias: -180,
        favored_rock: Some(SubsurfaceHabitat::ClayGallery),
    },
    Spec {
        kind: BiomeKind::PearlFen,
        plant: PlantKind::Moss,
        palette: [89, 151, 117],
        niche: [3650, 1650, 1400],
        fertility: 2400,
        canopy: 2160,
        warmth_bias: -410,
        favored_rock: Some(SubsurfaceHabitat::ClayGallery),
    },
    Spec {
        kind: BiomeKind::LanternCanopy,
        plant: PlantKind::Fern,
        palette: [122, 201, 95],
        niche: [3190, 2690, 2060],
        fertility: 3340,
        canopy: 3450,
        warmth_bias: -280,
        favored_rock: Some(SubsurfaceHabitat::RootChamber),
    },
    Spec {
        kind: BiomeKind::Sporewood,
        plant: PlantKind::Fungus,
        palette: [193, 129, 236],
        niche: [3150, 1590, 2110],
        fertility: 2900,
        canopy: 3010,
        warmth_bias: -350,
        favored_rock: Some(SubsurfaceHabitat::RootChamber),
    },
    Spec {
        kind: BiomeKind::GlassMeadow,
        plant: PlantKind::Grass,
        palette: [185, 235, 157],
        niche: [2550, 2470, 2050],
        fertility: 3010,
        canopy: 880,
        warmth_bias: 0,
        favored_rock: None,
    },
    Spec {
        kind: BiomeKind::PrismBarrens,
        plant: PlantKind::Lichen,
        palette: [151, 156, 255],
        niche: [1530, 2080, 2780],
        fertility: 1210,
        canopy: 740,
        warmth_bias: 90,
        favored_rock: Some(SubsurfaceHabitat::CrystalChamber),
    },
    Spec {
        kind: BiomeKind::BasaltWastes,
        plant: PlantKind::Succulent,
        palette: [231, 131, 115],
        niche: [1150, 3550, 1440],
        fertility: 630,
        canopy: 360,
        warmth_bias: 760,
        favored_rock: Some(SubsurfaceHabitat::HotIntrusion),
    },
    Spec {
        kind: BiomeKind::EmberSteppe,
        plant: PlantKind::Grass,
        palette: [245, 188, 104],
        niche: [1850, 3070, 1930],
        fertility: 1640,
        canopy: 520,
        warmth_bias: 530,
        favored_rock: Some(SubsurfaceHabitat::DryTube),
    },
    Spec {
        kind: BiomeKind::FrostScree,
        plant: PlantKind::Lichen,
        palette: [174, 227, 245],
        niche: [1430, 990, 3070],
        fertility: 850,
        canopy: 370,
        warmth_bias: -820,
        favored_rock: Some(SubsurfaceHabitat::DryTube),
    },
    Spec {
        kind: BiomeKind::TwilightHeath,
        plant: PlantKind::Fern,
        palette: [239, 123, 177],
        niche: [2280, 1840, 2460],
        fertility: 2120,
        canopy: 1620,
        warmth_bias: -140,
        favored_rock: None,
    },
];

impl BiomeKind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::OpenWater => "Open Water",
            Self::Reedbank => "Reedbank",
            Self::PearlFen => "Pearl Fen",
            Self::LanternCanopy => "Lantern Canopy",
            Self::Sporewood => "Sporewood",
            Self::GlassMeadow => "Glass Meadow",
            Self::PrismBarrens => "Prism Barrens",
            Self::BasaltWastes => "Basalt Wastes",
            Self::EmberSteppe => "Ember Steppe",
            Self::FrostScree => "Frost Scree",
            Self::TwilightHeath => "Twilight Heath",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FieldSample {
    pub(crate) biome: BiomeKind,
    pub(crate) plant: PlantKind,
    pub(crate) fertility: u16,
    pub(crate) warmth: u16,
    pub(crate) canopy: u16,
    pub(crate) palette: [u8; 3],
}

impl FieldSample {
    pub(crate) fn initial_producer(self) -> u16 {
        if self.plant == PlantKind::None {
            0
        } else {
            80 + (u32::from(self.fertility) * 1800 / u32::from(STOCK_MAX)) as u16
        }
    }

    pub(crate) fn producer_capacity(self) -> u16 {
        if self.plant == PlantKind::None {
            0
        } else {
            320 + (u32::from(self.fertility) * 3776 / u32::from(STOCK_MAX)) as u16
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EngineField {
    cells: Box<[FieldSample]>,
}

#[derive(Clone, Copy)]
struct Climate {
    moisture: i32,
    warmth: i32,
    relief: i32,
    rock: SubsurfaceHabitat,
    shore: bool,
    water: bool,
    fine: i32,
}

fn axis(seed: u64) -> WorldPlan {
    WorldPlan::build(WorldDescriptor::new(
        Size::Tiny,
        i64::from_le_bytes(seed.to_le_bytes()),
        ModifierFlags::NONE,
    ))
}

fn climate(
    world: World,
    east: &WorldPlan,
    south: &WorldPlan,
    fingerprint: u64,
    index: usize,
) -> Climate {
    let x = (index % SIDE) as i32;
    let y = (index / SIDE) as i32;
    let width = SIDE as i32;
    let noise = |ns, sx, sy, ord| lattice_noise(fingerprint, ns, x, y, sx, sy, ord) - 2048;
    let warp_x = noise(DOMAIN_UPLIFT, 11, 13, 70);
    let warp_y = noise(DOMAIN_UPLIFT, 13, 11, 71);
    let at = |plan: &WorldPlan, cell: i32, warp: i32| {
        ((2 * cell + 1) * plan.width / (2 * width) - plan.width / 2 + warp * plan.width / 24_576)
            .clamp(-plan.width / 2, plan.width / 2 - 1)
    };
    let ex = at(east, x, warp_x);
    let sy = at(south, y, warp_y);
    let e = east.region_for_x(ex);
    let s = south.region_for_x(sy);
    let position = Vec2::new(
        ((x as f32 + 0.5) / SIDE as f32 - 0.5) * 2. * RADIUS,
        ((y as f32 + 0.5) / SIDE as f32 - 0.5) * 2. * RADIUS,
    );
    let water = world.water_ratio(position);
    let combine = |left: u16, right: u16| (i32::from(left) * 58 + i32::from(right) * 42) / 100;
    let moisture = (combine(e.moisture, s.moisture)
        + noise(DOMAIN_CLIMATE, 7, 9, 72) / 2
        + if water < 1.6 { 490 } else { 0 })
    .clamp(0, 4096);
    let warmth = (combine(e.heat, s.heat) + noise(DOMAIN_CLIMATE, 10, 8, 73) / 3).clamp(0, 4096);
    let relief = (1810
        + (east.sea_y - east.surface_y(ex) + south.sea_y - south.surface_y(sy)) * 3
        + noise(DOMAIN_UPLIFT, 8, 8, 74) / 2)
        .clamp(0, 4096);
    Climate {
        moisture,
        warmth,
        relief,
        rock: if noise(DOMAIN_HABITAT, 6, 5, 75) > 0 {
            e.subsurface_habitat
        } else {
            s.subsurface_habitat
        },
        shore: water < 2.05,
        water: water < 1.,
        fine: noise(DOMAIN_HABITAT, 4, 4, 76),
    }
}

fn suitability(spec: Spec, climate: Climate) -> i32 {
    let [wet, warm, relief] = spec.niche;
    let geology = if spec.favored_rock == Some(climate.rock) {
        730
    } else {
        0
    };
    geology
        - (wet - climate.moisture).abs()
        - (warm - climate.warmth).abs() * 3 / 4
        - (relief - climate.relief).abs() / 2
        + if spec.kind == BiomeKind::Reedbank && climate.shore {
            1000
        } else {
            0
        }
}

fn distance_squared(a: usize, b: usize) -> i32 {
    let delta = |a, b| a as i32 - b as i32;
    delta(a % SIDE, b % SIDE).pow(2) + delta(a / SIDE, b / SIDE).pow(2)
}

impl EngineField {
    pub(crate) fn build(seed: u64) -> Self {
        let world = World::living(seed);
        let east = axis(seed);
        let south = axis(seed.rotate_left(27) ^ AXIS_SALT);
        let fingerprint = east.fingerprint ^ south.fingerprint.rotate_left(31);
        let climates = (0..SIDE * SIDE)
            .map(|i| climate(world, &east, &south, fingerprint, i))
            .collect::<Vec<_>>();

        // Establish a geographically suitable foothold of each land type
        // before tessellating districts. This avoids "many biomes" where all
        // but two are swallowed by broad climate bands. Each large district
        // competes against its neighbors instead of stamping isolated tiles.
        let mut anchors = Vec::with_capacity(SPECS.len() * 2);
        for pass in 0..2 {
            for order in 0..SPECS.len() {
                let i = if order == 0 {
                    0
                } else {
                    1 + (order - 1 + (fingerprint % 9) as usize) % 9
                };
                let spec = SPECS[i];
                let best = climates
                    .iter()
                    .copied()
                    .enumerate()
                    .filter_map(|(at, c)| {
                        if c.water || (i == 0 && !c.shore) {
                            return None;
                        }
                        let gap = anchors
                            .iter()
                            .map(|&(other, _)| distance_squared(at, other))
                            .min()
                            .unwrap_or(256);
                        if gap < if pass == 0 { 9 } else { 16 } {
                            return None;
                        }
                        Some((suitability(spec, c) + gap.min(100) * 14 + c.fine / 6, at))
                    })
                    .max();
                if let Some((_, center)) = best {
                    anchors.push((center, i));
                }
            }
        }

        let bounded = |v: i32| v.clamp(0, i32::from(STOCK_MAX)) as u16;
        let cells = climates
            .iter()
            .copied()
            .enumerate()
            .map(|(at, c)| {
                if c.water {
                    return FieldSample {
                        biome: BiomeKind::OpenWater,
                        plant: PlantKind::None,
                        fertility: 0,
                        warmth: bounded(c.warmth - 370),
                        canopy: 0,
                        palette: [72, 128, 191],
                    };
                }
                let spec = anchors
                    .iter()
                    .filter_map(|&(center, i)| {
                        let spec = SPECS[i];
                        if i == 0 && !c.shore {
                            return None;
                        }
                        let distance = distance_squared(at, center);
                        // The local anchor and immediately adjacent cells keep this
                        // niche's signature even where the wider ecotone overlaps.
                        let foothold = if distance <= 1 { 12_000 } else { 0 };
                        Some((foothold + suitability(spec, c) / 4 - distance * 35, i))
                    })
                    .max()
                    .map_or(SPECS[4], |(_, i)| SPECS[i]);
                FieldSample {
                    biome: spec.kind,
                    plant: spec.plant,
                    palette: spec.palette,
                    fertility: bounded(spec.fertility + (c.moisture - 2048) / 3 + c.fine / 4),
                    warmth: bounded(c.warmth + spec.warmth_bias),
                    canopy: bounded(spec.canopy + (c.moisture - 2048) / 4 + c.fine / 8),
                }
            })
            .collect();
        Self { cells }
    }

    pub(crate) fn sample(&self, x: f32, y: f32) -> FieldSample {
        let axis = |v: f32| {
            let finite = if v.is_finite() { v.clamp(0., 1.) } else { 0.5 };
            ((finite * SIDE as f32) as usize).min(SIDE - 1)
        };
        self.cells[axis(y) * SIDE + axis(x)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_is_seeded_and_covers_ten_distinct_dry_ecologies() {
        for seed in [0, 1, 41, 73, 771, 20261222, u64::MAX] {
            let field = EngineField::build(seed);
            assert_eq!(field, EngineField::build(seed));
            assert_ne!(field, EngineField::build(seed.wrapping_add(1)));
            let mut counts = [0usize; 11];
            for site in &field.cells {
                counts[site.biome as usize] += 1;
                assert!(
                    site.fertility <= STOCK_MAX
                        && site.warmth <= STOCK_MAX
                        && site.canopy <= STOCK_MAX
                );
                assert!(site.initial_producer() <= site.producer_capacity());
                assert_eq!(
                    site.initial_producer() == 0,
                    site.biome == BiomeKind::OpenWater
                        || site.fertility == 0 && site.plant == PlantKind::None
                );
            }
            assert!(
                counts.iter().all(|&count| count >= 3),
                "seed {seed}, counts {counts:?}"
            );
        }
    }

    #[test]
    fn hydrology_wins_and_other_biomes_appear_as_actual_patches() {
        let seed = 1;
        let field = EngineField::build(seed);
        let world = World::living(seed);
        let mut adjacent_same = 0;
        for (i, cell) in field.cells.iter().enumerate() {
            let x = (i % SIDE) as f32 + 0.5;
            let y = (i / SIDE) as f32 + 0.5;
            let p = Vec2::new(
                (x / SIDE as f32 - 0.5) * 2. * RADIUS,
                (y / SIDE as f32 - 0.5) * 2. * RADIUS,
            );
            assert_eq!(field.sample(x / SIDE as f32, y / SIDE as f32), *cell);
            assert_eq!(
                cell.biome == BiomeKind::OpenWater,
                world.water_ratio(p) < 1.
            );
            if i % SIDE > 0 && field.cells[i - 1].biome == cell.biome {
                adjacent_same += 1;
            }
        }
        assert!(adjacent_same > SIDE * SIDE / 2);
        assert_eq!(
            field.sample(f32::NAN, f32::INFINITY),
            field.sample(0.5, 0.5)
        );
        assert_eq!(BiomeKind::LanternCanopy.name(), "Lantern Canopy");
    }
}
