//! Readable native Android surfaces. The world continues behind the specimen view.
use crate::{
    audio::SoundEngine,
    biosphere::{
        engine_field::{BiomeKind, FieldSample, SIDE},
        life::{LivingLineages, TacticMode},
    },
    creature::Crawler,
    persistence::AppSettings,
};
use macroquad::prelude::*;
use noema_core::aetherium::RADIUS;
use std::io::Write as _;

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

/// Short, already interpreted labels from the live simulation. A meal may be
/// supplied only after the resident actually got food, not when it planned to.
pub(crate) struct DietReadout<'a> {
    pub(crate) preference: &'a str,
    pub(crate) last_food: Option<&'a str>,
    pub(crate) action: Option<&'a str>,
}

impl<'a> DietReadout<'a> {
    fn observation(&self, tactic: Option<&'a str>) -> Option<(&'static str, &'a str)> {
        self.last_food
            .map(|meal| ("Last ate", meal))
            .or_else(|| self.action.or(tactic).map(|action| ("Now", action)))
    }
}

pub(crate) struct InspectEcology<'a> {
    pub(crate) runtime: Option<&'a crate::biosphere::runtime::Runtime>,
    pub(crate) diet: Option<DietReadout<'a>>,
}

struct InspectorRows {
    diet: Option<f32>,
    observed: Option<f32>,
    optic: Option<f32>,
    body_top: f32,
}

impl InspectorRows {
    fn new(height: f32, show_diet: bool, show_observation: bool, show_optic: bool) -> Self {
        let short = height < 285.;
        let (mut baseline, mut body_top) = if short { (80., 64.) } else { (121., 119.) };
        // Reserve the live Nerves line before spending space on diet details.
        // A compact panel still keeps 72 logical px for the specimen itself.
        let maximum = height - 90.; // body (72), bottom (10), line-to-body (8)
        let optic = show_optic && baseline <= maximum;
        let diet_limit = maximum - if optic { 19. } else { 0. };
        let mut take = |requested, limit| {
            if requested && baseline <= limit {
                let top = baseline;
                baseline += 19.;
                body_top = top + 8.;
                Some(top)
            } else {
                None
            }
        };
        let diet = take(show_diet, diet_limit);
        let observed = take(show_observation, diet_limit);
        let optic = take(optic, maximum);
        Self {
            diet,
            observed,
            optic,
            body_top,
        }
    }
}

pub(crate) fn inspect(
    crawler: &Crawler,
    view: Vec2,
    time: f32,
    session: &crate::inspection_closeup::Session,
    layer: crate::inspection_closeup::Layer,
    ecology: InspectEcology<'_>,
) {
    let InspectEcology {
        runtime: biosphere,
        diet,
    } = ecology;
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
    let optic = if layer == crate::inspection_closeup::Layer::Nerves && r.h >= 175. {
        biosphere.and_then(|bio| bio.tactic(crawler.genome.seed))
    } else {
        None
    };
    let tactic = biosphere.and_then(|bio| bio.instinct_label(crawler.genome.seed));
    let observed = diet.as_ref().and_then(|diet| diet.observation(tactic));
    // Layer switches and changing meal/history signals must not resize the
    // microscope canvas. Reserve stable rows for a managed resident.
    let managed = biosphere.is_some();
    let rows = InspectorRows::new(r.h, managed, managed, managed);
    text_fit(
        &format!("{}  /  PINCH  {:.1}×", layer.label(), session.zoom()),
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
            let reserve = format!("{stage} · {:.0}% reserve", energy * 100.);
            let summary = if diet.is_some() {
                reserve
            } else if let Some(tactic) = tactic {
                format!("{role} · {tactic} · {reserve}")
            } else {
                format!("{role} · {reserve}")
            };
            text_fit(&summary, x, r.y + 81., w, 16, INK);
            let (parents, children) = biosphere
                .expect("the same active Biosphere")
                .descendants(crawler.genome.seed);
            let fit = biosphere
                .and_then(|bio| bio.local_fit(crawler.genome.seed))
                .unwrap_or(0.);
            let line = format!("Gen {} · Fit {:+.0}", crawler.genome.generation, fit * 100.);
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
            text_fit(&format!("{line} · {family}"), x, r.y + 101., w, 15, QUIET);
        }
    }
    if let Some((diet, y)) = diet.as_ref().zip(rows.diet) {
        text_fit(
            &format!("Diet · {}", diet.preference),
            x,
            r.y + y,
            w,
            15,
            INK,
        );
    }
    if let Some(((label, value), y)) = observed.zip(rows.observed) {
        text_fit(&format!("{label} · {value}"), x, r.y + y, w, 15, QUIET);
    }
    if let Some((tactic, y)) = optic.zip(rows.optic) {
        // These are live outputs used by the survival decision, not a
        // visualization of organ brightness or a diagnosis of a creature.
        let readout = tactic.readout;
        let percent = |value: f32| (value.clamp(0., 1.) * 100.).round() as u32;
        text_fit(
            &format!(
                "Instinct · alert {}% / hunt {}% / cover {}%",
                percent(readout.vigilance),
                percent(readout.drive),
                percent(readout.cover_bias),
            ),
            x,
            r.y + y,
            w,
            15,
            EDGE,
        );
    }
    crate::inspection_closeup::draw_layered(
        crawler,
        Rect::new(
            r.x + 7.,
            r.y + rows.body_top,
            (r.w - 14.).max(1.),
            (r.h - rows.body_top - 10.).max(1.),
        ),
        time,
        session,
        layer,
    );
}

