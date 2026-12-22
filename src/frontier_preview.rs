//! A read-only, opt-in EIDOLITH world survey, separate from NOEMA save storage.
use eidolith::{
    genesis::Size,
    worldforge::cosmogenesis::{
        descriptor::lattice_noise, ModifierFlags, SubsurfaceHabitat, WorldDescriptor, WorldPlan,
        DOMAIN_CLIMATE, DOMAIN_UPLIFT,
    },
};
use std::{collections::BTreeSet, fmt::Write, fs, io, path::Path};

const PROFILE: &str = "noema.frontier.v1";
const EIDOLITH: &str = "1d0e71641841c39c2efc0eaaed67ca17fe3d1433";
const WIDTH: usize = 64;
const HEIGHT: usize = 48;
const CELLS: usize = WIDTH * HEIGHT;
const DRAINAGE_CUTOFF: u32 = 130;
const AXIS_SALT: u64 = 0xcb85_3359_c7ef_f03d;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Zone {
    Ocean,
    Shore,
    Wetwood,
    Floodplain,
    Lake,
    Upland,
    Crystal,
    Dryland,
    Thermal,
    Meadow,
}
impl Zone {
    fn style(self) -> (&'static str, &'static str) {
        match self {
            Self::Ocean => ("midnight-ocean", "#102443"),
            Self::Shore => ("silver-shore", "#7ca7ac"),
            Self::Wetwood => ("bioluminescent-forest", "#257261"),
            Self::Floodplain => ("river-lace", "#55cbcb"),
            Self::Lake => ("closed-basin", "#3573a0"),
            Self::Upland => ("windward-ridge", "#7484ad"),
            Self::Crystal => ("crystal-field", "#a56dbe"),
            Self::Dryland => ("dry-terrace", "#ac7a65"),
            Self::Thermal => ("thermal-vent", "#d56670"),
            Self::Meadow => ("twilight-meadow", "#435778"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    elevation: i32,
    moisture: i32,
    warmth: i32,
    bedrock: SubsurfaceHabitat,
    downhill: Option<usize>,
    discharge: u32,
    zone: Zone,
    district: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Survey {
    seed: u64,
    cells: Vec<Cell>,
    districts: Vec<(u16, Zone, usize)>,
    borders: BTreeSet<(u16, u16)>,
}

fn axis(seed: u64) -> WorldPlan {
    WorldPlan::build(WorldDescriptor::new(
        Size::Small,
        i64::from_le_bytes(seed.to_le_bytes()),
        ModifierFlags::NONE,
    ))
}
fn axis_x(plan: &WorldPlan, i: usize, n: usize) -> i32 {
    (2 * i + 1) as i32 * plan.width / (2 * n as i32) - plan.width / 2
}
fn adjacent(at: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (at % WIDTH, at / WIDTH);
    [
        (x > 0).then(|| at - 1),
        (x + 1 < WIDTH).then_some(at + 1),
        (y > 0).then(|| at - WIDTH),
        (y + 1 < HEIGHT).then_some(at + WIDTH),
    ]
    .into_iter()
    .flatten()
}
fn choose_zone(cell: Cell, coastal: bool) -> Zone {
    if cell.elevation < 0 {
        Zone::Ocean
    } else if cell.discharge >= DRAINAGE_CUTOFF {
        if cell.downhill.is_some() {
            Zone::Floodplain
        } else {
            Zone::Lake
        }
    } else if coastal {
        Zone::Shore
    } else if cell.bedrock == SubsurfaceHabitat::HotIntrusion && cell.warmth > 1950 {
        Zone::Thermal
    } else if cell.bedrock == SubsurfaceHabitat::CrystalChamber {
        Zone::Crystal
    } else if cell.elevation > 1400 {
        Zone::Upland
    } else if cell.moisture > 2300 {
        Zone::Wetwood
    } else if cell.moisture < 1550 {
        Zone::Dryland
    } else {
        Zone::Meadow
    }
}

fn generate(seed: u64) -> Survey {
    let east = axis(seed);
    let north = axis(seed.rotate_left(27) ^ AXIS_SALT);
    let fp = east.fingerprint ^ north.fingerprint.rotate_left(31);
    let mut cells = Vec::with_capacity(CELLS);
    for row in 0..HEIGHT {
        for column in 0..WIDTH {
            let (x, y) = (column as i32, row as i32);
            let warp_x = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 14, 13, 44) - 2048;
            let warp_y = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 13, 14, 45) - 2048;
            let ex = (axis_x(&east, column, WIDTH) + warp_x * east.width / 12_288)
                .clamp(-east.width / 2, east.width / 2 - 1);
            let nx = (axis_x(&north, row, HEIGHT) + warp_y * north.width / 12_288)
                .clamp(-north.width / 2, north.width / 2 - 1);
            let e_region = east.region_for_x(ex);
            let n_region = north.region_for_x(nx);
            let e_relief = east.sea_y - east.surface_y(ex);
            let n_relief = north.sea_y - north.surface_y(nx);
            let macro_relief = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 18, 17, 46) - 2048;
            let detail = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 5, 5, 47) - 2048;
            let wx = (2 * x + 1) * 2048 / WIDTH as i32 - 2048 + warp_x / 5;
            let wy = (2 * y + 1) * 2048 / HEIGHT as i32 - 2048 + warp_y / 5;
            let landmass = 1800 - (wx * wx + wy * wy) / 1500;
            let mut elevation =
                landmass + (e_relief + n_relief) * 2 + macro_relief / 3 + detail / 8;
            if column == 0 || row == 0 || column + 1 == WIDTH || row + 1 == HEIGHT {
                elevation = elevation.min(-1);
            }
            let moisture = ((i32::from(e_region.moisture) + i32::from(n_region.moisture)) / 2
                + (lattice_noise(fp, DOMAIN_CLIMATE, x, y, 13, 11, 80) - 2048) / 2)
                .clamp(0, 4096);
            let warmth = ((i32::from(e_region.heat) + i32::from(n_region.heat)) / 2
                + (lattice_noise(fp, DOMAIN_CLIMATE, x, y, 21, 19, 81) - 2048) / 3)
                .clamp(0, 4096);
            let dominant = lattice_noise(fp, DOMAIN_UPLIFT, x, y, 9, 10, 82) >= 2048;
            let bedrock = if dominant {
                e_region.subsurface_habitat
            } else {
                n_region.subsurface_habitat
            };
            let discharge = if elevation >= 0 {
                (1 + moisture / 256) as u32
            } else {
                0
            };
            cells.push(Cell {
                elevation,
                moisture,
                warmth,
                bedrock,
                downhill: None,
                discharge,
                zone: Zone::Ocean,
                district: 0,
            });
        }
    }

