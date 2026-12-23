//! Read-only, screen-space anatomy of the selected NOEMA creature.
use crate::creature::{to_mq, Crawler};
use macroquad::prelude::*;
use noema_core::{
    circuit::Circuit, microfauna::Form, morph::AppendageClass, morph::SegmentGene, resonance,
};
use std::cell::RefCell;

pub(crate) const MAX_ZOOM: f32 = 10.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Layer {
    #[default]
    Anatomy,
    Nerves,
    Energy,
}

impl Layer {
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Anatomy => Self::Nerves,
            Self::Nerves => Self::Energy,
            Self::Energy => Self::Anatomy,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Anatomy => "Anatomy",
            Self::Nerves => "Nerves",
            Self::Energy => "Energy",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Anatomy => "Live pose + DNA structure",
            Self::Nerves => "Live chamber activation + signal direction",
            Self::Energy => "Live organ excitation (not stored food)",
        }
    }

    fn structure(self) -> f32 {
        match self {
            Self::Anatomy => 1.,
            Self::Nerves => 0.40,
            Self::Energy => 0.47,
        }
    }
}

fn trace_budget(width: f32, layer: Layer) -> (u8, usize) {
    match (width, layer) {
        (w, _) if w < 13. => (0, 0),
        (_, Layer::Energy) => (0, 0),
        (w, Layer::Nerves) if w >= 95. => (2, 128),
        (w, _) if w >= 52. => (2, 96),
        (w, _) if w >= 28. => (1, 56),
        _ => (0, 18),
    }
}

fn visible(bounds: Rect, a: Vec2, b: Vec2, padding: f32) -> bool {
    let low = a.min(b) - Vec2::splat(padding);
    let high = a.max(b) + Vec2::splat(padding);
    a.is_finite()
        && b.is_finite()
        && low.x <= bounds.x + bounds.w
        && low.y <= bounds.y + bounds.h
        && high.x >= bounds.x
        && high.y >= bounds.y
}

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
            zoom.clamp(1., MAX_ZOOM)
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

/// A rigid window follows this session's resident head, not the centre of
/// an expanding or contracting pose box. World movement and whole-creature
/// yaw are removed; relative limb, foil, and nerve motion still renders live.
#[derive(Clone, Copy)]
struct Basis {
    anchor: Vec2,
    axis: Vec2,
    heading: f32,
}

impl Basis {
    fn new(anchor: Vec2, heading: f32) -> Option<Self> {
        (anchor.is_finite() && heading.is_finite()).then(|| Self {
            anchor,
            axis: Vec2::from_angle(heading),
            heading,
        })
    }

    fn point(self, world: Vec2) -> Vec2 {
        self.direction(world - self.anchor)
    }

    fn direction(self, world: Vec2) -> Vec2 {
        vec2(world.dot(self.axis), world.dot(self.axis.perp()))
    }
}

/// Captured once per inspection session from chamber positions and anatomical
/// reaches, not scratch appendage positions or the current flap phase.
#[derive(Clone, Copy)]
struct AnatomyFrame {
    low: Vec2,
    high: Vec2,
}

impl AnatomyFrame {
    fn from_anatomy(parts: impl IntoIterator<Item = (Vec2, f32)>) -> Self {
        let (mut low, mut high) = (Vec2::splat(-1.), Vec2::ONE);
        for (point, reach) in parts {
            if point.is_finite() && reach.is_finite() {
                let reach = Vec2::splat(reach.max(0.));
                low = low.min(point - reach);
                high = high.max(point + reach);
            }
        }
        // A little room for changes of posture, without letting an outlying
        // live appendage zoom out the entire viewport.
        let margin = ((high - low) * 0.11).max(Vec2::splat(7.));
        Self {
            low: low - margin,
            high: high + margin,
        }
    }

    fn project(self, bounds: Rect, zoom: f32, pan: Vec2) -> Projection {
        Projection::fit(self.low, self.high, bounds).magnified(
            self.high - self.low,
            bounds.size(),
            zoom,
            pan,
        )
    }
}

pub(crate) struct Session {
    specimen: Option<(crate::individual::IndividualId, u64)>,
    anatomy: Option<AnatomyFrame>,
    zoom: f32,
    pan: Vec2,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            specimen: None,
            anatomy: None,
            zoom: 1.,
            pan: Vec2::ZERO,
        }
    }
}

impl Session {
    pub(crate) fn close(&mut self) {
        if self.specimen.is_some() {
            *self = Self::default();
        }
    }

