//! Android input for the real Frontier scout, travel, ecology and journal.
use macroquad::prelude::*;
use macroquad::window::screen_dpi_scale;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Back,
    Cross,
    Life,
    Inspect,
    Sound,
    Save,
    Follow,
}

const BUTTONS: [(Action, &str); 7] = [
    (Action::Back, "Back"),
    (Action::Cross, "Cross"),
    (Action::Life, "Life"),
    (Action::Inspect, "Inspect"),
    (Action::Sound, "Sound"),
    (Action::Save, "Save"),
    (Action::Follow, "Follow"),
];

pub(super) struct TouchBar {
    pending: Option<(u64, Action)>,
    blocked: bool,
    pinch: Option<(u64, u64, Vec2, f32)>,
    pub(super) follow: bool,
}

pub(super) struct Frame {
    pub(super) action: Option<Action>,
    pub(super) guide: Option<Vec2>,
    pub(super) pan: Vec2,
    pub(super) zoom: f32,
}

impl TouchBar {
    pub(super) fn new() -> Self {
        Self {
            pending: None,
            blocked: false,
            pinch: None,
            follow: true,
        }
    }

    fn button(index: usize) -> Rect {
        let w = screen_width().max(1.);
        let h = screen_height().max(1.);
        let unit = (w.min(h) / 450.).clamp(1., 2.25);
        let columns = if w >= 520. * unit { 7 } else { 4 };
        let rows = BUTTONS.len().div_ceil(columns);
        let gap = 5. * unit;
        let height = 45. * unit;
        let width = ((w - gap * (columns + 1) as f32) / columns as f32).max(1.);
        Rect::new(
            gap + (index % columns) as f32 * (width + gap),
            h - (rows - index / columns) as f32 * (height + gap),
            width,
            height,
        )
    }

    pub(super) fn reserved_height() -> f32 {
        (screen_height() - Self::button(0).y + 6.).max(0.)
    }

    pub(super) fn input(&mut self) -> Frame {
        let mut frame = Frame {
            action: None,
            guide: None,
            pan: Vec2::ZERO,
            zoom: 1.,
        };
        let factor = screen_dpi_scale().max(1.);
        let points = touches();
        let active = |t: &&Touch| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let mut current: Vec<_> = points.iter().filter(active).collect();
        current.sort_unstable_by_key(|t| t.id);
        let bar_top = Self::button(0).y;
        if current.len() >= 2 {
            self.pending = None;
            self.blocked = true;
            let (a, b) = (current[0], current[1]);
            let (a_pos, b_pos) = (a.position / factor, b.position / factor);
            if a_pos.y < bar_top && b_pos.y < bar_top {
                let mid = (a_pos + b_pos) * 0.5;
                let separation = a_pos.distance(b_pos).max(8.);
                if let Some((id_a, id_b, old_mid, old_separation)) = self.pinch {
                    if id_a == a.id && id_b == b.id {
                        self.follow = false;
                        frame.pan = old_mid - mid;
                        frame.zoom = (separation / old_separation).clamp(0.75, 1.33);
                    }
                }
                self.pinch = Some((a.id, b.id, mid, separation));
            } else {
                self.pinch = None;
            }
            return frame;
        }
        self.pinch = None;
        if let Some((id, choice)) = self.pending {
            if let Some(touch) = points.iter().find(|touch| touch.id == id) {
                if touch.phase == TouchPhase::Ended
                    && Self::button(BUTTONS.iter().position(|(a, _)| *a == choice).unwrap())
                        .contains(touch.position / factor)
                {
                    frame.action = Some(choice);
                }
            }
            if current.first().is_none_or(|touch| touch.id != id) {
                self.pending = None;
            }
        }
        if let Some(touch) = current.first() {
            let p = touch.position / factor;
            if touch.phase == TouchPhase::Started && p.y >= bar_top {
                self.blocked = true;
                self.pending = BUTTONS.iter().enumerate().find_map(|(i, (action, _))| {
                    Self::button(i).contains(p).then_some((touch.id, *action))
                });
            }
            if !self.blocked && p.y < bar_top {
                frame.guide = Some(p);
            }
        } else {
            self.blocked = false;
        }
        if frame.action == Some(Action::Follow) {
            self.follow = !self.follow;
        }
        frame
    }

    pub(super) fn draw(&self, reachable: bool, life: bool, journal: bool) {
        for (i, (action, label)) in BUTTONS.iter().enumerate() {
            let r = Self::button(i);
            let enabled = match action {
                Action::Cross => reachable,
                Action::Inspect => life,
                Action::Save => journal,
                _ => true,
            };
            let held = self.pending.is_some_and(|(_, a)| a == *action)
                || (*action == Action::Follow && self.follow);
            let color = if enabled {
                WHITE
            } else {
                Color::from_rgba(160, 156, 179, 255)
            };
            draw_rectangle(
                r.x,
                r.y,
                r.w,
                r.h,
                if held {
                    Color::from_rgba(71, 51, 112, 255)
                } else {
                    Color::from_rgba(22, 18, 38, 247)
                },
            );
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 1., color);
            let size = (r.h * 0.40) as u16;
            let text = measure_text(label, None, size, 1.);
            draw_text(
                label,
                r.x + (r.w - text.width) * 0.5,
                r.y + r.h * 0.66,
                size as f32,
                color,
            );
        }
    }
}