#[cfg(test)]
mod diet_inspector_tests {
    use super::*;

    #[test]
    fn behavior_does_not_count_as_a_completed_meal() {
        let mut diet = DietReadout {
            preference: "Plants first · scavenges",
            last_food: None,
            action: None,
        };
        assert_eq!(diet.observation(None), None);
        assert_eq!(diet.observation(Some("Evading")), Some(("Now", "Evading")));
        diet.action = Some("Seeking forage");
        assert_eq!(
            diet.observation(Some("Surveying")),
            Some(("Now", "Seeking forage"))
        );
        diet.last_food = Some("Reed shoots");
        assert_eq!(
            diet.observation(Some("Surveying")),
            Some(("Last ate", "Reed shoots"))
        );
    }

    #[test]
    fn cover_inner_and_compact_landscape_keep_a_readable_specimen() {
        // A 220px landscape panel still shows all three evidence rows.
        for height in [220., 315., 410., 660.] {
            let rows = InspectorRows::new(height, true, true, true);
            let (a, b, c) = (
                rows.diet.unwrap(),
                rows.observed.unwrap(),
                rows.optic.unwrap(),
            );
            assert!(a + 15. <= b && b + 15. <= c && rows.body_top > c);
            assert!(height - rows.body_top - 10. >= 72.);
        }
        // In the tightest Nerves view, live instinct outranks extra detail.
        let tiny = InspectorRows::new(175., true, true, true);
        assert!(tiny.diet.is_none() && tiny.observed.is_none() && tiny.optic.is_some());
        let tight = InspectorRows::new(175., true, true, false);
        assert!(tight.diet.is_some() && tight.observed.is_none() && tight.optic.is_none());
    }
}

pub(crate) fn habitat(
    state: &crate::biosphere::runtime::Runtime,
    view: Vec2,
    scene: Vec2,
    paused: bool,
    speed: f32,
    biome: BiomeKind,
    recent_call: Option<&str>,
) {
    let sample = state.climate(scene);
    let phase = state.phase_label(scene);
    let mode = if paused {
        "Paused"
    } else if speed > 1. {
        "Ecology 4×"
    } else {
        "Ecology 1×"
    };
    let local = if biome == BiomeKind::OpenWater {
        format!("{phase} · open water · {mode}")
    } else {
        format!(
            "{phase} · forage {:.0}% · {mode}",
            100. * (f32::from(sample.producer)
                / f32::from(state.engine_sample(scene).producer_capacity().max(1)))
            .min(1.),
        )
    };
    let w = (view.x - 24.).clamp(1., 405.);
    let y = 10.;
    draw_rectangle(12., y, w, 70., Color::from_rgba(12, 19, 32, 235));
    draw_rectangle_lines(12., y, w, 70., 1., Color::from_rgba(124, 204, 194, 170));
    text_fit(
        &format!("{} · {} alive world-wide", biome.name(), state.population()),
        21.,
        y + 23.,
        w - 18.,
        16,
        EDGE,
    );
    text_fit(&local, 21., y + 42., w - 18., 14, QUIET);
    text_fit(
        recent_call.unwrap_or("World Journal · map and lineages"),
        21.,
        y + 60.,
        w - 18.,
        13,
        QUIET,
    );
}