    pub(crate) fn focus(&mut self, c: &Crawler) {
        let specimen = Some((c.individual_id, c.genome.seed));
        if self.specimen != specimen {
            *self = Self {
                specimen,
                ..Self::default()
            };
        }
        if self.anatomy.is_some() {
            return;
        }
        let Some(basis) = body_basis(c) else { return };
        let chambers = c
            .rig
            .nodes
            .iter()
            .map(|n| (basis.point(to_mq(n.pos)), n.width.max(n.length) * 0.62));
        let legs = c.rig.limbs.iter().filter_map(|l| {
            let node = c.rig.nodes.get(l.node_idx)?;
            let reach = l.rest_reach * 1.25 + node.width * 0.65;
            Some((basis.point(to_mq(node.pos)), reach))
        });
        let tendrils = c.rig.tendrils.iter().filter_map(|chain| {
            let node = c.rig.nodes.get(chain.attach_node)?;
            let reach = chain.side_offset.length()
                + chain.spacing * chain.nodes.len() as f32
                + node.length * 0.25;
            Some((basis.point(to_mq(node.pos)), reach))
        });
        let has_rendered_foils = Form::identify(&c.genome).is_some();
        let foils = c
            .genome
            .morph
            .appendages
            .iter()
            .filter(|g| has_rendered_foils && g.class() == AppendageClass::Flap)
            .filter_map(|g| {
                let node = c.rig.nodes.get(usize::from(g.segment))?;
                Some((
                    basis.point(to_mq(node.pos)),
                    g.length_px() * 1.2 + node.width * 0.3,
                ))
            });
        self.anatomy = Some(AnatomyFrame::from_anatomy(
            chambers.chain(legs).chain(tendrils).chain(foils),
        ));
    }

    pub(crate) fn gesture(&mut self, pinch: f32, pan: Vec2, max_pan: Vec2) {
        if pinch.is_finite() {
            self.zoom = (self.zoom * pinch).clamp(1., MAX_ZOOM);
        }
        if pan.is_finite() && max_pan.is_finite() {
            let limit = max_pan.max(Vec2::ZERO);
            self.pan = (self.pan + pan).clamp(-limit, limit);
        }
        if self.zoom <= 1.001 {
            self.pan = Vec2::ZERO;
        }
    }

    pub(crate) fn zoom(&self) -> f32 {
        self.zoom
    }
}

