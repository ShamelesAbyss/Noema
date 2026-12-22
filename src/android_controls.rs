//! Android command surface. Dispatches the same frame-local actions as physical keys.
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    World,
    Garden,
    BackOnly,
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
    Hub,
    Paste,
    Key(KeyCode),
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

const WORLD: &[Button] = &[
    key("Places", KeyCode::F10),
    key("Atlas", KeyCode::End),
    key("Follow", KeyCode::F),
    key("Settings", KeyCode::F2),
    key("Companions", KeyCode::L),
    key("Inspect", KeyCode::V),
    key("Lineage", KeyCode::F11),
    key("Microscope", KeyCode::K),
    key("Mutation", KeyCode::U),
    key("Select next", KeyCode::Right),
    key("Favorite", KeyCode::B),
    key("Export DNA", KeyCode::E),
    key("Import DNA", KeyCode::I),
    key("Mute", KeyCode::M),
    key("Discover", KeyCode::Enter),
    key("Featured", KeyCode::P),
    key("Saved trail", KeyCode::F9),
    key("Chart", KeyCode::F12),
    key("Center", KeyCode::Home),
    key("Display", KeyCode::H),
    key("Enter seed", KeyCode::G),
    key("Rename", KeyCode::N),
    key("Search Wiki", KeyCode::Tab),
    key("Open article", KeyCode::O),
    key("Save specimen", KeyCode::F5),
    key("Snapshot", KeyCode::F3),
    key("Choose parent", KeyCode::F4),
    key("Crossbreed", KeyCode::X),
    key("New companion", KeyCode::J),
    key("New genome", KeyCode::R),
    key("Next habitat", KeyCode::F8),
    Button {
        label: "Return to hub",
        action: Action::Hub,
    },
];
const GARDEN: &[Button] = &[
    key("Listening", KeyCode::F2),
    key("Play / pause", KeyCode::Space),
    key("Music piece", KeyCode::C),
    key("Nature", KeyCode::N),
    key("Motion", KeyCode::R),
    key("Memory room", KeyCode::I),
    key("Volume −", KeyCode::Minus),
    key("Volume +", KeyCode::Equal),
];
const SETTINGS: &[Button] = &[
    key("UI smaller", KeyCode::F6),
    key("UI larger", KeyCode::F7),
    key("Quality", KeyCode::Q),
    key("Volume −", KeyCode::LeftBracket),
    key("Volume +", KeyCode::RightBracket),
    key("Mute", KeyCode::M),
];
const TEXT: &[Button] = &[
    Button {
        label: "Paste",
        action: Action::Paste,
    },
    key("Done", KeyCode::Enter),
];
const NONE: &[Button] = &[];
const MORE: Button = Button {
    label: "Controls",
    action: Action::Toggle,
};
const CLOSE: Button = Button {
    label: "Close",
    action: Action::Toggle,
};
const NEXT: Button = Button {
    label: "More ›",
    action: Action::Next,
};
const BACK: Button = key("Back", KeyCode::Escape);

fn actions(mode: Mode) -> &'static [Button] {
    match mode {
        Mode::World => WORLD,
        Mode::Garden => GARDEN,
        Mode::Settings => SETTINGS,
        Mode::BackOnly | Mode::Atlas | Mode::Gallery | Mode::Lineage | Mode::Inspector => NONE,
        Mode::Text => TEXT,
    }
}