#[derive(Clone, Copy)]
struct BehaviorMarker {
    anchor: Vec2,
    id: u64,
    label: &'static str,
    accent: Color,
    priority: u8,
}

fn field_marker(id: u64, mode: TacticMode, anchor: Vec2, view: Vec2) -> Option<BehaviorMarker> {
    // Do not attach a label to an offscreen action or cover the controls.
    // Leave space above the actor and avoid the bottom touch palette.
    if !anchor.is_finite()
        || anchor.x < 26.
        || anchor.x > view.x - 26.
        || anchor.y < 168.
        || anchor.y > view.y - 66.
    {
        return None;
    }
    let (priority, label, accent) = match mode {
        TacticMode::Pursue => (3, "Chasing", Color::from_rgba(255, 176, 137, 255)),
        TacticMode::Flee => (3, "Evading", Color::from_rgba(151, 222, 254, 255)),
        TacticMode::Hiding => (2, "In cover", Color::from_rgba(151, 222, 254, 255)),
        TacticMode::Stalk => (1, "Stalking", Color::from_rgba(255, 176, 137, 255)),
        TacticMode::Scout | TacticMode::Recover => return None,
    };
    Some(BehaviorMarker {
        anchor,
        id,
        label,
        accent,
        priority,
    })
}

fn mark_nearest(
    markers: impl Iterator<Item = BehaviorMarker>,
    view: Vec2,
) -> Option<BehaviorMarker> {
    let nearest = view * 0.5;
    markers.max_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| {
                b.anchor
                    .distance_squared(nearest)
                    .total_cmp(&a.anchor.distance_squared(nearest))
            })
            .then_with(|| b.id.cmp(&a.id))
    })
}

/// One quiet label for the most interesting visible action. Selection depends
/// on the live tactic, not perceived behavior or an unrelated journal line.
pub(crate) fn field_behavior(
    state: &crate::biosphere::runtime::Runtime,
    crawlers: &[Crawler],
    view: Vec2,
    camera: &Camera2D,
    ui_scale: f32,
) {
    if view.x < 165. || view.y < 250. || !ui_scale.is_finite() || ui_scale <= 0. {
        return;
    }
    let markers = crawlers.iter().filter_map(|c| {
        let id = c.genome.seed;
        let tactic = state.tactic(id)?;
        let point = camera.world_to_screen(c.head_pos()) / ui_scale;
        field_marker(id, tactic.mode, point, view)
    });
    if let Some(marker) = mark_nearest(markers, view) {
        let font = 16;
        let width = measure_text(marker.label, None, font, 1.).width + 18.;
        let x = (marker.anchor.x - width * 0.5).clamp(7., view.x - width - 7.);
        let y = marker.anchor.y - 39.;
        draw_rectangle(x, y, width, 24., Color::from_rgba(12, 19, 32, 244));
        draw_rectangle_lines(x, y, width, 24., 1., marker.accent);
        draw_line(
            marker.anchor.x,
            y + 24.,
            marker.anchor.x,
            marker.anchor.y - 5.,
            1.,
            marker.accent,
        );
        draw_circle(marker.anchor.x, marker.anchor.y - 5., 2., marker.accent);
        draw_text(marker.label, x + 9., y + 17., font as f32, INK);
    }
}

#[cfg(test)]
mod field_marker_tests {
    use super::*;

    #[test]
    fn no_marker_for_calm_modes_or_behind_controls() {
        let view = vec2(390., 780.);
        let center = view * 0.5;
        assert!(field_marker(1, TacticMode::Scout, center, view).is_none());
        assert!(field_marker(1, TacticMode::Recover, center, view).is_none());
        assert!(field_marker(1, TacticMode::Pursue, vec2(3., 400.), view).is_none());
        assert!(field_marker(1, TacticMode::Flee, vec2(160., 110.), view).is_none());
        assert!(field_marker(1, TacticMode::Stalk, vec2(160., 720.), view).is_none());
        assert!(field_marker(1, TacticMode::Stalk, vec2(f32::NAN, 350.), view).is_none());
    }

