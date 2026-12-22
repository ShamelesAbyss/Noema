//! Touch recognition shared by the main simulation and Frontier.
use macroquad::prelude::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct CameraGesture {
    pub(crate) midpoint: Vec2,
    pub(crate) pan: Vec2,
    pub(crate) zoom: f32,
}

#[derive(Default)]
pub(crate) struct GestureFrame {
    pub(crate) camera: Option<CameraGesture>,
    pub(crate) tap: Option<Vec2>,
}

#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    start: Vec2,
    last: Vec2,
    dragging: bool,
}

#[derive(Default)]
pub(crate) struct Gestures {
    viewport: Option<(Vec2, f32)>,
    finger: Option<Finger>,
    pair: Option<(u64, u64, Vec2, f32)>,
    wait_for_release: bool,
}

fn point(t: &Touch, dpi: f32) -> Vec2 {
    t.position / dpi
}

impl Gestures {
    pub(crate) fn step(
        &mut self,
        points: &[Touch],
        viewport: Vec2,
        dpi: f32,
        enabled: bool,
        over_world: impl Fn(Vec2) -> bool,
    ) -> GestureFrame {
        let mut result = GestureFrame::default();
        let active = |t: &&Touch| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        let a = points.iter().filter(active).min_by_key(|t| t.id);
        let b = a.and_then(|a| {
            points
                .iter()
                .filter(active)
                .filter(|t| t.id != a.id)
                .min_by_key(|t| t.id)
        });
        let resized = self
            .viewport
            .replace((viewport, dpi))
            .is_some_and(|old| old != (viewport, dpi));
        if resized || !enabled {
            self.finger = None;
            self.pair = None;
            self.wait_for_release = a.is_some();
            return result;
        }
        if let (Some(a), Some(b)) = (a, b) {
            let can_join = self.pair.is_some()
                || (!self.wait_for_release
                    && (self.finger.is_some()
                        || (a.phase == TouchPhase::Started && b.phase == TouchPhase::Started)));
            self.finger = None;
            let p = point(a, dpi);
            let q = point(b, dpi);
            if can_join && over_world(p) && over_world(q) {
                let midpoint = (p + q) * 0.5;
                let distance = p.distance(q).max(8.);
                if let Some((first, second, prev, separation)) = self.pair {
                    if (a.id, b.id) == (first, second) {
                        let pan = midpoint - prev;
                        let zoom = (distance / separation).clamp(0.75, 1.33);
                        if pan != Vec2::ZERO || zoom != 1. {
                            result.camera = Some(CameraGesture {
                                midpoint,
                                pan,
                                zoom,
                            });
                        }
                    }
                }
                self.pair = Some((a.id, b.id, midpoint, distance));
            } else {
                self.pair = None;
            }
            self.wait_for_release = true;
            return result;
        }
        self.pair = None;
        if self.wait_for_release {
            self.wait_for_release = a.is_some();
            return result;
        }
        let slop = (viewport.min_element() * 0.018).clamp(7., 15.);
        if let Some(finger) = self.finger.as_mut() {
            if let Some(t) = a.filter(|t| t.id == finger.id) {
                let p = point(t, dpi);
                if !finger.dragging && p.distance(finger.start) >= slop {
                    finger.dragging = true;
                }
                if finger.dragging && p != finger.last {
                    let pan = p - finger.last;
                    finger.last = p;
                    result.camera = Some(CameraGesture {
                        midpoint: p,
                        pan,
                        zoom: 1.,
                    });
                }
            } else {
                if !finger.dragging && a.is_none() {
                    if let Some(t) = points
                        .iter()
                        .find(|t| t.id == finger.id && t.phase == TouchPhase::Ended)
                    {
                        let p = point(t, dpi);
                        if p.distance(finger.start) < slop && over_world(p) {
                            result.tap = Some(p);
                        }
                    }
                }
                self.finger = None;
            }
        }
        if self.finger.is_none() {
            if let Some(t) = a.filter(|t| t.phase == TouchPhase::Started) {
                let p = point(t, dpi);
                if over_world(p) {
                    self.finger = Some(Finger {
                        id: t.id,
                        start: p,
                        last: p,
                        dragging: false,
                    });
                } else {
                    self.wait_for_release = true;
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(id: u64, phase: TouchPhase, x: f32, y: f32) -> Touch {
        Touch {
            id,
            phase,
            position: vec2(x, y),
        }
    }

    fn step(g: &mut Gestures, t: &[Touch]) -> GestureFrame {
        g.step(t, vec2(420., 820.), 2., true, |p| p.y < 760.)
    }

    #[test]
    fn tiny_motion_taps_on_release_but_drag_never_steers() {
        let mut g = Gestures::default();
        assert!(step(&mut g, &[touch(1, TouchPhase::Started, 100., 100.)])
            .tap
            .is_none());
        assert_eq!(
            step(&mut g, &[touch(1, TouchPhase::Ended, 106., 102.)]).tap,
            Some(vec2(53., 51.))
        );
        step(&mut g, &[touch(2, TouchPhase::Started, 100., 100.)]);
        let drag = step(&mut g, &[touch(2, TouchPhase::Moved, 160., 120.)])
            .camera
            .unwrap();
        assert_eq!(drag.pan, vec2(30., 10.));
        assert!(step(&mut g, &[touch(2, TouchPhase::Ended, 100., 100.)])
            .tap
            .is_none());
    }

    #[test]
    fn pinch_tracks_midpoint_and_cannot_end_in_a_tap() {
        let mut g = Gestures::default();
        step(&mut g, &[touch(1, TouchPhase::Started, 100., 100.)]);
        step(
            &mut g,
            &[
                touch(2, TouchPhase::Started, 200., 100.),
                touch(1, TouchPhase::Stationary, 100., 100.),
            ],
        );
        let frame = step(
            &mut g,
            &[
                touch(1, TouchPhase::Moved, 90., 120.),
                touch(2, TouchPhase::Moved, 220., 120.),
            ],
        );
        let pinch = frame.camera.unwrap();
        assert_eq!(pinch.pan, vec2(2.5, 10.));
        assert_eq!(pinch.midpoint, vec2(77.5, 60.));
        assert!((pinch.zoom - 1.3).abs() < 0.001);
        assert!(step(
            &mut g,
            &[
                touch(1, TouchPhase::Ended, 90., 120.),
                touch(2, TouchPhase::Moved, 220., 120.)
            ]
        )
        .camera
        .is_none());
        assert!(step(&mut g, &[touch(2, TouchPhase::Ended, 220., 120.)])
            .tap
            .is_none());
    }

    #[test]
    fn resize_cancel_and_control_capture_do_not_leak_into_the_world() {
        let mut g = Gestures::default();
        step(&mut g, &[touch(1, TouchPhase::Started, 100., 1600.)]);
        assert!(step(&mut g, &[touch(1, TouchPhase::Moved, 100., 100.)])
            .camera
            .is_none());
        assert!(step(&mut g, &[touch(1, TouchPhase::Ended, 100., 100.)])
            .tap
            .is_none());
        step(&mut g, &[touch(2, TouchPhase::Started, 100., 100.)]);
        assert!(g
            .step(
                &[touch(2, TouchPhase::Moved, 400., 100.)],
                vec2(840., 820.),
                2.,
                true,
                |_| true
            )
            .camera
            .is_none());
        assert!(g
            .step(
                &[touch(2, TouchPhase::Ended, 400., 100.)],
                vec2(840., 820.),
                2.,
                true,
                |_| true
            )
            .tap
            .is_none());
        step(&mut g, &[touch(3, TouchPhase::Started, 100., 100.)]);
        assert!(step(&mut g, &[touch(3, TouchPhase::Cancelled, 100., 100.)])
            .tap
            .is_none());
    }
}
