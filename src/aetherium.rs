//! Opt-in native world presentation. Live state is separate from companion DNA.
mod benchmark;
pub(crate) mod chorus;
mod eidolith_atlas;
pub use benchmark::run as benchmark;
pub mod echo;
mod exceptional;
pub mod forest;
pub mod history;
mod shelter;
pub(crate) mod watch_display;
pub(crate) mod watch_ecology;
pub(crate) mod watch_session;
pub(crate) mod waymarks;

use crate::{creature::Crawler, persistence::AppSettings, visual::View, web::KnowledgeWeb};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{
        shelter::{self as field, MotionField, Shelters},
        Region, World, RADIUS,
    },
    microfauna::Form,
    SplitMix64,
};
use serde::{Deserialize, Serialize};

pub use noema_core::aetherium::DEFAULT_SEED;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Memory {
    schema: u32,
    pub seed: u64,
    pub clock: f32,
    visited: u8,
    #[serde(default)]
    surveyed: [u64; 24],
    #[serde(default)]
    pub field_disabled: bool,
    #[serde(default)]
    cycle: u32,
    #[serde(default)]
    history: Vec<history::Visit>,
    #[serde(default, skip_serializing_if = "waymarks::Waymarks::is_empty")]
    pub(crate) waymarks: waymarks::Waymarks,
}
impl Default for Memory {
    fn default() -> Self {
        Self {
            schema: 1,
            seed: DEFAULT_SEED,
            clock: 0.,
            visited: 0,
            surveyed: [0; 24],
            field_disabled: false,
            cycle: 0,
            history: Vec::new(),
            waymarks: waymarks::Waymarks::default(),
        }
    }
}
impl Memory {
    pub fn valid(&self) -> bool {
        self.schema == 1
            && (0. ..240.).contains(&self.clock)
            && self.visited < 32
            && self.waymarks.valid()
            && history::valid(&self.history, self.cycle, self.clock)
            && self
                .surveyed
                .iter()
                .enumerate()
                .all(|(i, id)| *id == 0 || !self.surveyed[..i].contains(id))
    }
    pub fn has_site(&self, id: u64) -> bool {
        id != 0 && self.surveyed.contains(&id)
    }

    pub fn record_site(&mut self, id: u64) -> bool {
        if id == 0 || self.has_site(id) {
            return false;
        }
        if let Some(empty) = self.surveyed.iter_mut().find(|site| **site == 0) {
            *empty = id;
        } else {
            self.surveyed.rotate_left(1);
            self.surveyed[23] = id;
        }
        true
    }

    pub fn advance(&mut self, dt: f32) {
        if !dt.is_finite() {
            return;
        }
        let next = self.clock + dt.clamp(0., 0.04);
        if next >= 240. {
            if self.cycle == u32::MAX {
                return;
            }
            self.cycle += 1;
        }
        self.clock = next.rem_euclid(240.);
    }
    fn has(&self, r: Region) -> bool {
        self.visited & (1 << r as u8) != 0
    }
    pub fn visit(&mut self, r: Region) {
        self.visited |= 1 << r as u8;
    }
}

const VERTEX: &str = r#"
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
varying vec2 world;
void main() {
    world=position.xy;
    gl_Position=Projection*Model*vec4(position,1.0);
}
"#;