fn body_basis(c: &Crawler) -> Option<Basis> {
    let head = c.rig.nodes.first()?;
    Basis::new(to_mq(head.pos), head.angle)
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

pub(crate) fn draw_layered(c: &Crawler, bounds: Rect, time: f32, session: &Session, layer: Layer) {
    if bounds.w < 36. || bounds.h < 36. {
        return;
    }
    let Some((basis, anatomy)) = body_basis(c).zip(session.anatomy) else {
        return;
    };
    let fit = anatomy.project(bounds, session.zoom, session.pan);
    let world_to_card = |p| fit.project(basis.point(p));
    let at = |p| world_to_card(to_mq(p));
    let base = c.primary_rgb();
    let accent = c.accent_rgb();
    let structure = layer.structure();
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
        let [a, b, tip, d] = positions.map(world_to_card);
        if !visible(
            bounds,
            a.min(b).min(tip).min(d),
            a.max(b).max(tip).max(d),
            3.,
        ) {
            return;
        }
        draw_triangle(a, b, tip, ink(base, 0.72, 0.24 * structure));
        draw_triangle(a, tip, d, ink(accent, 0.68, 0.23 * structure));
        let edge = ink(accent, 1.0, 0.60 * structure);
        for (x, y) in [(a, b), (b, tip), (tip, d), (d, a), (a, tip), (b, d)] {
            line(x, y, 1.25, edge);
        }
    });
    for limb in &c.rig.limbs {
        let a = at(limb.hip_pos);
        let b = at(limb.knee_pos);
        let d = at(limb.foot_pos);
        let q = at(limb.ankle_pos);
        if !visible(bounds, a.min(b).min(q).min(d), a.max(b).max(q).max(d), 4.) {
            continue;
        }
        let edge = ink(base, 0.82, 0.78 * structure);
        line(a, b, 3.1, edge);
        if limb.three_segment {
            line(b, q, 2.6, edge);
            line(q, d, 1.7, edge);
        } else {
            line(b, d, 2.0, edge);
        }
        spot(b, 2.8, ink(accent, 0.92, 0.80 * structure));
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
        if !visible(bounds, a, b, 6.) {
            continue;
        }
        let routed = layer == Layer::Nerves;
        let weight = if routed {
            2.5 + magnitude * 4.8
        } else {
            2. + magnitude * 2.
        };
        let tint = if routed {
            Color::new(0.38, 0.88, 0.94, 0.26 + magnitude * 0.70)
        } else {
            ink(base, 0.88, (0.62 + 0.38 * magnitude) * structure)
        };
        line(a, b, weight, tint);
        // Direction is measured from the live chamber network, not inferred
        // from the moving decoration. No traveling light when there is no flux.
        if magnitude > 0.025 && layer != Layer::Energy {
            let progress = 0.10 + (now * (0.43 + magnitude) + edge.a as f32 * 0.123).fract() * 0.80;
            let p = a.lerp(b, if flow < 0. { 1. - progress } else { progress });
            spot(p, 2.2 + 2. * magnitude, Color::new(0.56, 1., 0.82, 0.95));
        }
    }

    CACHE.with_borrow_mut(|cache| {
        let genes = &c.genome.morph.segments;
        if layer != Layer::Energy && (cache.seed != c.genome.seed || cache.genes != *genes) {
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
            let axis = basis.direction(Vec2::from_angle(node.angle));
            let cross = axis.perp();
            let size = vec2(node.length, node.width) * fit.scale * 0.53;
            if !visible(bounds, center, center, size.length() + 10.) {
                continue;
            }
            let body = |p: Vec2| center + axis * p.x * size.x + cross * p.y * size.y;
            let level = live_activation(c.nerve.level(index));
            let frame = if layer == Layer::Nerves {
                Color::new(0.38 + level * 0.25, 0.63 + level * 0.33, 0.96, 0.94)
            } else {
                ink(base, 0.83 + 0.17 * level, 0.94 * structure)
            };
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
                    if layer == Layer::Nerves {
                        Color::new(
                            0.024 + level * 0.08,
                            0.040 + level * 0.15,
                            0.103 + level * 0.25,
                            0.94,
                        )
                    } else {
                        Color::new(0.029, 0.034 + level * 0.08, 0.076 + level * 0.06, 0.94)
                    },
                );
                line(a, b, 1.4, frame);
            }
            let width = size.min_element() * 2.;
            let (depth, budget) = trace_budget(width, layer);
            if let Some(circuit) = cache.circuits.get(index).filter(|_| budget > 0) {
                // Trace paths are DNA-derived. Drop tiny/distant geometry
                // instead of increasing full-view cost at deep zoom.
                for trace in circuit
                    .traces
                    .iter()
                    .filter(|edge| edge.depth <= depth)
                    .take(budget)
                {
                    let [a, b] = trace
                        .ends
                        .map(|p| body(to_mq(p) * if sides == 4 { 0.68 } else { 0.93 }));
                    let wire = if layer == Layer::Nerves {
                        Color::new(
                            0.32 + level * 0.52,
                            0.72 + level * 0.26,
                            1.,
                            0.43 + level * 0.49,
                        )
                    } else {
                        ink(accent, 0.68 + level * 0.30, 0.65 + level * 0.25)
                    };
                    line(a, b, if trace.depth == 0 { 1.25 } else { 0.78 }, wire);
                    if width > 55. && trace.depth == 0 && trace.phase > 0.79 {
                        spot(b, 1.4, wire);
                    }
                }
            }
            if layer == Layer::Energy {
                let active = live_activation(node.excite);
                let aura = (size.min_element() * 0.24).clamp(2.5, 22.);
                if active > 0.015 {
                    spot(center, aura, Color::new(0.96, 0.35, 0.19, active * 0.42));
                    draw_circle_lines(
                        center.x,
                        center.y,
                        aura + 1.,
                        1.5,
                        Color::new(1., 0.54, 0.29, active * 0.75),
                    );
                }
                if width >= 18. {
                    if let Some(gene) = genes.get(index) {
                        let (organs, count) = resonance::chambers(node, gene, index, c.phase);
                        for (slot, organ) in organs.into_iter().take(count).enumerate() {
                            let pos = at(organ.at);
                            let light = c
                                .organ_light
                                .get(index * resonance::MAX_ORGANS + slot)
                                .copied()
                                .map_or(0., live_activation);
                            let radius = (organ.radius * fit.scale).clamp(1.7, 24.);
                            if !visible(bounds, pos, pos, radius) {
                                continue;
                            }
                            let tone = Color::new(
                                1.,
                                0.47 + light * 0.43,
                                0.22 + light * 0.54,
                                0.30 + light * 0.67,
                            );
                            draw_poly(
                                pos.x,
                                pos.y,
                                organ.sides,
                                radius,
                                (organ.angle - basis.heading).to_degrees(),
                                Color::new(0.95, 0.29, 0.15, 0.10 + light * 0.54),
                            );
                            draw_poly_lines(
                                pos.x,
                                pos.y,
                                organ.sides,
                                radius,
                                (organ.angle - basis.heading).to_degrees(),
                                1.15,
                                tone,
                            );
                            if light > 0.05 {
                                spot(pos, (radius * 0.34).max(1.4), tone);
                            }
                        }
                    }
                }
                continue;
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
    fn moving_and_turning_do_not_move_the_inspector_anchor_or_scale() {
        let anatomy = AnatomyFrame::from_anatomy([
            (Vec2::ZERO, 20.),
            (vec2(-45., 0.), 36.),
            (vec2(-120., 0.), 15.),
        ]);
        let card = Rect::new(7., 120., 240., 280.);
        let projection = anatomy.project(card, 1., Vec2::ZERO);
        let expected_head = projection.project(Vec2::ZERO);
        let expected_joint = projection.project(vec2(-48., 12.));
        for index in 0..120 {
            let anchor = vec2(
                1000. + index as f32 * 6.,
                -980. + (index as f32).sin() * 42.,
            );
            let basis = Basis::new(anchor, index as f32 * 0.43).unwrap();
            let joint = anchor - basis.axis * 48. + basis.axis.perp() * 12.;
            assert_eq!(projection.project(basis.point(anchor)), expected_head);
            assert!(
                projection
                    .project(basis.point(joint))
                    .distance(expected_joint)
                    < 0.001
            );
        }
        // A leg can still reach/flex by a visible amount. A sudden extreme
        // pose clips at the panel instead of recentering the entire body.
        let basis = Basis::new(vec2(300., -50.), 0.).unwrap();
        let extended = basis.anchor + vec2(-55., 450.);
        assert!(!card.contains(projection.project(basis.point(extended))));
        let bent = basis.anchor + vec2(-50., 20.);
        assert!(
            projection
                .project(basis.point(bent))
                .distance(expected_joint)
                > 3.
        );
        assert_eq!(projection.project(basis.point(basis.anchor)), expected_head);
        assert!(
            (anatomy.project(card, 1., Vec2::ZERO).scale - projection.scale).abs() < f32::EPSILON
        );
    }

    #[test]
    fn manual_pinch_pan_and_resize_work_independently_of_live_pose() {
        let anatomy = AnatomyFrame::from_anatomy([(vec2(-10., 12.), 38.)]);
        let mut session = Session {
            anatomy: Some(anatomy),
            ..Session::default()
        };
        let cover = Rect::new(10., 70., 220., 280.);
        let inner = Rect::new(110., 70., 450., 390.);
        let base = anatomy.project(cover, 1., Vec2::ZERO);
        session.gesture(3., vec2(12., -9.), cover.size());
        let zoomed = anatomy.project(cover, session.zoom, session.pan);
        assert_eq!(session.zoom, 3.);
        assert!(zoomed.center.distance(base.center) > 0.);
        assert!((zoomed.scale / base.scale - 3.).abs() < 0.001);
        assert!(anatomy.project(inner, session.zoom, session.pan).scale > zoomed.scale);
        session.gesture(0.1, vec2(10., 10.), cover.size());
        assert_eq!(session.zoom, 1.);
        assert_eq!(session.pan, Vec2::ZERO);
        assert_eq!(
            anatomy.project(cover, session.zoom, session.pan).center,
            base.center
        );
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
        assert_eq!(bigger.scale, fit.scale * MAX_ZOOM);
        assert!(bigger.center.distance(fit.center) < pan.length());
    }

    #[test]
    fn deep_detail_is_selective_and_layer_cycle_is_named() {
        let pane = Rect::new(4., 4., 96., 96.);
        assert!(visible(pane, vec2(50., -20.), vec2(50., 125.), 0.));
        assert!(!visible(pane, vec2(-20., 0.), vec2(-20., 100.), 2.));
        assert_eq!(trace_budget(8., Layer::Nerves), (0, 0));
        assert_eq!(trace_budget(180., Layer::Nerves), (2, 128));
        assert_eq!(trace_budget(180., Layer::Energy), (0, 0));
        assert_eq!(Layer::Anatomy.next().next().next(), Layer::Anatomy);
        assert_eq!(Layer::Nerves.label(), "Nerves");
        assert!(Layer::Energy.description().contains("organ excitation"));
    }

    #[test]
    fn activation_is_never_fabricated_or_invalid() {
        assert_eq!(live_activation(0.), 0.);
        assert_eq!(live_activation(0.55), 0.55);
        assert_eq!(live_activation(f32::NAN), 0.);
        assert_eq!(live_activation(1.5), 1.);
    }
}
