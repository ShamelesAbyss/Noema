//! Original cosmetic silhouettes for synthetic Frontier residents.
//! Habitat, identity, and movement remain owned by the ecology runner.
//! No sprite files, persistent state, or allocations in this helper.

use macroquad::prelude::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Canopy,
    Shoreline,
}

const CYCLE_MS: u64 = 7_200;
const MIN_SCALE: f32 = 0.0625;
const MAX_SCALE: f32 = 12.0;
/// Conservative extent including glow; use for caller-side view culling.
pub(crate) const RADIUS: f32 = 23.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    forward: Vec2,
    stride: f32,
    fold: f32,
    glint: f32,
}

fn pose(kind: Kind, seed: u64, elapsed_ms: u64) -> Pose {
    let bits = seed ^ seed.rotate_left(29) ^ 0xc1a8_b55e_2c9b_6e9f;
    let angle = (bits & 1023) as f32 * (TAU / 1024.0);
    let phase = ((elapsed_ms % CYCLE_MS + (bits >> 16) % CYCLE_MS) % CYCLE_MS) as f32
        * (TAU / CYCLE_MS as f32);
    let (stride, fold, sway) = match kind {
        Kind::Canopy => {
            let step_window = (0.4 - phase.cos()).clamp(0.0, 1.0);
            let stride = (phase * 4.0).sin() * step_window;
            (stride, 0.5 + 0.5 * (2.0 * phase).cos(), 0.16 * stride)
        }
        Kind::Shoreline => {
            let fin_stroke = (phase * 3.0).sin();
            let fold = (phase * 2.0 + 0.4).sin() * 0.5 + 0.5;
            (fin_stroke, fold, 0.36 * (phase * 2.0).sin())
        }
    };
    Pose {
        forward: Vec2::from_angle(angle + sway),
        stride,
        fold,
        glint: 0.62 + 0.38 * (phase * 2.0).sin().powi(2),
    }
}

fn stroke(a: Vec2, b: Vec2, width: f32, ink: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, ink);
}

fn dot(at: Vec2, radius: f32, ink: Color) {
    draw_circle(at.x, at.y, radius, ink);
}

/// Draw one resident centered at its actual world position. Caller owns
/// population caps and viewport culling. Nominal diameter is 38–46 units.
/// A canopy resident uses at most 16 calls, shoreline at most 12.
pub(crate) fn draw(kind: Kind, center: Vec2, seed: u64, elapsed_ms: u64, scale: f32) {
    if !center.is_finite()
        || center.abs().max_element() > 16_777_216.0
        || !(MIN_SCALE..=MAX_SCALE).contains(&scale)
    {
        return;
    }

    let pose = pose(kind, seed, elapsed_ms);
    let f = pose.forward;
    let n = vec2(-f.y, f.x);
    let at = |fore: f32, side: f32| center + (fore * f + side * n) * scale;
    match kind {
        Kind::Canopy => {
            let leaf = Color::from_rgba(93, 187, 117, 255);
            let bark = Color::from_rgba(27, 73, 56, 255);
            let silk = Color::from_rgba(226, 252, 172, 255);
            dot(center, 14.0 * scale, Color::new(0.45, 0.90, 0.28, 0.1));
            for (i, hip) in [(8., -1.), (8., 1.), (-6., -1.), (-6., 1.)]
                .into_iter()
                .enumerate()
            {
                let gait = if i == 0 || i == 3 {
                    pose.stride
                } else {
                    -pose.stride
                };
                let knee = at(hip.0 + 3.0 * gait, 9.0 * hip.1);
                let foot = at(hip.0 + 5.0 * gait - 2.0, (12.0 - gait.max(0.0)) * hip.1);
                stroke(at(hip.0, 2.0 * hip.1), knee, 2.2 * scale, bark);
                stroke(knee, foot, 1.6 * scale, leaf);
                dot(foot, 1.1 * scale, silk);
            }
            let width = 6.4 + 1.4 * pose.fold;
            draw_triangle(at(12., 0.), at(-7., -width), at(-8., 0.), bark);
            draw_triangle(at(12., 0.), at(-8., 0.), at(-7., width), leaf);
            stroke(at(-8., 0.), at(13., 0.), 1.3 * scale, silk);
            // Four two-segment legs, two lobes, a luminous spine, and one glow.
        }
        Kind::Shoreline => {
            let foam = Color::from_rgba(181, 249, 251, 255);
            let pearl = Color::new(0.99, 0.85, 0.61, pose.glint);
            let tide = Color::from_rgba(46, 151, 182, 255);
            dot(center, 15.0 * scale, Color::new(0.33, 0.72, 0.91, 0.12));
            let sweep = 3.0 * pose.stride;
            for side in [-1.0, 1.0] {
                let fin = at(-11.0 + side * sweep, side * (11.0 + 3.0 * pose.fold));
                let root = at(8., 2.0 * side);
                let rear = at(-8., 3.0 * side);
                draw_triangle(root, fin, rear, tide);
                stroke(root, fin, 1.4 * scale, foam);
                stroke(fin, rear, 1.0 * scale, foam);
                dot(at(2.0, 2.4 * side), 1.5 * scale, pearl);
            }
            draw_triangle(at(11., 0.), at(-7., -5.), at(-7., 5.), foam);
            stroke(at(-6., 0.), at(-19., sweep), 1.2 * scale, tide);
            dot(at(6., 0.), 2.2 * scale, pearl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_seeded_and_periodic_even_at_max_time() {
        for kind in [Kind::Canopy, Kind::Shoreline] {
            for seed in [0, 1, u64::MAX] {
                assert_eq!(
                    pose(kind, seed, u64::MAX),
                    pose(kind, seed, u64::MAX % CYCLE_MS)
                );
                assert_eq!(pose(kind, seed, 720), pose(kind, seed, 7_920));
            }
        }
        assert_ne!(pose(Kind::Canopy, 0, 500), pose(Kind::Canopy, 1, 500));
        assert_ne!(pose(Kind::Canopy, 0, 500), pose(Kind::Shoreline, 0, 500));
    }

    #[test]
    fn invalid_inputs_are_rejected_before_any_graphics_context_is_needed() {
        draw(Kind::Canopy, Vec2::ZERO, 0, 0, f32::NAN);
        draw(Kind::Canopy, Vec2::ZERO, 0, 0, 0.01);
        draw(Kind::Shoreline, Vec2::new(f32::INFINITY, 0.0), 0, 0, 3.0);
        draw(Kind::Shoreline, Vec2::splat(f32::MAX), 0, 0, 3.0);
    }

    #[test]
    fn bounded_values_and_continuous_cycle() {
        for kind in [Kind::Canopy, Kind::Shoreline] {
            for time in (0..CYCLE_MS).step_by(101) {
                let p = pose(kind, 19, time);
                assert!((p.forward.length_squared() - 1.0).abs() < 0.001);
                assert!((-1.0..=1.0).contains(&p.stride));
                assert!((0.0..=1.0).contains(&p.fold));
                assert!((0.61..=1.01).contains(&p.glint));
            }
            let before = pose(kind, 0, CYCLE_MS - 1);
            let after = pose(kind, 0, CYCLE_MS);
            assert!((before.forward - after.forward).length() < 0.01);
            assert!((before.stride - after.stride).abs() < 0.01);
        }
        assert!(RADIUS >= 19.0f32.hypot(3.0));
    }
}
