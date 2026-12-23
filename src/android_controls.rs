//! Android command surface. Dispatches the same frame-local actions as physical keys.
use crate::android_gestures::{CameraGesture, Gestures};
use macroquad::prelude::*;
use macroquad::window::screen_dpi_scale;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    World,
    Wilds,
    Garden,
    BackOnly,
    Journal,
    Chart,
    Settings,
    Atlas,
    Gallery,
    Lineage,
    Inspector,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Toggle,
    Next,
    Previous,
    Hub,
    Paste,
    Key(KeyCode),
    Chord(KeyCode, KeyCode),
    Biosphere(BiosphereAction),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BiosphereAction {
    Pause,
    Speed,
    Journal,
    NextResident,
    PreviousResident,
    ExportObservation,
    Layer,
}

const fn biosphere(label: &'static str, action: BiosphereAction) -> Button {
    Button {
        label,
        action: Action::Biosphere(action),
    }
}

#[derive(Clone, Copy)]
struct Button {
    label: &'static str,
    action: Action,
}

const fn key(label: &'static str, code: KeyCode) -> Button {
    Button {
        label,
        action: Action::Key(code),
    }
}

const fn chord(label: &'static str, modifier: KeyCode, code: KeyCode) -> Button {
    Button {
        label,
        action: Action::Chord(modifier, code),
    }
}

#[derive(Clone, Copy)]
struct Group(&'static str, &'static [Button]);

