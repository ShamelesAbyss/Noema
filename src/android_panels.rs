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

pub(crate) fn inspect(
    crawler: &Crawler,
    view: Vec2,
    time: f32,
    zoom: f32,
    pan: Vec2,
    layer: crate::inspection_closeup::Layer,
    biosphere: Option<&crate::biosphere::runtime::Runtime>,
) {
    let wide = view.x > 760. && view.x > view.y * 1.17;
    let r = if wide {
        let w = (view.x * 0.46).clamp(340., 640.);
        let r = Rect::new(view.x - w - 10., 10., w, (view.y - 80.).max(1.));
        draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(11, 18, 31, 247));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, EDGE);
        r
    } else {
        surface(view)
    };
    let x = r.x + 13.;
    let w = r.w - 26.;
    let short = r.h < 285.;
    let head = if short { 64. } else { 119. };
    text_fit(
        &format!("{}  /  PINCH  {zoom:.1}×", layer.label()),
        x,
        r.y + 19.,
        w,
        15,
        EDGE,
    );
    text_fit(
        crawler.display_name(),
        x,
        r.y + 42.,
        w,
        if short { 20 } else { 27 },
        INK,
    );
    text_fit(layer.description(), x, r.y + 61., w, 16, QUIET);
    if !short {
        if let Some((role, stage, energy)) =
            biosphere.and_then(|bio| bio.record_view(crawler.genome.seed))
        {
            let role = match role {
                crate::biosphere::life::Role::Grazer => "Grazer",
                crate::biosphere::life::Role::Predator => "Predator",
                crate::biosphere::life::Role::Scavenger => "Scavenger",
            };
            text_fit(
                &format!("{role} · {stage} · metabolic reserve {:.0}%", energy * 100.),
                x,
                r.y + 81.,
                w,
                16,
                INK,
            );
            let (parents, children) = biosphere
                .expect("the same active Biosphere")
                .descendants(crawler.genome.seed);
            let family = parents.map_or_else(
                || format!("Founder   /   {children} offspring"),
                |p| {
                    format!(
                        "Parents {:04X} + {:04X}   /   {children} offspring",
                        p[0] & 0xffff,
                        p[1] & 0xffff
                    )
                },
            );
            text_fit(&family, x, r.y + 101., w, 15, QUIET);
        }
    }
    crate::inspection_closeup::draw_layered(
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
        layer,
    );
}

pub(crate) fn habitat(
    state: &crate::biosphere::runtime::Runtime,
    view: Vec2,
    scene: Vec2,
    paused: bool,
    speed: f32,
) {
    let sample = state.climate(scene);
    let label = state.phase_label(scene);
    let ending = if paused {
        "Paused".to_string()
    } else {
        format!("Ecology {speed:.0}×")
    };
    let local = format!(
        "{label} · {:.0}% moisture · {} alive · {ending}",
        f32::from(sample.moisture) / 40.96,
        state.population()
    );
    let w = (view.x - 24.).min(405.);
    let y = if view.y < 360. { 77. } else { 83. };
    draw_rectangle(12., y, w, 29., Color::from_rgba(12, 19, 32, 235));
    text_fit(&local, 21., y + 19., w - 18., 16, EDGE);
}

pub(crate) fn journal(state: &crate::biosphere::runtime::Runtime, view: Vec2) {
    let r = surface(view);
    let x = r.x + 14.;
    let w = r.w - 28.;
    text_fit("WORLD JOURNAL", x, r.y + 34., w, 25, EDGE);
    let rows = ((r.h - 69.) / 26.).max(1.) as usize;
    if state.notes().is_empty() {
        text_fit(
            "No major ecological events recorded yet.",
            x,
            r.y + 69.,
            w,
            17,
            INK,
        );
    }
    for (i, note) in state.notes().iter().rev().take(rows).enumerate() {
        text_fit(note, x, r.y + 68. + i as f32 * 26., w, 17, INK);
    }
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
