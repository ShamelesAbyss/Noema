//! Touch presentation for the existing Android ecosystem archive. No storage writes.
use macroquad::prelude::*;
use macroquad::window::screen_dpi_scale;

pub(crate) struct Entry {
    pub(crate) seed: u64,
    pub(crate) name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Back,
    New,
    Open(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Navigate(Action),
    Previous,
    Next,
}

#[derive(Clone, Copy)]
struct Layout {
    left: f32,
    width: f32,
    top: f32,
    list_y: f32,
    footer_y: f32,
    height: f32,
    gap: f32,
    cols: usize,
    rows: usize,
}

impl Layout {
    fn new(width: f32, height: f32) -> Self {
        let width = width.max(1.);
        let height = height.max(1.);
        let gap = if height < 330. { 6. } else { 9. };
        let edge = if height < 330. { 10. } else { 16. };
        let panel = (width - edge * 2.).clamp(1., 926.);
        let cols = if panel >= 490. { 2 } else { 1 };
        let top = edge;
        let heading = if height < 330. { 49. } else { 70. };
        let list_y = top + heading;
        let button = (height * 0.21).clamp(1., 54.);
        let footer_y = (height - edge - button).max(0.);
        let available = (footer_y - gap - list_y).max(1.);
        let target = if height < 330. { 48. } else { 65. };
        let rows = (((available + gap) / (target + gap)).floor() as usize).clamp(1, 8);
        let effective = ((available - (rows - 1) as f32 * gap) / rows as f32).clamp(1., target);
        Self {
            left: (width - panel) * 0.5,
            width: panel,
            top,
            list_y,
            footer_y,
            height: effective,
            gap,
            cols,
            rows,
        }
    }

    fn capacity(self) -> usize {
        self.cols * self.rows
    }

    fn count(self, length: usize) -> usize {
        length.div_ceil(self.capacity()).max(1)
    }

    fn card(self, index: usize) -> Rect {
        let width = ((self.width - (self.cols - 1) as f32 * self.gap) / self.cols as f32).max(1.);
        Rect::new(
            self.left + (index % self.cols) as f32 * (width + self.gap),
            self.list_y + (index / self.cols) as f32 * (self.height + self.gap),
            width,
            self.height,
        )
    }

    fn footer(self, index: usize, viewport_height: f32) -> Rect {
        let edge = self.top;
        let width = ((self.width - 3. * self.gap) / 4.).max(1.);
        Rect::new(
            self.left + index as f32 * (width + self.gap),
            self.footer_y,
            width,
            (viewport_height - self.footer_y - edge).max(1.),
        )
    }

    fn visible(self, worlds: &[Entry], page: usize) -> &[Entry] {
        let from = page.min(self.count(worlds.len()) - 1) * self.capacity();
        &worlds[from..(from + self.capacity()).min(worlds.len())]
    }