const WORLD: &[Group] = &[
    Group(
        "Biosphere",
        &[
            biosphere("Pause / Resume", BiosphereAction::Pause),
            biosphere("Ecology speed", BiosphereAction::Speed),
            biosphere("World Journal", BiosphereAction::Journal),
            biosphere("Export ecology report", BiosphereAction::ExportObservation),
        ],
    ),
    Group(
        "Explore",
        &[
            key("Places", KeyCode::F10),
            key("Atlas", KeyCode::End),
            key("Follow", KeyCode::F),
            key("Center view", KeyCode::Home),
            key("Next waystone", KeyCode::PageDown),
            key("Explore target", KeyCode::Enter),
            key("Next habitat", KeyCode::F8),
            key("Enter seed", KeyCode::G),
        ],
    ),
    Group(
        "Creatures",
        &[
            key("Companions", KeyCode::L),
            key("Inspect", KeyCode::V),
            key("Lineage", KeyCode::F11),
            key("Microscope", KeyCode::K),
            key("Next creature", KeyCode::Right),
            key("Previous creature", KeyCode::Left),
            key("Rename", KeyCode::N),
            key("Favorite", KeyCode::B),
            key("New companion", KeyCode::J),
        ],
    ),
    Group(
        "Genetics & files",
        &[
            key("Mutation", KeyCode::U),
            key("Snapshot", KeyCode::F3),
            key("Choose parent", KeyCode::F4),
            key("Crossbreed", KeyCode::X),
            key("New genome", KeyCode::R),
            key("Save specimen", KeyCode::F5),
            key("Export DNA", KeyCode::E),
            key("Import DNA", KeyCode::I),
        ],
    ),
    Group(
        "Knowledge",
        &[
            key("Search Wiki", KeyCode::Tab),
            key("Saved trail", KeyCode::F9),
            key("Chart", KeyCode::F12),
            key("Featured", KeyCode::P),
            key("Open article", KeyCode::O),
        ],
    ),
    Group(
        "Sound & display",
        &[
            key("Settings", KeyCode::F2),
            key("Mute", KeyCode::M),
            key("Display", KeyCode::H),
            key("Echo chime", KeyCode::T),
            chord("Sound scope", KeyCode::LeftShift, KeyCode::V),
            chord("Region music", KeyCode::LeftAlt, KeyCode::N),
            Button {
                label: "Return to hub",
                action: Action::Hub,
            },
        ],
    ),
];
const WILDS: &[Group] = &[
    Group(
        "Living world",
        &[
            biosphere("World Journal", BiosphereAction::Journal),
            biosphere("Pause / Resume", BiosphereAction::Pause),
            biosphere("Ecology speed", BiosphereAction::Speed),
            biosphere("Export ecology report", BiosphereAction::ExportObservation),
            key("Center view", KeyCode::Home),
            key("Follow resident", KeyCode::F),
        ],
    ),
    Group(
        "Residents",
        &[
            key("Inspect", KeyCode::V),
            biosphere("Previous resident", BiosphereAction::PreviousResident),
            biosphere("Next resident", BiosphereAction::NextResident),
            key("Lineage", KeyCode::F11),
            key("Export DNA", KeyCode::E),
        ],
    ),
    Group(
        "Sound & display",
        &[
            key("Settings", KeyCode::F2),
            key("Mute", KeyCode::M),
            chord("Region music", KeyCode::LeftAlt, KeyCode::N),
        ],
    ),
];
const SETTINGS: &[Group] = &[Group(
    "Settings",
    &[
        key("UI smaller", KeyCode::F6),
        key("UI larger", KeyCode::F7),
        key("Quality", KeyCode::Q),
        key("Volume −", KeyCode::LeftBracket),
        key("Volume +", KeyCode::RightBracket),
        key("Mute", KeyCode::M),
        chord("Test sound", KeyCode::LeftControl, KeyCode::M),
    ],
)];
const CHART: &[Group] = &[Group(
    "Knowledge chart",
    &[
        key("Previous entry", KeyCode::Left),
        key("Next entry", KeyCode::Right),
        key("Open selected", KeyCode::Enter),
    ],
)];
const ATLAS: &[Group] = &[Group(
    "Atlas sound",
    &[
        key("Region volume −", KeyCode::Comma),
        key("Region volume +", KeyCode::Period),
        key("Nature layer", KeyCode::Slash),
    ],
)];
const INSPECTOR: &[Group] = &[Group(
    "Creature inspector",
    &[
        biosphere("Anatomy / Nerves / Energy", BiosphereAction::Layer),
        key("Previous creature", KeyCode::Left),
        key("Next creature", KeyCode::Right),
        key("Lineage", KeyCode::F11),
        key("Rename", KeyCode::N),
        key("Save specimen", KeyCode::F5),
        key("Export DNA", KeyCode::E),
    ],
)];
const TEXT: [Button; 2] = [
    Button {
        label: "Paste",
        action: Action::Paste,
    },
    key("Done", KeyCode::Enter),
];
const MORE: Button = Button {
    label: "Controls",
    action: Action::Toggle,
};
const CLOSE: Button = Button {
    label: "Close",
    action: Action::Toggle,
};
const NEXT: Button = Button {
    label: "Next ›",
    action: Action::Next,
};
const PREVIOUS: Button = Button {
    label: "‹ Previous",
    action: Action::Previous,
};
const BACK: Button = key("Back", KeyCode::Escape);
const WORLDS: Button = Button {
    label: "Worlds",
    action: Action::Hub,
};
const WILDS_QUICK: [Button; 8] = [
    key("Inspect", KeyCode::V),
    biosphere("Next", BiosphereAction::NextResident),
    key("Follow", KeyCode::F),
    biosphere("Journal", BiosphereAction::Journal),
    WORLDS,
    biosphere("Pause", BiosphereAction::Pause),
    biosphere("Speed", BiosphereAction::Speed),
    MORE,
];

fn groups(mode: Mode) -> &'static [Group] {
    match mode {
        Mode::World => WORLD,
        Mode::Wilds => WILDS,
        Mode::Settings => SETTINGS,
        Mode::Atlas => ATLAS,
        Mode::Chart => CHART,
        Mode::Inspector => INSPECTOR,
        Mode::Garden
        | Mode::BackOnly
        | Mode::Journal
        | Mode::Gallery
        | Mode::Lineage
        | Mode::Text => &[],
    }
}

