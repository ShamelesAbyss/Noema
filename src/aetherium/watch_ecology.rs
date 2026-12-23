//! Bounded watch decisions for the Aetherium watch ecosystem.
//!
//! The host owns positions, locomotion, creature identity, audio and saves.
//! This model only proposes destinations and reports actual close-range events.

use macroquad::prelude::Vec2;
use noema_core::{
    behavior::{Intent as BrainIntent, Opportunity},
    temperament::{Choice as BrainChoice, TinyBrain},
    Genome, PersonalityVector,
};

const MAX_ACTORS: usize = 8;
const MAX_REMEMBERED: usize = 32;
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
    Rest,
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

#[derive(Clone, Debug)]
struct Circuit {
    // Real NOEMA TinyBrain coefficients come from inherited anatomy genes.
    brain: TinyBrain,
    seed: u64,
    generation: u32,
    personality: PersonalityVector,
}

#[derive(Clone, Copy, Debug)]
struct Friendship {
    peer: u64,
    companionship: f32,
}

#[derive(Clone, Debug)]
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
    brain_intent: BrainIntent,
    circuit: Option<Circuit>,
    active_seconds: f64,
    remembered_food: Option<Vec2>,
    friendships: [Option<Friendship>; 3],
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
            brain_intent: BrainIntent::Drift,
            circuit: None,
            active_seconds: 0.0,
            remembered_food: None,
            friendships: [None; 3],
        }
    }

    fn sync_circuit(&mut self, genome: &Genome, personality: PersonalityVector) {
        if let Some(circuit) = &mut self.circuit {
            if (circuit.seed, circuit.generation) == (genome.seed, genome.generation) {
                circuit.personality = personality;
                return;
            }
        }
        self.circuit = Some(Circuit {
            brain: TinyBrain::from_genome(genome),
            seed: genome.seed,
            generation: genome.generation,
            personality,
        });
        self.decision_in = 0.;
    }

    fn affinity(&self, peer: u64) -> f32 {
        self.friendships
            .iter()
            .flatten()
            .find(|old| old.peer == peer)
            .map_or(0., |old| old.companionship)
    }

    fn answered(&mut self, peer: u64) {
        if let Some(old) = self
            .friendships
            .iter_mut()
            .flatten()
            .find(|old| old.peer == peer)
        {
            old.companionship = (old.companionship + 0.28).min(1.);
            return;
        }
        if let Some(slot) = self.friendships.iter_mut().min_by(|a, b| {
            a.map_or(0., |old| old.companionship)
                .total_cmp(&b.map_or(0., |old| old.companionship))
        }) {
            *slot = Some(Friendship {
                peer,
                companionship: 0.32,
            });
        }
    }

    fn advance(&mut self, dt: f32) {
        self.active_seconds += f64::from(dt);
        self.hunger = (self.hunger + dt * 0.065).min(1.);
        for friendship in &mut self.friendships {
            if let Some(pair) = friendship {
                pair.companionship -= dt * 0.011;
                if pair.companionship <= 0. {
                    *friendship = None;
                }
            }
        }
        self.feed_cooldown = (self.feed_cooldown - dt).max(0.);
        self.chorus_cooldown = (self.chorus_cooldown - dt).max(0.);
        self.decision_in = (self.decision_in - dt).max(0.);
    }
}

pub(crate) struct WatchEcology {
    sites: Vec<SiteState>,
    actors: Vec<Actor>,
    events: Vec<Event>,
    climate: [f32; MAX_SITES],
    returning: Vec<ResidentMemory>,
    grazer_ids: Option<[Option<u64>; MAX_ACTORS]>,
}

