//! Transient waystone calls. Relative pitches carry the invitation; the visible
//! origin and real dwell supply place context. Neither suggests proof of value.
use super::{
    forest::Stone,
    waymarks::{Encounter, Waymarks},
};
use crate::individual::IndividualId;
use crate::{
    audio::SoundEngine,
    creature::{to_core, Crawler},
};
use macroquad::prelude::Vec2;
use noema_core::{
    ear_field,
    phoneme::{compose, decode, Cue, Phrase},
    turn_floor::TurnFloor,
};

pub(crate) const AUDIBLE_RADIUS: f32 = 176.;
const SPAN: f32 = 5.;
pub(crate) const SALIENCE: f32 = 10.;
// Simulated detection, not microphone decoding or an acoustic solver.
const DETECTION_FLOOR: f32 = 0.29;
const MAX_SAMPLE_STEP: f32 = 0.04;
type Positions<'a> = &'a [(IndividualId, Vec2)];

#[derive(Clone, Copy, Default, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Onset {
    #[default]
    Pending,
    Unobserved,
    Absent,
    OutOfRange,
    Sampled {
        antenna: Option<usize>,
        level: f32,
        pitch_hz: Option<f32>,
    },
}

impl Onset {
    fn pitch(self) -> Option<f32> {
        match self {
            Self::Sampled { pitch_hz, .. } => pitch_hz,
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ListenTrace {
    id: IndividualId,
    pub offsets_ms: [u16; 3],
    pub onsets: [Onset; 3],
    pub accepted: bool,
}

impl ListenTrace {
    fn decoded(self) -> Option<Cue> {
        let [a, b, c] = self.onsets;
        decode([a.pitch()?, b.pitch()?, c.pitch()?])
    }
}

struct ListeningWindow {
    call: Call,
    elapsed: f32,
    next: usize,
    listeners: [Option<ListenTrace>; 8],
}

pub(crate) fn anatomical_reception(c: &Crawler, origin: Vec2) -> ear_field::Reception {
    ear_field::sample(&c.rig, to_core(origin))
}

#[derive(Clone, Copy)]
pub(crate) struct Call {
    pub sender: IndividualId,
    pub site: u64,
    pub origin: Vec2,
    pub phrase: Phrase,
}

#[derive(Clone, Copy)]
struct Hint {
    listener: IndividualId,
    site: u64,
    left: f32,
}

#[derive(Default)]
pub(crate) struct Chorus {
    call: Option<ListeningWindow>,
    hints: [Option<Hint>; 8],
    last: [Option<ListenTrace>; 8],
}

impl Chorus {
    fn ready(&self) -> bool {
        self.call.is_none()
    }

    pub(crate) fn sound(
        &mut self,
        call: Call,
        active: Positions<'_>,
        receiver: impl Fn(IndividualId, Vec2) -> ear_field::Reception,
    ) {
        debug_assert!(self.ready());
        let mut listeners = [None; 8];
        let mut count = 0;
        for &(id, head) in active {
            if id == call.sender
                || listeners[..count]
                    .iter()
                    .flatten()
                    .any(|l: &ListenTrace| l.id == id)
            {
                continue;
            }
            let first = Self::sample_onset(head, call, 0, || receiver(id, call.origin));
            if matches!(first, Onset::OutOfRange) {
                continue;
            }
            listeners[count] = Some(ListenTrace {
                id,
                offsets_ms: [0, call.phrase.offset_ms(1), call.phrase.offset_ms(2)],
                onsets: [first, Onset::Pending, Onset::Pending],
                accepted: false,
            });
            count += 1;
            if count == listeners.len() {
                break;
            }
        }
        self.last = [None; 8];
        self.call = Some(ListeningWindow {
            call,
            elapsed: 0.,
            next: 1,
            listeners,
        });
    }

    fn sample_onset(
        head: Vec2,
        call: Call,
        note: usize,
        receiver: impl FnOnce() -> ear_field::Reception,
    ) -> Onset {
        let distance = head.distance(call.origin);
        if !(0.0..=AUDIBLE_RADIUS).contains(&distance) {
            return Onset::OutOfRange;
        }
        let r = receiver();
        if !r.gain.is_finite() || r.gain <= 0. {
            return Onset::Unobserved;
        }
        let level = r.gain * (1. - 0.68 * (distance / AUDIBLE_RADIUS));
        let hz = call.phrase.notes[note];
        Onset::Sampled {
            antenna: r.chain,
            level,
            pitch_hz: (level >= DETECTION_FLOOR && (80.0..=900.0).contains(&hz)).then_some(hz),
        }
    }

    /// Only the native completed-dwell callback can originate a place call.
    pub(crate) fn invite_on_return(
        &mut self,
        caller: &Crawler,
        event: (&Stone, u16, Encounter),
        nearby: &[(IndividualId, Vec2)],
        floor: &mut TurnFloor,
        output: (&SoundEngine, f32),
        receiver: impl Fn(IndividualId, Vec2) -> ear_field::Reception,
    ) -> Option<Call> {
        let (stone, visits, experience) = event;
        if visits <= 1 || experience != Encounter::Ease || !self.ready() {
            return None;
        }
        let phrase = compose(&caller.genome, Cue::Invite, 0.1).with_cadence(caller.voice_cadence());
        let call = Call {
            sender: caller.individual_id,
            site: stone.id,
            origin: stone.position,
            phrase,
        };
        if !nearby.iter().any(|&(who, p)| {
            who != call.sender
                && Self::sample_onset(p, call, 0, || receiver(who, call.origin))
                    .pitch()
                    .is_some()
        }) || !floor.admit(to_core(stone.position))
        {
            return None;
        }
        self.sound(call, nearby, receiver);
        output
            .0
            .tone_exchange((&caller.genome.sonic, output.1, phrase), None);
        Some(call)
    }

    pub fn advance(
        &mut self,
        dt: f32,
        book: &Waymarks,
        active: Positions<'_>,
        receiver: impl Fn(IndividualId, Vec2) -> ear_field::Reception,
    ) -> usize {
        if !dt.is_finite() || dt <= 0. {
            return 0;
        }
        for slot in &mut self.hints {
            if let Some(hint) = slot {
                hint.left -= dt;
                if hint.left <= 0. || !active.iter().any(|(who, _)| *who == hint.listener) {
                    *slot = None;
                }
            }
        }
        // The minimum onset gap is 48 ms. Never infer two poses from a single
        // oversized update or allow a disappeared caller to finish a cue.
        let Some(window) = &mut self.call else {
            return 0;
        };
        let call = window.call;
        if dt > MAX_SAMPLE_STEP || !active.iter().any(|(who, _)| *who == call.sender) {
            for trace in window.listeners.iter_mut().flatten() {
                trace.onsets[window.next..].fill(Onset::Unobserved);
            }
            self.last = window.listeners;
            self.call = None;
            return 0;
        }
        window.elapsed += dt;
        if window.elapsed < f32::from(call.phrase.offset_ms(window.next)) * 0.001 {
            return 0;
        }
        for trace in window.listeners.iter_mut().flatten() {
            trace.onsets[window.next] = active.iter().find(|(id, _)| *id == trace.id).map_or(
                Onset::Absent,
                |&(id, head)| {
                    Self::sample_onset(head, call, window.next, || receiver(id, call.origin))
                },
            );
        }
        if window.next < 2 {
            window.next += 1;
            return 0;
        }
        let mut listeners = window.listeners;
        self.call = None;
        let mut received = 0;
        if book.imprint(call.sender, call.site) > 0 {
            for trace in listeners.iter_mut().flatten() {
                let listener = trace.id;
                if trace.decoded() != Some(Cue::Invite)
                    || book.imprint(listener, call.site) <= 0
                    || self.hint(listener).is_some()
                {
                    continue;
                }
                if let Some(slot) = self.hints.iter_mut().find(|entry| entry.is_none()) {
                    *slot = Some(Hint {
                        listener,
                        site: call.site,
                        left: SPAN,
                    });
                    trace.accepted = true;
                    received += 1;
                }
            }
        }
        self.last = listeners;
        received
    }

    pub(crate) fn trace(&self, id: IndividualId) -> Option<ListenTrace> {
        self.call
            .as_ref()
            .map_or(&self.last, |window| &window.listeners)
            .iter()
            .flatten()
            .find(|trace| trace.id == id)
            .copied()
    }

    pub fn hint(&self, listener: IndividualId) -> Option<u64> {
        self.hints
            .iter()
            .flatten()
            .find(|h| h.listener == listener)
            .map(|h| h.site)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_must_complete_and_be_decoded_grounded_and_close() {
        let ids: [_; 6] = std::array::from_fn(|_| IndividualId::fresh());
        let mut book = Waymarks::default();
        let positions = ids.map(|id| (id, Vec2::ZERO));
        let mut active = positions;
        active[4].1.x = AUDIBLE_RADIUS + 1.;
        for i in [0, 1, 4, 5] {
            book.record(ids[i], 11, Encounter::Ease);
        }
        book.record(ids[3], 11, Encounter::Strain);
        let call = |notes| Call {
            sender: ids[0],
            site: 11,
            origin: Vec2::ZERO,
            phrase: Phrase {
                notes,
                spacing_ms: 128,
                swing_ms: 0,
                chamber: 0,
            },
        };
        let mut chorus = Chorus::default();
        for wrong in [Cue::Greet.encode(220.), [220., 220., f32::NAN]] {
            chorus.sound(call(wrong), &active, |_, _| ear_field::Reception::default());
            for _ in 0..9 {
                assert_eq!(
                    chorus.advance(0.03, &book, &active, |_, _| ear_field::Reception::default()),
                    0
                );
            }
        }
        chorus.sound(call(Cue::Invite.encode(248.)), &active, |_, _| {
            ear_field::Reception::default()
        });
        for _ in 0..8 {
            assert_eq!(
                chorus.advance(0.03, &book, &active, |_, _| ear_field::Reception::default()),
                0
            );
        }
        assert_eq!(
            chorus.advance(0.03, &book, &active[..5], |_, _| {
                ear_field::Reception::default()
            }),
            1
        );
        assert_eq!(
            ids.map(|id| chorus.hint(id)),
            [None, Some(11), None, None, None, None]
        );
        assert_eq!((book.imprint(ids[1], 11), book.visits(ids[1], 11)), (1, 1));
        chorus.sound(call(Cue::Invite.encode(248.)), &active[..5], |_, _| {
            ear_field::Reception::default()
        });
        for _ in 0..9 {
            assert_eq!(
                chorus.advance(0.03, &book, &active[..5], |_, _| {
                    ear_field::Reception::default()
                }),
                0,
                "no refresh"
            );
        }
        chorus.advance(SPAN, &book, &active, |_, _| ear_field::Reception::default());
        assert_eq!(chorus.hint(ids[1]), None);
    }

    #[test]
    fn sampled_antenna_controls_receipt_and_a_missed_note_cannot_be_recovered() {
        use macroquad::prelude::vec2;
        use noema_core::{microfauna::Form, Vec2 as CoreVec2};

        let sender = IndividualId::fresh();
        let mut moth = Crawler::from_microfauna(Form::Moth, 61, Vec2::ZERO);
        let id = moth.individual_id;
        let head = moth.head_pos();
        let origin = head + vec2(175., 0.);
        let mut book = Waymarks::default();
        for who in [sender, id] {
            book.record(who, 11, Encounter::Ease);
        }
        let call = Call {
            sender,
            site: 11,
            origin,
            phrase: Phrase {
                notes: Cue::Invite.encode(248.),
                spacing_ms: 100,
                swing_ms: 0,
                chamber: 0,
            },
        };
        let face = |moth: &mut Crawler, x: f32| {
            assert!(moth.rig.tendrils.iter().any(|c| c.is_antenna));
            for c in moth.rig.tendrils.iter_mut().filter(|c| c.is_antenna) {
                let root = c.nodes.first().unwrap().pos;
                c.nodes.last_mut().unwrap().pos = root + CoreVec2::new(x, 0.);
            }
            assert_eq!(moth.head_pos(), head);
        };
        let present = [(sender, origin), (id, head)];
        let out_of_range = [(sender, origin), (id, head - vec2(20., 0.))];

        // Same body, history, and head distance. Only the antenna pose at
        // an onset or the listener's presence differs between arms.
        for (first, middle, last, start_outside, middle_outside, stalled, expected) in [
            (70., 70., 70., false, false, false, 1),
            (-70., 70., 70., false, false, false, 0),
            (70., -70., 70., false, false, false, 0),
            (70., 70., -70., false, false, false, 0),
            (70., 70., 70., true, false, false, 0),
            (70., 70., 70., false, true, false, 0),
            (70., 70., 70., false, false, true, 0),
        ] {
            let mut chorus = Chorus::default();
            face(&mut moth, first);
            chorus.sound(
                call,
                if start_outside {
                    &out_of_range
                } else {
                    &present
                },
                |_, source| anatomical_reception(&moth, source),
            );
            face(&mut moth, middle);
            let mut accepted = 0;
            for _ in 0..4 {
                let dt = if stalled { 0.11 } else { 0.03 };
                accepted += chorus.advance(
                    dt,
                    &book,
                    if middle_outside {
                        &out_of_range
                    } else {
                        &present
                    },
                    |_, source| anatomical_reception(&moth, source),
                );
            }
            face(&mut moth, last);
            for _ in 0..4 {
                accepted += chorus.advance(0.03, &book, &present, |_, source| {
                    anatomical_reception(&moth, source)
                });
            }
            assert_eq!(accepted, expected);
            assert_eq!(chorus.hint(id), (expected == 1).then_some(11));
            assert_eq!((book.imprint(id, 11), book.visits(id, 11)), (1, 1));
        }
    }

    #[test]
    fn grounded_invitation_changes_real_routes_but_wrong_notes_do_not() {
        use crate::{
            aetherium::{forest::Forest, Memory},
            audio::SoundEngine,
            creature::{to_mq, Crawler},
            lexicon::LexiconEngine,
            web::KnowledgeWeb,
        };
        use macroquad::prelude::vec2;
        use noema_core::{
            aetherium::{shelter::MotionField, Region, World},
            microfauna::Form,
            phoneme::compose,
        };

        const STEP: f32 = 0.02;
        let silent = SoundEngine::disconnected(0., true);
        let base = Memory::default();
        let world = World::new(base.seed);
        let spawn = to_mq(world.landmark(Region::Expanse));
        let stones = [spawn - vec2(154., 0.), spawn + vec2(159., 0.)];
        let witness = Crawler::from_microfauna(Form::Moth, 23, stones[1]);
        let sender = witness.individual_id;
        for form in [Form::Ant, Form::Moth, Form::Centipede, Form::Spider] {
            for seed in [7, 19, 41, 71] {
                for (cue, expected) in [(None, 1), (Some(Cue::Greet), 1), (Some(Cue::Invite), 2)] {
                    let mut memory = base.clone();
                    let mut forest = Forest::study_pair(world, stones);
                    let mut c = Crawler::from_microfauna(form, seed, spawn);
                    let id = c.individual_id;
                    c.profile.age_seconds = 7.;
                    c.profile.personality.contemplation = 1.;
                    c.profile.personality.boldness = 0.05;
                    c.profile.personality.playfulness = 0.05;

                    for n in 0..2 {
                        let at = stones[n];
                        for _ in 0..34 {
                            let participants = [(id, at), (sender, at)];
                            forest.visit_with_field(
                                &participants[..n + 1],
                                STEP,
                                &mut memory,
                                |_, _| 0.9,
                                |_, _, _, _| {},
                            );
                        }
                    }
                    assert_eq!(
                        (
                            memory.waymarks.imprint(id, 1),
                            memory.waymarks.imprint(id, 2)
                        ),
                        (1, 1)
                    );
                    let mut chorus = Chorus::default();
                    if let Some(cue) = cue {
                        chorus.sound(
                            Call {
                                sender,
                                site: 2,
                                origin: stones[1],
                                phrase: compose(&witness.genome, cue, 0.1),
                            },
                            &[(id, spawn), (sender, stones[1])],
                            |_, _| ear_field::Reception::default(),
                        );
                    }
                    for _ in 0..20 {
                        chorus.advance(
                            STEP,
                            &memory.waymarks,
                            &[(id, spawn), (sender, stones[1])],
                            |_, _| ear_field::Reception::default(),
                        );
                    }
                    c.begin_study_route();
                    let mut lex = LexiconEngine::new();
                    let mut web = KnowledgeWeb::new(&mut lex);
                    let mut return_forest = Forest::study_pair(world, stones);
                    let mut arrival = None;
                    for _ in 0..180 {
                        let memory_target = c
                            .autonomy_due(STEP)
                            .then(|| {
                                memory.waymarks.nearby_with_hint(
                                    id,
                                    c.head_pos(),
                                    |n| return_forest.landmark(n),
                                    chorus.hint(id),
                                )
                            })
                            .flatten()
                            .map(|(_, p)| p);
                        c.update(
                            STEP,
                            Vec2::splat(9000.),
                            Vec2::ZERO,
                            false,
                            &mut web,
                            &mut lex,
                            &silent,
                            spawn,
                            400.,
                            MotionField::open(noema_core::Vec2::ZERO),
                            false,
                            None,
                            &[],
                            memory_target,
                        );
                        return_forest.visit(
                            &[(id, c.head_pos())],
                            STEP,
                            &mut memory,
                            |_, site, _| {
                                arrival = Some(site.id);
                            },
                        );
                        chorus.advance(
                            STEP,
                            &memory.waymarks,
                            &[(id, c.head_pos()), (sender, stones[1])],
                            |_, _| ear_field::Reception::default(),
                        );
                        if arrival.is_some() {
                            break;
                        }
                    }
                    assert_eq!(
                        arrival,
                        Some(expected),
                        "{form:?}, seed {seed}, cue {cue:?}"
                    );
                }
            }
        }
    }
}