#[derive(Clone, Copy)]
struct Layout {
    width: f32,
    height: f32,
    unit: f32,
    bar_width: f32,
    cols: usize,
    rows: usize,
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let width = width.max(1.);
        let height = height.max(1.);
        let unit = (width.min(height) * 0.115)
            .clamp(50., 80.)
            .min(height / 3.7);
        let bar_width = (width - 16.).clamp(1., 696.);
        let cols = ((bar_width / 143.) as usize).clamp(2, 4);
        let rows = (((height - 64.) / (unit + 6.)) as usize)
            .saturating_sub(2)
            .clamp(1, 4);
        Self {
            width,
            height,
            unit,
            bar_width,
            cols,
            rows,
        }
    }

    fn page_count(self, mode: Mode) -> usize {
        groups(mode)
            .iter()
            .map(|g| g.1.len().div_ceil(self.rows * self.cols))
            .sum()
    }

    fn page_at(self, mode: Mode, page: usize) -> Option<(&'static str, &'static [Button])> {
        let capacity = self.rows * self.cols;
        let mut page = page.checked_rem(self.page_count(mode))?;
        for Group(name, buttons) in groups(mode) {
            let count = buttons.len().div_ceil(capacity);
            if page < count {
                let start = page * capacity;
                return Some((name, &buttons[start..buttons.len().min(start + capacity)]));
            }
            page -= count;
        }
        None
    }

    fn bar(self) -> (f32, f32) {
        (
            (self.width - self.bar_width) * 0.5,
            (self.height - self.unit - 14.).max(0.),
        )
    }

    fn page_base(self, y: f32) -> f32 {
        y - self.unit - 6.
    }

    fn page_top(self, y: f32, buttons: usize) -> f32 {
        self.page_base(y) - buttons.div_ceil(self.cols) as f32 * (self.unit + 6.) - 38.
    }

    fn each(self, mode: Mode, opened: bool, page: usize, mut visit: impl FnMut(Rect, Button)) {
        let (x, y) = self.bar();
        let back = match mode {
            Mode::Settings => key("Back", KeyCode::F2),
            Mode::Atlas => key("Back", KeyCode::End),
            Mode::Gallery => key("Back", KeyCode::L),
            Mode::Lineage => key("Back", KeyCode::F11),
            Mode::Inspector => key("Back", KeyCode::V),
            _ => BACK,
        };
        let tile = |row_y, cols: usize, col: usize| {
            let width = ((self.bar_width - (cols - 1) as f32 * 6.) / cols as f32).max(1.);
            Rect::new(x + col as f32 * (width + 6.), row_y, width, self.unit)
        };
        if mode == Mode::Wilds && !opened && self.bar_width >= 194. && self.page_base(y) >= 0. {
            let columns = if self.bar_width >= 554. { 8 } else { 4 };
            let top = if columns == 8 { y } else { self.page_base(y) };
            for (i, button) in WILDS_QUICK.iter().copied().enumerate() {
                visit(
                    tile(
                        top + (i / columns) as f32 * (self.unit + 6.),
                        columns,
                        i % columns,
                    ),
                    button,
                );
            }
            return;
        }
        let count = self.page_count(mode);
        let nav: &[Button] = if mode == Mode::Text {
            &[back, TEXT[0], TEXT[1]]
        } else if count == 0 {
            &[back]
        } else if !opened && matches!(mode, Mode::World | Mode::Wilds) {
            &[
                if mode == Mode::Wilds { WORLDS } else { back },
                key("Inspect", KeyCode::V),
                MORE,
            ]
        } else {
            &[back, if opened { CLOSE } else { MORE }]
        };
        for (i, button) in nav.iter().copied().enumerate() {
            visit(tile(y, nav.len(), i), button);
        }
        if !opened {
            return;
        }
        if let Some((_, buttons)) = self.page_at(mode, page) {
            let base = self.page_base(y);
            if count > 1 {
                visit(tile(base, 2, 0), PREVIOUS);
                visit(tile(base, 2, 1), NEXT);
            }
            let rows = buttons.len().div_ceil(self.cols);
            for (i, button) in buttons.iter().copied().enumerate() {
                let row = rows - i / self.cols;
                let row_y = base - row as f32 * (self.unit + 6.);
                visit(tile(row_y, self.cols, i % self.cols), button);
            }
        }
    }

    // Host smoke uses the same hitboxes as painting and touch dispatch.
    // A very short viewport may put Journal on a later controls page.
    fn smoke_journal_controls(self) -> Option<(Vec2, Vec2)> {
        let mut controls = None;
        let mut journal = None;
        self.each(Mode::Wilds, false, 0, |rect, button| {
            if button.action == Action::Toggle {
                controls = Some(rect.center());
            }
        });
        self.each(Mode::Wilds, true, 0, |rect, button| {
            if button.action == Action::Biosphere(BiosphereAction::Journal) {
                journal = Some(rect.center());
            }
        });
        controls.zip(journal)
    }

    fn hit(self, mode: Mode, opened: bool, page: usize, point: Vec2) -> Option<Action> {
        let mut result = None;
        self.each(mode, opened, page, |rect, button| {
            if rect.contains(point) {
                result = Some(button.action);
            }
        });
        result
    }
}