/// Only learned data is persisted; inherited circuitry is derived from the
/// restored native genome, and decisions use live sensor inputs after reopen.
#[cfg(any(target_os = "android", test))]
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Memory {
    sites: Vec<f32>,
    actors: Vec<ResidentMemory>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct ResidentMemory {
    id: u64,
    hunger: f32,
    exploration: u32,
    lived: f64,
    food: Option<[f32; 2]>,
    affinity: [Option<(u64, f32)>; 3],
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
            climate: [1.; MAX_SITES],
            returning: Vec::new(),
            grazer_ids: None,
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn set_diet(&mut self, is_grazer: impl Fn(u64) -> bool) {
        let mut ids = [None; MAX_ACTORS];
        for (slot, id) in ids
            .iter_mut()
            .zip(self.actors.iter().map(|a| a.id).filter(|&id| is_grazer(id)))
        {
            *slot = Some(id);
        }
        self.grazer_ids = Some(ids);
    }

    #[cfg(any(target_os = "android", test))]
    pub(crate) fn apply_climate(&mut self, mut fertility: impl FnMut(Vec2) -> f32) {
        for (slot, site) in self.climate.iter_mut().zip(&self.sites) {
            let v = fertility(site.position);
            *slot = if v.is_finite() { v.clamp(0., 1.) } else { 0. };
        }
    }

    #[cfg(any(target_os = "android", test))]
    pub(crate) fn memorize(&self) -> Memory {
        let mut actors = self.returning.clone();
        actors.extend(self.actors.iter().map(|a| ResidentMemory {
            id: a.id,
            hunger: a.hunger,
            exploration: a.decision,
            lived: a.active_seconds,
            food: a.remembered_food.map(|p| p.to_array()),
            affinity: a.friendships.map(|f| f.map(|f| (f.peer, f.companionship))),
        }));
        actors.truncate(MAX_REMEMBERED);
        Memory {
            sites: self.sites.iter().map(|s| s.food).collect(),
            actors,
        }
    }

    #[cfg(any(target_os = "android", test))]
    pub(crate) fn restore(&mut self, memory: Memory) -> Result<(), &'static str> {
        if memory.sites.len() != self.sites.len()
            || memory.actors.len() > MAX_REMEMBERED
            || memory
                .sites
                .iter()
                .zip(&self.sites)
                .any(|(n, s)| !n.is_finite() || !(0. ..=s.capacity).contains(n))
            || memory.actors.iter().enumerate().any(|(i, a)| {
                !a.hunger.is_finite()
                    || !(0. ..=1.).contains(&a.hunger)
                    || !a.lived.is_finite()
                    || !(0. ..=1e10).contains(&a.lived)
                    || a.food
                        .is_some_and(|p| !p.into_iter().all(|v| v.is_finite() && v.abs() <= 10000.))
                    || a.affinity.iter().flatten().any(|(peer, value)| {
                        *peer == a.id || !value.is_finite() || !(0. ..=1.).contains(value)
                    })
                    || memory.actors[..i].iter().any(|other| other.id == a.id)
            })
        {
            return Err("Invalid Biosphere resource or learned memory state");
        }
        for (site, food) in self.sites.iter_mut().zip(memory.sites) {
            site.food = food;
        }
        self.returning = memory.actors;
        Ok(())
    }

    #[cfg(test)]
    fn tick(&mut self, dt: f32, actors: &[ActorSample]) {
        self.tick_with_genetics(dt, actors, |_| None);
    }

    /// Shallow-copy snapshot: no control over positions and no retained external reference.
    /// A circuit is prepared only on entry (or a new genetic generation).
    pub(crate) fn tick_with_genetics<'a>(
        &mut self,
        dt: f32,
        actors: &[ActorSample],
        mut genetics: impl FnMut(u64) -> Option<(&'a Genome, PersonalityVector)>,
    ) {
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
        self.actors.retain(|a| {
            let near = received.iter().flatten().any(|s| s.id == a.id);
            if !near && self.returning.len() < MAX_REMEMBERED {
                self.returning.push(ResidentMemory {
                    id: a.id,
                    hunger: a.hunger,
                    exploration: a.decision,
                    lived: a.active_seconds,
                    food: a.remembered_food.map(|p| p.to_array()),
                    affinity: a.friendships.map(|f| f.map(|f| (f.peer, f.companionship))),
                });
            }
            near
        });
        for sample in received.into_iter().flatten() {
            if let Some(actor) = self.actors.iter_mut().find(|a| a.id == sample.id) {
                actor.position = sample.position;
            } else {
                let mut actor = Actor::new(sample);
                if let Some(i) = self.returning.iter().position(|old| old.id == sample.id) {
                    let old = self.returning.swap_remove(i);
                    actor.hunger = old.hunger;
                    actor.decision = old.exploration;
                    actor.active_seconds = old.lived;
                    actor.remembered_food = old.food.map(Vec2::from_array);
                    actor.friendships = old.affinity.map(|f| {
                        f.map(|(peer, companionship)| Friendship {
                            peer,
                            companionship,
                        })
                    });
                }
                self.actors.push(actor);
            }
        }
        self.actors.sort_unstable_by_key(|a| a.id);
        for actor in &mut self.actors {
            if let Some((genome, personality)) = genetics(actor.id) {
                actor.sync_circuit(genome, personality);
            }
            actor.advance(dt);
        }
        for (site, fertility) in self.sites.iter_mut().zip(self.climate) {
            // A dry plot loses its above-capacity nectar gradually instead
            // of snapping to a new state as season changes.
            let available = site.capacity * (0.13 + 0.87 * fertility);
            site.food = if site.food > available {
                (site.food - dt * 0.027 * (1. - fertility)).max(available)
            } else {
                (site.food + dt * REGROWTH * fertility).min(available)
            };
        }
        if dt > 0. {
            self.feed();
            self.respond();
        }
        for i in 0..self.actors.len() {
            if self.actors[i].decision_in > 0. && self.actors[i].intent.is_some() {
                continue;
            }
            let neural = self.neural_choice(&self.actors[i]);
            let choice = self.choose(&self.actors[i], neural);
            let current = &mut self.actors[i];
            current.intent = Some(choice);
            current.decision = current.decision.wrapping_add(1);
            current.brain_intent = neural.map_or(BrainIntent::Drift, |choice| choice.intent);
            current.decision_in = (0.70 + phase(current.id, current.decision) * 0.65)
                * neural.map_or(1., |choice| choice.dwell_scale);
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
            if self
                .grazer_ids
                .is_some_and(|ids| !ids.contains(&Some(actor.id)))
                || actor.feed_cooldown > 0.
                || actor.hunger < 0.30
            {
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
            actor.remembered_food = Some(site.position);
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
            let current = &self.actors[i];
            if current.chorus_cooldown > 0. {
                continue;
            }
            let Some(j) = (i + 1..self.actors.len())
                .filter(|&j| {
                    let peer = &self.actors[j];
                    peer.chorus_cooldown == 0.
                        && current.position.distance_squared(peer.position)
                            <= CHORUS_RADIUS * CHORUS_RADIUS
                })
                .min_by(|&a, &b| {
                    self.social_distance(current, &self.actors[a])
                        .total_cmp(&self.social_distance(current, &self.actors[b]))
                })
            else {
                continue;
            };
            let peer = &self.actors[j];
            let (first, second) = (current.id, peer.id);
            let at = (current.position + peer.position) * 0.5;
            for (idx, id) in [(i, second), (j, first)] {
                let a = &mut self.actors[idx];
                a.answered(id);
                a.chorus_cooldown = 4.5 + phase(a.id, a.decision) * 2.5;
                a.decision_in = 0.;
            }
            self.events.push(Event {
                kind: EventKind::Chorus,
                at,
                actor: first,
                peer: Some(second),
            });
        }
    }

    fn social_distance(&self, actor: &Actor, peer: &Actor) -> f32 {
        actor.position.distance(peer.position) - actor.affinity(peer.id) * 55.
    }

    fn neural_choice(&self, actor: &Actor) -> Option<BrainChoice> {
        let circuit = actor.circuit.as_ref()?;
        let peer_distance = self
            .actors
            .iter()
            .filter(|peer| peer.id != actor.id)
            .map(|peer| actor.position.distance(peer.position))
            .min_by(f32::total_cmp);
        Some(circuit.brain.choose(
            actor.active_seconds,
            circuit.personality,
            Opportunity {
                familiar_landmark: actor.remembered_food.is_some(),
                neighbor_distance: peer_distance,
                ..Opportunity::default()
            },
            actor.brain_intent,
            u64::from(actor.decision),
        ))
    }

    fn choose(&self, actor: &Actor, neural: Option<BrainChoice>) -> Intent {
        let current = neural.map(|choice| choice.intent);
        // A neural preference influences a well-fed resident; urgent hunger
        // always retains priority over its learned or inherited tendencies.
        let hunger_threshold = match current {
            None | Some(BrainIntent::Revisit) => 0.30,
            Some(BrainIntent::Socialize | BrainIntent::Rest) => 0.48,
            _ => 0.39,
        };
        if self
            .grazer_ids
            .is_none_or(|ids| ids.contains(&Some(actor.id)))
            && actor.hunger >= hunger_threshold
        {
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
                    + if actor.remembered_food == Some(site.position) {
                        0.25
                    } else {
                        0.0
                    }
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
        let sociability = actor
            .circuit
            .as_ref()
            .map_or(0.5, |c| c.personality.sociability);
        let social_gate = if current == Some(BrainIntent::Socialize) {
            2.7 + sociability * 0.8
        } else {
            1.8
        };
        if actor.chorus_cooldown < social_gate {
            if let Some(peer) = self
                .actors
                .iter()
                .filter(|p| {
                    p.id != actor.id
                        && p.chorus_cooldown < social_gate
                        && p.position.distance_squared(actor.position)
                            <= SOCIAL_RANGE * SOCIAL_RANGE
                })
                .min_by(|a, b| {
                    self.social_distance(actor, a)
                        .total_cmp(&self.social_distance(actor, b))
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
        if current == Some(BrainIntent::Rest) {
            return Intent {
                target: actor.position,
                kind: IntentKind::Rest,
            };
        }
        let angle = phase(actor.id, actor.decision / 4) * std::f32::consts::TAU;
        let fallback = Vec2::from_angle(angle);
        let heading = neural.map_or(fallback, |choice| {
            let inherited = Vec2::new(choice.heading.x, choice.heading.y).normalize_or_zero();
            (inherited * 0.55 + fallback * 0.45).normalize_or(fallback)
        });
        let radius = if current == Some(BrainIntent::Explore) {
            156.
        } else {
            112.
        };
        Intent {
            target: around + heading * radius,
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

    #[test]
    fn learned_peer_food_and_depleted_resources_survive_reopen() {
        let at = Vec2::ZERO;
        let sites = [Site {
            position: at,
            capacity: 1.,
        }];
        let mut old = WatchEcology::new(&sites);
        old.tick(0., &[sample(1, 0., 0.), sample(2, 1., 0.)]);
        let actor = &mut old.actors[0];
        actor.answered(2);
        actor.remembered_food = Some(at);
        let affinity = actor.affinity(2);
        old.sites[0].food = 0.21;
        let mut new = WatchEcology::new(&sites);
        new.restore(old.memorize()).unwrap();
        new.apply_climate(|_| 0.);
        new.tick(0., &[sample(1, 0., 0.), sample(2, 1., 0.)]);
        assert_eq!(new.actors[0].affinity(2), affinity);
        assert_eq!(new.actors[0].remembered_food, Some(at));
        assert_eq!(new.sites[0].food, 0.21);
    }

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
    fn identical_sensors_can_yield_different_choices_from_real_genomes() {
        use noema_core::microfauna::Form;
        let genomes = Form::PRISM.map(|form| form.generate(57));
        let personality = PersonalityVector::default();
        let select = |genome: &Genome, age: f64, ordinal: u32, distance: f32| {
            let mut ecology = WatchEcology::new(&[]);
            let resident = sample(7, 0., 0.);
            ecology.tick(0., &[resident, sample(8, distance, 0.)]);
            let actor = &mut ecology.actors[0];
            actor.sync_circuit(genome, personality);
            actor.active_seconds = age;
            actor.decision = ordinal;
            ecology.neural_choice(&ecology.actors[0]).unwrap()
        };
        let first = select(&genomes[0], 3., 5, 100.);
        assert_eq!(first, select(&genomes[0], 3., 5, 100.));
        assert!(genomes.iter().skip(1).any(|g| {
            let other = select(g, 3., 5, 100.);
            other.hidden != first.hidden && other.heading != first.heading
        }));
        // Within at least one shared sensory context, different anatomy
        // weights break a near-tie between straying and seeking company.
        assert!((0..40).any(|n| {
            let age = f64::from(n) * 0.7;
            let distance = 40. + (n % 8) as f32 * 37.;
            let baseline = select(&genomes[0], age, n, distance).intent;
            genomes
                .iter()
                .skip(1)
                .any(|g| select(g, age, n, distance).intent != baseline)
        }));
    }

    #[test]
    fn repeated_local_answers_change_later_social_preference() {
        let mut ecology = WatchEcology::new(&[]);
        let current = sample(1, 0., 0.);
        let friend = sample(3, 50., 0.);
        let stranger = sample(2, 20., 0.);
        ecology.tick(0., &[current, friend]);
        for _ in 0..2 {
            for actor in &mut ecology.actors {
                actor.chorus_cooldown = 0.;
            }
            ecology.respond();
        }
        ecology.tick(0., &[current, stranger, friend]);
        for actor in &mut ecology.actors {
            actor.hunger = 0.;
            actor.chorus_cooldown = 0.;
        }
        let resident = &ecology.actors[0];
        assert!(resident.affinity(3) > resident.affinity(2));
        let intent = ecology.choose(resident, None);
        assert_eq!(intent.kind, IntentKind::Gather);
        assert_eq!(intent.target, current.position.lerp(friend.position, 0.55));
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
