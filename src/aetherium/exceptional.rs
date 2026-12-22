//! Three original specimens, constructed from geometry rather than imported art.

#[path = "exceptional_field.rs"]
mod field;

use super::{core, Region, World, RADIUS};
use crate::visual::View;
use field::{candidate, span, Kind, Pose, WANDER};
use macroquad::prelude::*;

const CANOPY: Color = Color::new(0.45, 0.98, 0.79, 1.0);
const PRISM: Color = Color::new(0.86, 0.55, 1.0, 1.0);
const CHORD: Color = Color::new(1.0, 0.82, 0.49, 1.0);
const SHADOW: Color = Color::new(0.035, 0.055, 0.12, 0.86);

pub(super) fn draw(world: World, view: View, seconds: f32, detailed: bool) {
    if !seconds.is_finite() || !view.scale.is_finite() || view.scale < 0.15 {
        return;
    }

    let margin = 28.0 + WANDER;
    let Some((x0, x1)) = span(view.min.x, view.max.x, RADIUS, margin) else {
        return;
    };
    let Some((y0, y1)) = span(view.min.y, view.max.y, RADIUS, margin) else {
        return;
    };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let Some(site) = candidate(world.seed, x, y) else {
                continue;
            };
            let origin = vec2(site.anchor[0], site.anchor[1]);
            if !view.around(origin, margin) || origin.length_squared() >= (RADIUS - margin).powi(2)
            {
                continue;
            }
            let region = world.region(core(origin));
            let kind = match region {
                Region::River | Region::Grove => Kind::CrownRay,
                Region::Forest | Region::Expanse => Kind::PrismCrawler,
                Region::Cathedral => Kind::ChordLantern,
            };
            let Some(pose) = site.pose(kind, seconds) else {
                continue;
            };
            let mut center = vec2(pose.center[0], pose.center[1]);
            if region == Region::River {
                // Keep the ray in the corridor even where the bank curves.
                center.y = center.y.clamp(
                    world.river(center.x) - world.river_width(center.x) * 0.9,
                    world.river(center.x) + world.river_width(center.x) * 0.9,
                );
            }
            if view.around(center, 28.0) {
                specimen(kind, center, pose, detailed && view.scale >= 0.55);
            }
        }
    }
}

fn opacity(mut ink: Color, a: f32) -> Color {
    ink.a = a;
    ink
}

fn stroke(a: Vec2, b: Vec2, width: f32, col: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, col);
}

fn disc(p: Vec2, r: f32, ink: Color) {
    draw_circle(p.x, p.y, r, ink);
}

fn specimen(kind: Kind, p: Vec2, pose: Pose, detailed: bool) {
    let forward = vec2(pose.heading[0], pose.heading[1]);
    let across = vec2(-forward.y, forward.x);
    let at = |x, y| p + forward * x + across * y;
    let ink = match kind {
        Kind::CrownRay => CANOPY,
        Kind::PrismCrawler => PRISM,
        Kind::ChordLantern => CHORD,
    };
    if detailed {
        disc(p, 20.0, opacity(ink, 0.038 * pose.glow));
        disc(p, 13.0, opacity(ink, 0.072 * pose.glow));
    }
    match kind {
        Kind::CrownRay => {
            let span = 10.0 + 6.0 * pose.beat;
            for side in [-1.0, 1.0] {
                let tip = at(-5.0, side * span);
                draw_triangle(at(10.0, 0.0), tip, at(-9.0, 0.0), SHADOW);
                stroke(at(10.0, 0.0), tip, 1.4, opacity(ink, 0.86));
                stroke(tip, at(-9.0, 0.0), 1.0, opacity(ink, 0.64));
                if detailed {
                    stroke(
                        at(4.0, 0.0),
                        at(-3.0, side * span * 0.67),
                        1.0,
                        opacity(ink, 0.55),
                    );
                }
            }
            stroke(at(-8.0, 0.0), at(-17.0, (pose.beat - 0.5) * 6.0), 1.2, ink);
            disc(at(4.0, 0.0), 2.0, ink);
        }
        Kind::PrismCrawler => {
            for side in [-1.0, 1.0] {
                for i in 0..3 {
                    let step = if i % 2 == 0 {
                        pose.beat
                    } else {
                        1.0 - pose.beat
                    };
                    let x = 5.0 - i as f32 * 5.0;
                    let elbow = at(x + 3.0, 5.0 * side);
                    stroke(at(x, 2.0 * side), elbow, 1.3, ink);
                    stroke(
                        elbow,
                        at(x - 4.0 + 4.0 * step, (7.0 + step * 4.0) * side),
                        1.1,
                        opacity(ink, 0.7),
                    );
                }
            }
            draw_triangle(at(7.0, 0.0), at(-4.0, 5.0), at(-4.0, -5.0), SHADOW);
            draw_poly(
                p.x,
                p.y,
                4,
                5.2,
                forward.y.atan2(forward.x).to_degrees(),
                ink,
            );
            disc(p, 1.8, SHADOW);
            if detailed {
                disc(at(7.0, -2.0), 1.2, ink);
                disc(at(7.0, 2.0), 1.2, ink);
            }
        }
        Kind::ChordLantern => {
            let bell = 6.0 + 3.8 * pose.beat;
            disc(at(4.0, 0.0), bell, SHADOW);
            draw_poly_lines(at(4.0, 0.0).x, at(4.0, 0.0).y, 8, bell, 22.5, 1.3, ink);
            for i in -1..=1 {
                let spread = i as f32;
                let elbow = at(-6.0, spread * (3.0 + pose.beat * 2.0));
                let end = at(-12.0 - 5.0 * pose.beat, spread * 5.0);
                stroke(at(1.0, spread * 2.6), elbow, 1.0, opacity(ink, 0.8));
                stroke(elbow, end, 1.0, opacity(ink, 0.56));
                if detailed {
                    disc(end, 1.35, opacity(ink, pose.glow));
                }
            }
            disc(at(4.0, 0.0), 2.0 + pose.beat, ink);
        }
    }
}