#[derive(Clone, Copy)]
struct Layout {
    width: f32,
    height: f32,
    unit: f32,
    bar_width: f32,
    cols: usize,
    capacity: usize,
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let unit = (width.min(height) * 0.1).clamp(44.0, 76.0);
        let bar_width = (width - 16.0).clamp(80.0, 520.0);
        let cols = ((bar_width / 106.0) as usize).clamp(2, 4);
        let rows = (((height - 24.0) / (unit + 6.0)) as usize)
            .saturating_sub(1)
            .clamp(1, 3);
        Self {
            width,
            height,
            unit,
            bar_width,
            cols,
            capacity: rows * cols - 1,
        }
    }

    fn each(self, mode: Mode, opened: bool, page: usize, mut visit: impl FnMut(Rect, Button)) {
        let list = actions(mode);
        let x = ((self.width - self.bar_width) * 0.5).max(0.0);
        // Leave space above the navigation inset. The system UI owns its own gestures.
        let y = (self.height - self.unit - 14.0).max(0.0);
        let half = (self.bar_width - 6.0) * 0.5;
        let back = match mode {
            Mode::Settings => key("Back", KeyCode::F2),
            Mode::Atlas => key("Back", KeyCode::End),
            Mode::Gallery => key("Back", KeyCode::L),
            Mode::Lineage => key("Back", KeyCode::F11),
            Mode::Inspector => key("Back", KeyCode::V),
            _ => BACK,
        };
        if mode == Mode::Text {
            let part = (self.bar_width - 12.) / 3.;
            for (i, button) in [back, TEXT[0], TEXT[1]].into_iter().enumerate() {
                visit(
                    Rect::new(x + i as f32 * (part + 6.), y, part, self.unit),
                    button,
                );
            }
            return;
        }
        visit(Rect::new(x, y, half, self.unit), back);
        if list.is_empty() {
            return;
        }
        visit(
            Rect::new(x + half + 6.0, y, half, self.unit),
            if opened { CLOSE } else { MORE },
        );
        if !opened {
            return;
        }
        let start = (page % list.len().div_ceil(self.capacity)) * self.capacity;
        let cell = self.bar_width / self.cols as f32;
        let end = (start + self.capacity).min(list.len());
        for (i, button) in list[start..end].iter().copied().enumerate() {
            visit(self.tile(x, y, cell, i), button);
        }
        if list.len() > self.capacity {
            visit(self.tile(x, y, cell, end - start), NEXT);
        }
    }

    fn tile(self, x: f32, y: f32, cell: f32, index: usize) -> Rect {
        Rect::new(
            x + (index % self.cols) as f32 * cell,
            y - (1 + index / self.cols) as f32 * (self.unit + 6.0),
            cell - 6.0,
            self.unit,
        )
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
    pinch: Option<(u64, u64, Vec2, f32)>,
    suppress_until_release: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Frame {
    key: Option<KeyCode>,
    pub(crate) captures_pointer: bool,
    pub(crate) return_to_hub: bool,
    paste: bool,
    pub(crate) gesture: Option<CameraGesture>,
}

#[derive(Clone, Copy)]
pub(crate) struct CameraGesture {
    pub(crate) midpoint: Vec2,
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
}

impl Frame {
    pub(crate) fn pressed(self, code: KeyCode) -> bool {
        self.key == Some(code) || (self.paste && code == KeyCode::V) || is_key_pressed(code)
    }

    pub(crate) fn down(self, code: KeyCode) -> bool {
        (self.paste && code == KeyCode::LeftControl) || is_key_down(code)
    }
}

impl Palette {
    pub(crate) fn new() -> Self {
        Self {
            mode: Mode::World,
            page: 0,
            opened: false,
            captured: false,
            pinch: None,
            suppress_until_release: false,
        }
    }

    pub(crate) fn begin(&mut self, mode: Mode) -> Frame {
        if mode != self.mode {
            if (mode == Mode::Text) != (self.mode == Mode::Text) {
                macroquad::miniquad::window::show_keyboard(mode == Mode::Text);
            }
            self.mode = mode;
            self.opened = false;
            self.page = 0;
        }
        let layout = Layout::new(screen_width(), screen_height());
        let points = touches();
        let mut active: Vec<_> = points
            .iter()
            .filter(|p| !matches!(p.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            .collect();
        active.sort_unstable_by_key(|p| p.id);
        let mut gesture = None;
        if active.len() >= 2 {
            self.suppress_until_release = true;
            let (a, b) = (active[0], active[1]);
            let dpi = screen_dpi_scale().max(1.);
            let (p, q) = (a.position / dpi, b.position / dpi);
            if mode == Mode::World
                && !self.opened
                && layout.hit(mode, false, 0, p).is_none()
                && layout.hit(mode, false, 0, q).is_none()
            {
                let midpoint = (p + q) * 0.5;
                let distance = p.distance(q).max(8.);
                if let Some((first, second, old_midpoint, old_distance)) = self.pinch {
                    if (first, second) == (a.id, b.id) {
                        gesture = Some(CameraGesture {
                            midpoint,
                            pan: midpoint - old_midpoint,
                            zoom: (distance / old_distance).clamp(0.75, 1.33),
                        });
                    }
                }
                self.pinch = Some((a.id, b.id, midpoint, distance));
            } else {
                self.pinch = None;
            }
        } else {
            self.pinch = None;
            if active.is_empty() {
                self.suppress_until_release = false;
            }
        }
        let mouse_down = is_mouse_button_down(MouseButton::Left);
        let mouse_pressed = is_mouse_button_pressed(MouseButton::Left);
        let mut key = None;
        let mut return_to_hub = false;
        let mut paste = false;
        if mouse_pressed && !self.suppress_until_release {
            let hit = layout.hit(mode, self.opened, self.page, Vec2::from(mouse_position()));
            self.captured = self.opened || hit.is_some();
            match hit {
                Some(Action::Toggle) => self.opened = !self.opened,
                Some(Action::Next) => self.page = self.page.wrapping_add(1),
                Some(Action::Paste) => paste = true,
                Some(Action::Hub) => {
                    return_to_hub = true;
                    self.opened = false;
                }
                Some(Action::Key(code)) => {
                    key = Some(code);
                    self.opened = false;
                }
                None => self.opened = false,
            }
        }
        // Edge and drag stay consumed after dismissal; a new world tap is independent.
        let captures_pointer = self.captured || self.opened || self.suppress_until_release;
        if !mouse_pressed && !mouse_down {
            self.captured = false;
        }
        Frame {
            key,
            captures_pointer,
            return_to_hub,
            paste,
            gesture,
        }
    }

    pub(crate) fn draw(&self) {
        push_camera_state();
        set_default_camera();
        Layout::new(screen_width(), screen_height()).each(
            self.mode,
            self.opened,
            self.page,
            |rect, button| {
                let fill = Color::new(0.025, 0.04, 0.12, 0.92);
                let line = Color::new(0.46, 0.50, 0.79, 0.85);
                draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
                draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.0, line);
                let mut size = (rect.h * 0.36).clamp(14.0, 25.0) as u16;
                let mut label = measure_text(button.label, None, size, 1.0);
                while label.width + 12.0 > rect.w && size > 11 {
                    size -= 1;
                    label = measure_text(button.label, None, size, 1.0);
                }
                draw_text(
                    button.label,
                    rect.x + (rect.w - label.width) * 0.5,
                    rect.y + (rect.h + label.height) * 0.5,
                    size as f32,
                    WHITE,
                );
            },
        );
        pop_camera_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_and_unfolded_layout_reaches_each_action_without_overlaps() {
        for (w, h) in [
            (320.0, 640.0),
            (640.0, 320.0),
            (700.0, 880.0),
            (1240.0, 920.0),
        ] {
            let layout = Layout::new(w, h);
            let mut seen = Vec::new();
            for page in 0..WORLD.len().div_ceil(layout.capacity) {
                let mut rects = Vec::new();
                layout.each(Mode::World, true, page, |rect, button| {
                    assert!(rect.x >= 0.0 && rect.y >= 0.0);
                    assert!(rect.x + rect.w <= w && rect.y + rect.h <= h);
                    assert_eq!(
                        layout.hit(
                            Mode::World,
                            true,
                            page,
                            vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
                        ),
                        Some(button.action),
                    );
                    seen.push(button.action);
                    assert!(rects.iter().all(|prior: &Rect| !prior.overlaps(&rect)));
                    rects.push(rect);
                });
            }
            for item in WORLD {
                assert!(seen.contains(&item.action));
            }
        }
    }
}
