//! Offline directory for NOEMA's places. Opening it never fetches an article.
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    #[default]
    World,
    Garden,
    Pelagic,
    Archive,
}

#[cfg(not(target_os = "android"))]
const PLACES: [Place; 4] = [Place::World, Place::Garden, Place::Pelagic, Place::Archive];

#[cfg(target_os = "android")]
const PLACES: [Place; 3] = [Place::World, Place::Pelagic, Place::Archive];

impl Place {
    const fn text(self) -> (&'static str, &'static str) {
        match self {
            Self::World => (
                "Aetherium",
                "Follow your companions through a world that makes music.",
            ),
            Self::Garden => (
                "Moonlit Garden",
                "Rest among roses, daffodils and starlight.",
            ),
            Self::Pelagic => (
                "Pelagic Waters",
                "Watch mathematical creatures drift without text.",
            ),
            Self::Archive => ("Knowledge Archive", "Explore Wikipedia when you choose to."),
        }
    }
}

#[derive(Default)]
pub struct Directory {
    selected: usize,
}

impl Directory {
    fn step(&mut self, delta: isize) {
        self.selected = (self.selected as isize + delta).rem_euclid(PLACES.len() as isize) as usize;
    }

    fn card(view: Vec2, index: usize) -> Rect {
        let width = (view.x - 28.).clamp(1., 652.);
        let height = (view.y * 0.13).clamp(1., 62.);
        let spacing = (view.y * 0.024).min(11.);
        let count = PLACES.len() as f32;
        let y = view.y * 0.48 - (count * height + (count - 1.) * spacing) * 0.5;
        Rect::new(
            (view.x - width) * 0.5,
            y + index as f32 * (height + spacing) + view.y * 0.09,
            width,
            height,
        )
    }

    #[cfg(target_os = "android")]
    pub(crate) fn tapped(view: Vec2, point: Vec2) -> Option<Place> {
        PLACES
            .into_iter()
            .enumerate()
            .find(|(i, _)| Self::card(view, *i).contains(point))
            .map(|(_, place)| place)
    }

    pub fn input(&mut self, view: Vec2, scale: f32) -> Option<Place> {
        if is_key_pressed(KeyCode::Down) {
            self.step(1);
        } else if is_key_pressed(KeyCode::Up) {
            self.step(-1);
        }
        if is_key_pressed(KeyCode::Enter) {
            return Some(PLACES[self.selected]);
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            let point = Vec2::from(mouse_position()) / scale;
            return PLACES
                .into_iter()
                .enumerate()
                .find(|(i, _)| Self::card(view, *i).contains(point))
                .map(|(_, place)| place);
        }
        None
    }

    pub fn draw(&self, view: Vec2, current: Place) {
        set_default_camera();
        clear_background(Color::from_rgba(12, 10, 26, 255));
        set_camera(&Camera2D {
            target: view * 0.5,
            zoom: Vec2::new(2. / view.x.max(1.), 2. / view.y.max(1.)),
            ..Default::default()
        });
        let tint = Color::from_rgba(187, 158, 242, 255);
        let soft = Color::from_rgba(205, 194, 223, 255);
        let first = Self::card(view, 0);
        let fit = |s: f32| s.min(first.w / 16.).min(view.y * 0.07);
        draw_text(
            "N O E M A   /   T H R E S H O L D S",
            first.x,
            first.y - 14.,
            fit(25.),
            tint,
        );
        for (index, place) in PLACES.into_iter().enumerate() {
            let r = Self::card(view, index);
            let focused = index == self.selected;
            draw_rectangle(r.x, r.y, r.w, r.h, Color::from_rgba(30, 25, 51, 255));
            draw_rectangle_lines(
                r.x,
                r.y,
                r.w,
                r.h,
                if focused { 2. } else { 1. },
                if focused {
                    tint
                } else {
                    Color::from_rgba(76, 62, 109, 255)
                },
            );
            let (label, detail) = place.text();
            let lead = if focused { "> " } else { "  " };
            let suffix = if current == place { "  [here]" } else { "" };
            let left = r.x + 10.;
            draw_text(
                format!("{lead}{label}{suffix}"),
                left,
                r.y + r.h * 0.44,
                fit(22.),
                WHITE,
            );
            draw_text(
                detail,
                left,
                r.y + r.h * 0.81,
                15.0_f32.min(r.w / 30.).min(r.h * 0.34),
                soft,
            );
        }
        let last = Self::card(view, PLACES.len() - 1);
        draw_text(
            if cfg!(target_os = "android") {
                "Tap a place to travel"
            } else {
                "Arrows  /  Enter to travel  /  Esc to return"
            },
            last.x,
            last.bottom() + (view.y * 0.055).min(24.),
            fit(16.),
            soft,
        );
        set_default_camera();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_leads_with_the_world_and_keyboard_wraps() {
        let mut directory = Directory::default();
        assert_eq!(PLACES[directory.selected], Place::World);
        directory.step(-1);
        assert_eq!(PLACES[directory.selected], Place::Archive);
        directory.step(1);
        assert_eq!(PLACES[directory.selected], Place::World);
    }

    #[test]
    fn directory_cards_are_nonoverlapping_inside_small_and_large_viewports() {
        for view in [Vec2::new(280., 220.), Vec2::new(1480., 940.)] {
            let mut bottom = 0.;
            for i in 0..PLACES.len() {
                let r = Directory::card(view, i);
                assert!(r.x >= 0. && r.right() <= view.x && r.y >= bottom);
                assert!(r.bottom() < view.y);
                bottom = r.bottom();
            }
        }
    }
}