pub struct Terrain {
    material: Option<Material>,
    atlas_seed: std::cell::Cell<Option<u64>>,
    #[cfg(target_os = "android")]
    wilds_palette_seed: std::cell::Cell<Option<u64>>,
    atlas_job: std::cell::RefCell<eidolith_atlas::Preparation>,
}
impl Terrain {
    pub fn new() -> Self {
        #[cfg(target_os = "android")]
        let fragment = concat!(
            "#define NOEMA_WILDS_TEXTURE\n",
            include_str!("aetherium/terrain.glsl")
        );
        #[cfg(not(target_os = "android"))]
        let fragment = include_str!("aetherium/terrain.glsl");
        let mat = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("Geography", UniformType::Float4),
                    UniformDesc::new("Lighting", UniformType::Float4),
                    UniformDesc::new("JarIdentity", UniformType::Float4),
                    UniformDesc::new("Channel", UniformType::Float4),
                    UniformDesc::new("Banks", UniformType::Float2),
                    UniformDesc::new("LakeA", UniformType::Float4),
                    UniformDesc::new("LakeB", UniformType::Float4),
                    UniformDesc::new("HabitatNorth", UniformType::Float4),
                    UniformDesc::new("HabitatSouth", UniformType::Float4),
                    #[cfg(target_os = "android")]
                    UniformDesc::new("WildsPaletteReady", UniformType::Float1),
                ],
                textures: vec![
                    "EngineAtlas".into(),
                    #[cfg(target_os = "android")]
                    "WildsPalette".into(),
                ],
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("AETHERIUM terrain shader: {e}"))
        .ok();
        Self {
            material: mat,
            atlas_seed: std::cell::Cell::new(None),
            #[cfg(target_os = "android")]
            wilds_palette_seed: std::cell::Cell::new(None),
            atlas_job: Default::default(),
        }
    }
    #[cfg(target_os = "android")]
    pub(crate) fn prepare_wilds_palette(&self, seed: u64, pixels: impl FnOnce() -> Vec<u8>) {
        if self.wilds_palette_seed.get() != Some(seed) {
            if let Some(material) = &self.material {
                let edge = crate::biosphere::engine_field::SIDE as u16;
                let texture = Texture2D::from_rgba8(edge, edge, &pixels());
                texture.set_filter(FilterMode::Linear);
                material.set_texture("WildsPalette", texture);
                self.wilds_palette_seed.set(Some(seed));
            }
        }
    }

    pub(crate) fn shader_ready(&self) -> bool {
        self.material.is_some()
    }
    pub fn draw(&self, world: World, shelters: &Shelters, view: View, time: f32, detailed: bool) {
        self.draw_with_identity(world, shelters, view, time, detailed, Vec4::ZERO);
    }

    pub(crate) fn draw_living(
        &self,
        world: World,
        shelters: &Shelters,
        view: View,
        time: f32,
        detailed: bool,
    ) {
        self.draw_with_identity(
            world,
            shelters,
            view,
            time,
            detailed,
            living_identity(world.seed),
        );
    }

    fn draw_with_identity(
        &self,
        world: World,
        shelters: &Shelters,
        view: View,
        time: f32,
        detailed: bool,
        identity: Vec4,
    ) {
        #[cfg(target_os = "android")]
        let wilds = identity.x > 0. && self.wilds_palette_seed.get() == Some(world.seed);
        #[cfg(not(target_os = "android"))]
        let wilds = false;
        if let Some(mat) = &self.material {
            if self.atlas_seed.get() != Some(world.seed) {
                if let Some(data) = self.atlas_job.borrow_mut().poll(world.seed) {
                    let atlas =
                        Texture2D::from_rgba8(eidolith_atlas::SIDE, eidolith_atlas::SIDE, &data);
                    atlas.set_filter(FilterMode::Linear);
                    mat.set_texture("EngineAtlas", atlas);
                    self.atlas_seed.set(Some(world.seed));
                }
            }
            let engine_ready = self.atlas_seed.get() == Some(world.seed);
            mat.set_uniform(
                "Geography",
                vec4(
                    world.offset.x,
                    world.offset.y,
                    world.phase,
                    if detailed { 1. } else { 0. },
                ),
            );
            mat.set_uniform(
                "Lighting",
                vec4(
                    time,
                    world.illumination(time),
                    RADIUS,
                    if engine_ready { 1. } else { 0. },
                ),
            );
            mat.set_uniform("JarIdentity", identity);
            #[cfg(target_os = "android")]
            mat.set_uniform("WildsPaletteReady", if wilds { 1. } else { 0. });
            let ([a, b, c, d], [base, swell]) = world.channel_profile();
            let [forest, grove, expanse, cathedral] = world.habitat_anchors();
            mat.set_uniform("Channel", vec4(a, b, c, d));
            mat.set_uniform("Banks", vec2(base, swell));
            let [a, b] = world.lakes();
            mat.set_uniform("LakeA", Vec4::from_array(a));
            mat.set_uniform("LakeB", Vec4::from_array(b));
            mat.set_uniform(
                "HabitatNorth",
                vec4(forest.x, forest.y, cathedral.x, cathedral.y),
            );
            mat.set_uniform("HabitatSouth", vec4(grove.x, grove.y, expanse.x, expanse.y));
            gl_use_material(mat);
            draw_rectangle(
                view.min.x - 4.,
                view.min.y - 4.,
                view.max.x - view.min.x + 8.,
                view.max.y - view.min.y + 8.,
                WHITE,
            );
            gl_use_default_material();
        } else {
            draw_rectangle(
                view.min.x,
                view.min.y,
                view.max.x - view.min.x,
                view.max.y - view.min.y,
                Color::from_rgba(12, 17, 29, 255),
            );
        }
        flow_lights(world, view, time);
        // Wilds draws plants separately from the authoritative food stock.
        // The old decorative flora can be mistaken for harvestable plants.
        if !wilds {
            flora(world, shelters, view, time, detailed);
        }
        shelter::draw(
            shelters,
            view,
            time,
            detailed,
            if wilds { 0.52 } else { 1. },
        );
        exceptional::draw(world, view, time, detailed);
        let cathedral = as_mq(world.landmark(Region::Cathedral));
        if view.around(cathedral, 570.) {
            cathedral_form(cathedral, view.scale, time);
        }
    }
}

// One inexpensive, reproducible style choice per terrain draw. The atlas and
// field geometry still use the entire seed independently of this palette.
fn living_identity(seed: u64) -> Vec4 {
    let mut rng = SplitMix64::new(seed ^ 0x4a41_525f_5049_474d);
    vec4(
        1. + rng.range_f32(0., 3.).floor().min(2.),
        rng.range_f32(-160., 160.),
        rng.range_f32(-160., 160.),
        rng.range_f32(0.72, 1.42),
    )
}

#[cfg(test)]
mod living_pigments_tests {
    use super::*;

    #[test]
    fn seeded_jars_get_reproducible_local_materials_and_diverse_families() {
        let mut families = [false; 3];
        for seed in 0..128 {
            let p = living_identity(seed);
            assert_eq!(p, living_identity(seed));
            assert_ne!(p, living_identity(seed + 1));
            assert!((1. ..=3.).contains(&p.x));
            assert!((0.72..=1.42).contains(&p.w));
            families[p.x as usize - 1] = true;
        }
        assert!(families.into_iter().all(|shown| shown));
    }
}