pub(crate) struct Palette {
    mode: Mode,
    page: usize,
    opened: bool,
    captured: bool,
    gestures: Gestures,
    suppress_until_release: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Frame {
    key: Option<KeyCode>,
    modifier: Option<KeyCode>,
    pub(crate) captures_pointer: bool,
    pub(crate) return_to_hub: bool,
    paste: bool,
    pub(crate) gesture: Option<CameraGesture>,
    pub(crate) world_tap: Option<Vec2>,
    pub(crate) biosphere: Option<BiosphereAction>,
}

impl Frame {
    pub(crate) fn pressed(self, code: KeyCode) -> bool {
        self.key == Some(code) || (self.paste && code == KeyCode::V) || is_key_pressed(code)
    }

    pub(crate) fn down(self, code: KeyCode) -> bool {
        self.modifier == Some(code)
            || (self.paste && code == KeyCode::LeftControl)
            || is_key_down(code)
    }
}

impl Palette {
    pub(crate) fn new() -> Self {
        Self {
            mode: Mode::World,
            page: 0,
            opened: false,
            captured: false,
            gestures: Gestures::default(),
            suppress_until_release: false,
        }
    }

    pub(crate) fn begin(&mut self, mode: Mode) -> Frame {
        let previous_mode = self.mode;
        if mode != previous_mode {
            if (mode == Mode::Text) != (self.mode == Mode::Text) {
                macroquad::miniquad::window::show_keyboard(mode == Mode::Text);
            }
            self.mode = mode;
            self.opened = false;
            self.page = 0;
        }
        let layout = Layout::new(screen_width(), screen_height());
        let points = touches();
        let active = points
            .iter()
            .filter(|p| !matches!(p.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            .count();
        // Track presses only on the world: commands retain their existing
        // pointer path, including outside-to-dismiss and keyboard controls.
        let accepts_gestures = matches!(
            mode,
            Mode::World | Mode::Wilds | Mode::Inspector | Mode::Journal
        );
        let world = self.gestures.step_android(
            &points,
            vec2(screen_width(), screen_height()),
            screen_dpi_scale().max(1.),
            accepts_gestures && mode == previous_mode && !self.opened && !self.captured,
            |p| layout.hit(mode, false, 0, p).is_none(),
        );
        if active >= 2 {
            self.suppress_until_release = true;
        }
        let suppress = self.suppress_until_release;
        if active == 0 {
            self.suppress_until_release = false;
        }
        let mouse_down = is_mouse_button_down(MouseButton::Left);
        let mouse_pressed = is_mouse_button_pressed(MouseButton::Left);
        let mut key = None;
        let mut modifier = None;
        let mut return_to_hub = false;
        let mut paste = false;
        let mut biosphere = None;
        if mouse_pressed && !suppress {
            let hit = layout.hit(mode, self.opened, self.page, Vec2::from(mouse_position()));
            self.captured = self.opened || hit.is_some();
            match hit {
                Some(Action::Toggle) => self.opened = !self.opened,
                Some(Action::Next | Action::Previous) => {
                    let count = layout.page_count(mode).max(1);
                    let step = if hit == Some(Action::Next) {
                        1
                    } else {
                        count - 1
                    };
                    self.page = (self.page % count + step) % count;
                }
                Some(Action::Paste) => paste = true,
                Some(Action::Biosphere(action)) => {
                    biosphere = Some(action);
                    self.opened = false;
                }
                Some(Action::Hub) => {
                    return_to_hub = true;
                    self.opened = false;
                }
                Some(Action::Key(code)) => {
                    key = Some(code);
                    self.opened = false;
                }
                Some(Action::Chord(held, code)) => {
                    key = Some(code);
                    modifier = Some(held);
                    self.opened = false;
                }
                None => self.opened = false,
            }
        }
        // Edge and drag stay consumed after dismissal; a new world tap is independent.
        let captures_pointer =
            self.captured || self.opened || suppress || (accepts_gestures && !points.is_empty());
        if !mouse_pressed && !mouse_down {
            self.captured = false;
        }
        Frame {
            key,
            modifier,
            captures_pointer,
            return_to_hub,
            paste,
            gesture: world.camera,
            world_tap: world.tap,
            biosphere,
        }
    }

    pub(crate) fn smoke_journal_controls() -> Option<(Vec2, Vec2)> {
        Layout::new(screen_width(), screen_height()).smoke_journal_controls()
    }

    pub(crate) fn draw(&self) {
        push_camera_state();
        set_default_camera();
        let layout = Layout::new(screen_width(), screen_height());
        if self.opened {
            if let Some((group, buttons)) = layout.page_at(self.mode, self.page) {
                let (x, y) = layout.bar();
                let top = layout.page_top(y, buttons.len()).max(1.);
                draw_rectangle(
                    x - 4.,
                    top,
                    layout.bar_width + 8.,
                    y + layout.unit - top + 4.,
                    Color::from_rgba(13, 13, 32, 247),
                );
                draw_rectangle_lines(
                    x - 4.,
                    top,
                    layout.bar_width + 8.,
                    y + layout.unit - top + 4.,
                    1.,
                    Color::from_rgba(138, 120, 198, 220),
                );
                let count = layout.page_count(self.mode);
                let title = format!("{group}  ·  {}/{}", self.page % count + 1, count);
                draw_text(&title, x + 10., top + 25., 19., WHITE);
            }
        }
        layout.each(self.mode, self.opened, self.page, |rect, button| {
            let accent = matches!(
                button.action,
                Action::Toggle | Action::Next | Action::Previous
            );
            let fill = if accent {
                Color::from_rgba(56, 44, 93, 249)
            } else {
                Color::from_rgba(29, 25, 58, 244)
            };
            let line = Color::from_rgba(144, 129, 208, 255);
            draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
            draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1., line);
            let mut size = (rect.h * 0.43).clamp(15., 30.) as u16;
            let mut label = measure_text(button.label, None, size, 1.);
            while label.width + 10. > rect.w && size > 12 {
                size -= 1;
                label = measure_text(button.label, None, size, 1.);
            }
            draw_text(
                button.label,
                rect.x + (rect.w - label.width) * 0.5,
                rect.y + (rect.h + label.height) * 0.5,
                size as f32,
                WHITE,
            );
        });
        pop_camera_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_journal_points_hit_the_real_touch_commands() {
        for (w, h) in [(320., 600.), (390., 844.), (700., 880.)] {
            let layout = Layout::new(w, h);
            let (controls, journal) = layout.smoke_journal_controls().unwrap();
            assert_eq!(
                layout.hit(Mode::Wilds, false, 0, controls),
                Some(Action::Toggle)
            );
            assert_eq!(
                layout.hit(Mode::Wilds, true, 0, journal),
                Some(Action::Biosphere(BiosphereAction::Journal)),
            );
        }
        let tiny = Layout::new(320., 220.);
        if let Some((controls, journal)) = tiny.smoke_journal_controls() {
            assert_eq!(
                tiny.hit(Mode::Wilds, false, 0, controls),
                Some(Action::Toggle)
            );
            assert_eq!(
                tiny.hit(Mode::Wilds, true, 0, journal),
                Some(Action::Biosphere(BiosphereAction::Journal))
            );
        }
    }

    #[test]
    fn wilds_quick_actions_are_disjoint_and_really_hit_their_targets() {
        for (w, h) in [(320., 592.), (390., 844.), (580., 250.), (700., 880.)] {
            let layout = Layout::new(w, h);
            let mut seen = Vec::new();
            layout.each(Mode::Wilds, false, 0, |tile, button| {
                assert!(tile.w >= 44. && tile.h >= 44.);
                assert!(tile.x >= 0. && tile.y >= 0. && tile.right() <= w && tile.bottom() <= h);
                assert!(seen
                    .iter()
                    .all(|(old, _): &(Rect, Action)| !old.overlaps(&tile)));
                assert_eq!(
                    layout.hit(Mode::Wilds, false, 0, tile.center()),
                    Some(button.action)
                );
                seen.push((tile, button.action));
            });
            assert_eq!(
                seen.iter().map(|(_, a)| *a).collect::<Vec<_>>(),
                WILDS_QUICK.map(|b| b.action)
            );
        }
    }

    #[test]
    fn command_panels_are_reachable_and_disjoint_across_screen_shapes() {
        for (w, h) in [
            (320., 640.),
            (390., 844.),
            (580., 250.),
            (640., 320.),
            (700., 880.),
            (1240., 920.),
        ] {
            let layout = Layout::new(w, h);
            for mode in [
                Mode::World,
                Mode::Wilds,
                Mode::Garden,
                Mode::Settings,
                Mode::Atlas,
                Mode::Chart,
                Mode::Inspector,
                Mode::BackOnly,
                Mode::Text,
            ] {
                let mut seen = Vec::new();
                let count = layout.page_count(mode);
                for page in 0..count.max(1) {
                    let mut rects = Vec::new();
                    if let Some((_, buttons)) = layout.page_at(mode, page) {
                        let (_, y) = layout.bar();
                        assert!(layout.page_top(y, buttons.len()) >= 0.);
                    }
                    layout.each(mode, true, page, |rect, button| {
                        assert!(rect.x >= 0. && rect.y >= 0.);
                        assert!(rect.x + rect.w <= w + 0.001 && rect.y + rect.h <= h);
                        assert!(rect.h >= 50. && rect.w >= 44.);
                        assert_eq!(
                            layout.hit(
                                mode,
                                true,
                                page,
                                vec2(rect.x + rect.w / 2., rect.y + rect.h / 2.)
                            ),
                            Some(button.action)
                        );
                        seen.push(button.action);
                        assert!(rects.iter().all(|prior: &Rect| !prior.overlaps(&rect)));
                        rects.push(rect);
                    });
                }
                if count > 1 {
                    assert!(seen.contains(&Action::Next));
                    assert!(seen.contains(&Action::Previous));
                }
                for button in groups(mode).iter().flat_map(|g| g.1) {
                    assert!(
                        seen.contains(&button.action),
                        "unreachable {} in {mode:?}",
                        button.label
                    );
                }
            }
        }
    }
}
