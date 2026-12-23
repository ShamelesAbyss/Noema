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
    contacts: Vec<Touch>,
}

fn point(t: &Touch, dpi: f32) -> Vec2 {
    t.position / dpi
}

// Macroquad's snapshot stores only the last phase for each id. The subscriber
// retains the ordered native phases so DOWN/UP or DOWN/MOVE within a single
// frame are not lost. Register once: the public API cannot unregister.
#[cfg(target_os = "android")]
thread_local! {
    static TOUCH_SUBSCRIBER: usize = macroquad::input::utils::register_input_subscriber();
}

#[cfg(target_os = "android")]
#[derive(Default)]
struct OrderedEvents {
    touches: Vec<Touch>,
    suspended: bool,
}

#[cfg(target_os = "android")]
impl macroquad::miniquad::EventHandler for OrderedEvents {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn touch_event(&mut self, phase: macroquad::miniquad::TouchPhase, id: u64, x: f32, y: f32) {
        self.touches.push(Touch {
            id,
            phase: phase.into(),
            position: vec2(x, y),
        });
    }

    fn window_minimized_event(&mut self) {
        self.suspended = true;
    }
}

#[cfg(target_os = "android")]
fn collect_ordered_events() -> OrderedEvents {
    let mut events = OrderedEvents::default();
    TOUCH_SUBSCRIBER
        .with(|id| macroquad::input::utils::repeat_all_miniquad_input(&mut events, *id));
    events
}

// Consume the application's only subscriber on every hub frame, even while
// no camera recognizer is present. Do not carry touches across scenes.
#[cfg(target_os = "android")]
pub(crate) fn discard_android_touch_events() {
    let _ = collect_ordered_events();
}

fn merge_camera(net: &mut Option<CameraGesture>, next: CameraGesture) {
    if let Some(current) = net {
        // The camera applies translation followed by scaling at the supplied
        // midpoint. Compose the two screen-space transforms around the newer
        // midpoint instead of dropping an earlier drag or pinch.
        let zoom = current.zoom * next.zoom;
        let translation = (current.pan * current.zoom + current.midpoint * (1. - current.zoom))
            * next.zoom
            + next.pan * next.zoom
            + next.midpoint * (1. - next.zoom);
        current.pan = (translation - next.midpoint * (1. - zoom)) / zoom;
        current.midpoint = next.midpoint;
        current.zoom = zoom;
    } else {
        *net = Some(next);
    }
}

impl Gestures {
    #[cfg(target_os = "android")]
    pub(crate) fn step_android(
        &mut self,
        points: &[Touch],
        viewport: Vec2,
        dpi: f32,
        enabled: bool,
        over_world: impl Fn(Vec2) -> bool,
    ) -> GestureFrame {
        let events = collect_ordered_events();
        self.step_ordered(
            points,
            &events.touches,
            viewport,
            dpi,
            enabled && !events.suspended,
            over_world,
        )
    }