fn core(p: Vec2) -> noema_core::Vec2 {
    noema_core::Vec2::new(p.x, p.y)
}
fn as_mq(p: noema_core::Vec2) -> Vec2 {
    vec2(p.x, p.y)
}
pub fn environment(
    world: World,
    shelters: &Shelters,
    p: Vec2,
    t: f32,
    enabled: bool,
) -> MotionField {
    MotionField::sample(world, shelters, core(p), t, enabled)
}
pub fn region(world: World, p: Vec2) -> Region {
    world.region(core(p))
}
fn pigment(r: Region, a: f32) -> Color {
    match r {
        Region::Forest => Color::new(0.25, 0.94, 0.70, a),
        Region::River => Color::new(0.42, 0.81, 1., a),
        Region::Grove => Color::new(0.94, 0.53, 0.85, a),
        Region::Expanse => Color::new(0.90, 0.24, 0.35, a),
        Region::Cathedral => Color::new(1., 0.79, 0.45, a),
    }
}
fn alpha(mut c: Color, a: f32) -> Color {
    c.a = a;
    c
}
fn line(a: Vec2, b: Vec2, thickness: f32, c: Color) {
    draw_line(a.x, a.y, b.x, b.y, thickness, c);
}
fn halo(p: Vec2, r: f32, col: Color, light: f32) {
    for i in 1..=3 {
        draw_poly(
            p.x,
            p.y,
            14,
            r * i as f32 / 3.,
            0.,
            alpha(col, light / i as f32 * 0.28),
        );
    }
}
fn crystal(p: Vec2, h: f32, angle: f32, tone: Color, light: f32, detail: bool) {
    let to = Vec2::from_angle(angle);
    let across = vec2(-to.y, to.x);
    let peak = p + to * h;
    let l = p + to * h * 0.26 + across * h * 0.18;
    let r = p + to * h * 0.19 - across * h * 0.23;
    let ridge = p + to * h * 0.24 - across * h * 0.035;
    draw_triangle(p, l, peak, alpha(tone, 0.09 * light));
    draw_triangle(p, peak, r, alpha(tone, 0.17 * light));
    draw_triangle(p, ridge, peak, alpha(tone, 0.12 * light));
    for (a, b) in [(p, l), (l, peak), (peak, r), (r, p), (ridge, peak)] {
        line(a, b, 1.3, alpha(tone, 0.46 * light));
    }
    if detail {
        line(l, r, 0.8, alpha(tone, 0.23 * light));
        let l2 = l.lerp(peak, 0.52);
        let r2 = r.lerp(peak, 0.52);
        line(l2, r2, 0.7, alpha(tone, 0.3 * light));
        line(l2, ridge.lerp(peak, 0.28), 0.8, alpha(tone, 0.19 * light));
    }
}
fn branch(root: Vec2, heading: f32, size: f32, level: u8, time: f32, hue: Color) {
    let p = root + Vec2::from_angle(heading) * size;
    let tint = alpha(hue, if level == 0 { 0.54 } else { 0.45 });
    line(root, p, if level == 0 { 1.1 } else { 2.1 }, tint);
    if level == 0 {
        let phase = 0.68 + 0.32 * (time * 1.1 + root.x * 0.03).sin();
        draw_poly(
            p.x,
            p.y,
            4,
            4.7,
            heading.to_degrees(),
            alpha(hue, 0.64 * phase),
        );
        draw_circle(p.x, p.y, 1.25, alpha(WHITE, 0.6 * phase));
        return;
    }
    let spread = 0.34 + 0.12 * (root.x * 0.08 + root.y * 0.02).sin();
    branch(p, heading - spread, size * 0.71, level - 1, time, hue);
    branch(
        p,
        heading + spread * 1.43,
        size * 0.64,
        level - 1,
        time,
        hue,
    );
    if level == 2 {
        branch(
            root.lerp(p, 0.62),
            heading + 1.0,
            size * 0.70,
            0,
            time,
            Color::new(0.74, 0.50, 1., 1.),
        );
    }
}
fn flora(world: World, shelters: &Shelters, view: View, time: f32, detail: bool) {
    let stride = 102.;
    let coarse = view.scale < 0.34;
    let low = (view.min - vec2(130., 130.)) / stride;
    let hi = (view.max + vec2(130., 150.)) / stride;
    for y in (low.y.floor() as i32).max(-40)..=(hi.y.ceil() as i32).min(40) {
        for x in (low.x.floor() as i32).max(-40)..=(hi.x.ceil() as i32).min(40) {
            // The coarse view is a subset of the same rooted vegetation,
            // not a second random world at a different zoom.
            if coarse && (x.rem_euclid(2) != 0 || y.rem_euclid(2) != 0) {
                continue;
            }
            let key = world.seed
                ^ ((x as u64).wrapping_mul(0x9E37_79B9))
                ^ ((y as u64).wrapping_mul(0xA511_E9B3));
            let mut rng = SplitMix64::new(key);
            let p = vec2(
                x as f32 * stride + rng.range_f32(-40., 40.),
                y as f32 * stride + rng.range_f32(-40., 40.),
            );
            let d = (p.y - world.river(p.x)).abs() / world.river_width(p.x);
            let r = region(world, p);
            if r == Region::River
                || p.distance(as_mq(world.landmark(Region::Cathedral))) < 375.
                || !view.around(p, 135.)
            {
                continue;
            }
            let chance = rng.range_f32(0., 1.);
            if chance < 0.2 {
                continue;
            }
            let tint = pigment(r, 1.);
            let sz = rng.range_f32(29., 92.);
            let phase = rng.range_f32(0., 7.);
            let light = 0.65 + 0.30 * (time * 0.42 + phase).sin();
            if d < 1.45 {
                halo(p, sz * 0.55, pigment(Region::River, 1.), 0.17);
            }
            match r {
                Region::Forest => {
                    let top = p - vec2(0., sz * 0.74);
                    if detail {
                        halo(top, sz * 0.36, tint, 0.13);
                    }
                    branch(
                        p,
                        -1.57 + phase.sin() * 0.32,
                        sz * 0.51,
                        if detail && view.scale > 0.56 && chance > 0.54 {
                            3
                        } else {
                            2
                        },
                        time,
                        tint,
                    );
                    if chance > 0.82 {
                        crystal(p + vec2(16., 8.), sz * 0.45, -1.25, tint, light, detail);
                    }
                }
                Region::Grove => {
                    // Open sightlines below each permanent canopy.
                    if shelters.cover(core(p)) > 0.19 {
                        continue;
                    }
                    halo(p, sz * 0.54, tint, 0.2);
                    for k in 0..(if chance > 0.58 { 6 } else { 3 }) {
                        let h = phase + k as f32 * 1.047;
                        let at = p + Vec2::from_angle(h) * sz * 0.42;
                        crystal(
                            at,
                            sz * (0.49 + 0.1 * (h * 3.).cos()),
                            h - 0.24,
                            if k % 2 == 0 {
                                tint
                            } else {
                                Color::new(0.99, 0.72, 0.47, 1.)
                            },
                            light,
                            detail,
                        );
                    }
                    draw_poly_lines(
                        p.x,
                        p.y,
                        6,
                        sz * 0.43,
                        phase.to_degrees(),
                        0.9,
                        alpha(tint, 0.43),
                    );
                }
                Region::Expanse => {
                    if chance > 0.4 {
                        crystal(
                            p,
                            sz * (1. + chance * 0.54),
                            -1.87 + phase.sin() * 0.55,
                            tint,
                            0.49 + light * 0.4,
                            detail,
                        );
                    }
                    line(
                        p - vec2(sz * 0.31, 1.),
                        p + vec2(sz * 0.55, sz * 0.21),
                        0.9,
                        alpha(tint, 0.25),
                    );
                }
                Region::Cathedral => {
                    crystal(
                        p,
                        sz * 0.86,
                        -1.56 + phase.sin() * 0.22,
                        tint,
                        light,
                        detail,
                    );
                    if chance > 0.6 {
                        crystal(
                            p + vec2(20., 5.),
                            sz * 0.49,
                            -1.83,
                            Color::new(0.52, 0.52, 1., 1.),
                            light,
                            detail,
                        );
                    }
                }
                Region::River => {}
            }
        }
    }
}
fn flow_lights(world: World, view: View, t: f32) {
    let shift = t * 20.;
    let from = ((view.min.x - shift) / 160.).floor() as i32 - 1;
    let to = ((view.max.x - shift) / 160.).ceil() as i32 + 1;
    for i in from.max(-75)..=to.min(30) {
        let mut rand = SplitMix64::new(world.seed ^ (i.rem_euclid(30) as u64).wrapping_mul(7407));
        for lane in 0..(if view.scale > 0.44 { 7 } else { 3 }) {
            let x = i as f32 * 160. + shift + rand.range_f32(0., 160.);
            let delta = rand.range_f32(-0.84, 0.84);
            let y = world.river(x) + world.river_width(x) * delta;
            let pos = vec2(x, y);
            let current = as_mq(world.flow(core(pos), t));
            let reach = rand.range_f32(0.86, 2.1);
            let tip = pos + current * reach;
            let col = if lane % 3 == 0 {
                Color::new(0.69, 0.59, 1., 0.52)
            } else {
                pigment(Region::River, 0.44)
            };
            if view.around(vec2(x, y), 24.) {
                line(
                    pos,
                    tip,
                    1.4,
                    alpha(col, (current.length() / 20.).clamp(0.08, 0.64)),
                );
                draw_circle(tip.x, tip.y, 1.65, alpha(WHITE, 0.49));
            }
        }
    }
}
fn cathedral_form(at: Vec2, scale: f32, t: f32) {
    let gold = pigment(Region::Cathedral, 1.);
    let orb = Color::new(0.60, 0.59, 1., 1.);
    halo(at, 300., orb, 0.18);
    let steps = 64;
    for j in 0..5 {
        let rad = 74. + 42. * j as f32;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let b = (i + 1) as f32 / steps as f32 * std::f32::consts::TAU;
            let ellipse = vec2(1., 0.64);
            let x = at + Vec2::from_angle(a) * rad * ellipse;
            let y = at + Vec2::from_angle(b) * rad * ellipse;
            let glow = 0.14 + 0.30 * (0.5 + 0.5 * (a * 5. + t * 0.9 - j as f32 * 0.8).cos());
            line(
                x,
                y,
                if j % 2 == 0 { 2.0 } else { 0.8 },
                alpha(if j % 2 == 0 { gold } else { orb }, glow),
            );
        }
    }
    for i in 0..noema_core::aetherium::echo::REFLECTORS {
        let f = i as f32 / noema_core::aetherium::echo::REFLECTORS as f32 * std::f32::consts::TAU;
        let p = as_mq(noema_core::aetherium::echo::wall(core(at), i));
        let h = 120. + 59. * (f * 3.).cos();
        crystal(
            p,
            h,
            -1.57 + (0.16 * f.sin()),
            if i % 2 == 0 { gold } else { orb },
            0.78,
            scale > 0.48,
        );
        let peak = p + vec2(0., -h);
        let control = peak.lerp(at, 0.52) - vec2(0., 75.);
        let mut last = peak;
        for step in 1..=16 {
            let u = step as f32 / 16.;
            let next = peak.lerp(control, u).lerp(control.lerp(at, u), u);
            line(last, next, 1.1, alpha(orb, 0.22));
            last = next;
        }
    }
    crystal(at, 170., -1.57, gold, 0.89, true);
}

