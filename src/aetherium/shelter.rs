//! Draw the same rooted ellipses used by the motion field as crystalline canopies.
use super::{alpha, as_mq, line};
use crate::visual::View;
use macroquad::prelude::*;
use noema_core::aetherium::shelter::Shelters;

pub fn draw(shelters: &Shelters, view: View, clock: f32, detail: bool, opacity: f32) {
    let ink = |color, amount| alpha(color, amount * opacity);
    const TAU: f32 = std::f32::consts::TAU;
    let paper = Color::new(0.51, 0.42, 1., 1.);
    let petal = Color::new(0.93, 0.50, 0.83, 1.);
    let gold = Color::new(1., 0.81, 0.59, 1.);
    for (id, roof) in shelters.canopies.iter().enumerate() {
        let origin = as_mq(roof.center);
        if !view.around(origin, roof.span.x + 32.) {
            continue;
        }
        let near = detail && view.scale > 0.46;
        let sides = if near { 48 } else { 24 };
        let pulse = 0.64 + 0.28 * (clock * TAU / 12. + id as f32).sin();
        for i in 0..sides {
            let a = TAU * (i as f32) / sides as f32;
            let b = TAU * (i + 1) as f32 / sides as f32;
            let point = |theta, f| as_mq(roof.point(theta, f));
            let (p, q) = (point(a, 1.), point(b, 1.));
            let middle = (a + b) * 0.5;
            let (m, n) = (point(a, 0.64), point(b, 0.64));
            let c = if (i / 4) % 2 == 0 { petal } else { paper };
            draw_triangle(origin, m, n, ink(paper, 0.09));
            draw_triangle(m, p, q, ink(c, 0.07 + 0.035 * pulse));
            draw_triangle(m, q, n, ink(c, 0.04));
            line(p, q, 1.55, ink(c, 0.64));
            line(m, n, 0.7, ink(c, 0.42));
            if i % (sides / 12) == 0 {
                let raised = point(middle, 0.87) - vec2(0., 8. + 4. * pulse);
                let seed = point(a, 0.36);
                line(p, raised, 1.3, ink(gold, 0.61));
                line(raised, seed, 1.0, ink(petal, 0.57));
                line(seed, origin, 0.8, ink(paper, 0.47));
                draw_circle(raised.x, raised.y, 3., ink(gold, 0.70));
                draw_circle(p.x, p.y, 1.6, ink(petal, 0.69));
                if near {
                    let lance = point(middle, 0.54) - vec2(0., 8.);
                    line(lance, m, 0.9, ink(petal, 0.6));
                    line(lance, n, 0.9, ink(petal, 0.6));
                    line(lance, seed, 0.9, ink(gold, 0.52));
                }
            }
        }
        for i in 1..=3 {
            draw_poly_lines(
                origin.x,
                origin.y,
                6,
                9. * i as f32,
                clock * 1.3 + i as f32 * 17.,
                0.8,
                ink(gold, 0.48 * pulse / i as f32),
            );
        }
        draw_circle(origin.x, origin.y, 3.0, ink(gold, 0.8));
    }
}
