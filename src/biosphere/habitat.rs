//! Deterministic fantasy habitat. All stocks and weather values use 0..=4096 fixed
//! units. Resource ticks are game clock units, not display frames or wall time.
//! Rain supplies water, local fertility supplies nutrients, and producer turnover
//! recycles into decomposing litter. This is not a biological or energy model.

use noema_core::{
    aetherium::{Region, World, RADIUS},
    Vec2,
};
use serde::{Deserialize, Serialize};

pub const SIDE: usize = 32;
pub const STOCK_MAX: u16 = 4096;
const MAX_TICKS_PER_CALL: u32 = 120;
const DAYS_PER_SEASON: u64 = 240;
const MAX_TICK: u64 = u64::MAX - 1;
const SNAPSHOT_VERSION: u16 = 1;
const MAX_SNAPSHOT_BYTES: usize = 180 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Season {
    Bloom,
    Warm,
    Harvest,
    Frost,
}

impl Season {
    fn at(tick: u64) -> Self {
        match (tick / DAYS_PER_SEASON) % 4 {
            0 => Self::Bloom,
            1 => Self::Warm,
            2 => Self::Harvest,
            _ => Self::Frost,
        }
    }

    fn weather(self) -> (u16, u16, u16) {
        // Rain baseline, evaporation baseline, growth coefficient.
        match self {
            Self::Bloom => (22, 9, 22),
            Self::Warm => (10, 18, 17),
            Self::Harvest => (17, 12, 13),
            Self::Frost => (12, 7, 5),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    moisture: u16,
    producer: u16,
    nutrients: u16,
    detritus: u16,
    fertility: u16,
    exposure: u16,
    water_source: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HabitatSample {
    pub season: Season,
    pub rain: u16,
    pub drought: bool,
    pub moisture: u16,
    pub producer: u16,
    pub nutrients: u16,
    pub detritus: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Habitat {
    seed: u64,
    tick: u64,
    sites: Vec<Site>,
}

#[derive(Serialize)]
struct SnapshotRef<'a> {
    version: u16,
    seed: u64,
    tick: u64,
    sites: &'a [Site],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u16,
    seed: u64,
    tick: u64,
    sites: Vec<Site>,
}

impl Habitat {
    pub fn new(seed: u64) -> Self {
        Self::with_hydrology(seed, |_, _| 0)
    }

    /// Adapter samples engine hydrology once at each cell center. A mapped
    /// water input in 0..=4096 raises starting soil water and maintains humid
    /// shores during drought. The native world need not be consulted per tick.
    pub fn with_hydrology(seed: u64, mut water: impl FnMut(f32, f32) -> u16) -> Self {
        let sites = (0..SIDE * SIDE)
            .map(|i| {
                let patch = (i % SIDE / 4 + (i / SIDE / 4) * (SIDE / 4)) as u64;
                let humidity = variation(seed, patch, 1, 1900);
                let richness = variation(seed, patch, 2, 1900);
                let local = variation(seed, i as u64, 3, 280);
                let x = ((i % SIDE) as f32 + 0.5) / SIDE as f32;
                let y = ((i / SIDE) as f32 + 0.5) / SIDE as f32;
                let water_source = water(x, y).min(STOCK_MAX);
                Site {
                    moisture: (800 + humidity + local + water_source / 2).min(STOCK_MAX),
                    nutrients: 900 + richness + local,
                    producer: 300 + (humidity + richness) / 4 + local,
                    detritus: local / 4,
                    fertility: 4 + richness / 300,
                    exposure: humidity / 400,
                    water_source,
                }
            })
            .collect();
        Self {
            seed,
            tick: 0,
            sites,
        }
    }

    pub(super) fn world_founder_sites(&self, count: usize, world: World) -> Vec<Vec2> {
        let anchor = world.landmark(Region::Grove);
        let home = (
            anchor.x / (2. * RADIUS) + 0.5,
            anchor.y / (2. * RADIUS) + 0.5,
        );
        self.founder_sites(count, home, |x, y| {
            let at = world_point(x, y);
            let banks = world.water_ratio(at);
            if banks < 1. {
                return None;
            }
            // Shore colonies get access to the watershed without hatching
            // underwater. The rest are balanced across their real regions.
            let region = if banks <= 1.34 {
                Region::River
            } else {
                world.region(at)
            };
            Region::ALL
                .iter()
                .position(|&candidate| candidate == region)
        })
        .into_iter()
        .map(|(x, y)| world_point(x, y))
        .collect()
    }

    pub(super) fn field_founder_sites(
        &self,
        count: usize,
        world: World,
        engine_field: &super::engine_field::EngineField,
    ) -> Vec<Vec2> {
        let anchor = world.landmark(Region::Grove);
        let home = (
            anchor.x / (2. * RADIUS) + 0.5,
            anchor.y / (2. * RADIUS) + 0.5,
        );
        let picks = self.founder_sites(count, home, |x, y| {
            let field = engine_field.sample(x, y);
            if world.water_ratio(world_point(x, y)) < 1.
                || field.biome == super::engine_field::BiomeKind::OpenWater
            {
                None
            } else {
                Some(field.biome as usize)
            }
        });
        if picks.len() != count {
            return self.world_founder_sites(count, world);
        }
        picks.into_iter().map(|(x, y)| world_point(x, y)).collect()
    }

    /// Pick separated, traversable colonies from real geography and local
    /// producer stocks. Small groups start within interaction range, but only
    /// one is placed near the opening camera; other groups must be discovered.
    /// This is used for fresh hatches only, not for checkpoint restoration.
    fn founder_sites(
        &self,
        count: usize,
        home: (f32, f32),
        mut habitat_at: impl FnMut(f32, f32) -> Option<usize>,
    ) -> Vec<(f32, f32)> {
        const REGIONS: usize = 11;
        const GROUP: usize = 3;
        let mut region_counts = [0usize; REGIONS];
        let mut candidates = Vec::with_capacity(SIDE * SIDE);
        for (i, site) in self.sites.iter().enumerate() {
            let x = (i % SIDE) as f32 + 0.5;
            let y = (i / SIDE) as f32 + 0.5;
            let center = (x / SIDE as f32, y / SIDE as f32);
            let Some(region) = habitat_at(center.0, center.1).filter(|&r| r < REGIONS) else {
                continue;
            };
            let sign = if variation(self.seed, i as u64, 6, 2) == 0 {
                -1.
            } else {
                1.
            };
            let positions = [(-0.16, -0.10), (0.16, -0.10), (0., 0.21)]
                .map(|(dx, dy)| ((x + dx * sign) / SIDE as f32, (y + dy * sign) / SIDE as f32));
            if positions.iter().any(|&(x, y)| habitat_at(x, y).is_none()) {
                continue;
            }
            let quality = i32::from(site.producer)
                + i32::from(site.nutrients) / 3
                + i32::from(variation(self.seed, i as u64, 7, 90));
            let home_dist = distance_squared(center, home);
            candidates.push((region, center, positions, quality, home_dist));
        }
        let mut centers = Vec::with_capacity(count.div_ceil(GROUP));
        let mut positions = Vec::with_capacity(count);
        while positions.len() < count {
            let best = candidates
                .iter()
                .enumerate()
                .filter_map(|(index, (region, center, _, quality, home_dist))| {
                    let clearance = centers
                        .iter()
                        .map(|&other| distance_squared(*center, other))
                        .fold(2., f32::min);
                    // Keep colonies at least three stock cells apart, including
                    // across region boundaries.
                    let group_gap = 3. / SIDE as f32;
                    if clearance < group_gap * group_gap {
                        return None;
                    }
                    let score = if centers.is_empty() {
                        (0, (home_dist * 1_000_000.) as i32)
                    } else {
                        (
                            region_counts[*region],
                            -quality - (clearance.min(0.032) * 18_000.) as i32,
                        )
                    };
                    Some((score, index))
                })
                .min();
            let Some((_, index)) = best else {
                break;
            };
            let (region, center, group, _, _) = candidates.swap_remove(index);
            region_counts[region] += 1;
            centers.push(center);
            let remaining = count - positions.len();
            positions.extend(group.into_iter().take(remaining));
        }
        positions
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string(&SnapshotRef {
            version: SNAPSHOT_VERSION,
            seed: self.seed,
            tick: self.tick,
            sites: &self.sites,
        })
        .map_err(|e| format!("Could not encode habitat checkpoint: {e}"))
    }

    /// Reject foreign worlds, unsupported formats, absurd clocks, forged
    /// immutable seed metadata, invalid stocks, and non-exact site counts.
    pub fn from_json(text: &str, expected_seed: u64) -> Result<Self, String> {
        if text.len() > MAX_SNAPSHOT_BYTES {
            return Err("Habitat checkpoint exceeds size limit.".into());
        }
        let snapshot: Snapshot =
            serde_json::from_str(text).map_err(|e| format!("Invalid habitat checkpoint: {e}"))?;
        if snapshot.version != SNAPSHOT_VERSION
            || snapshot.seed != expected_seed
            || snapshot.sites.len() != SIDE * SIDE
            || snapshot.tick > MAX_TICK
        {
            return Err(
                "Habitat checkpoint version, seed, grid size or clock does not match.".into(),
            );
        }
        let base = Self::new(expected_seed);
        if snapshot.sites.iter().zip(base.sites).any(|(s, expected)| {
            s.exposure != expected.exposure
                || s.fertility != expected.fertility
                || [
                    s.moisture,
                    s.producer,
                    s.nutrients,
                    s.detritus,
                    s.water_source,
                ]
                .iter()
                .any(|&value| value > STOCK_MAX)
        }) {
            return Err("Habitat checkpoint has invalid soil metadata or stocks.".into());
        }
        Ok(Self {
            seed: snapshot.seed,
            tick: snapshot.tick,
            sites: snapshot.sites,
        })
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Advances at most 120 ticks. Returns the number consumed, so a scheduler
    /// can retain excess elapsed ticks instead of silently losing them.
    pub fn advance(&mut self, ticks: u32) -> u32 {
        self.advance_with_soil(ticks, |_, _| (STOCK_MAX, 0, 0))
    }

    pub(super) fn seed_producers(&mut self, stock: impl Fn(f32, f32) -> u16) {
        for (index, site) in self.sites.iter_mut().enumerate() {
            let (x, y) = cell_center(index);
            site.producer = stock(x, y).min(STOCK_MAX);
        }
    }

    pub(super) fn advance_wilds(
        &mut self,
        ticks: u32,
        field: &super::engine_field::EngineField,
    ) -> u32 {
        self.advance_with_soil(ticks, |x, y| {
            let cell = field.sample(x, y);
            // Canopy retains rain, and fertile/lower ground receives bounded
            // groundwater recharge. Exposed mineral basins still dry down.
            let shade_retention = cell.canopy / 380;
            let equilibrium = 240u16 + cell.fertility / 2 + cell.canopy / 3;
            (cell.producer_capacity(), shade_retention, equilibrium)
        })
    }

    fn advance_with_soil(
        &mut self,
        ticks: u32,
        habitat: impl Fn(f32, f32) -> (u16, u16, u16),
    ) -> u32 {
        let count = ticks
            .min(MAX_TICKS_PER_CALL)
            .min((MAX_TICK - self.tick).min(u64::from(u32::MAX)) as u32);
        for _ in 0..count {
            let (rain, evaporation, growth, _) = weather(self.seed, self.tick);
            for (index, site) in self.sites.iter_mut().enumerate() {
                let (x, y) = cell_center(index);
                let (capacity, shade, equilibrium) = habitat(x, y);
                let recharge = equilibrium
                    .saturating_sub(site.moisture)
                    .div_ceil(36)
                    .min(30);
                evolve(
                    site,
                    rain + recharge,
                    evaporation.saturating_sub(shade),
                    growth,
                    capacity.min(STOCK_MAX),
                );
            }
            self.tick += 1;
        }
        count
    }

    /// Coordinates describe the finite habitat extent: [0, 1] on each axis.
    /// The sampler clamps finite out-of-range inputs and safely uses the center
    /// for non-finite axes. Grazing and deposition reject non-finite coordinates.
    pub fn sample(&self, x: f32, y: f32) -> HabitatSample {
        let site = self.sites[site_at(x, y)];
        let (rain, _, _, drought) = weather(self.seed, self.tick);
        HabitatSample {
            season: Season::at(self.tick),
            rain,
            drought,
            moisture: site.moisture,
            producer: site.producer,
            nutrients: site.nutrients,
            detritus: site.detritus,
        }
    }

    pub fn graze(&mut self, x: f32, y: f32, requested: u16) -> u16 {
        if !x.is_finite() || !y.is_finite() {
            return 0;
        }
        let site = &mut self.sites[site_at(x, y)];
        let actual = requested.min(site.producer);
        site.producer -= actual;
        actual
    }

    /// Remove litter from the same stock consumed by natural decomposition.
    pub fn scavenge(&mut self, x: f32, y: f32, requested: u16) -> u16 {
        if !x.is_finite() || !y.is_finite() {
            return 0;
        }
        let site = &mut self.sites[site_at(x, y)];
        let actual = requested.min(site.detritus);
        site.detritus -= actual;
        actual
    }

    /// Returns amount accepted. Full litter capacity does not silently absorb
    /// arbitrary input; the caller can retain or discard the rejected amount.
    pub fn deposit(&mut self, x: f32, y: f32, amount: u16) -> u16 {
        if !x.is_finite() || !y.is_finite() {
            return 0;
        }
        let site = &mut self.sites[site_at(x, y)];
        let accepted = amount.min(STOCK_MAX - site.detritus);
        site.detritus += accepted;
        accepted
    }
}

fn cell_center(index: usize) -> (f32, f32) {
    (
        ((index % SIDE) as f32 + 0.5) / SIDE as f32,
        ((index / SIDE) as f32 + 0.5) / SIDE as f32,
    )
}

fn world_point(x: f32, y: f32) -> Vec2 {
    Vec2::new((x - 0.5) * 2. * RADIUS, (y - 0.5) * 2. * RADIUS)
}

fn distance_squared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

fn axis(value: f32) -> usize {
    let value = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.5
    };
    ((value * SIDE as f32) as usize).min(SIDE - 1)
}

fn site_at(x: f32, y: f32) -> usize {
    axis(y) * SIDE + axis(x)
}

fn variation(seed: u64, key: u64, domain: u64, limit: u16) -> u16 {
    let mut x =
        seed ^ key.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ domain.wrapping_mul(0x94D0_49BB_1331_11EB);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) % u64::from(limit)) as u16
}

fn weather(seed: u64, tick: u64) -> (u16, u16, u16, bool) {
    let (normal_rain, normal_evaporation, growth) = Season::at(tick).weather();
    let drought = variation(seed, tick / 96, 4, 5) == 0;
    let storm = variation(seed, tick / 21, 5, 7) == 0;
    let rain = if drought {
        0
    } else {
        normal_rain + if storm { 22 } else { 0 }
    };
    (
        rain,
        normal_evaporation + if drought { 12 } else { 0 },
        growth,
        drought,
    )
}

fn evolve(site: &mut Site, rain: u16, evaporation: u16, growth: u16, capacity: u16) {
    site.moisture = site.moisture.saturating_sub(evaporation + site.exposure);
    site.moisture = (site.moisture + rain + site.water_source / 256).min(STOCK_MAX);

    // Litter becomes soil nutrients. Very dry ground slows the transformation.
    let decay = (site.detritus / 40 + 1)
        .min(1 + site.moisture / 192)
        .min(site.detritus)
        .min(STOCK_MAX - site.nutrients);
    site.detritus -= decay;
    site.nutrients += decay;

    let losses = (if site.moisture < 700 { 7 } else { 1 })
        .min(site.producer)
        .min(STOCK_MAX - site.detritus);
    site.producer -= losses;
    site.detritus += losses;

    // The producer budget is constrained by water, real mineral stock and
    // remaining cover. One unit of producer consumes one unit of nutrients.
    let gain = ((growth as u32 * site.moisture as u32 * site.nutrients as u32)
        / (STOCK_MAX as u32 * STOCK_MAX as u32)) as u16;
    let gain = gain
        .min(capacity.saturating_sub(site.producer))
        .min(site.nutrients);
    site.producer += gain;
    site.nutrients -= gain;
    site.nutrients = (site.nutrients + site.fertility).min(STOCK_MAX);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_drought_seed_preserves_forage_refuges_without_feeding_barrens() {
        use super::super::engine_field::{BiomeKind, EngineField};
        let seed = 5_952_368_954_641_599_961;
        let field = EngineField::build(seed);
        let mut baseline = Habitat::with_hydrology(seed, |x, y| {
            let p = world_point(x, y);
            let banks = World::living(seed).water_ratio(p);
            ((1. - (banks - 0.65).max(0.) * 0.54).clamp(0., 1.) * f32::from(STOCK_MAX)) as u16
        });
        baseline.seed_producers(|x, y| field.sample(x, y).initial_producer());
        let mut diversified = baseline.clone();
        for _ in 0..3 {
            baseline.advance_with_soil(112, |x, y| (field.sample(x, y).producer_capacity(), 0, 0));
            diversified.advance_wilds(112, &field);
        }
        let growing = |habitat: &Habitat| {
            habitat
                .sites
                .iter()
                .filter(|site| site.producer > 0)
                .count()
        };
        assert!(growing(&diversified) >= growing(&baseline) + 180);
        let mut moist_canopy = 0;
        let mut exposed_dry = 0;
        for i in 0..SIDE * SIDE {
            let (x, y) = cell_center(i);
            let biome = field.sample(x, y).biome;
            let site = diversified.sample(x, y);
            moist_canopy += usize::from(
                biome == BiomeKind::LanternCanopy && site.moisture > 1_100 && site.producer > 0,
            );
            exposed_dry += usize::from(biome == BiomeKind::BasaltWastes && site.moisture < 1_000);
            if biome == BiomeKind::OpenWater {
                assert_eq!(site.producer, 0);
            }
        }
        assert!(moist_canopy > 0 && exposed_dry > 0);
        assert_eq!(diversified.tick(), baseline.tick());
    }

    #[test]
    fn living_colonies_prefer_distinct_engine_biomes() {
        use super::super::engine_field::{BiomeKind, EngineField};
        for seed in [0, 1, 41, 771, u64::MAX] {
            let engine = EngineField::build(seed);
            let world = World::living(seed);
            let mut habitat = Habitat::new(seed);
            habitat.seed_producers(|x, y| engine.sample(x, y).initial_producer());
            let sites = habitat.field_founder_sites(32, world, &engine);
            assert_eq!(sites.len(), 32);
            let mut kinds = [false; 11];
            for at in &sites {
                assert!(world.water_ratio(*at) >= 1.);
                let sample = engine.sample(at.x / (2. * RADIUS) + 0.5, at.y / (2. * RADIUS) + 0.5);
                if sample.biome != BiomeKind::OpenWater {
                    kinds[sample.biome as usize] = true;
                }
            }
            assert!(
                kinds.into_iter().filter(|present| *present).count() >= 7,
                "{seed}"
            );
        }
    }

    #[test]
    fn procedural_capacity_changes_regrowth_without_rewriting_saved_stocks() {
        let mut habitat = Habitat::new(41);
        habitat.seed_producers(|x, _| if x < 0.5 { 512 } else { 0 });
        let above_cap = habitat.sample(0.2, 0.2).producer;
        assert_eq!(above_cap, 512);
        assert_eq!(habitat.sample(0.8, 0.2).producer, 0);
        let json = habitat.to_json().unwrap();
        let mut restored = Habitat::from_json(&json, 41).unwrap();
        assert_eq!(restored.sample(0.2, 0.2).producer, above_cap);
        restored.advance_with_soil(1, |_, _| (0, 0, 0));
        let remaining = restored.sample(0.2, 0.2).producer;
        assert!(remaining <= above_cap && remaining >= above_cap - 7);
        assert_eq!(restored.sample(0.8, 0.2).producer, 0);
    }

    #[test]
    fn living_world_founders_never_spawn_submerged_and_start_near_camera() {
        for seed in (0..96).chain([713, 123_456_789, u64::MAX]) {
            let world = World::living(seed);
            let sites = Habitat::new(seed).world_founder_sites(32, world);
            assert_eq!(sites.len(), 32, "seed {seed}");
            assert!(
                sites.iter().all(|&p| world.water_ratio(p) >= 1.),
                "seed {seed}"
            );
            let camera = world.landmark(Region::Grove);
            assert!(
                sites[..3].iter().all(|&p| (p - camera).length() < 410.),
                "seed {seed}"
            );
            let mut regions = [false; 5];
            for &site in &sites {
                let region = if world.water_ratio(site) <= 1.4 {
                    Region::River
                } else {
                    world.region(site)
                };
                regions[Region::ALL.iter().position(|&k| k == region).unwrap()] = true;
            }
            assert!(
                regions.into_iter().filter(|&present| present).count() >= 4,
                "seed {seed}"
            );
        }
    }

    #[test]
    fn founder_colonies_are_reproducible_separated_and_dry() {
        let classify =
            |x: f32, y: f32| (!(0.42..0.53).contains(&y)).then_some(((x * 5.) as usize).min(4));
        let home = (0.28, 0.71);
        let h = Habitat::new(73);
        let sites = h.founder_sites(32, home, classify);
        assert_eq!(sites, h.founder_sites(32, home, classify));
        assert_ne!(sites, Habitat::new(74).founder_sites(32, home, classify));
        assert_eq!(sites.len(), 32);
        assert!(sites.iter().all(|&(x, y)| classify(x, y).is_some()));
        assert!(sites[..3]
            .iter()
            .all(|&p| distance_squared(p, home) < 0.04_f32.powi(2)));
        for colony in sites.chunks(3) {
            for &p in colony.iter().skip(1) {
                assert!((0.008_f32.powi(2)..0.013_f32.powi(2))
                    .contains(&distance_squared(p, colony[0])));
            }
        }
        for (i, &p) in sites.iter().enumerate() {
            for (j, &other) in sites.iter().enumerate().skip(i + 1) {
                if i / 3 != j / 3 {
                    assert!(distance_squared(p, other) > 0.08_f32.powi(2));
                }
            }
        }
        let mut regions = [false; 5];
        for &(x, y) in &sites {
            regions[classify(x, y).unwrap()] = true;
        }
        assert!(regions.into_iter().all(|present| present));
    }

    #[test]
    fn deterministic_ticks_and_seed_change() {
        let mut a = Habitat::new(42);
        let mut b = a.clone();
        assert_ne!(a, Habitat::new(43));
        for _ in 0..80 {
            a.advance(17);
        }
        for _ in 0..136 {
            b.advance(10);
        }
        assert_eq!(a, b);
        assert_eq!(a.tick(), 1360);
    }

    #[test]
    fn drought_loses_water_and_litter_recycles() {
        let mut site = Site {
            moisture: 1400,
            detritus: 400,
            ..Site::default()
        };
        evolve(&mut site, 0, 28, 0, STOCK_MAX);
        assert_eq!(site.moisture, 1372);
        assert!(site.nutrients > 0);
        assert_eq!(site.nutrients + site.detritus, 400);
        let dry = site.moisture;
        evolve(&mut site, 48, 5, 0, STOCK_MAX);
        assert!(site.moisture > dry);
    }

    #[test]
    fn resources_are_local_and_return_exact_transfers() {
        let mut h = Habitat::new(13);
        let distant = h.sample(1., 1.);
        let prior = h.sample(0., 0.);
        assert_eq!(h.graze(0., 0., u16::MAX), prior.producer);
        assert_eq!(h.graze(0., 0., 1), 0);
        assert_eq!(h.deposit(0., 0., u16::MAX), STOCK_MAX - prior.detritus);
        assert_eq!(h.sample(0., 0.).detritus, STOCK_MAX);
        assert_eq!(h.scavenge(0., 0., u16::MAX), STOCK_MAX);
        assert_eq!(h.scavenge(0., 0., 1), 0);
        assert_eq!(h.sample(1., 1.), distant);
        let before = h.clone();
        assert_eq!(h.graze(f32::NAN, 0., 250), 0);
        assert_eq!(h.deposit(f32::INFINITY, 0.5, 250), 0);
        assert_eq!(h, before);
        assert_eq!(h.sample(-2., 6.), h.sample(0., 1.));
    }

    #[test]
    fn long_runs_span_weather_and_keep_bounded_stocks() {
        for seed in [0, 1, 42, 331, u64::MAX] {
            let mut h = Habitat::new(seed);
            for season in [Season::Bloom, Season::Warm, Season::Harvest, Season::Frost] {
                assert_eq!(h.sample(0.25, 0.75).season, season);
                assert_eq!(h.advance(u32::MAX), MAX_TICKS_PER_CALL);
                h.advance(120);
            }
            let intervals = (0..1000).map(|tick| weather(seed, tick));
            assert!(intervals
                .clone()
                .any(|(rain, _, _, drought)| rain > 0 && !drought));
            assert!(intervals
                .clone()
                .any(|(rain, _, _, drought)| rain == 0 && drought));
            for _ in 0..64 {
                h.advance(120);
                assert!(h
                    .sites
                    .iter()
                    .all(|s| [s.moisture, s.producer, s.nutrients, s.detritus]
                        .iter()
                        .all(|&v| v <= STOCK_MAX)));
            }
        }
    }
    #[test]
    fn hydrology_and_checkpoint_preserve_future_ticks() {
        let mut h = Habitat::with_hydrology(73, |x, _| if x < 0.5 { STOCK_MAX } else { 0 });
        let dry_world = Habitat::new(73);
        assert!(h.sample(0.1, 0.2).moisture > dry_world.sample(0.1, 0.2).moisture);
        assert_eq!(h.sample(0.8, 0.4), dry_world.sample(0.8, 0.4));
        h.advance(89);
        h.graze(0.6, 0.7, 44);
        h.deposit(0.1, 0.2, 300);
        let encoded = h.to_json().unwrap();
        let mut restored = Habitat::from_json(&encoded, 73).unwrap();
        assert_eq!(restored, h);
        restored.advance(70);
        h.advance(70);
        assert_eq!(restored, h);
        assert!(Habitat::from_json(&encoded, 74).is_err());
    }

    #[test]
    fn checkpoint_rejects_corrupt_shapes_and_excessive_stocks() {
        let encoded = Habitat::new(73).to_json().unwrap();
        let mut checkpoint: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        checkpoint["sites"][0]["producer"] = serde_json::json!(STOCK_MAX + 1);
        assert!(Habitat::from_json(&checkpoint.to_string(), 73).is_err());
        checkpoint["sites"] = serde_json::json!([]);
        assert!(Habitat::from_json(&checkpoint.to_string(), 73).is_err());
        assert!(Habitat::from_json(&" ".repeat(MAX_SNAPSHOT_BYTES + 1), 73).is_err());
    }
}
