//! Android forage rendering, sampled from the live Habitat resource grid.
//! A bed's crown follows producer stock; dampness affects tint, never quantity.
use super::habitat::{HabitatSample, SIDE, STOCK_MAX};
use crate::{aetherium::watch_ecology::SiteState, visual::View};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{Region, World, RADIUS},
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

fn pigments(world: World, at: Vec2) -> ([f32; 3], [f32; 3]) {
    let position = core(at);
    let edge = world.water_ratio(position) < 1.35;
    if edge {
        return ([0.26, 0.65, 0.58], [0.62, 0.94, 0.83]);
    }
    match world.region(position) {
        Region::Forest => ([0.29, 0.64, 0.43], [0.64, 0.90, 0.61]),
        Region::River => ([0.26, 0.65, 0.58], [0.62, 0.94, 0.83]),
        Region::Grove => ([0.53, 0.61, 0.27], [0.89, 0.94, 0.62]),
        Region::Expanse => ([0.57, 0.55, 0.36], [0.91, 0.78, 0.55]),
        Region::Cathedral => ([0.49, 0.48, 0.66], [0.87, 0.75, 0.99]),
    }
}

fn hue(rgb: [f32; 3], alpha: f32) -> Color {
    Color::new(rgb[0], rgb[1], rgb[2], alpha)
}

fn bed(view: View, world: World, at: Vec2, sample: HabitatSample, hash: u64, clearing: bool) {
    let fullness = stock_fraction(sample.producer);
    let shape = fullness.sqrt();
    let moisture = stock_fraction(sample.moisture);
    let radius = if clearing { 41. } else { 22. };
    let (stalk, blossom) = pigments(world, at);
    if view.scale * radius < 6. {
        if view.scale > 0.05 {
            draw_circle(
                at.x,
                at.y,
                (2.8 + radius * shape * 0.30).max(1.15 / view.scale),
                hue(stalk, 0.20 + shape * 0.56),
            );
        }
        return;
    }
    let faint = if clearing { 0.12 } else { 0.075 };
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
        let tip = base + axis * stem + wing * (stem * 0.16);
        let body = base + axis * stem * 0.48;
        let breadth = radius * (0.040 + amount * 0.097);
        draw_triangle(
            base,
            body - wing * breadth,
            tip,
            hue(stalk, 0.39 + amount * 0.35),
        );
        draw_triangle(
            base,
            tip,
            body + wing * breadth,
            hue(stalk, 0.33 + amount * 0.26),
        );
        draw_circle(
            tip.x,
            tip.y,
            (radius * (0.047 + amount * 0.027)).max(1.15 / view.scale),
            hue(blossom, 0.35 + amount * 0.55),
        );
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
            bed(view, world, at, sample(at), cell.hash(world.seed), true);
        }
    }
    for cell in survey.cells() {
        if occupied[cell.y][cell.x] {
            continue;
        }
        let Some(at) = paint_position(cell, world).filter(|&p| view.around(p, PATCH_PAD)) else {
            continue;
        };
        bed(view, world, at, sample(at), cell.hash(world.seed), false);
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
    }
}
