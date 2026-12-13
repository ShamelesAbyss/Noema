//! Visualizes the actual encounter admission budget, not acoustic range.
use crate::{
    creature::{to_mq, Crawler},
    lexicon::LexiconEngine,
    persistence::AppSettings,
    render,
    visual::View,
    web::KnowledgeWeb,
};
use macroquad::prelude::*;
use noema_core::turn_floor::{TurnFloor, HOLD, OVERLAP, ZONES};

const INK: Color = Color::new(0.72, 0.60, 1., 1.);

pub fn draw_world(floor: &TurnFloor, view: View) {
    for turn in floor.active() {
        let p = to_mq(turn.center);
        if !view.around(p, OVERLAP) {
            continue;
        }
        let fraction = (turn.left / HOLD).clamp(0., 1.);
        let units = (1. / view.scale.max(0.001)).min(20.);
        let outer = Color::new(INK.r, INK.g, INK.b, 0.22 + 0.15 * fraction);
        let bright = Color::new(0.49, 0.94, 0.99, 0.78);
        draw_circle(p.x, p.y, OVERLAP, Color::new(0.27, 0.14, 0.59, 0.08));
        draw_circle_lines(p.x, p.y, OVERLAP, units, outer);
        const STEPS: u16 = 64;
        for i in 0..STEPS {
            let start = f32::from(i) / f32::from(STEPS);
            if start >= fraction {
                break;
            }
            let end = (f32::from(i + 1) / f32::from(STEPS)).min(fraction);
            let point = |t: f32| p + Vec2::from_angle((t - 0.25) * std::f32::consts::TAU) * OVERLAP;
            let (a, b) = (point(start), point(end));
            draw_line(a.x, a.y, b.x, b.y, 1.9 * units, bright);
        }
        draw_circle_lines(p.x, p.y, 8. * units, units, bright);
        draw_circle(p.x, p.y, 2. * units, bright);
    }
}

/// Trace only the reciprocal link that actually changed movement this frame.
pub fn draw_accord(links: &[Option<crate::creature::AccordLink>], view: View) {
    for link in links.iter().flatten() {
        if !view.intersects(link.a.min(link.b), link.a.max(link.b)) {
            continue;
        }
        let ink = Color::new(
            0.91,
            0.66,
            1.,
            (0.48 + 0.42 * link.strength) * link.clearance.sqrt(),
        );
        let unit = (1. / view.scale.max(0.001)).min(20.);
        for i in 0..8 {
            let from = link.a.lerp(link.b, f32::from(i as u8) / 8.);
            let to = link.a.lerp(link.b, (f32::from(i as u8) + 0.56) / 8.);
            draw_line(from.x, from.y, to.x, to.y, unit * 1.4, ink);
        }
        let center = link.a.lerp(link.b, 0.5);
        draw_poly_lines(center.x, center.y, 4, unit * 5., 0., unit, ink);
    }
}

pub fn draw_legend(floor: &TurnFloor, xy: Vec2, logical_width: f32) {
    let width = (logical_width - xy.x * 2.).clamp(0., 278.);
    if width < 230. {
        return;
    }
    draw_rectangle(
        xy.x,
        xy.y - 18.,
        width,
        67.,
        Color::new(0.04, 0.027, 0.066, 0.90),
    );
    draw_text(
        format!("SOUND SCOPE   {}/{ZONES} RESERVED", floor.occupancy()),
        xy.x + 9.,
        xy.y + 1.,
        16.,
        INK,
    );
    draw_text(
        "Rings show turn reservations, not hearing range",
        xy.x + 9.,
        xy.y + 19.,
        12.,
        Color::new(0.76, 0.87, 0.99, 1.),
    );
    draw_text(
        "Violet links show a reciprocal approach",
        xy.x + 9.,
        xy.y + 34.,
        12.,
        Color::new(0.91, 0.71, 1., 1.),
    );
}

pub fn capture(floor: &TurnFloor, crawlers: &[Crawler], out: &std::path::Path) {
    let (w, h) = (screen_width(), screen_height());
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let view_camera = Camera2D {
        target: vec2(18., 0.),
        zoom: vec2(0.00103, 0.00103 * w / h.max(1.)),
        ..Default::default()
    };
    clear_background(Color::new(0.014, 0.013, 0.027, 1.));
    set_camera(&view_camera);
    draw_world(floor, View::camera(&view_camera, w, h));
    for crawler in crawlers {
        render::draw_crawler(crawler, &web, &settings, false);
    }
    set_default_camera();
    draw_text("NOEMA  /  SOUND SCOPE", 26., 52., 34., INK);
    draw_text(
        "STAGED EIGHT-SPECIMEN ENCOUNTER  /  LIVE TURN BUDGET",
        28.,
        79.,
        16.,
        Color::new(0.52, 0.95, 0.98, 1.),
    );
    draw_legend(floor, vec2(26., h - 72.), w);
    get_screen_data().export_png(&out.join("symphony-sound-scope.png").to_string_lossy());
}

pub fn capture_accord(
    crawlers: &[Crawler],
    links: &[Option<crate::creature::AccordLink>],
    out: &std::path::Path,
) {
    let (w, h) = (screen_width(), screen_height());
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let camera = Camera2D {
        target: vec2(7., 32.),
        zoom: vec2(0.00235, 0.00235 * w / h.max(1.)),
        ..Default::default()
    };
    clear_background(Color::new(0.014, 0.013, 0.027, 1.));
    set_camera(&camera);
    draw_accord(links, View::camera(&camera, w, h));
    for crawler in crawlers {
        render::draw_crawler(crawler, &web, &settings, false);
    }
    set_default_camera();
    draw_text("NOEMA  /  ACCORD", 26., 52., 34., INK);
    draw_text(
        "STAGED MUTUAL RECOGNITION   /   VIOLET: ACTIVE APPROACH",
        28.,
        79.,
        16.,
        Color::new(0.83, 0.73, 0.98, 1.),
    );
    draw_text(
        "A nearby moth with identical DNA has no link: it has not exchanged calls with the ant.",
        28.,
        h - 34.,
        16.,
        INK,
    );
    get_screen_data().export_png(&out.join("symphony-accord.png").to_string_lossy());
}