pub fn map_target(pointer: Vec2, screen: Vec2) -> Option<Vec2> {
    let size = chart_size(screen);
    let p = (pointer - screen * 0.5) / (size * 0.5);
    (p.abs().max_element() <= 1.).then_some(p * RADIUS)
}
pub fn chart_size(screen: Vec2) -> f32 {
    (screen.x.min(screen.y) * 0.63)
        .min(screen.y - 284.)
        .max(140.)
}

const ATLAS_GRID: usize = 44;
pub struct Atlas {
    world: World,
    tiles: [Region; ATLAS_GRID * ATLAS_GRID],
}
impl Atlas {
    pub fn new(world: World) -> Self {
        let cells = ATLAS_GRID as f32;
        let unit = 2. * RADIUS / cells;
        let tiles = std::array::from_fn(|i| {
            let x = (i % ATLAS_GRID) as f32 + 0.5;
            let y = (i / ATLAS_GRID) as f32 + 0.5;
            region(world, vec2(x * unit - RADIUS, y * unit - RADIUS))
        });
        Self { world, tiles }
    }
}

pub fn map(
    atlas: &Atlas,
    memory: &Memory,
    location: Vec2,
    creatures: impl Iterator<Item = Vec2>,
    center: Vec2,
    map_size: f32,
) {
    let left = center.x - map_size * 0.5;
    let top = center.y - map_size * 0.5;
    let scale = map_size / (2. * RADIUS);
    let pos = |p: Vec2| center + p * scale;
    draw_rectangle(
        left - 18.,
        top - 45.,
        map_size + 36.,
        map_size + 87.,
        Color::new(0.025, 0.031, 0.067, 0.97),
    );
    draw_rectangle_lines(
        left - 18.,
        top - 45.,
        map_size + 36.,
        map_size + 87.,
        1.1,
        Color::new(0.33, 0.34, 0.58, 0.85),
    );
    draw_text(
        "AETHERIUM  /  ATLAS OF STAYS",
        left,
        top - 18.,
        21.,
        Color::new(0.80, 0.79, 1., 1.),
    );
    let step = map_size / ATLAS_GRID as f32;
    for (i, &r) in atlas.tiles.iter().enumerate() {
        let x = (i % ATLAS_GRID) as f32;
        let y = (i / ATLAS_GRID) as f32;
        draw_rectangle(
            left + x * step,
            top + y * step,
            step + 0.5,
            step + 0.5,
            pigment(r, if memory.has(r) { 0.27 } else { 0.11 }),
        );
    }
    for (index, entry) in memory.history.iter().enumerate() {
        let p = pos(entry.point());
        let glow = 0.4 + 0.6 * (index + 1) as f32 / memory.history.len() as f32;
        draw_poly_lines(p.x, p.y, 4, 7.0, 0., 1.55, pigment(entry.region(), glow));
        if index + 1 == memory.history.len() {
            draw_circle_lines(p.x, p.y, 12., 1.15, pigment(entry.region(), 0.53));
        }
    }
    for r in Region::ALL {
        let p = pos(as_mq(atlas.world.landmark(r)));
        let surveyed = memory.has(r);
        if surveyed {
            draw_circle(p.x, p.y, 3.4, pigment(r, 1.));
        } else {
            draw_circle_lines(p.x, p.y, 3.4, 1.1, pigment(r, 0.76));
        }
        draw_text(
            r.name(),
            p.x + 10.,
            p.y - 5.,
            (map_size / 39.).clamp(6., 15.),
            Color::new(0.87, 0.86, 1., if surveyed { 0.96 } else { 0.63 }),
        );
    }
    for p in creatures
        .filter(|p| p.abs().max_element() <= RADIUS)
        .map(pos)
    {
        draw_circle(p.x, p.y, 2.4, Color::new(0.95, 0.65, 1., 1.));
    }
    let pointer = pos(location.clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS)));
    draw_circle_lines(pointer.x, pointer.y, 6., 1.2, WHITE);
    let timestamp =
        |v: history::Visit| format!("Day {} / {:03}s", u64::from(v.cycle()) + 1, v.second());
    let notes = if let Some(last) = memory.history.last().copied() {
        format!(
            "{} remembered | Latest: {}  /  {}",
            memory.history.len(),
            last.region().name(),
            timestamp(last)
        )
    } else {
        "No sustained stays recorded yet. Existing survey flags are preserved.".into()
    };
    let footer = (map_size / 43.).clamp(5., 13.);
    draw_text(
        &notes,
        left,
        top + map_size + 15.,
        footer,
        Color::new(0.90, 0.80, 1., 1.),
    );
    draw_text(
        "End close  /  Click to fly  /  Diamonds: stays  /  Dots: companions",
        left,
        top + map_size + 31.,
        footer,
        Color::new(0.72, 0.75, 0.9, 1.),
    );
}

