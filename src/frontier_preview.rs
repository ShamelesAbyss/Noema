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
#[derive(Debug, PartialEq, Eq)]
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
    fs::write(dir.join("manifest.txt"), format!("profile={PROFILE}\nseed={seed}\nwidth={WIDTH}\nheight={HEIGHT}\neidolith_revision={EIDOLITH}\nstatus=preview_not_live_world\n"))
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
