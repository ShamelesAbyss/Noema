//! Desktop viewport state. Input units are normalized before reaching world space.
use macroquad::prelude::Vec2;

const HOME: Vec2 = Vec2::new(0.0, -120.0);
const DEFAULT_ZOOM: f32 = 0.0011;
const MIN_ZOOM: f32 = 0.00048;
const MAX_ZOOM: f32 = 0.0033;
const X_BOUND: f32 = 2600.0;

#[derive(Clone, Copy)]
struct Bookmark {
    position: Vec2,
    goal: Vec2,
    zoom: f32,
    zoom_goal: f32,
    zoom_anchor: Vec2,
    following: bool,
}

pub struct Navigation {
    pub position: Vec2,
    goal: Vec2,
    pub zoom: f32,
    zoom_goal: f32,
    zoom_anchor: Vec2,
    pub following: bool,
    pub open_world: bool,
    world_bookmark: Option<Bookmark>,
}

impl Default for Navigation {
    fn default() -> Self {
        Self {
            position: HOME,
            goal: HOME,
            zoom: DEFAULT_ZOOM,
            zoom_goal: DEFAULT_ZOOM,
            zoom_anchor: Vec2::ZERO,
            following: false,
            open_world: false,
            world_bookmark: None,
        }
    }
}

pub(crate) fn wheel_units(raw: f32, win32: bool) -> f32 {
    // Miniquad's Win32 backend passes the signed WM_MOUSEWHEEL delta as-is.
    // X11 already emits +/-1 per notch. Clamp other high-resolution input bursts.
    if !raw.is_finite() {
        return 0.0;
    }
    (raw / if win32 { 120.0 } else { 1.0 }).clamp(-3.0, 3.0)
}

impl Navigation {
    pub fn leave_world(&mut self) {
        if self.open_world {
            self.world_bookmark = Some(Bookmark {
                position: self.position,
                goal: self.goal,
                zoom: self.zoom,
                zoom_goal: self.zoom_goal,
                zoom_anchor: self.zoom_anchor,
                following: self.following,
            });
        }
        self.open_world = false;
    }

    pub fn return_to_world(&mut self, focal: Vec2) {
        if self.open_world {
            return;
        }
        self.open_world = true;
        if let Some(saved) = self.world_bookmark.take() {
            self.position = saved.position;
            self.goal = saved.goal;
            self.zoom = saved.zoom;
            self.zoom_goal = saved.zoom_goal;
            self.zoom_anchor = saved.zoom_anchor;
            self.following = saved.following;
        } else {
            self.focus_region(focal);
        }
    }

    pub fn home(&mut self) {
        self.goal = HOME;
        self.zoom_goal = DEFAULT_ZOOM;
        self.zoom_anchor = Vec2::ZERO;
        self.following = false;
    }

    pub(crate) fn center_observation(&mut self, target: Vec2) {
        self.position = target;
        self.goal = target;
        self.zoom = 0.0019;
        self.zoom_goal = self.zoom;
        self.zoom_anchor = Vec2::ZERO;
        self.following = false;
    }

    pub fn focus_region(&mut self, target: Vec2) {
        self.goal = target;
        self.zoom_goal = DEFAULT_ZOOM;
        self.zoom_anchor = Vec2::ZERO;
        self.following = false;
    }

    pub fn chapter(&mut self) {
        self.position = HOME;
        self.goal = HOME;
        self.zoom_goal = self.zoom;
        self.following = false;
    }

    pub fn wheel(&mut self, delta: Vec2, resize: bool, cursor_pixels: Vec2, viewport: Vec2) {
        let steps = Vec2::new(
            wheel_units(delta.x, cfg!(windows)),
            wheel_units(delta.y, cfg!(windows)),
        );
        self.scroll(steps, resize, cursor_pixels, viewport);
    }

    fn scroll(&mut self, steps: Vec2, resize: bool, cursor_pixels: Vec2, size: Vec2) {
        if steps == Vec2::ZERO {
            return;
        }
        self.following = false;
        if resize {
            self.zoom_anchor = (cursor_pixels - size * 0.5) / (size.x.max(1.0) * 0.5);
            let floor = if self.open_world { 0.00017 } else { MIN_ZOOM };
            self.zoom_goal = (self.zoom_goal * (steps.y * 0.15).exp()).clamp(floor, MAX_ZOOM);
        } else {
            let viewport_scale = 2.0 / (size.x.max(1.0) * self.zoom);
            let pixels_per_notch = (size.y * 0.12).clamp(38.0, 86.0);
            let maximum = viewport_scale * (size.y * 0.56).max(45.0);
            self.goal = self.position
                + (self.goal - self.position - steps * pixels_per_notch * viewport_scale)
                    .clamp(Vec2::splat(-maximum), Vec2::splat(maximum));
        }
    }

    pub fn drag(&mut self, pixels: Vec2, width: f32) {
        if pixels != Vec2::ZERO {
            self.following = false;
            self.zoom_goal = self.zoom;
            self.position -= pixels / (width.max(1.0) * self.zoom * 0.5);
            self.goal = self.position;
        }
    }

    #[cfg(target_os = "android")]
    pub fn touch_camera(&mut self, pan: Vec2, scale: f32, midpoint: Vec2, viewport: Vec2) {
        let previous_goal = self.zoom_goal;
        self.drag(pan, viewport.x);
        self.zoom_goal = previous_goal;
        if scale.is_finite() && scale > 0. {
            self.scroll(Vec2::new(0., scale.ln() / 0.15), true, midpoint, viewport);
        }
    }