pub(crate) fn listening_panel(
    screen: Vec2,
    listening: &crate::region_sound::Listening,
    settings: crate::aeterna::GardenSettings,
    output_available: bool,
    muted: bool,
) {
    // Same chart geometry as input: the ribbon never becomes a map target.
    let size = chart_size(screen);
    let left = (screen.x - size) * 0.5;
    let bottom = (screen.y + size) * 0.5;
    let side = screen.x - (left + size + 38.) >= 335.;
    let (x, y, w) = if side {
        (left + size + 38., (screen.y - size) * 0.5 - 45., 312.)
    } else {
        let width = (size + 36.).max(252.).min(screen.x - 24.);
        ((screen.x - width) * 0.5, bottom + 47., width)
    };
    let ink = Color::new(0.94, 0.88, 1., 1.);
    let subtle = Color::new(0.79, 0.76, 0.92, 1.);
    draw_rectangle(x, y, w, 86., Color::new(0.045, 0.032, 0.077, 0.98));
    draw_rectangle_lines(x, y, w, 86., 1., Color::new(0.61, 0.47, 0.80, 1.));
    let line = |text: &str, dy: f32, size: u16, color: Color| {
        let width = measure_text(text, None, size, 1.).width;
        let fit = (f32::from(size) * (w - 22.) / width.max(1.)).min(f32::from(size));
        draw_text(text, x + 11., y + dy, fit, color);
    };
    let volume = settings.region_volume();
    let name = if !settings.region_music {
        "Off"
    } else if !output_available {
        "No audio device"
    } else if muted {
        "Master audio silent"
    } else if volume <= 0.001 {
        "Regional level zero"
    } else if let Some(region) = listening.playing {
        region.name()
    } else {
        "Waiting for companion"
    };
    line(&format!("INTERVALS / {name}"), 18., 16, ink);
    let weather = if settings.region_music_nature {
        "on"
    } else {
        "off"
    };
    line(
        &format!("Level {:.0}%   |   Nature {weather}", volume * 100.),
        37.,
        15,
        subtle,
    );
    if let Some((region, fraction)) = listening.candidate.filter(|_| settings.region_music) {
        line(&format!("Settling into {}", region.name()), 55., 15, subtle);
        draw_rectangle(
            x + 1.,
            y + 82.,
            (w - 2.) * fraction.clamp(0., 1.),
            3.,
            pigment(region, 1.),
        );
    } else if settings.region_music {
        line("Follows the companion, not the camera", 55., 15, subtle);
    }
    line(
        "Alt+N toggle   |   , . level   |   / nature",
        74.,
        15,
        subtle,
    );
}

