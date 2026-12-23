//! Android forage rendering, sampled from the live Habitat resource grid.
//! A bed's crown follows producer stock; dampness affects tint, never quantity.
use super::{
    engine_field::{FieldSample, PlantKind},
    habitat::{HabitatSample, SIDE, STOCK_MAX},
};
use crate::{aetherium::watch_ecology::SiteState, visual::View};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{World, RADIUS},
    SplitMix64,
};

const CELL: f32 = 2. * RADIUS / SIDE as f32;
const MAX_CELLS: usize = 40;
const PATCH_PAD: f32 = 72.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Cell {
    x: usize,
    y: usize,
}

impl Cell {
    fn at(p: Vec2) -> Self {
        let axis = |v: f32| ((v + RADIUS) / CELL).floor().clamp(0., (SIDE - 1) as f32) as usize;
        Self {
            x: axis(p.x),
            y: axis(p.y),
        }
    }

    fn center(self) -> Vec2 {
        vec2(self.x as f32 + 0.5, self.y as f32 + 0.5) * CELL - Vec2::splat(RADIUS)
    }

    fn hash(self, seed: u64) -> u64 {
        SplitMix64::mix_u64(seed ^ 0x424c_4f4f_4d42_4544 ^ (self.x + self.y * SIDE) as u64)
    }

    fn ray(self, seed: u64) -> Vec2 {
        let key = self.hash(seed);
        let offset = |byte: u8| (f32::from(byte) / 255. - 0.5) * CELL * 0.44;
        self.center() + vec2(offset(key as u8), offset((key >> 8) as u8))
    }
}

struct Survey {
    from: Cell,
    through: Cell,
    stride: usize,
}

impl Survey {
    fn visible(view: View) -> Option<Self> {
        if !view.min.is_finite()
            || !view.max.is_finite()
            || !view.scale.is_finite()
            || view.scale <= 0.
            || view.min.x > view.max.x
            || view.min.y > view.max.y
        {
            return None;
        }
        let min = view.min - Vec2::splat(PATCH_PAD);
        let max = view.max + Vec2::splat(PATCH_PAD);
        if min.max_element() > RADIUS || max.min_element() < -RADIUS {
            return None;
        }
        let from = Cell::at(min);
        let through = Cell::at(max);
        let spans = (through.x + 1 - from.x, through.y + 1 - from.y);
        let mut stride = 1;
        while spans.0.div_ceil(stride) * spans.1.div_ceil(stride) > MAX_CELLS {
            stride *= 2;
        }
        let snap = |v: usize| v.div_ceil(stride) * stride;
        Some(Self {
            from: Cell {
                x: snap(from.x),
                y: snap(from.y),
            },
            through,
            stride,
        })
    }

    fn cells(self) -> impl Iterator<Item = Cell> {
        (self.from.y..=self.through.y)
            .step_by(self.stride)
            .flat_map(move |y| {
                (self.from.x..=self.through.x)
                    .step_by(self.stride)
                    .map(move |x| Cell { x, y })
            })
    }
}

fn core(p: Vec2) -> noema_core::Vec2 {
    noema_core::Vec2::new(p.x, p.y)
}

fn paint_position(cell: Cell, world: World) -> Option<Vec2> {
    let varied = cell.ray(world.seed);
    let middle = cell.center();
    [varied, middle, middle.lerp(varied, 0.5)]
        .into_iter()
        .find(|&at| world.water_ratio(core(at)) >= 1.)
}

fn stock_fraction(available: u16) -> f32 {
    f32::from(available.min(STOCK_MAX)) / f32::from(STOCK_MAX)
}

fn producer_fraction(available: u16, capacity: u16) -> f32 {
    f32::from(available.min(capacity)) / f32::from(capacity.max(1))
}

fn pigments(palette: [u8; 3]) -> ([f32; 3], [f32; 3]) {
    let rgb = palette.map(|channel| f32::from(channel) / 255.);
    (rgb.map(|v| v * 0.76), rgb.map(|v| v * 0.51 + 0.49))
}

fn hue(rgb: [f32; 3], alpha: f32) -> Color {
    Color::new(rgb[0], rgb[1], rgb[2], alpha)
}

