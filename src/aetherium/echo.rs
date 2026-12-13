//! A visible trace of the actual strike plan sent to the mixer.
use super::{alpha, as_mq, core, line};
use macroquad::prelude::*;
use noema_core::aetherium::{echo::Strike, Region, World};

pub const DURATION: f32 = 1.25;

pub fn plan(world: World, listener: Vec2, wet: bool) -> Option<Strike> {
    let center = world.landmark(Region::Cathedral);
    Strike::plan(
        center,
        center + noema_core::Vec2::new(-25., 34.),
        core(listener),
        wet,
    )
}

pub fn draw(strike: Strike, age: f32) {
    if !(0. ..DURATION).contains(&age) {
        return;
    }
    let source = as_mq(strike.source);
    let ear = as_mq(strike.listener);
    let gold = Color::new(1., 0.80, 0.49, 1.);
    let violet = Color::new(0.74, 0.62, 1., 1.);
    let fade = (1. - age / DURATION).max(0.);
    line(source, ear, 1.5, alpha(gold, 0.5 * fade));
    draw_circle_lines(
        source.x,
        source.y,
        10. + age * 33.,
        1.4,
        alpha(gold, 0.84 * fade),
    );
    draw_circle_lines(ear.x, ear.y, 7., 1.1, alpha(gold, 0.65 * fade));
    for tap in strike.taps.into_iter().flatten() {
        let wall = as_mq(tap.wall);
        let arrival = tap.delay_ms as f32 / 1000.;
        let phase = (age / arrival).clamp(0., 1.);
        let fraction = (wall - source).length() / tap.path_units.max(1.);
        // Show the entire sampled path separately from the traveling tracer.
        line(source, wall, 1., alpha(violet, 0.36 * fade));
        line(wall, ear, 1., alpha(violet, 0.22 * fade));
        let spark = if phase < fraction {
            source.lerp(wall, phase / fraction.max(0.001))
        } else {
            wall.lerp(ear, (phase - fraction) / (1. - fraction).max(0.001))
        };
        let age_since = (age - arrival).max(0.);
        draw_circle(
            spark.x,
            spark.y,
            3.5,
            alpha(gold, 0.94 * (1. - age_since * 4.).max(0.)),
        );
        draw_circle_lines(wall.x, wall.y, 6., 1.3, alpha(violet, 0.7 * fade));
        let p = wall + vec2(7., -9.);
        draw_text(
            format!("{} ms", tap.delay_ms),
            p.x,
            p.y,
            15.,
            alpha(gold, 0.83 * fade),
        );
    }
}