    #[test]
    fn field_shows_one_nearby_tactic_and_breaks_ties_stably() {
        let view = vec2(720., 740.);
        let center = view * 0.5;
        let stalking = field_marker(5, TacticMode::Stalk, center, view).unwrap();
        let chaser = field_marker(4, TacticMode::Pursue, center + Vec2::X * 10., view).unwrap();
        let runner = field_marker(3, TacticMode::Flee, center - Vec2::X * 10., view).unwrap();
        let far = field_marker(2, TacticMode::Flee, center + Vec2::X * 40., view).unwrap();
        let selected = mark_nearest([stalking, chaser, runner, far].into_iter(), view).unwrap();
        assert_eq!(selected.id, 3);
        assert_eq!(selected.label, "Evading");
    }
}

const BIOMES: [BiomeKind; 11] = [
    BiomeKind::OpenWater,
    BiomeKind::Reedbank,
    BiomeKind::PearlFen,
    BiomeKind::LanternCanopy,
    BiomeKind::Sporewood,
    BiomeKind::GlassMeadow,
    BiomeKind::PrismBarrens,
    BiomeKind::BasaltWastes,
    BiomeKind::EmberSteppe,
    BiomeKind::FrostScree,
    BiomeKind::TwilightHeath,
];
const JOURNAL_CARDS: usize = BIOMES.len() + 1;

fn biome_index(biome: BiomeKind) -> usize {
    // Keep this array order explicit rather than treating enum values as a
    // persisted index.
    BIOMES.iter().position(|&kind| kind == biome).unwrap_or(0)
}

/// Renderer-independent observation snapshot: built once from the world's
/// real immutable EngineField grid, never from creature positions.
pub(crate) struct BiomeAtlas {
    cells: [[u8; SIDE]; SIDE],
    colors: [[u8; 3]; BIOMES.len()],
    representative: [Option<Vec2>; BIOMES.len()],
}

impl BiomeAtlas {
    pub(crate) fn new(sample: impl Fn(Vec2) -> FieldSample) -> Self {
        let mut cells = [[0; SIDE]; SIDE];
        let mut colors = [[0; 3]; BIOMES.len()];
        for (y, row) in cells.iter_mut().enumerate() {
            for (x, cell) in row.iter_mut().enumerate() {
                let site = sample(Self::center(x, y));
                let idx = biome_index(site.biome);
                *cell = idx as u8;
                colors[idx] = site.palette;
            }
        }
        let mut best = [None::<(u8, usize, usize)>; BIOMES.len()];
        for (y, row) in cells.iter().enumerate() {
            for (x, &cell) in row.iter().enumerate() {
                // An interior cell makes a better landing point than a one
                // tile boundary. Stable ties prefer the middle of the world.
                let support = [
                    (x.checked_sub(1), Some(y)),
                    (Some(x + 1), Some(y)),
                    (Some(x), y.checked_sub(1)),
                    (Some(x), Some(y + 1)),
                ]
                .iter()
                .filter(|&&(nx, ny)| {
                    nx.zip(ny)
                        .and_then(|(nx, ny)| cells.get(ny)?.get(nx))
                        .is_some_and(|&kind| kind == cell)
                })
                .count() as u8;
                let distance = x.abs_diff(SIDE / 2).pow(2) + y.abs_diff(SIDE / 2).pow(2);
                let entry = &mut best[cell as usize];
                if entry.is_none_or(|(count, ax, ay)| {
                    let old_distance = ax.abs_diff(SIDE / 2).pow(2) + ay.abs_diff(SIDE / 2).pow(2);
                    support > count || (support == count && distance < old_distance)
                }) {
                    *entry = Some((support, x, y));
                }
            }
        }
        Self {
            cells,
            colors,
            representative: best.map(|candidate| candidate.map(|(_, x, y)| Self::center(x, y))),
        }
    }

    fn center(x: usize, y: usize) -> Vec2 {
        let side = SIDE as f32;
        (vec2(x as f32 + 0.5, y as f32 + 0.5) / side * 2. - Vec2::ONE) * RADIUS
    }

    fn map_target(bounds: Rect, point: Vec2) -> Option<Vec2> {
        if !point.is_finite() || !bounds.contains(point) || bounds.w <= 0. || bounds.h <= 0. {
            return None;
        }
        let p = (point - bounds.point()) / bounds.size() * SIDE as f32;
        let x = (p.x as usize).min(SIDE - 1);
        let y = (p.y as usize).min(SIDE - 1);
        Some(Self::center(x, y))
    }