    fn step_ordered(
        &mut self,
        snapshot: &[Touch],
        events: &[Touch],
        viewport: Vec2,
        dpi: f32,
        enabled: bool,
        over_world: impl Fn(Vec2) -> bool,
    ) -> GestureFrame {
        let active = |t: &&Touch| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        // Drop the complete transition frame. A touch still held at the
        // boundary remains quarantined until up, including UI-origin drags.
        if !enabled || self.viewport != Some((viewport, dpi)) {
            self.contacts.clear();
            self.contacts
                .extend(snapshot.iter().filter(active).map(|t| Touch {
                    phase: TouchPhase::Stationary,
                    ..(*t).clone()
                }));
            self.viewport = Some((viewport, dpi));
            self.finger = None;
            self.pair = None;
            self.wait_for_release = !self.contacts.is_empty();
            return GestureFrame::default();
        }

        let mut contacts = std::mem::take(&mut self.contacts);
        let mut frame = GestureFrame::default();
        let mut moved = false;
        let mut flush = |state: &mut Self, contacts: &[Touch], cancel: bool| {
            let delta = state.step(contacts, viewport, dpi, true, &over_world);
            if cancel {
                frame = GestureFrame::default();
            } else {
                if let Some(camera) = delta.camera {
                    merge_camera(&mut frame.camera, camera);
                }
                if let Some(tap) = delta.tap {
                    frame.tap = Some(tap);
                }
            }
        };
        for event in events {
            let old = contacts.iter().position(|t| t.id == event.id);
            match event.phase {
                TouchPhase::Moved | TouchPhase::Stationary => {
                    if let Some(i) = old {
                        contacts[i] = event.clone();
                        moved = true;
                    }
                }
                TouchPhase::Started => {
                    if moved {
                        flush(self, &contacts, false);
                        moved = false;
                    }
                    // Do not steal a previously quarantined pointer when a
                    // duplicate DOWN is received for an already active id.
                    if old.is_none() {
                        contacts.push(event.clone());
                        flush(self, &contacts, false);
                        contacts.last_mut().unwrap().phase = TouchPhase::Stationary;
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    if let Some(i) = old {
                        if event.phase == TouchPhase::Ended
                            && contacts[i].position != event.position
                        {
                            contacts[i].position = event.position;
                            moved = true;
                        }
                        if moved {
                            flush(self, &contacts, false);
                            moved = false;
                        }
                        contacts[i] = event.clone();
                        flush(self, &contacts, event.phase == TouchPhase::Cancelled);
                        contacts.swap_remove(i);
                    }
                }
            }
        }
        if moved {
            flush(self, &contacts, false);
        }

        // A missed OS cancellation (focus or lifecycle loss) cannot leave a
        // phantom contact. Unknown held ids are not promoted to fresh presses.
        if snapshot.iter().filter(active).count() != contacts.len()
            || snapshot
                .iter()
                .filter(active)
                .any(|t| !contacts.iter().any(|c| c.id == t.id))
        {
            contacts.clear();
            contacts.extend(snapshot.iter().filter(active).map(|t| Touch {
                phase: TouchPhase::Stationary,
                ..(*t).clone()
            }));
            self.finger = None;
            self.pair = None;
            self.wait_for_release = !contacts.is_empty();
            frame = GestureFrame::default();
        }
        if frame.camera.is_some() {
            frame.tap = None;
        }
        self.contacts = contacts;
        frame
    }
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

    fn ordered(g: &mut Gestures, snapshot: &[Touch], events: &[Touch]) -> GestureFrame {
        g.step_ordered(snapshot, events, vec2(420., 820.), 2., true, |p| p.y < 760.)
    }

    #[test]
    fn ordered_down_and_up_in_a_single_frame_are_a_tap() {
        let mut g = Gestures::default();
        ordered(&mut g, &[], &[]);
        let down = touch(1, TouchPhase::Started, 100., 100.);
        let up = touch(1, TouchPhase::Ended, 106., 102.);
        let frame = ordered(&mut g, std::slice::from_ref(&up), &[down, up.clone()]);
        assert_eq!(frame.tap, Some(vec2(53., 51.)));
        assert!(frame.camera.is_none());
    }

    #[test]
    fn ordered_immediate_move_and_release_do_not_erase_the_down() {
        let mut g = Gestures::default();
        ordered(&mut g, &[], &[]);
        let down = touch(1, TouchPhase::Started, 100., 100.);
        let moved = touch(1, TouchPhase::Moved, 155., 120.);
        let up = touch(1, TouchPhase::Ended, 180., 120.);
        let frame = ordered(
            &mut g,
            std::slice::from_ref(&up),
            &[down, moved, up.clone()],
        );
        let pan = frame.camera.unwrap();
        assert_eq!(pan.pan, vec2(40., 10.));
        assert_eq!(pan.zoom, 1.);
        assert!(frame.tap.is_none());
    }

    #[test]
    fn ordered_batched_pinch_coalesces_motion_without_tapping() {
        let mut g = Gestures::default();
        ordered(&mut g, &[], &[]);
        let events = [
            touch(1, TouchPhase::Started, 100., 100.),
            touch(2, TouchPhase::Started, 200., 100.),
            touch(1, TouchPhase::Moved, 90., 120.),
            touch(2, TouchPhase::Moved, 220., 120.),
            touch(1, TouchPhase::Ended, 90., 120.),
            touch(2, TouchPhase::Ended, 220., 120.),
        ];
        let frame = ordered(&mut g, &events[4..], &events);
        let pinch = frame.camera.unwrap();
        assert_eq!(pinch.pan, vec2(2.5, 10.));
        assert_eq!(pinch.midpoint, vec2(77.5, 60.));
        assert!((pinch.zoom - 1.3).abs() < 0.001);
        assert!(frame.tap.is_none());
    }

    #[test]
    fn ordered_ui_cancel_and_modal_transition_never_leak_into_world() {
        let mut g = Gestures::default();
        ordered(&mut g, &[], &[]);
        let up = touch(1, TouchPhase::Ended, 100., 100.);
        let frame = ordered(
            &mut g,
            std::slice::from_ref(&up),
            &[
                touch(1, TouchPhase::Started, 100., 1600.),
                touch(1, TouchPhase::Moved, 100., 100.),
                up.clone(),
            ],
        );
        assert!(frame.camera.is_none() && frame.tap.is_none());

        let down = touch(2, TouchPhase::Started, 100., 100.);
        ordered(
            &mut g,
            std::slice::from_ref(&down),
            std::slice::from_ref(&down),
        );
        let moved = touch(2, TouchPhase::Moved, 200., 100.);
        g.step_ordered(
            std::slice::from_ref(&moved),
            std::slice::from_ref(&moved),
            vec2(420., 820.),
            2.,
            false,
            |_| true,
        );
        let moved = touch(2, TouchPhase::Moved, 400., 100.);
        let frame = ordered(
            &mut g,
            std::slice::from_ref(&moved),
            std::slice::from_ref(&moved),
        );
        assert!(frame.camera.is_none() && frame.tap.is_none());
        let up = touch(2, TouchPhase::Ended, 420., 100.);
        let frame = ordered(&mut g, std::slice::from_ref(&up), std::slice::from_ref(&up));
        assert!(frame.camera.is_none() && frame.tap.is_none());

        let stopped = touch(3, TouchPhase::Cancelled, 200., 100.);
        let frame = ordered(
            &mut g,
            std::slice::from_ref(&stopped),
            &[
                touch(3, TouchPhase::Started, 100., 100.),
                touch(3, TouchPhase::Moved, 200., 100.),
                stopped.clone(),
            ],
        );
        assert!(frame.camera.is_none() && frame.tap.is_none());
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