    // Every flow edge strictly lowers height/index, even on plateaus.
    let rank = |cells: &[Cell], at: usize| (cells[at].elevation, at);
    let mut top_to_bottom = (0..CELLS).collect::<Vec<_>>();
    top_to_bottom.sort_unstable_by_key(|&at| std::cmp::Reverse(rank(&cells, at)));
    for at in top_to_bottom {
        if cells[at].elevation < 0 {
            continue;
        }
        let here = rank(&cells, at);
        if let Some(next) = adjacent(at)
            .filter(|&next| rank(&cells, next) < here)
            .min_by_key(|&next| rank(&cells, next))
        {
            cells[at].downhill = Some(next);
            cells[next].discharge += cells[at].discharge;
        }
    }
    for at in 0..CELLS {
        let coastal = adjacent(at).any(|near| cells[near].elevation < 0);
        cells[at].zone = choose_zone(cells[at], coastal);
    }

    let mut districts = Vec::new();
    let mut stack = Vec::new();
    for start in 0..CELLS {
        if cells[start].district != 0 {
            continue;
        }
        let zone = cells[start].zone;
        let id = (start + 1) as u16;
        cells[start].district = id;
        stack.push(start);
        let mut size = 0;
        while let Some(at) = stack.pop() {
            size += 1;
            for neighbor in adjacent(at) {
                let cell = &mut cells[neighbor];
                if cell.district == 0 && cell.zone == zone {
                    cell.district = id;
                    stack.push(neighbor);
                }
            }
        }
        districts.push((id, zone, size));
    }
    let mut borders = BTreeSet::new();
    for at in 0..CELLS {
        let district = cells[at].district;
        for to in adjacent(at) {
            let other = cells[to].district;
            if district < other {
                borders.insert((district, other));
            }
        }
    }
    Survey {
        seed,
        cells,
        districts,
        borders,
    }
}

