//! Readable native Android surfaces. The world continues behind the specimen view.
use crate::{audio::SoundEngine, creature::Crawler, persistence::AppSettings};
use macroquad::prelude::*;

const INK: Color = Color::new(0.94, 0.96, 1., 1.);
const QUIET: Color = Color::new(0.67, 0.77, 0.87, 1.);
const EDGE: Color = Color::new(0.48, 0.86, 0.79, 1.);

fn text_fit(text: &str, x: f32, y: f32, width: f32, size: u16, color: Color) {
    let natural = measure_text(text, None, size, 1.).width;
    let scale = (width / natural.max(1.)).min(1.);
    draw_text(text, x, y, size as f32 * scale, color);
}

fn surface(view: Vec2) -> Rect {
    let w = (view.x - 20.).clamp(1., 800.);
    let r = Rect::new((view.x - w) * 0.5, 10., w, (view.y - 80.).max(1.));
    draw_rectangle(
        0.,
        0.,
        view.x,
        view.y,
        Color::new(0.025, 0.038, 0.065, 0.55),
    );
    draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(11, 18, 31, 247));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, Color::new(0.32, 0.52, 0.57, 0.82));
    r
}

pub(crate) fn inspect(crawler: &Crawler, view: Vec2, time: f32, zoom: f32, pan: Vec2) {
    let r = surface(view);
    let x = r.x + 13.;
    let w = r.w - 26.;
    let short = r.h < 320.;
    let head = if short { 49. } else { 73. };
    text_fit(
        &format!("LIVE SPECIMEN  /  PINCH TO ZOOM  {zoom:.1}×"),
        x,
        r.y + 19.,
        w,
        14,
        EDGE,
    );
    text_fit(
        crawler.display_name(),
        x,
        r.y + 42.,
        w,
        if short { 20 } else { 28 },
        INK,
    );
    if !short {
        let form =
            noema_core::microfauna::Form::identify(&crawler.genome).map_or("Hybrid", |f| f.label());
        text_fit(
            &format!("{form}  /  DNA {}", crawler.hex_seed()),
            x,
            r.y + 62.,
            w,
            17,
            QUIET,
        );
    }
    crate::inspection_closeup::draw(
        crawler,
        Rect::new(
            r.x + 7.,
            r.y + head,
            (r.w - 14.).max(1.),
            (r.h - head - 10.).max(1.),
        ),
        time,
        zoom,
        pan,
    );
}

pub(crate) fn settings(audio: &SoundEngine, settings: &AppSettings, view: Vec2) {
    let r = surface(view);
    let x = r.x + 15.;
    let w = r.w - 30.;
    text_fit("SOUND & DISPLAY", x, r.y + 33., w, 25, INK);
    let volume = audio.master_volume.clamp(0., 1.);
    let state = if audio.muted {
        "Muted"
    } else {
        "Creature & environment mix"
    };
    text_fit(state, x, r.y + 59., w, 18, QUIET);
    draw_rectangle(
        x,
        r.y + 73.,
        w.max(1.),
        8.,
        Color::new(0.22, 0.27, 0.35, 1.),
    );
    draw_rectangle(x, r.y + 73., (w * volume).max(0.), 8., EDGE);
    let status = if audio.output_available() {
        "Audio output ready"
    } else {
        "Audio output not ready"
    };
    text_fit(
        &format!("{:.0}%  /  {status}", volume * 100.),
        x,
        r.y + 108.,
        w,
        19,
        INK,
    );
    if r.h >= 190. {
        text_fit(
            &format!("Visual quality: {}", settings.quality.label()),
            x,
            r.y + 138.,
            w,
            18,
            QUIET,
        );
        text_fit(
            "Use the phone buttons for media volume.",
            x,
            r.y + 169.,
            w,
            16,
            QUIET,
        );
    }
}
