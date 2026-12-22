//! CPU-only material bake over the exact Frontier survey lattice.
pub(super) const TEXELS: usize = 12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Material {
    Ocean,
    Shore,
    Forest,
    River,
    Basin,
    Ridge,
    Crystal,
    Dry,
    Thermal,
    Meadow,
}

impl Material {
    const fn color(self) -> [i32; 3] {
        match self {
            Self::Shore => [81, 96, 106],
            Self::Forest => [31, 69, 58],
            Self::Ridge => [65, 74, 96],
            Self::Crystal => [77, 47, 105],
            Self::Dry => [90, 62, 55],
            Self::Thermal => [112, 52, 59],
            Self::Meadow => [43, 55, 87],
            _ => [0; 3],
        }
    }

    const fn water(self) -> bool {
        matches!(self, Self::Ocean | Self::River | Self::Basin)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Cell {
    pub(crate) material: Material,
    pub(crate) elevation: i32,
    pub(crate) moisture: i32,
}

pub(super) fn overview(cells: &[Cell]) -> Vec<u8> {
    cells
        .iter()
        .flat_map(|cell| {
            let rgb = match cell.material {
                Material::Ocean => [13, 27, 55],
                Material::Basin => [24, 48, 84],
                Material::River => [42, 108, 118],
                material => material.color(),
            };
            [rgb[0] as u8, rgb[1] as u8, rgb[2] as u8, 255]
        })
        .collect()
}

pub(super) fn noise(seed: u64, x: usize, y: usize) -> i32 {
    let mut z = seed
        ^ (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 56) as i32
}

const PERIOD: usize = 19;

fn coarse(lattice: &[i32], stride: usize, x: usize, y: usize) -> i32 {
    let (i, j) = (x / PERIOD, y / PERIOD);
    let (u, v) = ((x % PERIOD) as i32, (y % PERIOD) as i32);
    let n = PERIOD as i32;
    let l = j * stride + i;
    let a = lattice[l] * (n - u) + lattice[l + 1] * u;
    let b = lattice[l + stride] * (n - u) + lattice[l + stride + 1] * u;
    (a * (n - v) + b * v) / (n * n)
}

fn blend(base: [i32; 3], color: [i32; 3], alpha: i32) -> [i32; 3] {
    std::array::from_fn(|i| base[i] + (color[i] - base[i]) * alpha.clamp(0, 255) / 255)
}

pub(super) fn rgba(cells: &[Cell], size: [usize; 2], seed: u64) -> Vec<u8> {
    let [w, h] = size;
    assert_eq!(cells.len(), w * h);
    let mut pixels = vec![0; w * h * TEXELS * TEXELS * 4];
    let wide = w * TEXELS;
    let pitch = TEXELS as i32;
    let stride = wide.div_ceil(PERIOD) + 1;
    let lattice: Vec<_> = (0..(h * TEXELS).div_ceil(PERIOD) + 1)
        .flat_map(|row| (0..stride).map(move |column| noise(seed ^ 0x51f0_b10f, column, row)))
        .collect();
    for y in 0..h {
        for x in 0..w {
            let c = cells[y * w + x];
            let left = cells[y * w + x.saturating_sub(1)];
            let right = cells[y * w + (x + 1).min(w - 1)];
            let up = cells[y.saturating_sub(1) * w + x];
            let down = cells[(y + 1).min(h - 1) * w + x];
            let relief = ((left.elevation - right.elevation) / 80
                + (up.elevation - down.elevation) / 130)
                .clamp(-14, 18);
            let wet = c.material.water();
            // Identify contrary neighbors once per cell; no per-fragment topology work.
            let edges = [
                left.material.water() != wet,
                right.material.water() != wet,
                up.material.water() != wet,
                down.material.water() != wet,
            ];
            for v in 0..TEXELS {
                for u in 0..TEXELS {
                    let px = x * TEXELS + u;
                    let py = y * TEXELS + v;
                    let [a, b] = [u as i32, v as i32];
                    let grain = (noise(seed, px, py) - 128) / 20;
                    let haze = (coarse(&lattice, stride, px, py) - 128) / 10;
                    let shore = [
                        if edges[0] { a } else { pitch },
                        if edges[1] { pitch - 1 - a } else { pitch },
                        if edges[2] { b } else { pitch },
                        if edges[3] { pitch - 1 - b } else { pitch },
                    ]
                    .into_iter()
                    .min()
                    .unwrap();
                    let level = c.elevation
                        + (right.elevation - left.elevation) * (2 * a - pitch) / (4 * pitch)
                        + (down.elevation - up.elevation) * (2 * b - pitch) / (4 * pitch);
                    let strata = (level + haze * 12).rem_euclid(186);
                    let edge_highlight = (12 - strata).max(0);
                    let (base, accent, fleck) = match c.material {
                        Material::Ocean => ([10, 20, 44], [24, 58, 102], haze + grain / 2),
                        Material::River => ([21, 66, 78], [62, 122, 134], haze),
                        Material::Basin => ([19, 31, 68], [38, 80, 125], haze + grain / 2),
                        Material::Shore => ([58, 70, 84], [123, 146, 145], strata / 15 + grain),
                        Material::Forest => ([15, 42, 42], [48, 111, 83], grain + haze / 2),
                        Material::Ridge => ([40, 43, 65], [99, 117, 149], edge_highlight + grain),
                        Material::Crystal => ([40, 28, 65], [134, 82, 170], grain),
                        Material::Dry => ([55, 38, 44], [143, 93, 78], edge_highlight + grain),
                        Material::Thermal => ([77, 37, 53], [176, 84, 74], edge_highlight + grain),
                        Material::Meadow => ([29, 36, 69], [63, 85, 119], grain + haze),
                    };
                    let accent_weight = if wet {
                        (97 + haze * 5 - ((-level).max(0) / 11)).clamp(14, 160)
                    } else {
                        (73 + c.moisture / 28 + haze * 4 + relief * 3).clamp(35, 225)
                    };
                    let mut color = blend(base, accent, accent_weight);
                    if wet {
                        let shallows = (pitch - 1 - shore).max(0);
                        let pearl = if c.material == Material::Ocean {
                            [61, 143, 148]
                        } else {
                            [105, 166, 159]
                        };
                        // Shallows and surf live entirely inside the assigned water cells.
                        color = blend(color, pearl, shallows * shallows + haze / 2);
                        let ripple = (py as i32 * 3 + px as i32 + haze).rem_euclid(34);
                        if ripple < 2 && shore < pitch {
                            color = blend(color, [170, 217, 207], 13 + shallows * 2);
                        }
                    } else {
                        match c.material {
                            Material::Forest => {
                                if noise(seed ^ 0x3942, px / 2, py / 2) > 247 {
                                    color = blend(color, [106, 218, 153], 56);
                                }
                            }
                            Material::Crystal => {
                                let facet = (px as i32 + 2 * py as i32 + haze).rem_euclid(17);
                                if facet <= 1 {
                                    color = blend(color, [177, 148, 246], 62);
                                }
                            }
                            Material::Shore if shore < 5 => {
                                color = blend(color, [160, 185, 181], (5 - shore) * 15);
                            }
                            _ => (),
                        }
                    }
                    if !wet {
                        let boundary = [
                            (a, left.material),
                            (pitch - 1 - a, right.material),
                            (b, up.material),
                            (pitch - 1 - b, down.material),
                        ];
                        for (distance, material) in boundary {
                            if distance < 4 && !material.water() && material != c.material {
                                color = blend(color, material.color(), (4 - distance) * 18);
                            }
                        }
                    }
                    let i = (py * wide + px) * 4;
                    for channel in 0..3 {
                        pixels[i + channel] = (color[channel] + fleck).clamp(0, 255) as u8;
                    }
                    pixels[i + 3] = 255;
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shoreline_bake_is_deterministic_bounded_and_row_major() {
        let water = Cell {
            material: Material::Ocean,
            elevation: -200,
            moisture: 0,
        };
        let dry = Cell {
            material: Material::Dry,
            elevation: 20,
            moisture: 100,
        };
        let map = [water, dry, water, dry];
        let a = rgba(&map, [2, 2], 41);
        assert_eq!(a.len(), 4 * 4 * TEXELS.pow(2));
        assert_eq!(a, rgba(&map, [2, 2], 41));
        assert_ne!(a, rgba(&map, [2, 2], 42));
        let (texels, tail) = a.as_chunks::<4>();
        assert!(tail.is_empty() && texels.iter().all(|p| p[3] == 255));
        let pixel = |x: usize, y: usize| {
            let at = (y * 2 * TEXELS + x) * 4;
            &a[at..at + 4]
        };
        assert!(pixel(TEXELS - 1, 3)[1] > pixel(0, 3)[1] + 15);
        assert!(pixel(TEXELS / 2, 9)[2] > pixel(TEXELS / 2, 9)[0]);
        assert!(pixel(TEXELS + TEXELS / 2, 9)[0] > pixel(TEXELS + TEXELS / 2, 9)[2]);
        // The bottom row is equally divided, not transposed.
        assert!(pixel(TEXELS - 1, TEXELS + 3)[1] > pixel(0, TEXELS + 3)[1] + 15);
    }
    #[test]
    fn full_seed_atlas_keeps_north_south_row_order_and_exact_plan_inputs() {
        use crate::frontier_preview::surface::{Surface, PITCH, SIZE};
        let survey = Surface::new(41);
        let cells = survey.art_cells();
        let [width, height] = SIZE;
        let rgba = rgba(&cells, SIZE, 41);
        let plain = overview(&cells);
        let x = width * TEXELS;
        let expected = [
            ("midnight-ocean", Material::Ocean),
            ("silver-shore", Material::Shore),
            ("bioluminescent-forest", Material::Forest),
            ("river-lace", Material::River),
            ("closed-basin", Material::Basin),
            ("windward-ridge", Material::Ridge),
            ("crystal-field", Material::Crystal),
            ("dry-terrace", Material::Dry),
            ("thermal-vent", Material::Thermal),
            ("twilight-meadow", Material::Meadow),
        ];
        for (j, row) in cells.chunks_exact(width).enumerate() {
            for (i, cell) in row.iter().enumerate() {
                let point = [(i as f32 + 0.5) * PITCH, (j as f32 + 0.5) * PITCH];
                let live = survey.sample(point[0], point[1]).unwrap();
                assert!(expected.contains(&(live.name, cell.material)));
                let center = ((j * TEXELS + TEXELS / 2) * x + i * TEXELS + TEXELS / 2) * 4;
                assert_eq!(rgba[center + 3], 255);
                assert_eq!(plain[(j * width + i) * 4 + 3], 255);
            }
        }
        assert_eq!(rgba.len(), x * height * TEXELS * 4);
    }
}