    fn project(bounds: Rect, at: Vec2) -> Option<Vec2> {
        if !at.is_finite() || at.abs().max_element() > RADIUS {
            return None;
        }
        Some(bounds.point() + (at / (2. * RADIUS) + Vec2::splat(0.5)) * bounds.size())
    }

    fn tint(&self, idx: usize) -> Color {
        let [r, g, b] = self.colors[idx];
        Color::from_rgba(r, g, b, 255)
    }

    fn draw(&self, bounds: Rect) {
        let unit = bounds.w / SIDE as f32;
        for (y, row) in self.cells.iter().enumerate() {
            // Adjacent cells of the same biome share one primitive.
            let mut start = 0;
            while start < row.len() {
                let idx = row[start];
                let end = row[start..]
                    .iter()
                    .position(|&other| other != idx)
                    .map_or(row.len(), |offset| start + offset);
                draw_rectangle(
                    bounds.x + start as f32 * unit,
                    bounds.y + y as f32 * unit,
                    (end - start) as f32 * unit,
                    unit,
                    self.tint(idx as usize),
                );
                start = end;
            }
        }
        draw_rectangle_lines(bounds.x, bounds.y, bounds.w, bounds.h, 1., EDGE);
    }
}

/// Paint and input share this model so panels stay usable on both Fold screens.
struct JournalLayout {
    panel: Rect,
    cards: [Rect; JOURNAL_CARDS],
    atlas: Option<Rect>,
    notes_start: f32,
    note_count: usize,
}