pub(crate) async fn capture_listening_atlas(path: &std::path::Path) {
    assert!(!path.exists(), "Supply a new capture path");
    let world = World::new(DEFAULT_SEED);
    let atlas = Atlas::new(world);
    let memory = history::fixture(world);
    let river = world.landmark(Region::River);
    let mut score = crate::region_sound::RegionSound::default();
    for _ in 0..24 {
        score.update(world, river, 1, 0.04);
    }
    for _ in 0..10 {
        score.update(world, world.landmark(Region::Grove), 1, 0.04);
    }
    let state = score.listening();
    assert_eq!(state.playing, Some(Region::River));
    assert_eq!(state.candidate.map(|(r, _)| r), Some(Region::Grove));
    let config = crate::aeterna::GardenSettings {
        region_music: true,
        region_volume: 0.6,
        region_music_nature: false,
        ..Default::default()
    };
    for frame in 0..5 {
        let screen = vec2(screen_width(), screen_height());
        clear_background(Color::new(0.015, 0.020, 0.040, 1.));
        map(
            &atlas,
            &memory,
            Vec2::ZERO,
            std::iter::once(as_mq(river)),
            screen * 0.5,
            chart_size(screen),
        );
        listening_panel(screen, &state, config, true, false);
        draw_text("NATIVE CAPTURE / CONTROLLED ROUTE", 24., 30., 16., WHITE);
        if frame == 4 {
            get_screen_data().export_png(path.to_str().expect("PNG path must be UTF-8"));
        } else {
            next_frame().await;
        }
    }
}

// Keep this overlay inside the existing upper-left footprint. This is the
// Aetherium HUD only; Aeterna's Moonlit Garden has a separate draw path.
fn world_hud_width(width: f32) -> f32 {
    (width - 30.).clamp(0., 410.)
}

fn hud_text(text: &str, x: f32, y: f32, max_width: f32, font_size: u16, ink: Color) {
    if max_width < 1. {
        return;
    }
    let natural = measure_text(text, None, font_size, 1.).width;
    let size = f32::from(font_size) * (max_width / natural.max(1.)).min(1.);
    draw_text(text, x, y, size, ink);
}

pub fn hud(world: World, location: Vec2, clock: f32, width: f32) {
    let r = region(world, location);
    let phase = if !(40. ..200.).contains(&clock) {
        "Dawn"
    } else if !(85. ..155.).contains(&clock) {
        "Twilight"
    } else {
        "Midnight"
    };
    let w = world_hud_width(width);
    if w < 72. {
        return;
    }
    let x = 15.;
    let tone = pigment(r, 0.90);
    let quiet = Color::new(0.73, 0.77, 0.92, 1.);
    let room = w - 26.;
    draw_rectangle(x, 16., w, 61., Color::new(0.016, 0.019, 0.043, 0.93));
    draw_rectangle_lines(x, 16., w, 61., 1., pigment(r, 0.29));
    draw_rectangle(x, 16., 2., 61., tone);
    hud_text("AETHERIUM", x + 13., 31., room * 0.55, 13, tone);
    let phase_width = measure_text(phase, None, 13, 1.).width;
    if w >= 144. {
        hud_text(
            phase,
            x + w - phase_width - 13.,
            31.,
            phase_width,
            13,
            quiet,
        );
    }
    hud_text(r.name(), x + 13., 53., room, 23, WHITE);
    hud_text(
        if w >= 315. {
            "End Atlas  /  PgDn Waystones  /  F10 Knowledge"
        } else {
            "End Atlas  /  PgDn Waystones"
        },
        x + 13.,
        69.,
        room,
        13,
        quiet,
    );
}

