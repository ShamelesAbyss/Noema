//! A local view of the bounded article cache; a map edge never triggers a fetch.
use crate::trail::{Connection, ConnectionKind, Trail};
use macroquad::prelude::{
    draw_circle, draw_circle_lines, draw_line, draw_rectangle, draw_rectangle_lines, draw_text,
    draw_triangle, measure_text, Color, Rect, Vec2,
};

const PAPER: Color = Color::new(0.90, 0.87, 1.0, 1.0);
const SOURCE: Color = Color::new(0.40, 0.87, 0.81, 1.0);
const JOURNEY: Color = Color::new(0.82, 0.60, 1.0, 1.0);

fn panel(sw: f32, sh: f32) -> Rect {
    let w = (sw - 24.0).clamp(1.0, 740.0);
    let h = (sh - 24.0).clamp(1.0, 556.0);
    Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h)
}

fn points(trail: &Trail, r: Rect) -> Vec<Vec2> {
    let n = trail.entries().len();
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by(|&a, &b| trail.entries()[a].title.cmp(&trail.entries()[b].title));
    let mut points = vec![Vec2::ZERO; n];
    for (rank, i) in order.into_iter().enumerate() {
        // Equal area is allocated to each point in the elliptical chart.
        let radius = (rank as f32 / n.max(1) as f32).sqrt();
        let angle = rank as f32 * 2.399_963_1 - 1.2;
        points[i] = Vec2::new(
            r.x + r.w * 0.5 + angle.cos() * radius * r.w * 0.39,
            r.y + r.h * 0.51 + angle.sin() * radius * r.h * 0.29,
        );
    }
    points
}

pub fn hit(trail: &Trail, mouse: Vec2, sw: f32, sh: f32) -> Option<usize> {
    points(trail, panel(sw, sh))
        .iter()
        .enumerate()
        .map(|(i, p)| (i, p.distance_squared(mouse)))
        .filter(|(_, distance)| *distance <= 16.0 * 16.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn title(text: &str, width: f32, size: u16) -> String {
    if measure_text(text, None, size, 1.0).width <= width {
        return text.to_owned();
    }
    let mut prefix: String = text.chars().take(96).collect();
    while prefix.pop().is_some() {
        let candidate = format!("{prefix}...");
        if measure_text(&candidate, None, size, 1.0).width <= width {
            return candidate;
        }
    }
    String::new()
}

pub fn draw(trail: &Trail, edges: &[Connection], focus: usize, sw: f32, sh: f32, fixture: bool) {
    let r = panel(sw, sh);
    if r.w < 210.0 || r.h < 180.0 {
        return;
    }
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.042, 0.029, 0.079, 0.98));
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, JOURNEY);
    let x = r.x + 20.0;
    draw_text("MNEMONIC CONSTELLATION / F12", x, r.y + 28.0, 19.0, PAPER);
    let legend = if fixture {
        "SYNTHETIC DEMO / no retrieved articles"
    } else {
        "LOCAL WIKIPEDIA CACHE / no network activity"
    };
    draw_text(title(legend, r.w - 40.0, 14), x, r.y + 51.0, 14.0, PAPER);
    let Some(page) = trail.entries().get(focus) else {
        draw_text(
            title(
                "No discoveries saved. Tab searches Wikipedia.",
                r.w - 40.0,
                15,
            ),
            x,
            r.y + r.h * 0.5,
            15.0,
            PAPER,
        );
        return;
    };
    let nodes = points(trail, r);
    let mut source_count = 0;
    let mut journey_count = 0;
    for edge in edges {
        if focus != edge.from && focus != edge.to {
            continue;
        }
        let a = nodes[edge.from];
        let b = nodes[edge.to];
        let dir = (b - a).normalize_or_zero();
        let normal = Vec2::new(-dir.y, dir.x);
        let (color, lane) = match edge.kind {
            ConnectionKind::SourceLink => {
                source_count += 1;
                (SOURCE, 3.0)
            }
            ConnectionKind::Journey => {
                journey_count += 1;
                (JOURNEY, 7.0)
            }
        };
        let start = a + dir * 10.0 + normal * lane;
        let tip = b - dir * 12.0 + normal * lane;
        draw_line(start.x, start.y, tip.x, tip.y, 1.3, color);
        draw_triangle(
            tip,
            tip - dir * 7.0 + normal * 3.0,
            tip - dir * 7.0 - normal * 3.0,
            color,
        );
    }
    for (i, p) in nodes.iter().enumerate() {
        if i == focus {
            draw_circle(p.x, p.y, 17.0, Color::new(0.56, 0.34, 0.95, 0.20));
            draw_circle_lines(p.x, p.y, 11.0, 1.8, JOURNEY);
            draw_circle(p.x, p.y, 5.5, PAPER);
        } else {
            draw_circle(p.x, p.y, 4.5, Color::new(0.67, 0.63, 0.87, 0.90));
        }
    }
    let detail_y = r.y + r.h - 55.0;
    draw_text(title(&page.title, r.w - 40.0, 21), x, detail_y, 21.0, PAPER);
    let journey_x = x + (r.w * 0.47).min(245.0);
    draw_text(
        format!("Source links: {source_count}"),
        x,
        detail_y + 19.0,
        13.0,
        SOURCE,
    );
    draw_text(
        format!("Visit steps: {journey_count}"),
        journey_x,
        detail_y + 19.0,
        13.0,
        JOURNEY,
    );
    draw_text(
        title(
            "Arrows or click: select | Enter: reopen offline | Esc: close",
            r.w - 40.0,
            13,
        ),
        x,
        detail_y + 40.0,
        13.0,
        PAPER,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_positions_are_repeatable_and_headless_hit_testing_uses_the_same_geometry() {
        let trail = Trail::demo();
        let (sw, sh) = (680.0, 420.0);
        let rect = panel(sw, sh);
        let first = points(&trail, rect);
        assert_eq!(first, points(&trail, rect));
        for (i, p) in first.into_iter().enumerate() {
            assert!(rect.contains(p));
            assert_eq!(hit(&trail, p, sw, sh), Some(i));
        }
        assert_eq!(hit(&trail, Vec2::ZERO, sw, sh), None);
    }
}