impl JournalLayout {
    fn new(panel: Rect) -> Self {
        let columns = if panel.w >= 480. { 4 } else { 3 };
        let rows = JOURNAL_CARDS.div_ceil(columns);
        let gap = 5.;
        let inner = (panel.w - 24.).max(1.);
        let card_w = ((inner - gap * (columns - 1) as f32) / columns as f32).max(1.);
        let top = if panel.h >= 225. { 51. } else { 32. };
        let floor = if panel.h >= 250. {
            49.
        } else if panel.h >= 225. {
            32.
        } else {
            14.
        };
        let card_h =
            ((panel.h - top - floor - gap * (rows - 1) as f32) / rows as f32).clamp(1., 46.);
        let cards = std::array::from_fn(|i| {
            Rect::new(
                panel.x + 12. + (i % columns) as f32 * (card_w + gap),
                panel.y + top + (i / columns) as f32 * (card_h + gap),
                card_w,
                card_h,
            )
        });
        const MAP_MIN: f32 = 76.;
        const MAP_TOP: f32 = 23.;
        const NOTES_TOP: f32 = 18.;
        const NOTE_LINE: f32 = 23.;
        const BOTTOM_PAD: f32 = 7.;
        let cards_bottom = cards[JOURNAL_CARDS - 1].bottom();
        let room = panel.bottom() - cards_bottom - MAP_TOP - BOTTOM_PAD;
        // Preserve a recent note when it fits without shrinking the map
        // below its usable cover-screen touch size. Never shrink the cards.
        let with_notes = (room - NOTES_TOP - NOTE_LINE).max(MAP_MIN);
        let map_side = room.min(with_notes).min(160.).min(inner * 0.58);
        let atlas = (map_side >= MAP_MIN)
            .then(|| Rect::new(panel.x + 12., cards_bottom + MAP_TOP, map_side, map_side));
        let notes_start = atlas.map_or(cards_bottom, |map| map.bottom()) + NOTES_TOP;
        let note_count = ((panel.bottom() - notes_start - BOTTOM_PAD) / NOTE_LINE)
            .floor()
            .max(0.) as usize;
        Self {
            panel,
            cards,
            atlas,
            notes_start,
            note_count,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct HabitatCard {
    count: usize,
    target: Option<Vec2>,
}

fn survey(
    residents: impl Iterator<Item = Vec2>,
    classify: impl Fn(Vec2) -> BiomeKind,
) -> [HabitatCard; BIOMES.len()] {
    let mut census = [HabitatCard::default(); BIOMES.len()];
    for at in residents.filter(|at| at.is_finite()) {
        // Don't depend on enum discriminants for the visible control order.
        let biome = classify(at);
        if let Some(index) = BIOMES.iter().position(|&choice| choice == biome) {
            let entry = &mut census[index];
            entry.count += 1;
            entry.target.get_or_insert(at);
        }
    }
    census
}

/// Visit a live resident first; otherwise use a surveyed real biome cell.
/// Empty biomes can be explored without pretending they have residents.
pub(crate) fn journal_target(
    state: &crate::biosphere::runtime::Runtime,
    view: Vec2,
    point: Vec2,
    atlas: &BiomeAtlas,
    classify: impl Fn(Vec2) -> BiomeKind,
) -> Option<Vec2> {
    let layout = JournalLayout::new(surface_bounds(view));
    if let Some(index) = layout.cards.iter().position(|card| card.contains(point)) {
        return if index == BIOMES.len() {
            state.activity_focus().filter(|at| at.is_finite())
        } else {
            survey(state.resident_positions(), classify)[index]
                .target
                .or(atlas.representative[index])
        };
    }
    layout
        .atlas
        .and_then(|map| BiomeAtlas::map_target(map, point))
}

/// Format in a small stack buffer; this is a live panel, not an event log.
fn lineage_label(lineages: &LivingLineages, buffer: &mut [u8; 96]) -> usize {
    let mut remaining = &mut buffer[..];
    let _ = write!(
        remaining,
        "Alive · {} founders · {} descendants",
        lineages.founders, lineages.descendants,
    );
    if let Some(generation) = lineages.highest_descendant_generation {
        let _ = write!(remaining, " · Max gen {generation}");
    }
    96 - remaining.len()
}

pub(crate) fn journal(
    state: &crate::biosphere::runtime::Runtime,
    view: Vec2,
    atlas: &BiomeAtlas,
    classify: impl Fn(Vec2) -> BiomeKind,
) -> bool {
    let layout = JournalLayout::new(surface(view));
    let r = layout.panel;
    let x = r.x + 12.;
    let w = (r.w - 24.).max(1.);
    text_fit("WORLD JOURNAL", x, r.y + 24., w, 23, EDGE);
    if r.h >= 225. {
        let mut buffer = [0; 96];
        let len = lineage_label(&state.living_lineages(), &mut buffer);
        if let Ok(label) = std::str::from_utf8(&buffer[..len]) {
            text_fit(label, x, r.y + 43., w, 15, QUIET);
        }
    }
    let census = survey(state.resident_positions(), classify);
    let action = state.activity_focus().is_some_and(|at| at.is_finite());
    for (i, card) in layout.cards.into_iter().enumerate() {
        let (title, enabled) = match BIOMES.get(i) {
            Some(region) => (region.name(), atlas.representative[i].is_some()),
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
        if i < BIOMES.len() && enabled {
            draw_rectangle(card.x + 2., card.y + 2., 2., card.h - 4., atlas.tint(i));
        }
        if card.h >= 22. {
            let size = (card.h * 0.39).min(16.) as u16;
            let width = (card.w - 12.).max(1.);
            text_fit(title, card.x + 6., card.y + card.h * 0.40, width, size, INK);
            if let Some(entry) = census.get(i) {
                let subtitle = if !enabled {
                    "Absent on this map".to_owned()
                } else if entry.count == 0 {
                    "0 alive · Explore".to_owned()
                } else {
                    format!("{} alive", entry.count)
                };
                text_fit(
                    &subtitle,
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
    if let Some(map) = layout.atlas {
        atlas.draw(map);
        for p in state
            .resident_positions()
            .filter_map(|at| BiomeAtlas::project(map, at))
        {
            draw_circle(p.x, p.y, 2.5, Color::from_rgba(13, 16, 29, 236));
            draw_circle(p.x, p.y, 1.45, INK);
        }
        text_fit("BIOME ATLAS", map.x, map.y - 5., map.w, 14, EDGE);
        let side = map.right() + 12.;
        let available = (r.right() - side - 12.).max(1.);
        let captions: &[&str] = if map.h < 96. || available < 130. {
            &["Tap map to travel.", "Dots: living residents."]
        } else {
            &[
                "Tap the map to travel.",
                "Colors match biome cards.",
                "Dots are living residents.",
                "Explore even empty habitats.",
            ]
        };
        for (index, line) in captions.iter().copied().enumerate() {
            text_fit(
                line,
                side,
                map.y + 19. + index as f32 * 22.,
                available,
                15,
                QUIET,
            );
        }
    }
    if layout.note_count == 0 {
        return layout.atlas.is_some();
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
    layout.atlas.is_some()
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
    fn journal_labels_only_surviving_generations() {
        let mut buffer = [0; 96];
        let mut readout = LivingLineages {
            founders: 0,
            descendants: 3,
            highest_descendant_generation: Some(2),
        };
        let n = lineage_label(&readout, &mut buffer);
        assert_eq!(
            std::str::from_utf8(&buffer[..n]).unwrap(),
            "Alive · 0 founders · 3 descendants · Max gen 2"
        );
        readout.descendants = 0;
        readout.highest_descendant_generation = None;
        let n = lineage_label(&readout, &mut buffer);
        assert_eq!(
            std::str::from_utf8(&buffer[..n]).unwrap(),
            "Alive · 0 founders · 0 descendants"
        );
    }

    #[test]
    fn census_uses_engine_biome_and_can_only_visit_current_resident_positions() {
        let near = vec2(5., 3.);
        let other = vec2(-8., 3.);
        let invalid = vec2(f32::NAN, 0.);
        let census = survey([near, other, invalid].into_iter(), |point| {
            if point.x < 0. {
                BiomeKind::Sporewood
            } else {
                BiomeKind::GlassMeadow
            }
        });
        let idx = |biome| BIOMES.iter().position(|&value| value == biome).unwrap();
        assert_eq!(census.iter().map(|row| row.count).sum::<usize>(), 2);
        assert_eq!(census[idx(BiomeKind::GlassMeadow)].target, Some(near));
        assert_eq!(census[idx(BiomeKind::Sporewood)].target, Some(other));
        assert_eq!(census[idx(BiomeKind::OpenWater)].target, None);
    }

    #[test]
    fn compact_cover_fits_an_atlas_without_shrinking_cards() {
        for (view, should_show_notes) in [
            // 320px hosted/android-cover shape after system bars and UI scaling.
            (vec2(320., 592.) / 1.2, true),
            (vec2(320., 580.) / 1.3, false),
            (vec2(390., 844.) / 1.2, true),
        ] {
            let layout = JournalLayout::new(surface_bounds(view));
            let map = layout.atlas.expect("safe portrait atlas space");
            assert!(map.w >= 76. && map.w <= 160.);
            assert!(map.bottom() <= layout.panel.bottom() - 7.);
            assert!(layout.cards.iter().all(|r| r.h == 46. && !r.overlaps(&map)));
            assert!(layout.notes_start >= map.bottom() + 18.);
            assert_eq!(layout.note_count > 0, should_show_notes);
            // The same draw rectangle selects the matching edge cells.
            for cell in [(0, 0), (SIDE - 1, 0), (0, SIDE - 1), (SIDE - 1, SIDE - 1)] {
                let point = BiomeAtlas::center(cell.0, cell.1);
                let tap = BiomeAtlas::project(map, point).unwrap();
                assert_eq!(BiomeAtlas::map_target(map, tap), Some(point));
            }
        }
        for view in [vec2(680., 310.), vec2(320., 468.) / 1.2] {
            let layout = JournalLayout::new(surface_bounds(view));
            assert!(layout.atlas.is_none(), "short viewport remains census-only");
        }
    }

    #[test]
    fn atlas_targets_authoritative_cells_with_no_residents_required() {
        use crate::biosphere::engine_field::EngineField;
        let field = EngineField::build(41);
        let sample = |p: Vec2| {
            let n = p / (2. * RADIUS) + Vec2::splat(0.5);
            field.sample(n.x, n.y)
        };
        let atlas = BiomeAtlas::new(sample);
        for (i, biome) in BIOMES.into_iter().enumerate() {
            let town = atlas.representative[i].expect("seed 41 contains all biomes");
            assert_eq!(sample(town).biome, biome);
        }
        let view = vec2(740., 740.);
        let layout = JournalLayout::new(surface_bounds(view));
        let map = layout.atlas.expect("ample Fold display space");
        let picked = BiomeAtlas::map_target(map, map.point() + map.size() * 0.25).unwrap();
        assert_eq!(picked, BiomeAtlas::center(SIDE / 4, SIDE / 4));
        let projected = BiomeAtlas::project(map, picked).unwrap();
        assert_eq!(BiomeAtlas::map_target(map, projected), Some(picked));
        assert!(BiomeAtlas::map_target(map, map.point() - Vec2::Y).is_none());
        assert!(layout.cards.iter().all(|card| !card.overlaps(&map)));
        let short = JournalLayout::new(surface_bounds(vec2(680., 310.)));
        assert!(short.atlas.is_none());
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
