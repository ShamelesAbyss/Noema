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
    phoneme::{compose, decode, Cue, Phrase},
    turn_floor::TurnFloor,
};

pub(crate) const AUDIBLE_RADIUS: f32 = 176.;
const SPAN: f32 = 5.;
pub(crate) const SALIENCE: f32 = 10.;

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
    call: Option<(Call, f32)>,
    hints: [Option<Hint>; 8],
}

impl Chorus {
    fn ready(&self) -> bool {
        self.call.is_none()
    }

    fn sound(&mut self, call: Call) {
        debug_assert!(self.ready());
        self.call = Some((call, f32::from(call.phrase.offset_ms(2)) * 0.001));
    }

    fn in_range(head: Vec2, origin: Vec2) -> bool {
        head.distance_squared(origin) <= AUDIBLE_RADIUS * AUDIBLE_RADIUS
    }

    /// Only the native completed-dwell callback can originate a place call.
    pub(crate) fn invite_on_return(
        &mut self,
        caller: &Crawler,
        event: (&Stone, u16, Encounter),
        nearby: &[(IndividualId, Vec2)],
        floor: &mut TurnFloor,
        output: (&SoundEngine, f32),
    ) -> Option<Call> {
        let (stone, visits, experience) = event;
        if visits <= 1
            || experience != Encounter::Ease
            || !self.ready()
            || !nearby
                .iter()
                .any(|(who, p)| *who != caller.individual_id && Self::in_range(*p, stone.position))
            || !floor.admit(to_core(stone.position))
        {
            return None;
        }
        let phrase = compose(&caller.genome, Cue::Invite, 0.1).with_cadence(caller.voice_cadence());
        let call = Call {
            sender: caller.individual_id,
            site: stone.id,
            origin: stone.position,
            phrase,
        };
        self.sound(call);
        output
            .0
            .tone_exchange((&caller.genome.sonic, output.1, phrase), None);
        Some(call)
    }

    pub fn advance(&mut self, dt: f32, book: &Waymarks, active: &[(IndividualId, Vec2)]) -> usize {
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
        let Some((call, remaining)) = self.call.as_mut() else {
            return 0;
        };
        *remaining -= dt;
        if *remaining > 0. {
            return 0;
        }
        let call = *call;
        self.call = None;
        if decode(call.phrase.notes) != Some(Cue::Invite)
            || book.imprint(call.sender, call.site) <= 0
            || !active.iter().any(|(who, _)| *who == call.sender)
        {
            return 0;
        }
        let mut received = 0;
        for &(listener, head) in active {
            if listener == call.sender
                || !Self::in_range(head, call.origin)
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
                received += 1;
            }
        }
        received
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
            chorus.sound(call(wrong));
            assert_eq!(chorus.advance(0.5, &book, &active), 0);
        }
        chorus.sound(call(Cue::Invite.encode(248.)));
        assert_eq!(chorus.advance(0.20, &book, &active), 0);
        assert_eq!(chorus.advance(0.07, &book, &active[..5]), 1);
        assert_eq!(
            ids.map(|id| chorus.hint(id)),
            [None, Some(11), None, None, None, None]
        );
        assert_eq!((book.imprint(ids[1], 11), book.visits(ids[1], 11)), (1, 1));
        chorus.sound(call(Cue::Invite.encode(248.)));
        assert_eq!(chorus.advance(0.5, &book, &active[..5]), 0, "no refresh");
        chorus.advance(SPAN, &book, &active);
        assert_eq!(chorus.hint(ids[1]), None);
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
                        chorus.sound(Call {
                            sender,
                            site: 2,
                            origin: stones[1],
                            phrase: compose(&witness.genome, cue, 0.1),
                        });
                    }
                    for _ in 0..20 {
                        chorus.advance(STEP, &memory.waymarks, &[(id, spawn), (sender, stones[1])]);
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