    fn hit(self, point: Vec2, worlds: &[Entry], page: usize, viewport_height: f32) -> Option<Hit> {
        for (i, hit) in [
            Some(Hit::Navigate(Action::Back)),
            (page > 0).then_some(Hit::Previous),
            (page + 1 < self.count(worlds.len())).then_some(Hit::Next),
            Some(Hit::Navigate(Action::New)),
        ]
        .into_iter()
        .enumerate()
        {
            if hit.is_some() && self.footer(i, viewport_height).contains(point) {
                return hit;
            }
        }
        self.visible(worlds, page)
            .iter()
            .enumerate()
            .find(|(i, _)| self.card(*i).contains(point))
            .map(|(_, entry)| Hit::Navigate(Action::Open(entry.seed)))
    }
}

#[derive(Clone, Copy)]
struct Hold {
    id: u64,
    hit: Hit,
    start: Vec2,
}

#[derive(Default)]
pub(crate) struct Library {
    page: usize,
    held: Option<Hold>,
    viewport: Option<(f32, f32, f32)>,
    block_until_released: bool,
}

impl Library {
    pub(crate) fn frame(&mut self, worlds: &[Entry]) -> Option<Action> {
        let (w, h) = (screen_width(), screen_height());
        let dpi = screen_dpi_scale().max(1.);
        let view = (w, h, dpi);
        let layout = Layout::new(w, h);
        let pages = layout.count(worlds.len());
        self.page = self.page.min(pages - 1);
        if self.viewport != Some(view) {
            self.held = None;
            self.block_until_released = true;
            self.viewport = Some(view);
        }
        let points = touches();
        let active = points
            .iter()
            .filter(|p| !matches!(p.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            .count();
        if active >= 2 {
            self.held = None;
            self.block_until_released = true;
        }
        let mut action = None;
        if !self.block_until_released {
            for touch in &points {
                let p = touch.position / dpi;
                match touch.phase {
                    TouchPhase::Started if self.held.is_none() => {
                        self.held = layout.hit(p, worlds, self.page, h).map(|hit| Hold {
                            id: touch.id,
                            hit,
                            start: p,
                        });
                    }
                    TouchPhase::Moved => {
                        if self.held.is_some_and(|hold| {
                            hold.id == touch.id && hold.start.distance_squared(p) > 14. * 14.
                        }) {
                            self.held = None;
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        if let Some(hold) = self.held.filter(|hold| hold.id == touch.id) {
                            self.held = None;
                            if touch.phase == TouchPhase::Ended
                                && hold.start.distance_squared(p) <= 14. * 14.
                                && layout.hit(p, worlds, self.page, h) == Some(hold.hit)
                            {
                                match hold.hit {
                                    Hit::Previous => self.page = self.page.saturating_sub(1),
                                    Hit::Next => self.page = (self.page + 1).min(pages - 1),
                                    Hit::Navigate(next) => action = Some(next),
                                }
                            }
                        }
                    }
                    _ => (),
                }
            }
        }
        if active == 0 {
            self.block_until_released = false;
            self.held = None;
        }
        self.paint(layout, h, worlds);
        action
    }

    fn paint(&self, layout: Layout, h: f32, worlds: &[Entry]) {
        push_camera_state();
        set_default_camera();
        clear_background(Color::from_rgba(11, 11, 25, 255));
        let gold = Color::from_rgba(234, 218, 174, 255);
        let lavender = Color::from_rgba(209, 202, 231, 255);
        let title_y = layout.top + 23.;
        draw_text("Ecosystem Library", layout.left, title_y, 26., gold);
        let pages = layout.count(worlds.len());
        draw_text(
            &format!(
                "{} worlds  ·  Page {} of {pages}",
                worlds.len(),
                self.page + 1
            ),
            layout.left,
            title_y + 19.,
            16.,
            lavender,
        );
        if worlds.is_empty() {
            draw_text(
                "No worlds yet. Tap New world to begin.",
                layout.left,
                layout.list_y + 26.,
                16.,
                lavender,
            );
        }
        for (i, entry) in layout.visible(worlds, self.page).iter().enumerate() {
            let r = layout.card(i);
            let hit = Hit::Navigate(Action::Open(entry.seed));
            surface(
                r,
                self.held.is_some_and(|hold| hold.hit == hit),
                true,
                false,
            );
            let name = display_name(&entry.name, entry.seed, (r.w - 24.).max(1.));
            draw_text(&name, r.x + 12., r.y + r.h * 0.45, 20., WHITE);
            draw_text(
                &format!("Seed {}", entry.seed),
                r.x + 12.,
                r.y + r.h * 0.79,
                14.,
                lavender,
            );
        }
        for (i, (text, hit, enabled)) in [
            ("Back", Hit::Navigate(Action::Back), true),
            ("‹ Prev", Hit::Previous, self.page > 0),
            ("Next ›", Hit::Next, self.page + 1 < pages),
            ("New world", Hit::Navigate(Action::New), true),
        ]
        .into_iter()
        .enumerate()
        {
            let r = layout.footer(i, h);
            surface(
                r,
                self.held.is_some_and(|hold| hold.hit == hit),
                enabled,
                i == 3,
            );
            let mut size = 18;
            let mut info = measure_text(text, None, size, 1.);
            while info.width + 8. > r.w && size > 12 {
                size -= 1;
                info = measure_text(text, None, size, 1.);
            }
            draw_text(
                text,
                r.x + (r.w - info.width) * 0.5,
                r.y + (r.h + info.height) * 0.5,
                size as f32,
                if enabled { WHITE } else { GRAY },
            );
        }
        pop_camera_state();
    }
}

fn surface(r: Rect, held: bool, enabled: bool, emphasis: bool) {
    let shade = match (held, enabled, emphasis) {
        (true, _, _) => Color::from_rgba(68, 52, 108, 255),
        (_, false, _) => Color::from_rgba(20, 18, 33, 255),
        (_, _, true) => Color::from_rgba(56, 46, 85, 255),
        _ => Color::from_rgba(30, 26, 53, 255),
    };
    draw_rectangle(r.x, r.y, r.w, r.h, shade);
    draw_rectangle_lines(
        r.x,
        r.y,
        r.w,
        r.h,
        1.,
        Color::from_rgba(136, 117, 179, if enabled { 245 } else { 99 }),
    );
}

fn display_name(name: &str, seed: u64, width: f32) -> String {
    let mut clean = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(56)
        .collect::<String>();
    if clean.trim().is_empty() {
        clean = format!("Ecosystem {seed}");
    }
    if measure_text(&clean, None, 20, 1.).width > width {
        while !clean.is_empty() && measure_text(&format!("{clean}…"), None, 20, 1.).width > width
        {
            clean.pop();
        }
        clean.push('…');
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_archive_entry_is_visible_and_tappable_across_layouts() {
        let worlds: Vec<_> = (0..61)
            .map(|seed| Entry {
                seed,
                name: String::new(),
            })
            .collect();
        for (w, h) in [
            (300., 600.),
            (390., 844.),
            (320., 240.),
            (580., 250.),
            (640., 320.),
            (700., 880.),
            (1240., 920.),
        ] {
            let layout = Layout::new(w, h);
            let pages = layout.count(worlds.len());
            let mut seen = Vec::new();
            for page in 0..pages {
                let mut rects = Vec::new();
                for (i, entry) in layout.visible(&worlds, page).iter().enumerate() {
                    let r = layout.card(i);
                    assert_eq!(
                        layout.hit(center(r), &worlds, page, h),
                        Some(Hit::Navigate(Action::Open(entry.seed)))
                    );
                    seen.push(entry.seed);
                    rects.push(r);
                }
                for (i, hit) in [
                    Some(Hit::Navigate(Action::Back)),
                    (page > 0).then_some(Hit::Previous),
                    (page + 1 < pages).then_some(Hit::Next),
                    Some(Hit::Navigate(Action::New)),
                ]
                .into_iter()
                .enumerate()
                {
                    let r = layout.footer(i, h);
                    assert_eq!(layout.hit(center(r), &worlds, page, h), hit);
                    rects.push(r);
                }
                for (i, r) in rects.iter().enumerate() {
                    assert!(r.x >= 0. && r.x + r.w <= w + 0.001);
                    assert!(r.y >= 0. && r.y + r.h <= h);
                    assert!(r.h >= 48. && r.w >= 48.);
                    assert!(rects[..i].iter().all(|prior| !prior.overlaps(r)));
                }
            }
            assert!(seen.into_iter().eq(0..61));
        }
    }

    #[test]
    fn empty_and_decreased_page_counts_cannot_index_past_the_archive() {
        let layout = Layout::new(320., 640.);
        assert_eq!(layout.count(0), 1);
        assert!(layout.visible(&[], 99).is_empty());
        let worlds = [Entry {
            seed: 1,
            name: String::new(),
        }];
        assert_eq!(layout.visible(&worlds, 99)[0].seed, 1);
    }

    fn center(rect: Rect) -> Vec2 {
        vec2(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
    }
}
