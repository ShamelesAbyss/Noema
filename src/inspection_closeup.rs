//! Read-only, screen-space anatomy of the selected NOEMA creature.
use crate::creature::{to_mq, Crawler};
use macroquad::prelude::*;
use noema_core::{
    circuit::Circuit, microfauna::Form, morph::AppendageClass, morph::SegmentGene, resonance,
};
use std::cell::RefCell;

#[derive(Default)]
struct Circuits {
    seed: u64,
    genes: Vec<SegmentGene>,
    circuits: Vec<Circuit>,
}

thread_local! {
    // A single selected specimen cache, not a per-frame allocation or a world
    // rendering path. Compare DNA too so the view responds to real mutations.
    static CACHE: RefCell<Circuits> = RefCell::new(Circuits::default());
}

#[derive(Clone, Copy)]
struct Projection {
    origin: Vec2,
    center: Vec2,
    scale: f32,
}

impl Projection {
    fn fit(low: Vec2, high: Vec2, bounds: Rect) -> Self {
        let margin = (bounds.w.min(bounds.h) * 0.08).clamp(8., 34.);
        let size = vec2(bounds.w - 2. * margin, bounds.h - 2. * margin).max(Vec2::ONE);
        let world = (high - low).max(Vec2::splat(1.));
        Self {
            origin: low + world * 0.5,
            center: vec2(bounds.x + bounds.w * 0.5, bounds.y + bounds.h * 0.5),
            scale: (size / world).min_element(),
        }
    }
    fn magnified(mut self, extent: Vec2, size: Vec2, zoom: f32, pan: Vec2) -> Self {
        let zoom = if zoom.is_finite() {
            zoom.clamp(1., 4.)
        } else {
            1.
        };
        self.scale *= zoom;
        // Keep a usable strip of the fitted specimen in reach. No pan at
        // fit size, and no jump at the smallest pinch movement.
        let limit =
            ((extent * self.scale - size * 0.72) * 0.5).max(Vec2::ZERO) * (zoom - 1.).min(1.);
        if pan.is_finite() {
            self.center += pan.clamp(-limit, limit);
        }
        self
    }

    fn project(self, p: Vec2) -> Vec2 {
        self.center + (p - self.origin) * self.scale
    }
}

fn line(a: Vec2, b: Vec2, weight: f32, color: Color) {
    draw_line(a.x, a.y, b.x, b.y, weight, color);
}

fn spot(p: Vec2, radius: f32, tint: Color) {
    draw_circle(p.x, p.y, radius, tint);
}

fn ink(rgb: (f32, f32, f32), brightness: f32, alpha: f32) -> Color {
    let channel = |v: f32| (0.20 + v.clamp(0., 1.) * 0.77) * brightness;
    Color::new(channel(rgb.0), channel(rgb.1), channel(rgb.2), alpha)
}

fn live_activation(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

// Use the same species-specific wing geometry as the live render, not
// placeholders attached to all morphologies.
fn wings(c: &Crawler, mut visit: impl FnMut([Vec2; 4])) {
    let Some(form) = Form::identify(&c.genome) else {
        return;
    };
    for gene in c
        .genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == AppendageClass::Flap)
    {
        if let Some(node) = c.rig.nodes.get(usize::from(gene.segment)) {
            for side in [true, false] {
                let points =
                    resonance::foil(node, gene, c.phase, side, resonance::foil_aspect(form));
                // Traverse the leaf root, outer joints and tip in the same
                // order as the underlying foil outline.
                visit([
                    to_mq(points[0]),
                    to_mq(points[1]),
                    to_mq(points[2]),
                    to_mq(points[3]),
                ]);
            }
        }
    }
}

/// Clip to the screen-space panel without allocating a second render target.
/// Use with the default screen camera and outside any enclosing scissor.
struct PaneClip;
impl PaneClip {
    fn begin(bounds: Rect) -> Self {
        let dpi = macroquad::window::screen_dpi_scale();
        let left = (bounds.x.max(0.) * dpi).ceil() as i32;
        let top = (bounds.y.max(0.) * dpi).ceil() as i32;
        let right = ((bounds.x + bounds.w).min(screen_width()) * dpi).floor() as i32;
        let bottom = ((bounds.y + bounds.h).min(screen_height()) * dpi).floor() as i32;
        // SAFETY: this function runs on Macroquad's frame/render thread,
        // borrows its context only for this state change, and never retains
        // an internal GL reference across a draw or a frame boundary.
        unsafe {
            macroquad::window::get_internal_gl().quad_gl.scissor(Some((
                left,
                top,
                (right - left).max(0),
                (bottom - top).max(0),
            )));
        }
        Self
    }
}

impl Drop for PaneClip {
    fn drop(&mut self) {
        // SAFETY: same render-thread scope as begin; discard its borrows
        // before restoring the parent's drawing.
        unsafe {
            macroquad::window::get_internal_gl().quad_gl.scissor(None);
        }
    }
}

