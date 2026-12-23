//! Low-cost visual echoes of real Living Jar ecology events.
use super::watch_ecology::{Event, EventKind, SiteState};
use crate::visual::View;
use macroquad::prelude::*;

const MAX_ECHOES: usize = 8;
const ECHO_SECONDS: f32 = 2.6;
const CAPTION_SECONDS: f32 = 7.0;

#[derive(Clone, Copy)]
struct Echo {
    age: f32,
    at: Vec2,
    from: Vec2,
    to: Option<Vec2>,
}

#[derive(Default)]
pub(crate) struct WatchDisplay {
    echoes: [Option<Echo>; MAX_ECHOES],
    next_echo: usize,
    caption: Option<(String, f32)>,
}

impl WatchDisplay {
    pub(crate) fn observe<'a>(
        &mut self,
        dt: f32,
        events: &[Event],
        actor_position: impl Fn(u64) -> Option<Vec2>,
        actor_name: impl Fn(u64) -> Option<&'a str>,
    ) {
        let dt = if dt.is_finite() {
            dt.clamp(0., 0.1)
        } else {
            0.
        };
        for slot in &mut self.echoes {
            if let Some(echo) = slot {
                echo.age += dt;
                if echo.age >= ECHO_SECONDS {
                    *slot = None;
                }
            }
        }
        if let Some((_, left)) = &mut self.caption {
            *left -= dt;
            if *left <= 0. {
                self.caption = None;
            }
        }
        for event in events.iter().filter(|event| event.at.is_finite()) {
            let actor = actor_position(event.actor).filter(|p| p.is_finite());
            let name = actor_name(event.actor);
            let (from, to, caption) = match event.kind {
                EventKind::Fed => (
                    event.at,
                    None,
                    format!("{} fed at a glowbed", name.unwrap_or("A creature")),
                ),
                EventKind::Chorus => {
                    let other = event
                        .peer
                        .and_then(&actor_position)
                        .filter(|p| p.is_finite());
                    (
                        actor.unwrap_or(event.at),
                        other,
                        match (name, event.peer.and_then(&actor_name)) {
                            (Some(a), Some(b)) => format!("{a} called to {b}"),
                            _ => "Two creatures exchanged a call".into(),
                        },
                    )
                }
            };
            self.echoes[self.next_echo] = Some(Echo {
                age: 0.,
                at: event.at,
                from,
                to,
            });
            self.next_echo = (self.next_echo + 1) % MAX_ECHOES;
            self.caption = Some((caption, CAPTION_SECONDS));
        }
    }

    pub(crate) fn latest(&self) -> Option<&str> {
        self.caption.as_ref().map(|(text, _)| text.as_str())
    }

    pub(crate) fn draw_world(&self, view: View, sites: &[SiteState], time: f32) {
        let unit = if view.scale.is_finite() {
            view.scale.max(0.04).recip().clamp(0.35, 6.)
        } else {
            1.
        };
        let time = if time.is_finite() { time } else { 0. };
        for (index, site) in sites.iter().enumerate() {
            let p = site.position;
            if !p.is_finite() || !view.around(p, 62. + 8. * unit) {
                continue;
            }
            let charge = fullness(site.food, site.capacity);
            let pulse = 0.5 + 0.5 * (time * 1.6 + index as f32 * 1.47).sin();
            let radius = 20. + 9. * charge;
            // An empty bed retains a small outline so the return of nectar
            // can be seen, rather than an entire site blinking in and out.
            draw_circle(
                p.x,
                p.y,
                radius + 8.,
                Color::new(0.25, 0.62, 0.54, 0.05 + charge * 0.07),
            );
            draw_circle_lines(
                p.x,
                p.y,
                radius,
                unit,
                Color::new(0.48, 0.81, 0.68, 0.25 + charge * 0.28),
            );
            draw_circle(
                p.x,
                p.y,
                (2. + 5. * charge).max(1.3 * unit),
                Color::new(0.74, 0.99, 0.76, 0.27 + charge * 0.66),
            );
            if view.scale * radius >= 8. {
                // Petals open in proportion to the live food budget.
                for petal in 0..5 {
                    let filled = (charge * 5. - petal as f32).clamp(0., 1.);
                    let axis = petal as f32 * std::f32::consts::TAU / 5. + index as f32 * 0.6;
                    let (y, x) = axis.sin_cos();
                    let v = vec2(x, y);
                    let q = p + v * (9. + filled * 10.);
                    let r = p + v * (3. + filled * 4.);
                    let half = vec2(-v.y, v.x) * (2. + filled * 3.);
                    draw_triangle(
                        r - half,
                        q,
                        r + half,
                        Color::new(0.52, 0.90, 0.68, 0.12 + filled * (0.57 + pulse * 0.11)),
                    );
                }
            } else {
                draw_circle(
                    p.x,
                    p.y,
                    2.5 * unit,
                    Color::new(0.75, 0.98, 0.79, 0.14 + charge * 0.65),
                );
            }
        }

        for echo in self.echoes.iter().flatten() {
            let t = (echo.age / ECHO_SECONDS).clamp(0., 1.);
            let fade = (1. - t).powi(2);
            let color = if let Some(to) = echo.to {
                let tint = Color::new(0.91, 0.66, 0.99, 0.78 * fade);
                // Only draw a connecting trace for a recorded pair with two
                // real positions; unpaired echoes never guess a second actor.
                if echo.from.distance_squared(to) > 0.1
                    && view.intersects(echo.from.min(to), echo.from.max(to))
                {
                    draw_line(
                        echo.from.x,
                        echo.from.y,
                        to.x,
                        to.y,
                        1.2 * unit,
                        Color::new(0.79, 0.54, 0.96, 0.44 * fade),
                    );
                    for phase in [(t * 2.).min(1.), (t * 1.8 - 0.17).clamp(0., 1.)] {
                        let q = echo.from.lerp(to, phase);
                        draw_circle(q.x, q.y, 2.8 * unit, tint);
                    }
                }
                tint
            } else {
                Color::new(0.68, 0.99, 0.68, 0.88 * fade)
            };
            let radius = 13. + 42. * t;
            if view.around(echo.at, radius) {
                draw_circle_lines(echo.at.x, echo.at.y, radius, 1.6 * unit, color);
            }
        }
    }
}