fn bed(view: View, at: Vec2, sample: HabitatSample, style: FieldSample, hash: u64, clearing: bool) {
    if style.plant == PlantKind::None {
        return;
    }
    // Use the local biome capacity: a full lichen bed in poor soil is still
    // visibly full. The footprint marks this one stock cell, not a new item.
    let fullness = producer_fraction(sample.producer, style.producer_capacity());
    let shape = fullness.sqrt();
    let moisture = stock_fraction(sample.moisture);
    let radius = if clearing { 41. } else { 22. };
    let (stalk, blossom) = pigments(style.palette);
    if view.scale * radius < 6. {
        if view.scale > 0.05 && sample.producer > 0 {
            let core = (0.85 + shape * 1.45) / view.scale;
            draw_circle(
                at.x,
                at.y,
                core + 1.25 / view.scale,
                hue(stalk, 0.30 * shape),
            );
            draw_circle(at.x, at.y, core, hue(blossom, 0.40 + 0.50 * shape));
        }
        return;
    }
    let faint = if clearing { 0.12 } else { 0.075 };
    if sample.producer > 0 {
        draw_circle(
            at.x,
            at.y,
            radius * (0.74 + shape * 0.47),
            Color::new(0.013, 0.021, 0.039, 0.38 * shape),
        );
    }
    draw_circle(
        at.x,
        at.y,
        radius * (0.69 + shape * 0.43),
        hue(stalk, faint + fullness * 0.12),
    );
    // The rhizome persists as a faint scar; no stem or edible light remains
    // when the authoritative stock is exhausted.
    draw_circle(
        at.x,
        at.y,
        radius * 0.18,
        hue(stalk, 0.22 + moisture * 0.13),
    );
    if sample.producer == 0 {
        return;
    }
    let skew = (hash & 255) as f32 / 255. * std::f32::consts::TAU;
    let n = if clearing { 5 } else { 3 };
    for i in 0..n {
        let amount = (shape * n as f32 - i as f32).clamp(0., 1.);
        if amount <= 0.01 {
            break;
        }
        let angle = skew + i as f32 * 2.399_963;
        let (dy, dx) = angle.sin_cos();
        let axis = vec2(dx, dy);
        let wing = vec2(-dy, dx);
        let base = at + axis * radius * 0.15;
        let stem = radius * (0.33 + amount * 0.65);
        let thickness = (radius * (0.018 + amount * 0.025)).max(1. / view.scale);
        let tip = base + axis * stem + wing * (stem * 0.16);
        let light = hue(blossom, 0.35 + amount * 0.55);
        let body = hue(stalk, 0.34 + amount * 0.40);
        match style.plant {
            PlantKind::None => (),
            PlantKind::Reed => {
                let seed_head = tip + axis * radius * 0.07;
                draw_line(base.x, base.y, tip.x, tip.y, thickness, body);
                draw_line(
                    tip.x,
                    tip.y,
                    seed_head.x,
                    seed_head.y,
                    thickness * 2.1,
                    light,
                );
            }
            PlantKind::Fern => {
                draw_line(base.x, base.y, tip.x, tip.y, thickness, body);
                for k in 1..=3 {
                    let middle = base.lerp(tip, k as f32 * 0.24);
                    let spread = radius * (0.23 - k as f32 * 0.044) * amount;
                    let next = middle + axis * stem * 0.18;
                    draw_triangle(middle, next, middle + wing * spread, body);
                    draw_triangle(middle, middle - wing * spread, next, body);
                }
            }
            PlantKind::Moss => {
                let p = base + axis * stem * 0.52;
                draw_circle(p.x, p.y, radius * (0.08 + amount * 0.16), body);
                let bead = p + wing * radius * 0.07;
                draw_circle(bead.x, bead.y, thickness * 1.3, light);
            }
            PlantKind::Fungus => {
                let cap = base.lerp(tip, 0.77);
                draw_line(base.x, base.y, cap.x, cap.y, thickness, body);
                draw_circle(cap.x, cap.y, radius * (0.09 + amount * 0.09), light);
                draw_circle(cap.x, cap.y, thickness, hue(blossom, 0.85));
            }
            PlantKind::Grass | PlantKind::Succulent => {
                let middle = base + axis * stem * 0.45;
                let spread = if style.plant == PlantKind::Grass {
                    0.058
                } else {
                    0.17
                };
                let width = radius * (0.03 + amount * spread);
                draw_triangle(base, middle - wing * width, tip, body);
                draw_triangle(base, tip, middle + wing * width, light);
            }
            PlantKind::Lichen => {
                let rim = base + axis * stem * 0.56;
                draw_poly(
                    rim.x,
                    rim.y,
                    5,
                    radius * (0.05 + amount * 0.19),
                    angle.to_degrees(),
                    body,
                );
                draw_circle(rim.x, rim.y, thickness, light);
            }
        }
    }
}