pub(crate) fn draw(c: &Crawler, bounds: Rect, time: f32, zoom: f32, pan: Vec2) {
    if bounds.w < 36. || bounds.h < 36. || c.rig.nodes.is_empty() {
        return;
    }
    let head = c.head_pos();
    if !head.is_finite() {
        return;
    }
    let mut low = head;
    let mut high = head;
    let mut include = |p: Vec2, radius: f32| {
        if p.is_finite() && radius.is_finite() {
            let radius = Vec2::splat(radius.max(0.));
            low = low.min(p - radius);
            high = high.max(p + radius);
        }
    };
    for n in &c.rig.nodes {
        include(to_mq(n.pos), n.width.max(n.length) * 0.62);
    }
    for l in &c.rig.limbs {
        for p in [l.hip_pos, l.knee_pos, l.ankle_pos, l.foot_pos] {
            include(to_mq(p), 3.);
        }
    }
    for chain in &c.rig.tendrils {
        for n in &chain.nodes {
            include(to_mq(n.pos), n.box_size.max(2.) * 0.5);
        }
    }
    wings(c, |p| p.into_iter().for_each(|p| include(p, 2.)));
    let fit = Projection::fit(low, high, bounds).magnified(
        high - low,
        vec2(bounds.w, bounds.h),
        zoom,
        pan,
    );
    let at = |p| fit.project(to_mq(p));
    let base = c.primary_rgb();
    let accent = c.accent_rgb();
    let now = if time.is_finite() {
        time.rem_euclid(240.)
    } else {
        0.
    };

    draw_rectangle(
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        Color::new(0.016, 0.020, 0.047, 1.),
    );
    let gap = (bounds.w.min(bounds.h) / 8.).clamp(12., 40.);
    let guides = Color::new(0.42, 0.54, 0.74, 0.13);
    for i in 1..(bounds.w / gap) as usize {
        let x = bounds.x + i as f32 * gap;
        line(vec2(x, bounds.y), vec2(x, bounds.y + bounds.h), 1., guides);
    }
    for i in 1..(bounds.h / gap) as usize {
        let y = bounds.y + i as f32 * gap;
        line(vec2(bounds.x, y), vec2(bounds.x + bounds.w, y), 1., guides);
    }

    let clip = PaneClip::begin(bounds);
    wings(c, |positions| {
        let [a, b, tip, d] = positions.map(|p| fit.project(p));
        draw_triangle(a, b, tip, ink(base, 0.72, 0.24));
        draw_triangle(a, tip, d, ink(accent, 0.68, 0.23));
        let edge = ink(accent, 1.0, 0.60);
        for (x, y) in [(a, b), (b, tip), (tip, d), (d, a), (a, tip), (b, d)] {
            line(x, y, 1.25, edge);
        }
    });
    for limb in &c.rig.limbs {
        let a = at(limb.hip_pos);
        let b = at(limb.knee_pos);
        let d = at(limb.foot_pos);
        let edge = ink(base, 0.82, 0.78);
        line(a, b, 3.1, edge);
        if limb.three_segment {
            let q = at(limb.ankle_pos);
            line(b, q, 2.6, edge);
            line(q, d, 1.7, edge);
        } else {
            line(b, d, 2.0, edge);
        }
        spot(b, 2.8, ink(accent, 0.92, 0.80));
        spot(
            d,
            2.4,
            ink(
                accent,
                0.61 + 0.39 * live_activation(limb.excite_foot),
                0.89,
            ),
        );
    }
    for chain in &c.rig.tendrils {
        let Some(body) = c.rig.nodes.get(chain.attach_node) else {
            continue;
        };
        let mut previous = at(body.pos);
        for node in &chain.nodes {
            let p = at(node.pos);
            let act = live_activation(node.excite);
            line(previous, p, 1.4, ink(accent, 0.71 + act * 0.29, 0.70));
            spot(p, 1.7 + act, ink(accent, 0.79 + act * 0.21, 0.75));
            previous = p;
        }
    }

    for edge in &c.rig.links {
        let Some((from, to)) = c.rig.nodes.get(edge.a).zip(c.rig.nodes.get(edge.b)) else {
            continue;
        };
        let a = at(from.pos);
        let b = at(to.pos);
        let flow = c.nerve.route(edge.a, edge.b);
        let magnitude = live_activation(flow.abs());
        line(
            a,
            b,
            2.0 + magnitude * 2.,
            ink(base, 0.88, 0.62 + 0.38 * magnitude),
        );
        // Direction is measured from the live chamber network, not inferred
        // from the moving decoration. No traveling light when there is no flux.
        if magnitude > 0.025 {
            let progress = 0.10 + (now * (0.43 + magnitude) + edge.a as f32 * 0.123).fract() * 0.80;
            let p = a.lerp(b, if flow < 0. { 1. - progress } else { progress });
            spot(p, 2.2 + 2. * magnitude, Color::new(0.56, 1., 0.82, 0.95));
        }
    }

    CACHE.with_borrow_mut(|cache| {
        let genes = &c.genome.morph.segments;
        if cache.seed != c.genome.seed || cache.genes != *genes {
            cache.seed = c.genome.seed;
            cache.genes.clone_from(genes);
            cache.circuits = genes
                .iter()
                .enumerate()
                .map(|(i, g)| Circuit::generate(c.genome.seed, i, g))
                .collect();
        }
        for (index, node) in c.rig.nodes.iter().enumerate().rev() {
            let center = at(node.pos);
            let axis = Vec2::from_angle(node.angle);
            let cross = axis.perp();
            let size = vec2(node.length, node.width) * fit.scale * 0.53;
            let body = |p: Vec2| center + axis * p.x * size.x + cross * p.y * size.y;
            let level = live_activation(c.nerve.level(index));
            let frame = ink(base, 0.83 + 0.17 * level, 0.94);
            let sides = match node.style {
                noema_core::ChamberGeometry::HollowRect
                | noema_core::ChamberGeometry::NestedDiamond => 4,
                noema_core::ChamberGeometry::HexFrame
                | noema_core::ChamberGeometry::PrismLattice => 6,
                _ => 16,
            };
            for side in 0..sides {
                let angle = std::f32::consts::TAU / sides as f32;
                let a = body(Vec2::from_angle(angle * side as f32));
                let b = body(Vec2::from_angle(angle * (side + 1) as f32));
                draw_triangle(
                    center,
                    a,
                    b,
                    Color::new(0.029, 0.034 + level * 0.08, 0.076 + level * 0.06, 0.94),
                );
                line(a, b, 1.4, frame);
            }
            if let Some(circuit) = cache.circuits.get(index) {
                // Each displayed trace is a real DNA-derived chamber path.
                // A compact chamber omits tiny traces rather than cluttering.
                let width = size.min_element() * 2.;
                let depth = if width >= 52. {
                    2
                } else if width >= 28. {
                    1
                } else {
                    0
                };
                for trace in circuit
                    .traces
                    .iter()
                    .filter(|edge| edge.depth <= depth)
                    .take(96)
                {
                    let [a, b] = trace
                        .ends
                        .map(|p| body(to_mq(p) * if sides == 4 { 0.68 } else { 0.93 }));
                    let wire = ink(accent, 0.68 + level * 0.30, 0.65 + level * 0.25);
                    line(a, b, if trace.depth == 0 { 1.25 } else { 0.78 }, wire);
                    if width > 55. && trace.depth == 0 && trace.phase > 0.79 {
                        spot(b, 1.4, wire);
                    }
                }
            }
            let orb = (size.min_element() * 0.11).clamp(1.2, 5.8);
            spot(center, orb, ink(accent, 0.70 + 0.3 * level, 0.94));
            draw_circle_lines(
                center.x,
                center.y,
                orb + 2.5,
                1.,
                ink(base, 0.8, 0.44 + level * 0.5),
            );
        }
    });
    drop(clip);
    draw_rectangle_lines(
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        1.,
        Color::new(0.54, 0.69, 0.87, 0.48),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_or_tall_creatures_remain_inside_phone_panel() {
        let bounds = Rect::new(7., 46., 250., 342.);
        for (low, high) in [
            (vec2(-640., -20.), vec2(640., 20.)),
            (vec2(25., -730.), vec2(42., 760.)),
        ] {
            let fit = Projection::fit(low, high, bounds);
            let a = fit.project(low);
            let b = fit.project(high);
            assert!(bounds.contains(a) && bounds.contains(b));
            assert!((fit.project((low + high) * 0.5) - fit.center).length() < 0.01);
        }
    }

    #[test]
    fn microscope_zoom_is_bounded_and_fit_has_no_pan() {
        let card = Rect::new(0., 0., 220., 280.);
        let a = vec2(-80., -70.);
        let b = -a;
        let fit = Projection::fit(a, b, card);
        let size = vec2(card.w, card.h);
        let pan = vec2(2000., -2000.);
        assert_eq!(fit.magnified(b - a, size, 1., pan).center, fit.center);
        let bigger = fit.magnified(b - a, size, 100., pan);
        assert_eq!(bigger.scale, fit.scale * 4.);
        assert!(bigger.center.distance(fit.center) < pan.length());
    }

    #[test]
    fn activation_is_never_fabricated_or_invalid() {
        assert_eq!(live_activation(0.), 0.);
        assert_eq!(live_activation(0.55), 0.55);
        assert_eq!(live_activation(f32::NAN), 0.);
        assert_eq!(live_activation(1.5), 1.);
    }
}