fn fullness(food: f32, capacity: f32) -> f32 {
    if food.is_finite() && capacity.is_finite() && capacity > 0. {
        (food / capacity).clamp(0., 1.)
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_has_bounded_and_truthful_charge() {
        assert_eq!(fullness(0., 3.), 0.);
        assert_eq!(fullness(1., 4.), 0.25);
        assert_eq!(fullness(9., 4.), 1.);
        assert_eq!(fullness(f32::NAN, 4.), 0.);
        assert_eq!(fullness(1., 0.), 0.);
    }

    #[test]
    fn pulse_and_caption_are_bounded_and_expire() {
        let mut view = WatchDisplay::default();
        let event = Event {
            kind: EventKind::Chorus,
            at: Vec2::ZERO,
            actor: 12,
            peer: Some(99),
        };
        for _ in 0..12 {
            view.observe(
                0.,
                std::slice::from_ref(&event),
                |id| (id == 12).then_some(Vec2::ONE),
                |_| None,
            );
        }
        assert_eq!(view.echoes.iter().flatten().count(), MAX_ECHOES);
        assert!(view.echoes.iter().flatten().all(|echo| echo.to.is_none()));
        assert_eq!(view.latest(), Some("Two creatures exchanged a call"));
        for _ in 0..80 {
            view.observe(0.1, &[], |_| None, |_| None);
        }
        assert_eq!(view.latest(), None);
        assert!(view.echoes.iter().all(Option::is_none));
    }

    #[test]
    fn a_chorus_link_uses_observed_positions_not_their_midpoint() {
        let mut view = WatchDisplay::default();
        let event = Event {
            kind: EventKind::Chorus,
            at: Vec2::ZERO,
            actor: 1,
            peer: Some(2),
        };
        view.observe(
            0.,
            &[event],
            |id| match id {
                1 => Some(vec2(-8., 0.)),
                2 => Some(vec2(8., 0.)),
                _ => None,
            },
            |id| match id {
                1 => Some("Mica"),
                2 => Some("Rill"),
                _ => None,
            },
        );
        assert_eq!(view.latest(), Some("Mica called to Rill"));
        let echo = view.echoes[0].unwrap();
        assert_eq!(echo.from, vec2(-8., 0.));
        assert_eq!(echo.to, Some(vec2(8., 0.)));
    }
}