/// Watch clearings keep their actual interaction positions. Ordinary land
/// cells use a representative within the same spatial stock bucket, and are
/// never presented as independent resource deposits. No draw state mutates
/// the habitat or reads the secondary legacy visual fullness.
pub(crate) fn draw(
    view: View,
    world: World,
    clearings: &[SiteState],
    sample: impl Fn(Vec2) -> HabitatSample,
    style: impl Fn(Vec2) -> FieldSample,
) {
    let Some(survey) = Survey::visible(view) else {
        return;
    };
    let clearing = |s: &SiteState| {
        s.position.is_finite()
            && s.position.abs().max_element() <= RADIUS
            && world.water_ratio(core(s.position)) >= 1.
    };
    let mut occupied = [[false; SIDE]; SIDE];
    for site in clearings.iter().filter(|site| clearing(site)) {
        let at = site.position;
        let cell = Cell::at(at);
        if view.around(at, PATCH_PAD) && !occupied[cell.y][cell.x] {
            occupied[cell.y][cell.x] = true;
            bed(view, at, sample(at), style(at), cell.hash(world.seed), true);
        }
    }
    for cell in survey.cells() {
        if occupied[cell.y][cell.x] {
            continue;
        }
        let Some(at) = paint_position(cell, world).filter(|&p| view.around(p, PATCH_PAD)) else {
            continue;
        };
        bed(
            view,
            at,
            sample(at),
            style(at),
            cell.hash(world.seed),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_sampling_is_bounded_and_does_not_escape_the_grid() {
        for scale in [0.060, 0.4, 1., 3.] {
            let view = View {
                min: vec2(-450., -350.) / scale,
                max: vec2(600., 500.) / scale,
                scale,
            };
            let survey = Survey::visible(view).unwrap();
            let cells = survey.cells().collect::<Vec<_>>();
            assert!(!cells.is_empty());
            assert!(cells.len() <= MAX_CELLS);
            assert!(cells.iter().all(|c| c.x < SIDE && c.y < SIDE));
        }
        assert!(Survey::visible(View {
            min: vec2(7000., 7000.),
            max: vec2(9000., 9000.),
            scale: 1.,
        })
        .is_none());
    }

    #[test]
    fn patches_stay_in_their_exact_stock_cell_on_dry_land() {
        for seed in [1, 41, 20261222] {
            let world = World::living(seed);
            let mut rendered = 0;
            for x in 0..SIDE {
                for y in 0..SIDE {
                    let c = Cell { x, y };
                    if let Some(p) = paint_position(c, world) {
                        assert_eq!(c, Cell::at(p));
                        assert!(world.water_ratio(core(p)) >= 1.);
                        assert_eq!(paint_position(c, world), Some(p));
                        rendered += 1;
                    }
                }
            }
            assert!(rendered > 800 && rendered < SIDE * SIDE);
        }
        assert_eq!(stock_fraction(0), 0.);
        assert_eq!(stock_fraction(STOCK_MAX / 2), 0.5);
        assert_eq!(stock_fraction(u16::MAX), 1.);
        assert_eq!(producer_fraction(0, 0), 0.);
        assert_eq!(producer_fraction(120, 800), producer_fraction(480, 3200));
        assert_eq!(producer_fraction(999, 800), 1.);
    }
}
