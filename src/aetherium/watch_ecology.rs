//! Bounded session-only decisions for the Aetherium watch ecosystem.
//!
//! The host owns positions, locomotion, creature identity, audio and saves.
//! This model only proposes destinations and reports actual close-range events.

use macroquad::prelude::Vec2;

const MAX_ACTORS: usize = 8;
const MAX_SITES: usize = 12;
const FEED_RADIUS: f32 = 29.;
const CHORUS_RADIUS: f32 = 74.;
const SOCIAL_RANGE: f32 = 330.;
const BITE: f32 = 0.19;
const REGROWTH: f32 = 0.065;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Site {
    pub(crate) position: Vec2,
    pub(crate) capacity: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SiteState {
    pub(crate) position: Vec2,
    pub(crate) capacity: f32,
    pub(crate) food: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ActorSample {
    pub(crate) id: u64,
    pub(crate) position: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntentKind {
    Forage,
    Gather,
    Wander,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Intent {
    pub(crate) target: Vec2,
    pub(crate) kind: IntentKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EventKind {
    Fed,
    Chorus,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Event {
    pub(crate) kind: EventKind,
    pub(crate) at: Vec2,
    pub(crate) actor: u64,
    pub(crate) peer: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
struct Actor {
    id: u64,
    position: Vec2,
    origin: Vec2,
    hunger: f32,
    feed_cooldown: f32,
    chorus_cooldown: f32,
    decision_in: f32,
    decision: u32,
    intent: Option<Intent>,
}

impl Actor {
    fn new(sample: ActorSample) -> Self {
        Self {
            id: sample.id,
            position: sample.position,
            origin: sample.position,
            hunger: 0.25 + 0.38 * phase(sample.id, 0),
            feed_cooldown: 0.,
            chorus_cooldown: 0.7 + 1.8 * phase(sample.id, 1),
            decision_in: 0.,
            decision: 0,
            intent: None,
        }
    }

    fn advance(&mut self, dt: f32) {
        self.hunger = (self.hunger + dt * 0.065).min(1.);
        self.feed_cooldown = (self.feed_cooldown - dt).max(0.);
        self.chorus_cooldown = (self.chorus_cooldown - dt).max(0.);
        self.decision_in = (self.decision_in - dt).max(0.);
    }
}

pub(crate) struct WatchEcology {
    sites: Vec<SiteState>,
    actors: Vec<Actor>,
    events: Vec<Event>,
}

fn phase(id: u64, decision: u32) -> f32 {
    let mut v = id ^ (u64::from(decision).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    v ^= v >> 30;
    v = v.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v ^= v >> 27;
    v = v.wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^= v >> 31;
    (v >> 40) as f32 / 16_777_216.
}

impl WatchEcology {
    pub(crate) fn new(sites: &[Site]) -> Self {
        let mut bounded = Vec::with_capacity(MAX_SITES);
        for s in sites {
            if !s.position.is_finite() || !s.capacity.is_finite() || s.capacity < BITE {
                continue;
            }
            if bounded
                .iter()
                .any(|p: &SiteState| p.position.distance_squared(s.position) < 24. * 24.)
            {
                continue;
            }
            let capacity = s.capacity.min(4.);
            bounded.push(SiteState {
                position: s.position,
                capacity,
                food: capacity,
            });
            if bounded.len() == MAX_SITES {
                break;
            }
        }
        Self {
            sites: bounded,
            actors: Vec::with_capacity(MAX_ACTORS),
            events: Vec::with_capacity(MAX_ACTORS * 2),
        }
    }

    /// Shallow-copy snapshot: no control over positions and no retained external reference.
    pub(crate) fn tick(&mut self, dt: f32, actors: &[ActorSample]) {
        self.events.clear();
        if !dt.is_finite() || dt < 0. {
            return;
        }
        let dt = dt.min(0.15);
        let mut received = [None; MAX_ACTORS];
        let mut count = 0;
        for sample in actors.iter().filter(|s| s.position.is_finite()) {
            let index = received[..count]
                .partition_point(|s: &Option<ActorSample>| s.is_some_and(|x| x.id < sample.id));
            if index == MAX_ACTORS || received[index].is_some_and(|s| s.id == sample.id) {
                continue;
            }
            if count < MAX_ACTORS {
                count += 1;
            }
            received.copy_within(index..count - 1, index + 1);
            received[index] = Some(*sample);
        }
        self.actors
            .retain(|a| received.iter().flatten().any(|s| s.id == a.id));
        for sample in received.into_iter().flatten() {
            if let Some(actor) = self.actors.iter_mut().find(|a| a.id == sample.id) {
                actor.position = sample.position;
            } else {
                self.actors.push(Actor::new(sample));
            }
        }
        self.actors.sort_unstable_by_key(|a| a.id);
        for actor in &mut self.actors {
            actor.advance(dt);
        }
        for site in &mut self.sites {
            site.food = (site.food + dt * REGROWTH).min(site.capacity);
        }
        if dt > 0. {
            self.feed();
            self.respond();
        }
        for i in 0..self.actors.len() {
            if self.actors[i].decision_in > 0. && self.actors[i].intent.is_some() {
                continue;
            }
            let choice = self.choose(&self.actors[i]);
            let current = &mut self.actors[i];
            current.intent = Some(choice);
            current.decision = current.decision.wrapping_add(1);
            current.decision_in = 0.70 + phase(current.id, current.decision) * 0.65;
        }
    }

    fn feed(&mut self) {
        // Prefer the hungriest arrival when a patch has only one portion left.
        let mut order = [0; MAX_ACTORS];
        let order = &mut order[..self.actors.len()];
        for (index, slot) in order.iter_mut().enumerate() {
            *slot = index;
        }
        order.sort_unstable_by(|&a, &b| {
            self.actors[b]
                .hunger
                .total_cmp(&self.actors[a].hunger)
                .then_with(|| self.actors[a].id.cmp(&self.actors[b].id))
        });
        for &i in order.iter() {
            let actor = &mut self.actors[i];
            if actor.feed_cooldown > 0. || actor.hunger < 0.30 {
                continue;
            }
            let Some(site) = self
                .sites
                .iter_mut()
                .filter(|p| {
                    p.food >= BITE
                        && p.position.distance_squared(actor.position) <= FEED_RADIUS * FEED_RADIUS
                })
                .min_by(|a, b| {
                    a.position
                        .distance_squared(actor.position)
                        .total_cmp(&b.position.distance_squared(actor.position))
                })
            else {
                continue;
            };
            site.food -= BITE;
            actor.hunger = (actor.hunger - 0.30).max(0.);
            actor.feed_cooldown = 1.25;
            actor.decision_in = 0.;
            self.events.push(Event {
                kind: EventKind::Fed,
                at: site.position,
                actor: actor.id,
                peer: None,
            });
        }
    }

    fn respond(&mut self) {
        // A call needs a real nearby partner. Both are put on cooldown, so the
        // group cannot manufacture all pair permutations every frame.
        for i in 0..self.actors.len() {
            let current = self.actors[i];
            if current.chorus_cooldown > 0. {
                continue;
            }
            let Some(j) = (i + 1..self.actors.len())
                .filter(|&j| {
                    let peer = self.actors[j];
                    peer.chorus_cooldown == 0.
                        && current.position.distance_squared(peer.position)
                            <= CHORUS_RADIUS * CHORUS_RADIUS
                })
                .min_by(|&a, &b| {
                    current
                        .position
                        .distance_squared(self.actors[a].position)
                        .total_cmp(&current.position.distance_squared(self.actors[b].position))
                })
            else {
                continue;
            };
            let peer = self.actors[j];
            for idx in [i, j] {
                let a = &mut self.actors[idx];
                a.chorus_cooldown = 4.5 + phase(a.id, a.decision) * 2.5;
                a.decision_in = 0.;
            }
            self.events.push(Event {
                kind: EventKind::Chorus,
                at: (current.position + peer.position) * 0.5,
                actor: current.id,
                peer: Some(peer.id),
            });
        }
    }

    fn choose(&self, actor: &Actor) -> Intent {
        if actor.hunger >= 0.30 {
            let score = |site: &SiteState| {
                let crowd = self
                    .actors
                    .iter()
                    .filter(|a| {
                        a.id != actor.id && a.position.distance_squared(site.position) <= 72. * 72.
                    })
                    .count() as f32;
                // Favor reachable, still-productive spots rather than stacking
                // every creature at the rich patch or oscillating on a tie.
                site.food / site.capacity * 2.2
                    - crowd * 0.62
                    - site.position.distance(actor.position) / 255.
            };
            if let Some(site) = self
                .sites
                .iter()
                .filter(|p| p.food >= BITE)
                .max_by(|a, b| score(a).total_cmp(&score(b)))
            {
                return Intent {
                    target: site.position,
                    kind: IntentKind::Forage,
                };
            }
        }
        if actor.chorus_cooldown < 1.80 {
            if let Some(peer) = self
                .actors
                .iter()
                .filter(|p| {
                    p.id != actor.id
                        && p.chorus_cooldown < 1.80
                        && p.position.distance_squared(actor.position)
                            <= SOCIAL_RANGE * SOCIAL_RANGE
                })
                .min_by(|a, b| {
                    a.position
                        .distance_squared(actor.position)
                        .total_cmp(&b.position.distance_squared(actor.position))
                })
            {
                return Intent {
                    target: actor.position.lerp(peer.position, 0.55),
                    kind: IntentKind::Gather,
                };
            }
        }
        let around = self
            .sites
            .iter()
            .min_by(|p, q| {
                p.position
                    .distance_squared(actor.position)
                    .total_cmp(&q.position.distance_squared(actor.position))
            })
            .map_or(actor.origin, |p| p.position);
        let angle = phase(actor.id, actor.decision / 4) * std::f32::consts::TAU;
        Intent {
            target: around + Vec2::new(angle.cos(), angle.sin()) * 112.,
            kind: IntentKind::Wander,
        }
    }

    pub(crate) fn intent(&self, id: u64) -> Option<Intent> {
        self.actors
            .iter()
            .find(|x| x.id == id)
            .and_then(|a| a.intent)
    }

    pub(crate) fn sites(&self) -> &[SiteState] {
        &self.sites
    }

    /// Only events caused by the latest tick, including real pairs and bites.
    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: u64, x: f32, y: f32) -> ActorSample {
        ActorSample {
            id,
            position: Vec2::new(x, y),
        }
    }

    #[test]
    fn distant_actor_can_plan_to_forage_without_a_fake_feeding_event() {
        let mut ecology = WatchEcology::new(&[Site {
            position: Vec2::new(80., 0.),
            capacity: 1.,
        }]);
        let actors = [sample(1, 0., 0.)];
        for _ in 0..20 {
            ecology.tick(0.10, &actors);
            assert!(ecology.events().is_empty());
        }
        let intent = ecology.intent(1).unwrap();
        assert_eq!(intent.kind, IntentKind::Forage);
        assert_eq!(intent.target, ecology.sites()[0].position);
        assert_eq!(ecology.sites()[0].food, 1.);
    }

    #[test]
    fn arrival_consumes_and_unvisited_food_recovers() {
        let mut ecology = WatchEcology::new(&[Site {
            position: Vec2::ZERO,
            capacity: 1.,
        }]);
        let mut feeding = 0;
        for _ in 0..25 {
            ecology.tick(0.10, &[sample(7, 0., 0.)]);
            for e in ecology.events() {
                assert_eq!(e.kind, EventKind::Fed);
                assert_eq!(e.actor, 7);
                assert_eq!(e.at, Vec2::ZERO);
                assert_eq!(e.peer, None);
                feeding += 1;
            }
        }
        assert!(feeding > 0);
        assert!(ecology.sites()[0].food < 1.);
        for _ in 0..100 {
            ecology.tick(0.10, &[]);
        }
        assert_eq!(ecology.sites()[0].food, 1.);
        assert!(ecology.intent(7).is_none());
    }

    #[test]
    fn nearby_actors_answer_once_and_then_cool_down() {
        let actors = [sample(30, 0., 0.), sample(7, 10., 0.), sample(9, 800., 0.)];
        let mut ecology = WatchEcology::new(&[]);
        let mut chorus = Vec::new();
        for _ in 0..40 {
            ecology.tick(0.10, &actors);
            chorus.extend(ecology.events().iter().copied());
        }
        assert_eq!(chorus.len(), 1);
        assert_eq!(chorus[0].kind, EventKind::Chorus);
        assert_eq!(chorus[0].actor, 7);
        assert_eq!(chorus[0].peer, Some(30));
        assert_eq!(chorus[0].at, Vec2::new(5., 0.));
        assert!(ecology.events().is_empty());
    }

    #[test]
    fn crowding_can_move_a_hungry_arrival_to_the_other_patch() {
        let mut ecology = WatchEcology::new(&[
            Site {
                position: Vec2::ZERO,
                capacity: 1.,
            },
            Site {
                position: Vec2::new(95., 0.),
                capacity: 1.,
            },
        ]);
        let actors = [
            sample(1, 30., 0.),
            sample(2, -20., 0.),
            sample(3, -18., 0.),
            sample(4, -10., 0.),
        ];
        for _ in 0..15 {
            ecology.tick(0.10, &actors);
        }
        let intent = ecology.intent(1).unwrap();
        assert_eq!(intent.kind, IntentKind::Forage);
        assert_eq!(intent.target, ecology.sites()[1].position);
    }

    #[test]
    fn bounded_snapshot_is_order_independent_and_ignores_bad_coordinates() {
        let actors: Vec<_> = (0..20).map(|id| sample(id, id as f32 * 42., 0.)).collect();
        let reversed: Vec<_> = actors.iter().copied().rev().collect();
        let mut a = WatchEcology::new(&[]);
        let mut b = WatchEcology::new(&[]);
        a.tick(0.10, &actors);
        b.tick(0.10, &reversed);
        assert_eq!(a.actors.len(), MAX_ACTORS);
        assert_eq!(a.actors.last().unwrap().id, 7);
        for id in 0..8 {
            let x = a.intent(id).unwrap();
            let y = b.intent(id).unwrap();
            assert_eq!(x.kind, y.kind);
            assert_eq!(x.target, y.target);
        }
        a.tick(0.10, &[sample(2, f32::NAN, 0.)]);
        assert!(a.actors.is_empty());
    }
}