pub fn field_panel(sample: MotionField, enabled: bool, width: f32) {
    let x = 15.;
    let w = world_hud_width(width);
    if w < 72. {
        return;
    }
    let panel = if enabled { "ON" } else { "OFF" };
    let label = format!(
        "Y Fields {panel}  |  Shade {:02.0}%  /  Flow {:04.1} u/s",
        sample.shade * 100.,
        sample.flow.length()
    );
    let quiet = Color::new(0.76, 0.81, 0.94, 1.);
    draw_rectangle(x, 77., w, 30., Color::new(0.018, 0.023, 0.047, 0.93));
    draw_rectangle_lines(x, 77., w, 30., 1., Color::new(0.38, 0.44, 0.62, 0.30));
    hud_text(&label, x + 13., 96., w - 26., 14, quiet);
}

pub async fn capture(out: &std::path::Path) {
    std::fs::create_dir(out).expect("Create an isolated native atlas directory");
    let world = World::new(DEFAULT_SEED);
    let shelters = Shelters::new(world);
    let terrain = Terrain::new();
    assert!(
        terrain.shader_ready(),
        "AETHERIUM terrain shader could not compile"
    );
    // Exercise the production draw/upload path before collecting evidence.
    // The normal app may draw the classic fallback while an atlas is prepared;
    // a screenshot claiming the engine atlas must wait for the matching seed.
    let camera = Camera2D {
        target: Vec2::ZERO,
        zoom: vec2(0.00027, 0.00027 * screen_width() / screen_height()),
        ..Default::default()
    };
    let started = std::time::Instant::now();
    loop {
        clear_background(BLACK);
        set_camera(&camera);
        let view = View::camera(&camera, screen_width(), screen_height());
        terrain.draw(world, &shelters, view, 25., true);
        set_default_camera();
        if terrain.atlas_seed.get() == Some(world.seed) {
            break;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "AETHERIUM engine atlas was not uploaded for the capture seed"
        );
        next_frame().await;
    }
    next_frame().await;
    let mut lexicon = crate::lexicon::LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let forms = [
        Form::Ant,
        Form::Dragonfly,
        Form::Moth,
        Form::Spider,
        Form::Centipede,
        Form::Beetle,
    ];
    let grove = forest::Forest::capture_fixture(world);
    let stone = grove.chosen().expect("capture stone").position;
    let scenes = [
        ("atlas-panorama", Vec2::ZERO, 0.00027, 25.),
        (
            "mnemonic-forest",
            as_mq(world.landmark(Region::Forest)),
            0.00165,
            28.,
        ),
        (
            "harmonic-river",
            as_mq(world.landmark(Region::River)),
            0.00149,
            68.,
        ),
        (
            "genesis-grove",
            as_mq(world.landmark(Region::Grove)),
            0.00182,
            118.,
        ),
        (
            "obsidian-expanse",
            as_mq(world.landmark(Region::Expanse)),
            0.00136,
            143.,
        ),
        (
            "resonance-cathedral",
            as_mq(world.landmark(Region::Cathedral)),
            0.00185,
            207.,
        ),
        ("glass-index", stone + vec2(30., -18.), 0.00245, 90.),
        (
            "understory",
            as_mq(shelters.canopies[0].center) + vec2(20., 24.),
            0.00223,
            50.,
        ),
        (
            "vesper-echo",
            as_mq(world.landmark(Region::Cathedral)) + vec2(22., -28.),
            0.00211,
            228.,
        ),
    ];
    let chapel = as_mq(world.landmark(Region::Cathedral));
    let listener = chapel + vec2(117., -49.);
    let strike = echo::plan(world, listener, true).expect("Cathedral capture listener in range");
    let dry = echo::plan(world, listener, false).unwrap();
    let sonic = Form::Moth.generate(142).sonic;
    crate::audio::capture_cathedral(&out.join("cathedral-dry.wav"), &sonic, dry).unwrap();
    crate::audio::capture_cathedral(&out.join("cathedral-wet.wav"), &sonic, strike).unwrap();
    let mut memory = Memory::default();
    let mut evidence = Vec::new();
    for (i, (name, center, zoom, time)) in scenes.into_iter().enumerate() {
        let offsets = if name == "glass-index" {
            [vec2(-240., 108.), vec2(150., -92.), vec2(-50., 148.)]
        } else if name == "understory" {
            [vec2(-87., -32.), vec2(154., -98.), vec2(-163., 158.)]
        } else if name == "vesper-echo" {
            [vec2(-192., 144.), vec2(204., 87.), vec2(25., -145.)]
        } else {
            [vec2(-234., 142.), vec2(218., 87.), vec2(-21., -136.)]
        };
        let specimens: Vec<_> = offsets
            .into_iter()
            .enumerate()
            .map(|(j, p)| {
                let genome = forms[(i + j) % forms.len()].generate(193 + i as u64 * 37 + j as u64);
                let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1);
                Crawler::from_genome_and_profile(j + 1, genome, profile, center + p)
            })
            .collect();
        let width = screen_width();
        let height = screen_height();
        let camera = Camera2D {
            target: center,
            zoom: vec2(zoom, zoom * width / height),
            ..Default::default()
        };
        clear_background(BLACK);
        set_camera(&camera);
        let view = View::camera(&camera, width, height);
        terrain.draw(world, &shelters, view, time, true);
        grove.draw(view, time, &memory);
        for (j, c) in specimens.iter().enumerate() {
            crate::render::draw_crawler_view(c, &web, &settings, j == 0, Some(view));
            memory.visit(region(world, c.head_pos()));
        }
        if name == "vesper-echo" {
            echo::draw(strike, 0.12);
        }
        set_default_camera();
        hud(world, center, time, width);
        field_panel(
            environment(world, &shelters, specimens[0].head_pos(), time, true),
            true,
            width,
        );
        if name == "glass-index" {
            grove.card(vec2(width, height), &memory, None);
        }
        get_screen_data().export_png(&out.join(format!("{name}.png")).to_string_lossy());
        evidence.push(serde_json::json!({"capture":name,"clock":time,"camera":[center.x,center.y],"occupants":specimens.len()}));
        next_frame().await;
    }
    let fixture = history::fixture(world);
    let width = screen_width();
    let height = screen_height();
    clear_background(Color::new(0.015, 0.020, 0.040, 1.));
    let camera = Camera2D {
        target: Vec2::ZERO,
        zoom: vec2(0.00027, 0.00027 * width / height),
        ..Default::default()
    };
    set_camera(&camera);
    terrain.draw(
        world,
        &shelters,
        View::camera(&camera, width, height),
        32.,
        true,
    );
    set_default_camera();
    map(
        &Atlas::new(world),
        &fixture,
        Vec2::ZERO,
        std::iter::empty(),
        vec2(width * 0.5, height * 0.5),
        chart_size(vec2(width, height)),
    );
    draw_text(
        "NATIVE CAPTURE  /  STAGED DWELL FIXTURE",
        30.,
        48.,
        18.,
        WHITE,
    );
    get_screen_data().export_png(&out.join("atlas-of-stays.png").to_string_lossy());
    let stays: Vec<_> = fixture.history.iter().map(|e| serde_json::json!({
        "region":e.region().name(),"day":e.cycle()+1,"second":e.second(),"point":[e.point().x,e.point().y]
    })).collect();
    let matched = field::measure(world, &shelters);
    let reflections: Vec<_> = strike.taps.into_iter().flatten().map(|tap|
        serde_json::json!({"delay_ms":tap.delay_ms,"gain":tap.gain,"pan":tap.pan,"via":[tap.wall.x,tap.wall.y],"path_units":tap.path_units})).collect();
    let report = serde_json::json!({"schema":"noema.aetherium.atlas-of-stays.v1","atlas":{"capture":"atlas-of-stays","fixture":"staged specimen positions; not autonomous travel","stays":stays},"cathedral_strike":{"sample_rate":44100,"dry_onset_frame":11025,"taps":reflections,"fixture":"matched native mixer with and without Cathedral taps"},"matched_rig":{"units":"x displacement in simulation units over 1 second","columns":["fields_on","fields_off"],"grove":matched[0],"open_ground":matched[1],"river":matched[2]},"seed":world.seed,"captures":evidence,"render":"native software-or-hardware OpenGL","territories_simulated":false,"forest_sites":"illustrative waystones only; no user cache loaded"});
    let mut report = report;
    report["symbiogenesis_capture"] = serde_json::json!({
        "seed_matches_uploaded_atlas": terrain.atlas_seed.get() == Some(world.seed),
        "terrain_shader_ready": terrain.shader_ready(),
        "frame_route": "native production terrain and Aetherium HUD; staged companions",
        "profile": "synthetic",
    });
    std::fs::write(
        out.join("aetherium.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn terrain_width_square_matches_world_over_both_cosine_halves() {
        // Pin the signed-safe shader expression; the native startup smoke
        // separately compiles and draws the actual shader on both platforms.
        let terrain = include_str!("aetherium/terrain.glsl");
        assert!(terrain.contains("float breadth=cos(world.x*.0021+tc);"));
        assert!(terrain.contains("float rw=Banks.x+Banks.y*(breadth*breadth);"));
        let (mut positive, mut negative) = (false, false);
        for seed in [0, 1, 42, u64::MAX] {
            let classic = World::new(seed);
            assert_eq!(classic.channel_profile().1, [138., 58.]);
            for world in [classic, World::living(seed)] {
                let (_, [base, swell]) = world.channel_profile();
                for i in -400..=400 {
                    let x = i as f32 * 13.;
                    let breadth = (x * 0.0021 + world.phase).cos();
                    positive |= breadth > 0.;
                    negative |= breadth < 0.;
                    let shader_width = base + swell * (breadth * breadth);
                    assert!((base..=base + swell).contains(&shader_width));
                    assert!((shader_width - world.river_width(x)).abs() <= 2e-5);
                }
            }
        }
        assert!(positive && negative);
    }

    #[test]
    fn legacy_state_and_bounded_survey_history() {
        let mut m: Memory =
            serde_json::from_str(r#"{"schema":1,"seed":42,"clock":10,"visited":0}"#).unwrap();
        assert!(m.valid() && !m.has_site(0));
        for id in 1..=26 {
            assert!(m.record_site(id));
        }
        assert!(!m.has_site(1) && !m.has_site(2) && m.has_site(3) && m.has_site(26));
        assert!(!m.record_site(26) && m.valid());
        m.surveyed[0] = 26;
        assert!(!m.valid());
    }
    #[test]
    fn aetherium_memory_roundtrips_and_rejects_future_schemas() {
        let mut m = Memory::default();
        m.visit(Region::Cathedral);
        m.advance(0.016);
        let raw = serde_json::to_string(&m).unwrap();
        let d: Memory = serde_json::from_str(&raw).unwrap();
        assert!(d.valid() && d.has(Region::Cathedral) && !d.has(Region::Forest));
        assert_eq!(d.seed, m.seed);
        assert_eq!(d.clock, m.clock);
        assert!(!Memory { schema: 2, ..m }.valid());
    }
}