    pub fn keyboard(&mut self, direction: f32, dt: f32) {
        if direction != 0.0 {
            self.following = false;
            self.goal.y += direction * dt * 700.0;
        }
    }

    pub fn update(&mut self, dt: f32, bottom: f32, focal: Vec2) {
        let low = Vec2::new(-X_BOUND, -600.0);
        let high = Vec2::new(X_BOUND, bottom.max(1_100.0));
        let (low, high) = if self.open_world {
            let edge = Vec2::splat(noema_core::aetherium::RADIUS);
            (-edge, edge)
        } else {
            (low, high)
        };
        let blend = 1.0 - (-13.0 * dt.clamp(0.0, 0.06)).exp();
        if self.following && focal.is_finite() {
            self.goal = focal;
        }
        self.goal = self.goal.clamp(low, high);
        let old_zoom = self.zoom;
        self.zoom += (self.zoom_goal - self.zoom) * blend;
        let compensation = self.zoom_anchor * (old_zoom.recip() - self.zoom.recip());
        self.goal = (self.goal + compensation).clamp(low, high);
        self.position =
            (self.position.lerp(self.goal - compensation, blend) + compensation).clamp(low, high);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returning_from_other_habitats_keeps_the_world_view() {
        let mut nav = Navigation::default();
        nav.return_to_world(Vec2::new(1400., -1000.));
        nav.update(0.03, 0., Vec2::ZERO);
        nav.scroll(Vec2::Y, true, Vec2::new(600., 560.), Vec2::new(800., 600.));
        nav.update(0.03, 0., Vec2::ZERO);
        let (position, goal, zoom, zoom_goal, zoom_anchor) = (
            nav.position,
            nav.goal,
            nav.zoom,
            nav.zoom_goal,
            nav.zoom_anchor,
        );
        nav.leave_world();
        nav.chapter();
        nav.leave_world();
        nav.home();
        nav.update(0.03, 6000., Vec2::ZERO);
        nav.return_to_world(Vec2::ZERO);
        assert!(nav.open_world);
        assert_eq!(
            (
                nav.position,
                nav.goal,
                nav.zoom,
                nav.zoom_goal,
                nav.zoom_anchor
            ),
            (position, goal, zoom, zoom_goal, zoom_anchor)
        );
    }

    #[test]
    fn windows_notches_match_x11_notches_and_fractional_input_is_kept() {
        for sign in [-1.0, 1.0] {
            assert_eq!(wheel_units(120.0 * sign, true), wheel_units(sign, false));
            assert_eq!(wheel_units(30.0 * sign, true), 0.25 * sign);
        }
        assert_eq!(wheel_units(1200.0, true), 3.0);
        assert_eq!(wheel_units(f32::NAN, true), 0.0);
    }

    #[test]
    fn scroll_eases_in_both_directions_without_snapping_on_normal_or_burst_input() {
        let viewport = Vec2::new(1480.0, 940.0);
        let mut nav = Navigation::default();
        let start = nav.position;
        nav.scroll(
            Vec2::new(0.0, wheel_units(-120.0, true)),
            false,
            Vec2::ZERO,
            viewport,
        );
        nav.update(1.0 / 60.0, 4_000.0, Vec2::ZERO);
        let first_step = nav.position.y - start.y;
        assert!((12.0..28.0).contains(&first_step), "{first_step}");
        for _ in 0..40 {
            nav.update(1.0 / 60.0, 4_000.0, Vec2::ZERO);
        }
        assert!((98.0..108.0).contains(&(nav.position.y - start.y)));
        nav.scroll(
            Vec2::new(0.0, wheel_units(120.0, true)),
            false,
            Vec2::ZERO,
            viewport,
        );
        for _ in 0..40 {
            nav.update(1.0 / 60.0, 4_000.0, Vec2::ZERO);
        }
        assert!((nav.position.y - start.y).abs() < 0.04);
        nav.scroll(
            Vec2::new(0.0, wheel_units(-100000.0, true)),
            false,
            Vec2::ZERO,
            viewport,
        );
        nav.update(1.0 / 60.0, 4_000.0, Vec2::ZERO);
        assert!(nav.position.y > start.y && nav.position.y < start.y + 80.0);
    }

    #[test]
    fn zoom_holds_the_cursor_anchor_and_manual_input_releases_follow() {
        let viewport = Vec2::new(1480.0, 940.0);
        let cursor = viewport * Vec2::new(0.66, 0.43);
        let offset = (cursor - viewport * 0.5) / (viewport.x * 0.5);
        let mut nav = Navigation {
            following: true,
            ..Navigation::default()
        };
        let point = nav.position + offset / nav.zoom;
        nav.scroll(Vec2::new(0.0, 1.0), true, cursor, viewport);
        for _ in 0..50 {
            nav.update(1.0 / 60.0, 4_000.0, Vec2::ZERO);
        }
        assert!(!nav.following);
        assert!(nav.zoom > DEFAULT_ZOOM);
        assert!((nav.position + offset / nav.zoom).distance(point) < 0.02);
        let before_drag = nav.position;
        nav.drag(Vec2::new(32.0, 20.0), viewport.x);
        assert!(nav.position.x < before_drag.x);
        assert!(nav.position.y < before_drag.y);
        assert_eq!(nav.position, nav.goal);
    }
}
