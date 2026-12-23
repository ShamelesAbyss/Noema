//! Readable native Android surfaces. The world continues behind the specimen view.
use crate::{audio::SoundEngine, creature::Crawler, persistence::AppSettings};
use macroquad::prelude::*;
use noema_core::aetherium::{Region, World};

const INK: Color = Color::new(0.94, 0.96, 1., 1.);
const QUIET: Color = Color::new(0.67, 0.77, 0.87, 1.);
const EDGE: Color = Color::new(0.48, 0.86, 0.79, 1.);

fn text_fit(text: &str, x: f32, y: f32, width: f32, size: u16, color: Color) {
    let natural = measure_text(text, None, size, 1.).width;
    let scale = (width / natural.max(1.)).min(1.);
    draw_text(text, x, y, size as f32 * scale, color);
}

fn surface_bounds(view: Vec2) -> Rect {
    let w = (view.x - 20.).clamp(1., 800.);
    Rect::new((view.x - w) * 0.5, 10., w, (view.y - 80.).max(1.))
}

fn surface(view: Vec2) -> Rect {
    let r = surface_bounds(view);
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
                &format!(
                    "{role} · {stage} · {} · {:.0}% reserve",
                    biosphere
                        .and_then(|bio| bio.instinct_label(crawler.genome.seed))
                        .unwrap_or("Foraging"),
                    energy * 100.,
                ),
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

/// Paint and input share this model so panels stay usable on both Fold screens.
struct JournalLayout {
    panel: Rect,
    cards: [Rect; 6],
    notes_start: f32,
    note_count: usize,
}

impl JournalLayout {
    fn new(panel: Rect) -> Self {
        // Six equal cards: five habitat surveys and the latest activity.
        // Three columns fit landscape; narrower portrait uses two.
        let columns = if panel.w >= 485. || panel.h < 245. {
            3
        } else {
            2
        };
        let rows = 6 / columns;
        let gap = 6.;
        let inner = (panel.w - 24.).max(1.);
        let card_w = ((inner - gap * (columns - 1) as f32) / columns as f32).max(1.);
        let top = if panel.h >= 220. { 52. } else { 34. };
        let card_h = ((panel.h - top - 27. - gap * (rows - 1) as f32) / rows as f32).clamp(1., 46.);
        let cards = std::array::from_fn(|i| {
            Rect::new(
                panel.x + 12. + (i % columns) as f32 * (card_w + gap),
                panel.y + top + (i / columns) as f32 * (card_h + gap),
                card_w,
                card_h,
            )
        });
        let notes_start = cards[5].bottom() + 18.;
        let note_count = ((panel.bottom() - notes_start - 7.) / 23.).floor().max(0.) as usize;
        Self {
            panel,
            cards,
            notes_start,
            note_count,
        }
    }
}

#[derive(Clone, Copy)]
struct HabitatCard {
    count: usize,
    target: Option<Vec2>,
    distance: f32,
}

fn survey(world: World, residents: impl Iterator<Item = Vec2>) -> [HabitatCard; 5] {
    let mut census = [HabitatCard {
        count: 0,
        target: None,
        distance: f32::INFINITY,
    }; 5];
    for at in residents {
        if !at.is_finite() {
            continue;
        }
        let core = noema_core::Vec2::new(at.x, at.y);
        let region = if world.water_ratio(core) <= 1.34 {
            Region::River
        } else {
            world.region(core)
        };
        let index = match region {
            Region::Forest => 0,
            Region::River => 1,
            Region::Grove => 2,
            Region::Expanse => 3,
            Region::Cathedral => 4,
        };
        let anchor = world.landmark(region);
        let distance = at.distance_squared(vec2(anchor.x, anchor.y));
        let entry = &mut census[index];
        entry.count += 1;
        if distance < entry.distance {
            entry.distance = distance;
            entry.target = Some(at);
        }
    }
    census
}

/// A blank region or absent activity cannot move the camera. Activity jumps
/// are to recorded coordinates, not to an assumed current location.
pub(crate) fn journal_target(
    state: &crate::biosphere::runtime::Runtime,
    view: Vec2,
    world: World,
    point: Vec2,
) -> Option<Vec2> {
    let layout = JournalLayout::new(surface_bounds(view));
    let index = layout.cards.iter().position(|card| card.contains(point))?;
    if index == 5 {
        state.activity_focus().filter(|at| at.is_finite())
    } else {
        survey(world, state.resident_positions())[index].target
    }
}

pub(crate) fn journal(state: &crate::biosphere::runtime::Runtime, view: Vec2, world: World) {
    let layout = JournalLayout::new(surface(view));
    let r = layout.panel;
    let x = r.x + 12.;
    let w = (r.w - 24.).max(1.);
    let subtitle = r.h >= 220.;
    text_fit("WORLD JOURNAL", x, r.y + 24., w, 23, EDGE);
    if subtitle {
        text_fit(
            "Habitat census · Tap a populated habitat to watch",
            x,
            r.y + 43.,
            w,
            15,
            QUIET,
        );
    }
    let census = survey(world, state.resident_positions());
    let action = state.activity_focus().is_some_and(|at| at.is_finite());
    for (i, card) in layout.cards.into_iter().enumerate() {
        let (title, enabled) = match Region::ALL.get(i) {
            Some(region) => (region.name(), census[i].target.is_some()),
            None => ("Latest activity", action),
        };
        let color = if enabled { EDGE } else { QUIET };
        let bg = if enabled {
            Color::from_rgba(23, 45, 55, 255)
        } else {
            Color::from_rgba(20, 27, 43, 255)
        };
        draw_rectangle(card.x, card.y, card.w, card.h, bg);
        draw_rectangle_lines(card.x, card.y, card.w, card.h, 1., color);
        if card.h >= 22. {
            let size = (card.h * 0.39).min(16.) as u16;
            let width = (card.w - 12.).max(1.);
            text_fit(title, card.x + 6., card.y + card.h * 0.40, width, size, INK);
            if let Some(entry) = census.get(i) {
                text_fit(
                    &format!("{} alive", entry.count),
                    card.x + 6.,
                    card.y + card.h * 0.84,
                    width,
                    size,
                    color,
                );
            } else {
                text_fit(
                    if action {
                        "Visit event site"
                    } else {
                        "None this visit"
                    },
                    card.x + 6.,
                    card.y + card.h * 0.84,
                    width,
                    size,
                    color,
                );
            }
        }
    }
    if layout.note_count == 0 {
        return;
    }
    text_fit("RECENT OBSERVATIONS", x, layout.notes_start, w, 14, EDGE);
    if state.notes().is_empty() {
        text_fit(
            "No major ecological events recorded yet.",
            x,
            layout.notes_start + 23.,
            w,
            17,
            QUIET,
        );
    }
    for (i, note) in state
        .notes()
        .iter()
        .rev()
        .take(layout.note_count)
        .enumerate()
    {
        text_fit(
            note,
            x,
            layout.notes_start + 23. * (i + 1) as f32,
            w,
            17,
            INK,
        );
    }
}

#[cfg(test)]
mod journal_tests {
    use super::*;

    #[test]
    fn fold_and_phone_journal_tiles_fit_the_panel_and_do_not_overlap() {
        for view in [
            vec2(320., 600.),
            vec2(680., 310.),
            vec2(740., 740.),
            vec2(1200., 840.),
        ] {
            let bounds = surface_bounds(view);
            let layout = JournalLayout::new(bounds);
            for (i, tile) in layout.cards.iter().enumerate() {
                assert!(tile.h >= 44., "short hit target {tile:?} at {view:?}");
                assert!(tile.x >= bounds.x && tile.y >= bounds.y);
                assert!(tile.x + tile.w <= bounds.x + bounds.w + 0.01);
                assert!(tile.bottom() <= bounds.bottom() + 0.01);
                assert_eq!(
                    layout.cards.iter().position(|r| r.contains(tile.center())),
                    Some(i)
                );
            }
        }
    }

    #[test]
    fn census_counts_only_observed_positions_and_selects_a_real_resident() {
        let world = World::living(41);
        let a = world.landmark(Region::Grove);
        let near = vec2(a.x, a.y);
        assert_eq!(world.region(a), Region::Grove);
        let b = world.landmark(Region::Forest);
        let other = vec2(b.x, b.y);
        assert_eq!(world.region(b), Region::Forest);
        let invalid = vec2(f32::NAN, 0.);
        let census = survey(world, [near, other, invalid].into_iter());
        assert_eq!(census.iter().map(|row| row.count).sum::<usize>(), 2);
        assert_eq!(census[2].target, Some(near));
        assert_eq!(census[0].target, Some(other));
        assert_eq!(census[1].target, None);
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