fn map_svg(survey: &Survey) -> String {
    let mut svg = String::new();
    writeln!(svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="768" height="576" viewBox="0 0 {WIDTH} {HEIGHT}" shape-rendering="crispEdges">"#).unwrap();
    writeln!(
        svg,
        "<title>NOEMA Frontier v1 | seed {}</title>",
        survey.seed
    )
    .unwrap();
    for (i, cell) in survey.cells.iter().enumerate() {
        let (zone, fill) = cell.zone.style();
        writeln!(svg, r#"<rect x="{}" y="{}" width="1" height="1" fill="{fill}"><title>{zone} district {}</title></rect>"#, i % WIDTH, i / WIDTH, cell.district).unwrap();
    }
    svg.push_str("</svg>\n");
    svg
}

pub(crate) fn write_preview(dir: &Path, seed: u64) -> io::Result<()> {
    fs::create_dir(dir)?;
    let survey = generate(seed);
    let mut districts = String::from("district\tzone\tcells\n");
    for (id, zone, count) in &survey.districts {
        writeln!(districts, "{id}\t{}\t{count}", zone.style().0).unwrap();
    }
    let mut borders = String::from("district_a\tdistrict_b\n");
    for &(a, b) in &survey.borders {
        writeln!(borders, "{a}\t{b}").unwrap();
    }
    fs::write(dir.join("frontier.svg"), map_svg(&survey))?;
    fs::write(dir.join("districts.tsv"), districts)?;
    fs::write(dir.join("borders.tsv"), borders)?;
    fs::write(
        dir.join("manifest.txt"),
        format!(
            "profile={PROFILE}\nseed={seed}\nwidth={WIDTH}\nheight={HEIGHT}\neidolith_revision={EIDOLITH}\nstatus=preview_not_live_world\n"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_distinct() {
        let first = generate(0xfedc_ba98_7654_3210);
        assert_eq!(first, generate(0xfedc_ba98_7654_3210));
        let second = generate(0xfedc_ba98_7654_3211);
        let diff = first
            .cells
            .iter()
            .zip(second.cells)
            .filter(|(a, b)| a.zone != b.zone)
            .count();
        assert!(diff > CELLS / 10, "only {diff} changed cells");
    }

    #[test]
    fn six_seeds_conserve_rain_and_have_connected_partitions() {
        let mut zones = BTreeSet::new();
        for seed in [0, 1, 41, 771, 20261222, u64::MAX] {
            let s = generate(seed);
            assert_eq!(s.cells.len(), CELLS);
            assert_eq!(s.districts.iter().map(|&(_, _, n)| n).sum::<usize>(), CELLS);
            let mut seen = BTreeSet::from([1]);
            while seen.len() < s.districts.len() {
                let prev = seen.len();
                for &(a, b) in &s.borders {
                    if seen.contains(&a) || seen.contains(&b) {
                        seen.extend([a, b]);
                    }
                }
                assert!(seen.len() > prev);
            }
            let mut sinks = 0u32;
            let mut rain = 0u32;
            for (i, cell) in s.cells.iter().enumerate() {
                zones.insert(cell.zone);
                if cell.elevation >= 0 {
                    rain += (1 + cell.moisture / 256) as u32;
                }
                if let Some(next) = cell.downhill {
                    let n = s.cells[next];
                    assert!(adjacent(i).any(|j| j == next));
                    assert!((n.elevation, next) < (cell.elevation, i));
                    assert!(n.discharge >= cell.discharge);
                } else {
                    sinks += cell.discharge;
                }
                let (x, y) = (i % WIDTH, i / WIDTH);
                if x == 0 || y == 0 || x == WIDTH - 1 || y == HEIGHT - 1 {
                    assert_eq!(cell.zone, Zone::Ocean);
                }
                assert!((0..=4096).contains(&cell.moisture));
                assert!((0..=4096).contains(&cell.warmth));
            }
            assert_eq!(rain, sinks);
        }
        assert!(
            zones.len() > 5 && zones.contains(&Zone::Floodplain) && zones.contains(&Zone::Crystal)
        );
    }

    #[test]
    fn refuses_existing_directories() {
        let root = std::env::temp_dir().join(format!("noema-frontier-v1-{}", std::process::id()));
        write_preview(&root, 20261222).unwrap();
        let manifest = fs::read(root.join("manifest.txt")).unwrap();
        assert_eq!(
            write_preview(&root, 16).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(root.join("manifest.txt")).unwrap(), manifest);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 4);
        fs::remove_dir_all(root).unwrap();
    }
}

/// Render and movement resolve the same half-open top-down cell domain.
pub(crate) mod travel;

pub(crate) mod surface {
    use super::*;
    pub const PITCH: f32 = 64.;
    pub const SIZE: [usize; 2] = [WIDTH, HEIGHT];

    #[derive(Clone)]
    pub struct Surface(Survey);
    #[derive(Clone, Copy)]
    pub struct Sample {
        pub district: u16,
        pub name: &'static str,
        pub habitat: noema_core::frontier_ecology::Habitat,
        pub flow: [f32; 2],
        pub shade: f32,
    }

    impl Surface {
        pub fn new(seed: u64) -> Self {
            Self(generate(seed))
        }
        pub(crate) fn district_count(&self) -> u16 {
            self.0
                .districts
                .len()
                .try_into()
                .expect("survey is bounded")
        }

        /// Nearest inland cell to the central survey point. All zones remain
        /// navigable for the floating scout; this only selects a welcoming spawn.
        pub fn spawn(&self) -> [f32; 2] {
            let center = [WIDTH / 2, HEIGHT / 2];
            let at = self
                .0
                .cells
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    !matches!(
                        c.zone,
                        Zone::Ocean | Zone::Lake | Zone::Thermal | Zone::Floodplain
                    )
                })
                .min_by_key(|&(i, _)| {
                    (i % WIDTH).abs_diff(center[0]) + (i / WIDTH).abs_diff(center[1])
                })
                .map_or(center[1] * WIDTH + center[0], |(i, _)| i);
            cell_center(at)
        }

        pub fn fixture_route(&self) -> Option<([f32; 2], [f32; 2])> {
            self.0.cells.iter().enumerate().find_map(|(i, c)| {
                let j = c.downhill?;
                (c.zone == Zone::Floodplain && c.district != self.0.cells[j].district)
                    .then(|| (cell_center(i), cell_center(j)))
            })
        }
        pub fn sample(&self, x: f32, y: f32) -> Option<Sample> {
            let (x, y) = (x / PITCH, y / PITCH);
            if !(0.0..WIDTH as f32).contains(&x) || !(0.0..HEIGHT as f32).contains(&y) {
                return None;
            }
            let (x, y) = (x as usize, y as usize);
            let c = self.0.cells[y * WIDTH + x];
            let shade = match c.zone {
                Zone::Wetwood => 0.9,
                Zone::Ocean | Zone::Lake => 0.8,
                Zone::Crystal => 0.45,
                _ => 0.15,
            };
            let flow = match (c.zone, c.downhill) {
                (Zone::Floodplain, Some(n)) => [
                    (n as i32 % WIDTH as i32 - x as i32) as f32 * 44.,
                    (n / WIDTH) as f32 * 44. - y as f32 * 44.,
                ],
                _ => [0.; 2],
            };
            Some(Sample {
                district: c.district,
                name: c.zone.style().0,
                habitat: match c.zone {
                    Zone::Wetwood => noema_core::frontier_ecology::Habitat::Canopy,
                    Zone::Floodplain => noema_core::frontier_ecology::Habitat::Channel,
                    Zone::Ocean | Zone::Lake => noema_core::frontier_ecology::Habitat::DeepWater,
                    Zone::Crystal => noema_core::frontier_ecology::Habitat::Crystal,
                    Zone::Thermal => noema_core::frontier_ecology::Habitat::Thermal,
                    _ => noema_core::frontier_ecology::Habitat::Open,
                },
                flow,
                shade,
            })
        }
        pub(crate) fn same_topology(&self, other: &Self) -> bool {
            self.0.cells == other.0.cells
        }

        pub(crate) fn material_count(&self) -> usize {
            self.0
                .cells
                .iter()
                .map(|c| c.zone)
                .collect::<BTreeSet<_>>()
                .len()
        }

        /// Project authoritative cells without resampling climate or topology.
        pub(crate) fn art_cells(&self) -> Vec<crate::frontier_art::bake::Cell> {
            use crate::frontier_art::bake::{Cell, Material};
            self.0
                .cells
                .iter()
                .map(|c| Cell {
                    elevation: c.elevation,
                    moisture: c.moisture,
                    material: match c.zone {
                        Zone::Ocean => Material::Ocean,
                        Zone::Shore => Material::Shore,
                        Zone::Wetwood => Material::Forest,
                        Zone::Floodplain => Material::River,
                        Zone::Lake => Material::Basin,
                        Zone::Upland => Material::Ridge,
                        Zone::Crystal => Material::Crystal,
                        Zone::Dryland => Material::Dry,
                        Zone::Thermal => Material::Thermal,
                        Zone::Meadow => Material::Meadow,
                    },
                })
                .collect()
        }
    }

    fn cell_center(i: usize) -> [f32; 2] {
        [
            (i % WIDTH) as f32 * PITCH + PITCH / 2.,
            (i / WIDTH) as f32 * PITCH + PITCH / 2.,
        ]
    }

    #[cfg(test)]
    #[test]
    fn fixture_has_a_real_downstream_district_boundary() {
        let grid = Surface::new(41);
        let (start, end) = grid.fixture_route().unwrap();
        let a = grid.sample(start[0], start[1]).unwrap();
        let b = grid.sample(end[0], end[1]).unwrap();
        assert_ne!(a.district, b.district);
        assert_eq!(a.name, "river-lace");
        assert!(a.flow[0] * (end[0] - start[0]) + a.flow[1] * (end[1] - start[1]) > 0.);
        assert!(grid.sample(grid.spawn()[0], grid.spawn()[1]).is_some());
    }

    #[cfg(test)]
    #[test]
    fn cell_centers_and_flow_stay_in_the_render_lattice() {
        let grid = Surface::new(41);
        assert!(grid.sample(-0.1, 0.).is_none());
        assert!(grid.sample(PITCH * WIDTH as f32, 0.).is_none());
        assert!(grid.sample(f32::NAN, 1.).is_none());
        assert_eq!(grid.art_cells().len(), SIZE[0] * SIZE[1]);
        for (i, c) in grid.0.cells.iter().enumerate() {
            let (x, y) = (i % WIDTH, i / WIDTH);
            let s = grid
                .sample((x as f32 + 0.5) * PITCH, (y as f32 + 0.5) * PITCH)
                .unwrap();
            assert_eq!(s.district, c.district);
            assert_eq!(s.name, c.zone.style().0);
            assert!((0. ..=1.).contains(&s.shade));
            if s.flow != [0.; 2] {
                let n = c.downhill.unwrap();
                assert_eq!((x as f32 + s.flow[0] / 44.) as usize, n % WIDTH);
                assert_eq!((y as f32 + s.flow[1] / 44.) as usize, n / WIDTH);
            }
        }
    }
}
