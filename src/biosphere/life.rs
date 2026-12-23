//! Bounded life history for the opt-in, synthetic Biosphere.
use macroquad::prelude::Vec2;
use noema_core::{
    genome::GenomeOrigin,
    temperament::{InstinctReadout, InstinctSenses, TinyBrain},
    Genome, OrganismProfile, SpecimenBundle, SplitMix64,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Match the native game's bounded population and keep the lineage append-only.
pub(crate) const MAX_ALIVE: usize = 8;
const MAX_CAPACITY: usize = 512;
const MAX_RECORDS: usize = 4096;
const MAX_CHECKPOINT_BYTES: usize = 32 * 1024 * 1024;

fn default_capacity() -> usize {
    MAX_ALIVE
}

fn history_bound(capacity: usize) -> usize {
    (capacity * 20).clamp(160, MAX_RECORDS)
}

fn cell(position: [f32; 2]) -> (i32, i32) {
    (
        (position[0] / BREED_RADIUS).floor() as i32,
        (position[1] / BREED_RADIUS).floor() as i32,
    )
}
const MAX_ELAPSED: f64 = 365. * 24. * 60. * 60.;
const MAX_POSITION: f32 = 1_000_000.;
const MATURE: f32 = 18.;
const ELDER: f32 = 100.;
const LIFESPAN: f32 = 154.;
const BREED_RADIUS: f32 = 94.;
const BREED_DWELL: f32 = 2.8;
const BREED_COST: f32 = 0.23;
const BREED_RECOVERY: f32 = 24.;
const BIO_SEED: u64 = 0x4249_4f53_5048_4552;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Juvenile,
    Adult,
    Elder,
    Dead,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Grazer,
    Predator,
    Scavenger,
}

impl Role {
    /// Keep the recognizable founder body plans readable. For hybrid genomes,
    /// classify the inherited head and sensor adaptations, not the name.
    pub(crate) fn of(genome: &Genome) -> Self {
        use noema_core::{
            genome::{CapabilityKind, HeadMorphology},
            microfauna::Form,
        };
        if let Some(form) = Form::identify(genome) {
            return match form {
                Form::Spider | Form::Mantis | Form::Dragonfly | Form::Centipede => Self::Predator,
                Form::Beetle | Form::Ant => Self::Scavenger,
                Form::Moth | Form::Gnat => Self::Grazer,
            };
        }
        match genome.head_morphology {
            HeadMorphology::MandiblePincers | HeadMorphology::ArachnidCluster => Self::Predator,
            HeadMorphology::AcousticDish | HeadMorphology::TriProngCrown => Self::Scavenger,
            HeadMorphology::CyclopsLens
                if genome
                    .has_capability(CapabilityKind::SilkWeaver)
                    .is_some_and(|strength| strength > 0.60) =>
            {
                Self::Predator
            }
            _ => Self::Grazer,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Observation {
    /// Exactly the native `Genome::seed`, not the sound voice or a rig index.
    pub(crate) id: u64,
    pub(crate) position: Vec2,
    /// Amount actually consumed this tick; sighting a resource gives no energy.
    pub(crate) food: f32,
    /// Local environmental shelter, in the range 0 to 1.
    pub(crate) shelter: f32,
}

#[derive(Clone, Debug)]
pub(crate) enum Event {
    Born {
        id: u64,
        parents: [u64; 2],
        genome: Box<Genome>,
        position: Vec2,
    },
    Died {
        id: u64,
        position: Vec2,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub(crate) id: u64,
    pub(crate) genome: Genome,
    pub(crate) parents: Option<[u64; 2]>,
    pub(crate) position: [f32; 2],
    pub(crate) energy: f32,
    pub(crate) age: f32,
    pub(crate) born_at: f64,
    pub(crate) death: Option<f64>,
    shelter: f32,
    next_breed_at: f64,
}

impl Record {
    fn stage(&self) -> Stage {
        if self.death.is_some() {
            Stage::Dead
        } else if self.age < MATURE {
            Stage::Juvenile
        } else if self.age < ELDER {
            Stage::Adult
        } else {
            Stage::Elder
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    ids: [u64; 2],
    seconds: f32,
}

/// Only biosphere-owned state belongs in this isolated versioned envelope.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: u8,
    #[serde(default = "default_capacity")]
    capacity: usize,
    world_seed: u64,
    elapsed: f64,
    next_birth: u64,
    records: Vec<Record>,
    mating: Vec<Pair>,
}

/// Census of this world's active records, not a count of births in its history.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LivingLineages {
    pub(crate) founders: usize,
    pub(crate) descendants: usize,
    pub(crate) highest_descendant_generation: Option<u32>,
}

/// An archive's local ancestry, not the generation number of imported founders.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct HistoricalLineages {
    pub(crate) founders: usize,
    pub(crate) births: usize,
    pub(crate) deepest_local_generation: u32,
}

pub(crate) struct Life {
    state: Checkpoint,
    events: Vec<Event>,
    index: BTreeMap<u64, usize>,
    alive: Vec<usize>,
    instincts: BTreeMap<u64, Mind>,
    courtships: BTreeMap<u64, Courtship>,
}

fn point_ok(p: [f32; 2]) -> bool {
    p.into_iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_POSITION)
}

fn genome_ok(g: &Genome) -> bool {
    // Reuse NOEMA's specimen guard, but don't alter or silently migrate this
    // dedicated exact-genome checkpoint. Existing specimen files are untouched.
    let mut bundle = SpecimenBundle::new(g.clone(), OrganismProfile::new_for_genome(g, 0));
    bundle.validate_and_migrate().is_ok() && &bundle.genome == g
}

impl Life {
    pub(crate) fn new(world_seed: u64) -> Self {
        Self::with_capacity(world_seed, MAX_ALIVE)
    }

    pub(crate) fn with_capacity(world_seed: u64, max_alive: usize) -> Self {
        let capacity = max_alive.clamp(1, MAX_CAPACITY);
        Self {
            state: Checkpoint {
                schema: 1,
                capacity,
                world_seed,
                elapsed: 0.,
                next_birth: 0,
                records: Vec::with_capacity(capacity),
                mating: Vec::with_capacity(capacity / 2),
            },
            events: Vec::with_capacity(capacity),
            index: BTreeMap::new(),
            alive: Vec::with_capacity(capacity),
            instincts: BTreeMap::new(),
            courtships: BTreeMap::new(),
        }
    }

    fn append(&mut self, record: Record) {
        let i = self.state.records.len();
        self.index.insert(record.id, i);
        if record.death.is_none() {
            self.alive.push(i);
        }
        self.state.records.push(record);
    }

    pub(crate) fn capacity(&self) -> usize {
        self.state.capacity
    }

    /// Register an existing founder without modifying its genome or save.
    pub(crate) fn register(&mut self, id: u64, genome: Genome) -> Result<(), String> {
        self.register_at(id, genome, Vec2::ZERO)
    }

    pub(crate) fn register_at(
        &mut self,
        id: u64,
        genome: Genome,
        position: Vec2,
    ) -> Result<(), String> {
        if id != genome.seed || self.record(id).is_some() {
            return Err("Founder identity is duplicated or does not match its genome".into());
        }
        if !point_ok(position.to_array()) || !genome_ok(&genome) {
            return Err("Founder position or genome is outside the native bounds".into());
        }
        if self.alive_count() >= self.capacity()
            || self.records().len() >= history_bound(self.capacity())
        {
            return Err("Biosphere population or lineage capacity reached".into());
        }
        let mixed = SplitMix64::mix_u64(id ^ self.state.world_seed);
        self.append(Record {
            id,
            genome,
            parents: None,
            position: position.to_array(),
            energy: 0.82,
            age: 26. + (mixed % 30) as f32,
            born_at: self.state.elapsed,
            death: None,
            shelter: 0.0,
            next_breed_at: self.state.elapsed,
        });
        Ok(())
    }

    pub(crate) fn records(&self) -> &[Record] {
        &self.state.records
    }

    pub(crate) fn historical_lineages(&self) -> HistoricalLineages {
        // Records are append-only; checkpoint validation requires each parent
        // to precede its child. No extra lineage data is written on disk.
        let mut ranks = BTreeMap::<u64, u32>::new();
        let mut births = 0;
        let mut deepest = 0;
        for record in self.records() {
            let rank = record.parents.map_or(0, |[a, b]| {
                births += 1;
                1 + ranks[&a].max(ranks[&b])
            });
            deepest = deepest.max(rank);
            ranks.insert(record.id, rank);
        }
        HistoricalLineages {
            founders: self.records().len() - births,
            births,
            deepest_local_generation: deepest,
        }
    }

    pub(crate) fn active_records(&self) -> impl Iterator<Item = &Record> + '_ {
        self.alive.iter().map(|&i| &self.state.records[i])
    }

    pub(crate) fn living_lineages(&self) -> LivingLineages {
        let mut descendants = 0;
        let mut highest_descendant_generation = None;
        for record in self
            .active_records()
            .filter(|record| record.parents.is_some())
        {
            descendants += 1;
            highest_descendant_generation =
                highest_descendant_generation.max(Some(record.genome.generation));
        }
        LivingLineages {
            founders: self.alive_count() - descendants,
            descendants,
            highest_descendant_generation,
        }
    }

    pub(crate) fn record(&self, id: u64) -> Option<&Record> {
        self.index.get(&id).map(|&i| &self.state.records[i])
    }

    pub(crate) fn role(&self, id: u64) -> Option<Role> {
        self.record(id).map(|r| Role::of(&r.genome))
    }

    /// External trophic actions must first prove contact, availability and
    /// other gameplay rules. Returns actual signed transfer, never the ask.
    /// Exhausted prey dies on the next tick before it can feed again.
    pub(crate) fn adjust_energy(&mut self, id: u64, delta: f32) -> Option<f32> {
        if !delta.is_finite() {
            return None;
        }
        let i = *self.index.get(&id)?;
        let r = &mut self.state.records[i];
        if r.death.is_some() {
            return None;
        }
        if r.energy == 0. {
            return None;
        }
        let before = r.energy;
        r.energy = (before + delta.clamp(-0.25, 0.25)).clamp(0., 1.);
        let applied = r.energy - before;
        if r.energy < 0.63 {
            self.state.mating.retain(|p| !p.ids.contains(&id));
        }
        Some(applied)
    }

    pub(crate) fn stage(&self, id: u64) -> Option<Stage> {
        self.record(id).map(Record::stage)
    }

    pub(crate) fn growth(&self, id: u64) -> Option<f32> {
        let r = self.record(id)?;
        Some(0.48 + (r.age / MATURE).clamp(0., 1.) * 0.52)
    }

    pub(crate) fn alive_count(&self) -> usize {
        self.alive.len()
    }

    pub(crate) fn elapsed(&self) -> f64 {
        self.state.elapsed
    }

    pub(crate) fn world_seed(&self) -> u64 {
        self.state.world_seed
    }

    pub(crate) fn events(&self) -> &[Event] {
        &self.events
    }

    pub(crate) fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&self.state)
    }

    pub(crate) fn from_json(text: &str) -> Result<Self, String> {
        if text.len() > MAX_CHECKPOINT_BYTES {
            return Err("Biosphere checkpoint exceeds its byte limit".into());
        }
        let state: Checkpoint =
            serde_json::from_str(text).map_err(|e| format!("Invalid biosphere checkpoint: {e}"))?;
        if state.schema != 1
            || !(0.0..=MAX_ELAPSED).contains(&state.elapsed)
            || !(1..=MAX_CAPACITY).contains(&state.capacity)
            || state.records.len() > history_bound(state.capacity)
            || state.records.iter().filter(|r| r.death.is_none()).count() > state.capacity
            || state.mating.len() > state.capacity / 2
            || state.next_birth > history_bound(state.capacity) as u64
        {
            return Err("Unsupported or unbounded biosphere checkpoint".into());
        }
        let records = &state.records;
        let mut birth_count = 0u64;
        let mut index = BTreeMap::<u64, usize>::new();
        let mut alive = Vec::with_capacity(state.capacity);
        for (i, r) in records.iter().enumerate() {
            if r.id != r.genome.seed
                || index.contains_key(&r.id)
                || !point_ok(r.position)
                || !(0.0..=1.0).contains(&r.energy)
                || !(0.0..=LIFESPAN).contains(&r.age)
                || !(0.0..=state.elapsed).contains(&r.born_at)
                || !(r.born_at..=(state.elapsed + f64::from(BREED_RECOVERY)))
                    .contains(&r.next_breed_at)
                || !(0.0..=1.0).contains(&r.shelter)
                || r.death
                    .is_some_and(|t| !(r.born_at..=state.elapsed).contains(&t))
                || (r.death.is_none() && r.age >= LIFESPAN)
                || !genome_ok(&r.genome)
            {
                return Err("Invalid or duplicate resident in biosphere checkpoint".into());
            }
            if let Some([a, b]) = r.parents {
                birth_count += 1;
                let lookup = |id| {
                    index.get(&id).map(|&i| &records[i]).filter(|old| {
                        old.born_at <= r.born_at && old.death.is_none_or(|d| d > r.born_at)
                    })
                };
                let both = lookup(a).zip(lookup(b));
                if a >= b
                    || !both.is_some_and(|(pa, pb)| {
                        !related(pa, pb)
                            && r.genome.generation
                                == pa
                                    .genome
                                    .generation
                                    .max(pb.genome.generation)
                                    .saturating_add(1)
                    })
                    || !matches!(r.genome.origin, GenomeOrigin::Crossbred { parent_a, parent_b }
                    if parent_a == a && parent_b == b)
                {
                    return Err("Invalid biosphere ancestry".into());
                }
            }
            index.insert(r.id, i);
            if r.death.is_none() {
                alive.push(i);
            }
        }
        let mut pair_members = Vec::with_capacity(state.capacity);
        if birth_count != state.next_birth
            || state.mating.iter().any(|p| {
                let [a, b] = p.ids;
                let valid = a < b
                    && (0.0..BREED_DWELL).contains(&p.seconds)
                    && !pair_members.contains(&a)
                    && !pair_members.contains(&b)
                    && p.ids.into_iter().all(|id| {
                        index.get(&id).is_some_and(|&i| {
                            let r = &records[i];
                            r.stage() == Stage::Adult
                                && r.shelter >= 0.28
                                && r.energy >= 0.63
                                && state.elapsed >= r.next_breed_at
                        })
                    });
                pair_members.extend(p.ids);
                !valid
            })
        {
            return Err("Invalid biosphere encounter or birth counter".into());
        }
        Ok(Self {
            events: Vec::with_capacity(state.capacity),
            state,
            index,
            alive,
            instincts: BTreeMap::new(),
            courtships: BTreeMap::new(),
        })
    }

    pub(crate) fn tick(&mut self, dt: f32, observations: &[Observation]) {
        self.tick_with_metabolism(dt, observations, |_| 1.);
    }

    pub(crate) fn tick_with_metabolism(
        &mut self,
        dt: f32,
        observations: &[Observation],
        mut multiplier: impl FnMut(u64) -> f32,
    ) {
        self.events.clear();
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let dt = dt.min(0.15);
        let now = (self.state.elapsed + f64::from(dt)).min(MAX_ELAPSED);
        self.state.elapsed = now;
        let mut fresh = BTreeMap::new();
        for o in observations
            .iter()
            .take(self.capacity())
            .filter(|o| point_ok(o.position.to_array()))
        {
            fresh.entry(o.id).or_insert(o);
        }
        for &i in &self.alive {
            let r = &mut self.state.records[i];
            if r.energy == 0. {
                r.death = Some(now);
                self.events.push(Event::Died {
                    id: r.id,
                    position: Vec2::from_array(r.position),
                });
                continue;
            }
            let observed = fresh.get(&r.id).copied();
            r.shelter = observed
                .filter(|o| o.shelter.is_finite())
                .map_or(0., |o| o.shelter.clamp(0., 1.));
            if let Some(o) = observed {
                r.position = o.position.to_array();
                if o.food.is_finite() {
                    r.energy = (r.energy + o.food.clamp(0., 1.) * 0.42).min(1.);
                }
            }
            let metabolism = match r.stage() {
                Stage::Juvenile => 0.010,
                Stage::Adult => 0.0063,
                Stage::Elder => 0.0085,
                Stage::Dead => 0.,
            };
            let basal = multiplier(r.id);
            let basal = if basal.is_finite() {
                basal.clamp(0.75, 1.25)
            } else {
                1.
            };
            r.energy = (r.energy - dt * metabolism * basal * (1.15 - 0.42 * r.shelter)).max(0.);
            r.age = (r.age + dt).min(LIFESPAN);
            if r.age >= LIFESPAN || r.energy == 0. {
                r.death = Some(now);
                self.events.push(Event::Died {
                    id: r.id,
                    position: Vec2::from_array(r.position),
                });
            }
        }
        self.alive
            .retain(|&i| self.state.records[i].death.is_none());
        for event in &self.events {
            if let Event::Died { id, .. } = event {
                self.instincts.remove(id);
                if let Some(pair) = self.courtships.remove(id) {
                    self.courtships.remove(&pair.partner);
                }
            }
        }
        self.breed(dt, &fresh);
    }

    fn breed(&mut self, dt: f32, observations: &BTreeMap<u64, &Observation>) {
        let room = (self.capacity() - self.alive_count())
            .min(history_bound(self.capacity()) - self.records().len());
        if room == 0 {
            self.state.mating.clear();
            return;
        }
        let now = self.state.elapsed;
        let mut adults = self
            .alive
            .iter()
            .copied()
            .filter(|&i| {
                let r = &self.state.records[i];
                r.stage() == Stage::Adult
                    && r.energy >= 0.63
                    && r.shelter >= 0.28
                    && now >= r.next_breed_at
                    && observations.contains_key(&r.id)
                    && self.tactic(r.id).is_none_or(|t| {
                        !matches!(
                            t.mode,
                            TacticMode::Flee | TacticMode::Pursue | TacticMode::Stalk
                        )
                    })
            })
            .collect::<Vec<_>>();
        if adults.len() < 2 {
            self.state.mating.clear();
            return;
        }
        adults.sort_unstable_by_key(|&i| self.state.records[i].id);
        let mut grid = BTreeMap::<(i32, i32), Vec<usize>>::new();
        for (local, &i) in adults.iter().enumerate() {
            grid.entry(cell(self.state.records[i].position))
                .or_default()
                .push(local);
        }
        let old = self
            .state
            .mating
            .iter()
            .map(|p| (p.ids, p.seconds))
            .collect::<BTreeMap<_, _>>();
        let mut used = vec![false; adults.len()];
        let mut next = Vec::with_capacity(adults.len() / 2);
        let mut births = Vec::with_capacity(room.min(adults.len() / 2));
        for (i, &a) in adults.iter().enumerate() {
            if used[i] {
                continue;
            }
            let x = &self.state.records[a];
            let x_pos = Vec2::from_array(x.position);
            let (cx, cy) = cell(x.position);
            let mut best = None::<(f32, usize)>;
            for gx in cx - 1..=cx + 1 {
                for gy in cy - 1..=cy + 1 {
                    for &j in grid.get(&(gx, gy)).into_iter().flatten() {
                        if j <= i || used[j] {
                            continue;
                        }
                        let y = &self.state.records[adults[j]];
                        let dist = x_pos.distance(Vec2::from_array(y.position));
                        let focused_on =
                            |from, to| self.tactic(from).is_some_and(|t| t.target == Some(to));
                        if dist > BREED_RADIUS
                            || related(x, y)
                            || focused_on(x.id, y.id)
                            || focused_on(y.id, x.id)
                        {
                            continue;
                        }
                        let rank = dist
                            - if old.contains_key(&[x.id, y.id]) {
                                BREED_RADIUS
                            } else {
                                0.
                            };
                        if best.is_none_or(|(r, k)| rank < r || (rank == r && j < k)) {
                            best = Some((rank, j));
                        }
                    }
                }
            }
            let Some((_, j)) = best else { continue };
            used[i] = true;
            used[j] = true;
            let b = adults[j];
            let ids = [x.id, self.state.records[b].id];
            let seconds = old.get(&ids).copied().unwrap_or(0.) + dt;
            if seconds >= BREED_DWELL && births.len() < room {
                births.push((a, b));
            } else {
                next.push(Pair {
                    ids,
                    seconds: seconds.min(BREED_DWELL - 0.001),
                });
            }
        }
        self.state.mating = next;
        for (a, b) in births {
            let x = &self.state.records[a];
            let y = &self.state.records[b];
            let parents = [x.id, y.id];
            let base = self.state.world_seed
                ^ BIO_SEED
                ^ self.state.next_birth.rotate_left(19)
                ^ x.id.rotate_left(7)
                ^ y.id.rotate_right(13);
            let id = (0..=MAX_RECORDS)
                .map(|i| SplitMix64::mix_u64(base.wrapping_add(i as u64)))
                .find(|&id| self.record(id).is_none())
                .expect("More distinct candidates than bounded resident records");
            let genome = Genome::crossbreed(&x.genome, &y.genome, id);
            let position = (Vec2::from_array(x.position) + Vec2::from_array(y.position)) * 0.5
                + Vec2::new(7., -7.);
            for i in [a, b] {
                self.state.records[i].energy -= BREED_COST;
                self.state.records[i].next_breed_at = now + f64::from(BREED_RECOVERY);
            }
            self.state.next_birth += 1;
            self.append(Record {
                id,
                genome: genome.clone(),
                parents: Some(parents),
                position: position.to_array(),
                energy: BREED_COST * 2.,
                age: 0.,
                born_at: now,
                death: None,
                shelter: 0.,
                next_breed_at: now + f64::from(MATURE),
            });
            self.events.push(Event::Born {
                id,
                parents,
                genome: Box::new(genome),
                position,
            });
        }
    }
}

fn related(a: &Record, b: &Record) -> bool {
    a.parents.is_some_and(|p| p.contains(&b.id))
        || b.parents.is_some_and(|p| p.contains(&a.id))
        || a.parents
            .zip(b.parents)
            .is_some_and(|(x, y)| x.iter().any(|id| y.contains(id)))
}

/// A simultaneous snapshot, independent of whether a resident has a rendered rig.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrophicSample {
    pub(crate) id: u64,
    pub(crate) position: Vec2,
    pub(crate) cover: f32,
    pub(crate) water: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TacticMode {
    Scout,
    Stalk,
    Pursue,
    Flee,
    Hiding,
    Recover,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tactic {
    pub(crate) mode: TacticMode,
    pub(crate) goal: Option<Vec2>,
    pub(crate) speed: f32,
    pub(crate) target: Option<u64>,
    pub(crate) readout: InstinctReadout,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Catch {
    pub(crate) hunter: u64,
    pub(crate) prey: u64,
    pub(crate) energy: f32,
    pub(crate) gained: f32,
}

struct Mind {
    brain: TinyBrain,
    alarm: f32,
    contact: f32,
    cooldown: f32,
    rush_seconds: f32,
    rush_recovery: f32,
    tactic: Option<Tactic>,
}

#[derive(Clone, Copy)]
struct Courtship {
    partner: u64,
    nest: Vec2,
    long_route: bool,
}

type Perception = BTreeMap<u64, (usize, TrophicSample, Role)>;

const RENDEZVOUS_RADIUS: f32 = 185.;
const DESCENDANT_RENDEZVOUS_RADIUS: f32 = 540.;
const COURTSHIP_CELL: f32 = 192.;
const MAX_NEST_CANDIDATES: usize = 4;
const MAX_ROUTE_PROBE_GAP: f32 = 32.;
const NEST_COVER: f32 = 0.37;

const REFUGE: f32 = 0.64;
const SIGHT: f32 = 230.;
const CONTACT: f32 = 32.;

fn sight_cell(position: Vec2, predator: bool) -> (i32, i32, bool) {
    // Power-of-two width safely exceeds the f32 sight radius, including
    // roundoff right on a circle or cell boundary.
    let at = (position / 256.).floor().as_ivec2();
    (at.x, at.y, predator)
}
fn courtship_cell(position: Vec2) -> (i32, i32) {
    let at = (position / COURTSHIP_CELL).floor().as_ivec2();
    (at.x, at.y)
}

fn dry_approach(from: Vec2, nest: Vec2, refuge: &mut impl FnMut(Vec2) -> Option<f32>) -> bool {
    // The nest is checked separately. Probe the route at bounded intervals;
    // a known flooded/invalid sample vetoes a direct approach.
    let steps = (from.distance(nest) / MAX_ROUTE_PROBE_GAP).ceil().max(1.) as u32;
    (0..steps).all(|i| refuge(from.lerp(nest, i as f32 / steps as f32)).is_some_and(f32::is_finite))
}

const ESCAPE_DIRECTIONS: [(f32, f32); 5] = [(1., 0.), (0.7, 0.7), (0.7, -0.7), (0., 1.), (0., -1.)];

/// Sound/visibility, not a hard predator flag: motion state, movement
/// phenotype, and the hunter's own cover all change detection range.
fn grazer_signal(distance: f32, cover: f32, speed: f32, gait: TacticMode) -> f32 {
    let loudness = match gait {
        TacticMode::Stalk => 0.43,
        TacticMode::Pursue => 1.,
        TacticMode::Scout => 0.62,
        _ => 0.58,
    };
    let stride = 0.83 + 0.17 * speed.clamp(0.55, 1.45);
    let horizon = 60. + 170. * loudness * stride * (1. - cover01(cover) * 0.48);
    (1. - distance / horizon).clamp(0., 1.)
}

fn cover01(x: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0., 1.)
    } else {
        // Missing data cannot make a contact attack legal.
        1.
    }
}

impl Life {
    pub(crate) fn tactic(&self, id: u64) -> Option<Tactic> {
        self.instincts.get(&id)?.tactic
    }

    /// Travel advice only, never an extra breeding/mating entry. The pair
    /// still needs live sheltered contact, energy and time in `breed`.
    pub(crate) fn courtship_goal(&self, id: u64) -> Option<Vec2> {
        let pair = self.courtships.get(&id)?;
        let alive = |id| {
            self.record(id)
                .is_some_and(|r| r.death.is_none() && r.energy >= 0.63)
        };
        (alive(id) && alive(pair.partner)).then_some(pair.nest)
    }

    fn plan_courtship(
        &mut self,
        sensed: &Perception,
        refuge: &mut impl FnMut(Vec2) -> Option<f32>,
    ) {
        if self.alive_count() >= self.capacity()
            || self.records().len() >= history_bound(self.capacity())
        {
            self.courtships.clear();
            return;
        }
        let previous = std::mem::take(&mut self.courtships);
        let ready = |record: &Record| {
            record.stage() == Stage::Adult
                && record.energy >= 0.65
                && self.state.elapsed >= record.next_breed_at
                && self
                    .tactic(record.id)
                    .is_none_or(|t| t.target.is_none() && matches!(t.mode, TacticMode::Scout))
        };
        let mut adults = BTreeMap::<_, Vec<_>>::new();
        let mut descendants = BTreeMap::<_, Vec<_>>::new();
        let mut eligible = Vec::new();
        for &(i, sample, _) in sensed.values() {
            if !sample.water && ready(&self.state.records[i]) {
                let cell = courtship_cell(sample.position);
                adults.entry(cell).or_default().push((i, sample));
                if self.state.records[i].parents.is_some() {
                    descendants.entry(cell).or_default().push((i, sample));
                }
                eligible.push((i, sample));
            }
        }
        let nest_quality = |cover: f32| cover.is_finite() && cover.clamp(0., 1.) >= NEST_COVER;
        let dwelling: BTreeSet<_> = self.state.mating.iter().map(|pair| pair.ids).collect();
        let mut plans = BTreeMap::new();
        // Resolve every local candidate first. A distant plan must not take
        // an otherwise viable nearby partner away from someone else.
        for radius in [RENDEZVOUS_RADIUS, DESCENDANT_RENDEZVOUS_RADIUS] {
            let remote = radius > RENDEZVOUS_RADIUS;
            if remote && descendants.is_empty() {
                break;
            }
            let reach = (radius / COURTSHIP_CELL).ceil() as i32;
            for &(i, a) in &eligible {
                if plans.contains_key(&a.id) {
                    continue;
                }
                let a_record = &self.state.records[i];
                let grid = if remote && a_record.parents.is_none() {
                    &descendants
                } else {
                    &adults
                };
                let (cx, cy) = courtship_cell(a.position);
                let candidates = (cx - reach..=cx + reach).flat_map(|x| {
                    (cy - reach..=cy + reach)
                        .flat_map(move |y| grid.get(&(x, y)).into_iter().flatten())
                });
                let mut shortlist = Vec::<(f32, u64, Vec2)>::with_capacity(MAX_NEST_CANDIDATES);
                for &(j, b) in candidates {
                    let squared = a.position.distance_squared(b.position);
                    let b_record = &self.state.records[j];
                    if b.id <= a.id
                        || plans.contains_key(&b.id)
                        || squared > radius * radius
                        || (remote && squared <= RENDEZVOUS_RADIUS * RENDEZVOUS_RADIUS)
                        || related(a_record, b_record)
                    {
                        continue;
                    }
                    let persistent = previous.get(&a.id).is_some_and(|p| p.partner == b.id);
                    let dwell = dwelling.contains(&[a.id, b.id]);
                    let rank = squared.sqrt()
                        - if dwell {
                            190.
                        } else if persistent {
                            85.
                        } else {
                            0.
                        };
                    // Keep only the best few ranks even in a dense cell.
                    let place = shortlist.partition_point(|&(r, id, _)| {
                        r.total_cmp(&rank).then(id.cmp(&b.id)).is_lt()
                    });
                    if place < MAX_NEST_CANDIDATES {
                        if shortlist.len() == MAX_NEST_CANDIDATES {
                            shortlist.pop();
                        }
                        shortlist.insert(place, (rank, b.id, b.position));
                    }
                }
                for (_, partner, position) in shortlist {
                    let between = a.position.lerp(position, 0.5);
                    let direction = (position - a.position).normalize_or_zero();
                    let side = Vec2::new(-direction.y, direction.x);
                    let last = previous.get(&a.id).filter(|p| p.partner == partner);
                    let long_route = remote || last.is_some_and(|p| p.long_route);
                    let locations = last.map(|p| p.nest).into_iter().chain([
                        between,
                        between + side * 35.,
                        between - side * 35.,
                        a.position.lerp(position, 0.27),
                        a.position.lerp(position, 0.73),
                    ]);
                    let goal = locations
                        .filter(|p| p.distance_squared(between) <= 70. * 70.)
                        .find(|&p| {
                            refuge(p).is_some_and(nest_quality)
                                && if long_route {
                                    dry_approach(a.position, p, refuge)
                                        && dry_approach(position, p, refuge)
                                } else {
                                    refuge(a.position.lerp(p, 0.5)).is_some()
                                        && refuge(position.lerp(p, 0.5)).is_some()
                                }
                        });
                    if let Some(nest) = goal {
                        plans.insert(
                            a.id,
                            Courtship {
                                partner,
                                nest,
                                long_route,
                            },
                        );
                        plans.insert(
                            partner,
                            Courtship {
                                partner: a.id,
                                nest,
                                long_route,
                            },
                        );
                        break;
                    }
                }
            }
        }
        self.courtships = plans;
    }

    /// Update everyone perceptually before applying a single strike per victim.
    /// No new fields enter the checkpoint: an opened world cannot resume an old
    /// attack mid-strike, and its existing genomes are not regenerated.
    #[cfg(test)]
    pub(crate) fn advance_trophic(
        &mut self,
        dt: f32,
        samples: &[TrophicSample],
        refuge: impl FnMut(Vec2) -> Option<f32>,
    ) -> Vec<Catch> {
        self.advance_trophic_with_diet(dt, samples, refuge, |_, role| role, |_, _| true)
    }

    pub(crate) fn advance_trophic_with_diet(
        &mut self,
        dt: f32,
        samples: &[TrophicSample],
        mut refuge: impl FnMut(Vec2) -> Option<f32>,
        current_role: impl Fn(u64, Role) -> Role,
        can_take_prey: impl Fn(u64, u64) -> bool,
    ) -> Vec<Catch> {
        if !dt.is_finite() || dt <= 0. {
            return Vec::new();
        }
        let dt = dt.min(0.25);
        let sensed: Perception = samples
            .iter()
            .take(self.capacity())
            .filter(|s| point_ok(s.position.to_array()))
            .filter_map(|s| {
                let i = *self.index.get(&s.id)?;
                let r = &self.state.records[i];
                (r.death.is_none() && r.energy > 0.)
                    .then(|| (s.id, (i, *s, current_role(s.id, Role::of(&r.genome)))))
            })
            .collect();
        // A withheld/invalid sample revokes its old steering and contact.
        for (id, mind) in &mut self.instincts {
            if !sensed.contains_key(id) {
                mind.tactic = None;
                mind.contact = 0.;
                mind.alarm = (mind.alarm - dt * 0.18).max(0.);
                mind.cooldown = (mind.cooldown - dt).max(0.);
                mind.rush_seconds = 0.;
                mind.rush_recovery = (mind.rush_recovery - dt).max(0.);
            }
        }
        // All prey hear the prior gait; ID order cannot change which noises
        // they hear in a simultaneous decision.
        let gaits: BTreeMap<_, _> = self
            .instincts
            .iter()
            .filter_map(|(&id, m)| m.tactic.map(|t| (id, t.mode)))
            .collect();
        // The 3×3 neighboring cells cover the full sight circle, even
        // at negative coordinates. Separate the role lanes to skip actors
        // that could not be perceived as quarry or threat.
        let mut local = BTreeMap::<_, Vec<_>>::new();
        for &(i, sample, role) in sensed.values() {
            if role != Role::Scavenger {
                local
                    .entry(sight_cell(sample.position, role == Role::Predator))
                    .or_default()
                    .push((i, sample));
            }
        }
        let mut queued = Vec::new();
        for (&id, &(i, me, role)) in &sensed {
            if role == Role::Scavenger {
                continue;
            }
            let record = &self.state.records[i];
            let hunger = (1. - record.energy).clamp(0., 1.);
            let mine_cover = cover01(me.cover);
            let mind = self.instincts.entry(id).or_insert_with(|| Mind {
                brain: TinyBrain::from_genome(&record.genome),
                alarm: 0.,
                contact: 0.,
                cooldown: 0.,
                rush_seconds: 0.,
                rush_recovery: 0.,
                tactic: None,
            });
            mind.cooldown = (mind.cooldown - dt).max(0.);
            mind.rush_seconds = (mind.rush_seconds - dt).max(0.);
            mind.rush_recovery = (mind.rush_recovery - dt).max(0.);
            let prev = mind.tactic;
            let mut nearest: Option<(TrophicSample, f32, f32, f32)> = None;
            let hunting = role == Role::Predator;
            let (cx, cy, _) = sight_cell(me.position, hunting);
            let nearby = (cx - 1..=cx + 1).flat_map(|x| {
                let local = &local;
                (cy - 1..=cy + 1)
                    .flat_map(move |y| local.get(&(x, y, !hunting)).into_iter().flatten())
            });
            for &(j, other) in nearby {
                let other_record = &self.state.records[j];
                let squared = me.position.distance_squared(other.position);
                if squared > SIGHT * SIGHT {
                    continue;
                }
                let dist = squared.sqrt();
                let (rank, signal) = if hunting {
                    if other.water || cover01(other.cover) >= REFUGE || !can_take_prey(id, other.id)
                    {
                        continue;
                    }
                    (
                        dist + cover01(other.cover) * 83.
                            - (1. - other_record.energy) * 33.
                            - if prev.is_some_and(|p| p.target == Some(other.id)) {
                                24.
                            } else {
                                0.
                            },
                        (1. - dist / SIGHT).clamp(0., 1.),
                    )
                } else {
                    if other.water
                        || !can_take_prey(other.id, id)
                        || other_record.energy > 0.89
                        || other_record.stage() == Stage::Juvenile
                    {
                        continue;
                    }
                    let signal = grazer_signal(
                        dist,
                        other.cover,
                        other_record.genome.speed_mul,
                        gaits.get(&other.id).copied().unwrap_or(TacticMode::Scout),
                    );
                    if signal <= 0. {
                        continue;
                    }
                    ((1. - signal) * SIGHT + other_record.energy * 36., signal)
                };
                if nearest.is_none_or(|(previous, _, r, _)| {
                    rank < r || (rank == r && other.id < previous.id)
                }) {
                    nearest = Some((other, dist, rank, signal));
                }
            }
            let nearby = nearest.map_or(0., |(_, _, _, signal)| signal);
            let threat = if role == Role::Grazer { nearby } else { 0. };
            mind.alarm = threat.max((mind.alarm - dt * 0.17).max(0.));
            let output = mind.brain.instinct(InstinctSenses {
                hunger,
                threat,
                quarry: if role == Role::Predator { nearby } else { 0. },
                refuge: mine_cover,
                alarm_memory: mind.alarm,
            });
            let mut tactic = Tactic {
                mode: TacticMode::Scout,
                goal: None,
                speed: 1.,
                target: None,
                readout: output,
            };
            if role == Role::Predator {
                if mind.cooldown > 0. {
                    tactic.mode = TacticMode::Recover;
                    tactic.speed = 0.67;
                    mind.contact = 0.;
                } else if let Some((prey, dist, _, _)) = nearest
                    .filter(|_| !me.water && hunger > 0.19 && record.stage() != Stage::Juvenile)
                {
                    tactic.target = Some(prey.id);
                    let chase = dist < 74. + output.drive * 73.;
                    tactic.mode = if chase {
                        TacticMode::Pursue
                    } else {
                        TacticMode::Stalk
                    };
                    if chase && dist <= 63. && record.energy > 0.22 && mind.rush_recovery == 0. {
                        mind.rush_seconds = 2.9 + output.drive * 0.9;
                        mind.rush_recovery = 8.2;
                    }
                    let prey_stride = self.state.records[self.index[&prey.id]].genome.speed_mul;
                    let stride_edge = (record.genome.speed_mul - prey_stride).clamp(-0.4, 0.4);
                    tactic.speed = if chase {
                        if mind.rush_seconds > 0. {
                            1.97 + output.drive * 0.21 + stride_edge * 0.17
                        } else {
                            1.19 + output.drive * 0.30 + stride_edge * 0.15
                        }
                    } else {
                        0.79
                    };
                    let approach = (prey.position - me.position).normalize_or_zero();
                    let towards = if chase {
                        prey.position
                    } else {
                        prey.position - approach * 27.
                    };
                    tactic.goal = refuge(towards).map(|_| towards);
                    let still_on_target = prev.is_some_and(|p| p.target == Some(prey.id));
                    if still_on_target
                        && dist <= CONTACT
                        && tactic.goal.is_some()
                        && refuge(me.position.lerp(prey.position, 0.5))
                            .is_some_and(|c| cover01(c) < REFUGE)
                    {
                        mind.contact += dt;
                        if mind.contact >= 0.22 + (1. - output.drive) * 0.45 {
                            queued.push((id, prey.id, dist, 0.085 + output.drive * 0.06));
                            mind.contact = 0.;
                            mind.cooldown = 1.8 + (1. - output.drive) * 1.4;
                            mind.rush_seconds = 0.;
                        }
                    } else {
                        mind.contact = 0.;
                    }
                } else {
                    mind.contact = 0.;
                }
            } else if let Some((hunter, dist, _, _)) = nearest
                .filter(|_| threat * (0.80 + output.vigilance * 0.52) + mind.alarm * 0.28 > 0.27)
            {
                tactic.target = Some(hunter.id);
                if !me.water && mine_cover >= REFUGE && dist > CONTACT {
                    tactic.mode = TacticMode::Hiding;
                    tactic.speed = 0.26;
                    tactic.goal = Some(me.position);
                } else {
                    tactic.mode = TacticMode::Flee;
                    tactic.speed = 1.15 + output.vigilance * 0.48;
                    let offset = me.position - hunter.position;
                    let away = if offset.length_squared() < 0.001 {
                        Vec2::from_angle((id % 1024) as f32 * (std::f32::consts::TAU / 1024.))
                    } else {
                        offset.normalize()
                    };
                    let side = Vec2::new(-away.y, away.x);
                    let mut best: Option<(f32, Vec2)> = None;
                    for (forward, across) in ESCAPE_DIRECTIONS {
                        let target = me.position + (away * forward + side * across) * 94.;
                        let Some(cover) = refuge(target) else {
                            continue;
                        };
                        if refuge(me.position.lerp(target, 0.60)).is_none() && !me.water {
                            continue;
                        }
                        let distance_gain = (target.distance(hunter.position) - dist) / 94.;
                        let score = distance_gain + cover01(cover) * (0.6 + output.cover_bias);
                        if best.is_none_or(|(rank, _)| score > rank) {
                            best = Some((score, target));
                        }
                    }
                    tactic.goal = best.map(|(_, p)| p);
                }
            } else if !me.water && mine_cover >= REFUGE && mind.alarm > 0.3 {
                tactic.mode = TacticMode::Hiding;
                tactic.goal = Some(me.position);
                tactic.speed = 0.3;
            }
            mind.tactic = Some(tactic);
        }
        queued.sort_unstable_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.0.cmp(&b.0)));
        queued.dedup_by_key(|r| r.1);
        let mut events = Vec::with_capacity(queued.len());
        for (hunter, prey, _, amount) in queued {
            let energy = -self.adjust_energy(prey, -amount).unwrap_or(0.);
            if energy > 0. {
                let gained = self.adjust_energy(hunter, energy * 0.70).unwrap_or(0.);
                events.push(Catch {
                    hunter,
                    prey,
                    energy,
                    gained,
                });
            }
        }
        self.plan_courtship(&sensed, &mut refuge);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::microfauna::Form;

    fn location(id: u64, x: f32, food: f32, shelter: f32) -> Observation {
        Observation {
            id,
            position: Vec2::new(x, 12.),
            food,
            shelter,
        }
    }

    fn population(n: u64) -> Life {
        let mut life = Life::new(198);
        for id in 1..=n {
            life.register(id, Form::PRISM[id as usize % 8].generate(id))
                .unwrap();
        }
        life
    }

    #[test]
    fn repeated_sheltered_encounters_spend_energy_and_create_real_genetic_family() {
        let mut life = population(2);
        let obs = [location(1, 20., 0., 0.8), location(2, 45., 0., 0.8)];
        for _ in 0..29 {
            life.tick(0.1, &obs);
        }
        assert_eq!(life.alive_count(), 3);
        assert_eq!(life.world_seed(), 198);
        assert!(life.elapsed() > f64::from(BREED_DWELL));
        let Event::Born {
            id,
            parents,
            genome,
            position,
        } = &life.events()[0]
        else {
            panic!("expected a real birth")
        };
        assert_eq!(*parents, [1, 2]);
        assert_eq!(*id, genome.seed);
        assert_eq!(*position, Vec2::new(39.5, 5.));
        assert_eq!(
            **genome,
            Genome::crossbreed(
                &life.record(1).unwrap().genome,
                &life.record(2).unwrap().genome,
                *id
            )
        );
        assert!(life.record(1).unwrap().energy < 0.61);
        assert_eq!(life.stage(*id), Some(Stage::Juvenile));
        assert_eq!(life.growth(*id), Some(0.48));
        let saved = life.to_json().unwrap();
        let copy = Life::from_json(&saved).unwrap();
        assert_eq!(copy.to_json().unwrap(), saved);
    }

    #[test]
    fn separation_or_missing_shelter_cannot_manufacture_a_birth() {
        let mut life = population(2);
        for _ in 0..80 {
            life.tick(
                0.1,
                &[location(1, 20., 0.1, 0.8), location(2, 250., 0.1, 0.8)],
            );
            assert!(life.events().is_empty());
        }
        for _ in 0..80 {
            life.tick(
                0.1,
                &[location(1, 20., 0.1, 0.8), location(2, 21., 0.1, 0.1)],
            );
            assert!(life.events().is_empty());
        }
    }

    #[test]
    fn starvation_and_age_remove_life_once_without_overwriting_history() {
        let mut life = population(2);
        life.state.records[0].energy = 0.001;
        life.state.records[1].age = LIFESPAN - 0.001;
        for _ in 0..2 {
            life.tick(0.15, &[]);
            if !life.events().is_empty() {
                assert_eq!(life.events().len(), 2);
                assert!(matches!(
                    life.events()[0],
                    Event::Died {
                        id: 1,
                        position: Vec2::ZERO
                    }
                ));
                assert!(matches!(
                    life.events()[1],
                    Event::Died {
                        id: 2,
                        position: Vec2::ZERO
                    }
                ));
            }
        }
        assert!(life.events().is_empty());
        assert_eq!(life.alive_count(), 0);
        assert_eq!(life.records().len(), 2);
        assert_eq!(life.stage(2), Some(Stage::Dead));
        assert!(life.register(2, Form::Moth.generate(2)).is_err());
        Life::from_json(&life.to_json().unwrap()).unwrap();
    }

    #[test]
    fn unrelated_offspring_mature_and_create_a_second_generation() {
        let mut life = population(4);
        let founders = [
            location(1, 0., 0.03, 0.8),
            location(2, 20., 0.03, 0.8),
            location(3, 300., 0.03, 0.8),
            location(4, 320., 0.03, 0.8),
        ];
        for _ in 0..29 {
            life.tick(0.1, &founders);
        }
        let first = life.records()[4].id;
        let second = life.records()[5].id;
        assert_ne!(first, second);
        for _ in 0..230 {
            life.tick(
                0.1,
                &[
                    location(first, 730., 0.03, 0.8),
                    location(second, 760., 0.03, 0.8),
                ],
            );
        }
        assert_eq!(life.stage(first), Some(Stage::Adult));
        let next = &life.records()[6];
        assert_eq!(next.genome.generation, 2);
        assert_eq!(
            next.parents.unwrap(),
            [first.min(second), first.max(second)]
        );
        assert_eq!(
            life.living_lineages(),
            LivingLineages {
                founders: 4,
                descendants: 3,
                highest_descendant_generation: Some(2),
            }
        );
        let next_id = next.id;
        let mut restored = Life::from_json(&life.to_json().unwrap()).unwrap();
        assert_eq!(restored.living_lineages(), life.living_lineages());
        for _ in 0..4 {
            let _ = restored.adjust_energy(next_id, -0.25);
        }
        restored.tick(0.1, &[]);
        assert_eq!(
            restored.living_lineages(),
            LivingLineages {
                founders: 4,
                descendants: 2,
                highest_descendant_generation: Some(1),
            }
        );
        assert!(restored.record(next_id).is_some());
        let ids = restored.active_records().map(|r| r.id).collect::<Vec<_>>();
        for id in ids {
            for _ in 0..4 {
                let _ = restored.adjust_energy(id, -0.25);
            }
        }
        restored.tick(0.1, &[]);
        assert_eq!(restored.alive_count(), 0);
        let archived = Life::from_json(&restored.to_json().unwrap()).unwrap();
        assert_eq!(
            archived.historical_lineages(),
            HistoricalLineages {
                founders: 4,
                births: 3,
                deepest_local_generation: 2,
            }
        );
    }

    #[test]
    fn founder_genome_generation_does_not_imply_a_local_descendant() {
        let mut life = Life::new(198);
        let mut genome = Form::Moth.generate(71);
        genome.generation = 4;
        life.register(71, genome).unwrap();
        assert_eq!(
            life.living_lineages(),
            LivingLineages {
                founders: 1,
                descendants: 0,
                highest_descendant_generation: None,
            }
        );
        assert_eq!(
            life.historical_lineages(),
            HistoricalLineages {
                founders: 1,
                births: 0,
                deepest_local_generation: 0,
            }
        );
    }

    #[test]
    fn roles_are_grounded_in_founder_form_and_trophic_energy_moves_only_once() {
        assert_eq!(Role::of(&Form::Mantis.generate(41)), Role::Predator);
        assert_eq!(Role::of(&Form::Beetle.generate(41)), Role::Scavenger);
        assert_eq!(Role::of(&Form::Moth.generate(41)), Role::Grazer);
        let mut life = Life::new(41);
        life.register(1, Form::Beetle.generate(1)).unwrap();
        life.register(2, Form::Mantis.generate(2)).unwrap();
        assert_eq!(life.role(1), Some(Role::Scavenger));
        assert_eq!(life.role(2), Some(Role::Predator));
        assert_eq!(life.adjust_energy(1, f32::NAN), None);
        for _ in 0..4 {
            let moved = -life.adjust_energy(1, -0.69).unwrap();
            assert!(moved <= 0.25);
            life.adjust_energy(2, moved).unwrap();
        }
        assert_eq!(life.adjust_energy(1, 1.), None);
        let mut restored = Life::from_json(&life.to_json().unwrap()).unwrap();
        restored.tick(0.1, &[location(1, 0., 1., 1.)]);
        assert_eq!(restored.stage(1), Some(Stage::Dead));
        assert!(matches!(
            restored.events().first(),
            Some(Event::Died { id: 1, .. })
        ));
    }

    #[test]
    fn cap_is_bounded_backward_compatible_and_restores_lookup_indices() {
        let mut life = Life::with_capacity(21, usize::MAX);
        assert_eq!(life.capacity(), MAX_CAPACITY);
        for i in 0..MAX_CAPACITY as u64 {
            life.register(i, Form::Moth.generate(i)).unwrap();
        }
        assert_eq!(life.alive_count(), MAX_CAPACITY);
        assert!(life.register(712, Form::Mantis.generate(712)).is_err());
        let restored = Life::from_json(&life.to_json().unwrap()).unwrap();
        assert_eq!(restored.capacity(), 512);
        assert_eq!(restored.record(511).unwrap().id, 511);
        assert_eq!(restored.alive_count(), 512);
        let mut legacy: serde_json::Value =
            serde_json::from_str(&population(2).to_json().unwrap()).unwrap();
        legacy.as_object_mut().unwrap().remove("capacity");
        assert_eq!(Life::from_json(&legacy.to_string()).unwrap().capacity(), 8);
    }

    #[test]
    #[ignore = "headless timing experiment, not a runtime release gate"]
    fn profile_population_counts() {
        use std::{hint::black_box, time::Instant};
        for n in [32, 128, 512, 511] {
            let mut life = Life::with_capacity(100, MAX_CAPACITY);
            let observations = (0..n as u64)
                .map(|i| {
                    let x = (i % 24) as f32 * 69.;
                    let y = (i / 24) as f32 * 69.;
                    let pos = Vec2::new(x, y);
                    life.register_at(i, Form::PRISM[(i % 8) as usize].generate(i), pos)
                        .unwrap();
                    Observation {
                        id: i,
                        position: pos,
                        food: 0.001,
                        shelter: 0.72,
                    }
                })
                .collect::<Vec<_>>();
            let dt = 1. / 120.;
            for _ in 0..30 {
                life.tick(dt, &observations);
            }
            let mut samples = (0..240)
                .map(|_| {
                    let start = Instant::now();
                    life.tick(dt, black_box(&observations));
                    black_box(life.alive_count());
                    start.elapsed().as_nanos()
                })
                .collect::<Vec<_>>();
            samples.sort_unstable();
            assert_eq!(life.alive_count(), n);
            println!(
                "n={n:3} mode={} p50={:.2}us p95={:.2}us max={:.2}us",
                if n == MAX_CAPACITY {
                    "cap(no matching)"
                } else {
                    "spatial matching"
                },
                samples[samples.len() / 2] as f64 / 1000.,
                samples[samples.len() * 95 / 100] as f64 / 1000.,
                *samples.last().unwrap() as f64 / 1000.
            );
        }
    }

    fn habitat_sample(id: u64, x: f32, cover: f32, water: bool) -> TrophicSample {
        TrophicSample {
            id,
            position: Vec2::new(x, 0.),
            cover,
            water,
        }
    }

    fn food_chain() -> Life {
        let mut life = Life::new(51);
        life.register(1, Form::Mantis.generate(1)).unwrap();
        life.register(2, Form::Moth.generate(2)).unwrap();
        life.adjust_energy(1, -0.25);
        life
    }

    #[test]
    fn adaptive_hunter_requires_a_real_eligible_contact_and_single_transfer() {
        let mut life = Life::new(77);
        life.register(1, Form::Moth.generate(1)).unwrap();
        life.register(2, Form::Gnat.generate(2)).unwrap();
        life.adjust_energy(1, -0.25);
        assert_eq!(life.role(1), Some(Role::Grazer));
        let choose = |id, _| {
            if id == 1 {
                Role::Predator
            } else {
                Role::Grazer
            }
        };
        let samples = [
            habitat_sample(1, 0., 0., false),
            habitat_sample(2, 19., 0., false),
        ];
        for _ in 0..6 {
            assert!(life
                .advance_trophic_with_diet(0.2, &samples, |_| Some(0.), choose, |_, _| false)
                .is_empty());
        }
        let before = life.record(1).unwrap().energy;
        let mut catches = Vec::new();
        for _ in 0..6 {
            catches.extend(life.advance_trophic_with_diet(
                0.2,
                &samples,
                |_| Some(0.),
                choose,
                |a, b| a == 1 && b == 2,
            ));
        }
        let [caught] = catches.as_slice() else {
            panic!("expected one committed catch")
        };
        assert_eq!(caught.hunter, 1);
        assert_eq!(caught.gained, life.record(1).unwrap().energy - before);
        assert!((caught.gained - caught.energy * 0.70).abs() < 0.00001);
    }

    #[test]
    fn observations_drive_stalking_evasion_and_contact_before_energy_moves() {
        let mut life = food_chain();
        let previous = life.to_json().unwrap();
        let far = [
            habitat_sample(2, 182., 0., false),
            habitat_sample(1, 0., 0., false),
        ];
        assert!(life.advance_trophic(0.2, &far, |_| Some(0.)).is_empty());
        let hunter = life.tactic(1).unwrap();
        assert_eq!(hunter.mode, TacticMode::Stalk);
        assert_eq!(hunter.target, Some(2));
        assert_eq!(hunter.goal, Some(Vec2::new(155., 0.)));
        assert!(hunter.readout.activation.iter().any(|v| v.abs() > 0.001));
        assert!(hunter.speed < 1.);
        assert_eq!(life.to_json().unwrap(), previous);
        let close = [
            habitat_sample(1, 0., 0., false),
            habitat_sample(2, 26., 0., false),
        ];
        assert!(life.advance_trophic(0.2, &close, |_| Some(0.)).is_empty());
        assert_eq!(life.tactic(1).unwrap().mode, TacticMode::Pursue);
        let moth = life.tactic(2).unwrap();
        assert_eq!(moth.mode, TacticMode::Flee);
        assert!(moth.goal.unwrap().x > 26.);
        assert!(moth.speed > 1.);
        let mut caught = Vec::new();
        for _ in 0..6 {
            caught.extend(life.advance_trophic(0.2, &close, |_| Some(0.)));
        }
        assert_eq!(caught.len(), 1);
        let [catch] = caught.as_slice() else {
            unreachable!()
        };
        assert_eq!((catch.hunter, catch.prey), (1, 2));
        assert!((life.record(2).unwrap().energy - (0.82 - catch.energy)).abs() < 0.00001);
        assert!((life.record(1).unwrap().energy - (0.57 + catch.energy * 0.70)).abs() < 0.00001);
        assert_eq!(life.tactic(1).unwrap().mode, TacticMode::Recover);
    }

    #[test]
    fn dry_refuges_and_water_block_strikes_and_stale_senses_reset_contact() {
        let mut life = food_chain();
        let exposed = [
            habitat_sample(1, 0., 0., false),
            habitat_sample(2, 23., 0., false),
        ];
        let protected = [exposed[0], habitat_sample(2, 39., 0.92, false)];
        let watery = [exposed[0], habitat_sample(2, 17., 0., true)];
        assert!(life.advance_trophic(0.2, &exposed, |_| Some(0.)).is_empty());
        assert!(life
            .advance_trophic(0.2, &protected, |_| Some(0.92))
            .is_empty());
        assert_eq!(life.tactic(2).unwrap().mode, TacticMode::Hiding);
        assert_eq!(life.tactic(1).unwrap().target, None);
        for _ in 0..8 {
            assert!(life.advance_trophic(0.2, &watery, |_| None).is_empty());
        }
        for _ in 0..8 {
            assert!(life
                .advance_trophic(0.2, &exposed, |_| Some(0.92))
                .is_empty());
        }
        let saved = life.to_json().unwrap();
        let restored = Life::from_json(&saved).unwrap();
        assert!(restored.tactic(1).is_none());
        assert_eq!(restored.to_json().unwrap(), saved);
        assert!(life.advance_trophic(0.2, &[], |_| None).is_empty());
        assert!(life.tactic(1).is_none());
        assert!(life.advance_trophic(0.2, &exposed, |_| Some(0.)).is_empty());
        assert_eq!(life.record(2).unwrap().energy, 0.82);
    }

    #[test]
    fn active_hunt_interrupts_mating_but_pair_can_resume_in_quiet_habitat() {
        let mut life = Life::new(198);
        for id in 1..=2 {
            life.register(id, Form::Moth.generate(id)).unwrap();
        }
        life.register(3, Form::Mantis.generate(3)).unwrap();
        life.adjust_energy(3, -0.25);
        let watched = [
            habitat_sample(1, 0., 0.48, false),
            habitat_sample(2, 20., 0.48, false),
            habitat_sample(3, 72., 0.48, false),
        ];
        let mut observations = [
            location(1, 0., 0.018, 0.48),
            location(2, 20., 0.018, 0.48),
            location(3, 72., 0., 0.48),
        ];
        for _ in 0..34 {
            assert!(life
                .advance_trophic(0.1, &watched, |_| Some(0.48))
                .is_empty());
            life.tick(0.1, &observations);
        }
        assert_eq!(life.records().len(), 3);
        assert!(life.state.mating.is_empty());
        let quiet = [watched[0], watched[1], habitat_sample(3, 720., 0.48, false)];
        observations[2] = location(3, 720., 0., 0.48);
        for _ in 0..31 {
            life.advance_trophic(0.1, &quiet, |_| Some(0.48));
            life.tick(0.1, &observations);
        }
        assert_eq!(life.records().len(), 4);
        assert_eq!(life.records()[3].parents, Some([1, 2]));
        Life::from_json(&life.to_json().unwrap()).unwrap();
    }

    #[test]
    fn calm_unrelated_species_seek_real_shared_nest_before_hybrid_birth() {
        let mut life = food_chain();
        life.adjust_energy(1, 0.25);
        life.adjust_energy(1, 0.15);
        let distant = [
            habitat_sample(1, 0., 0.15, false),
            habitat_sample(2, 146., 0.14, false),
        ];
        let cover = |p: Vec2| Some(if (p.x - 73.).abs() < 8. { 0.78 } else { 0.1 });
        life.advance_trophic(0.2, &distant, cover);
        assert_eq!(life.courtship_goal(1), Some(Vec2::new(73., 0.)));
        assert_eq!(life.courtship_goal(2), life.courtship_goal(1));
        for _ in 0..35 {
            life.tick(
                0.1,
                &[location(1, 0., 0., 0.15), location(2, 146., 0., 0.14)],
            );
        }
        assert_eq!(life.records().len(), 2, "a plan must not create a birth");
        life.advance_trophic(0.2, &distant, |_| None);
        assert_eq!(
            life.courtship_goal(1),
            None,
            "flooded nest must revoke adventure"
        );
        let together = [
            habitat_sample(1, 70., 0.78, false),
            habitat_sample(2, 76., 0.78, false),
        ];
        for _ in 0..30 {
            life.advance_trophic(0.1, &together, cover);
            life.tick(
                0.1,
                &[location(1, 70., 0., 0.78), location(2, 76., 0., 0.78)],
            );
        }
        let child = &life.records()[2];
        assert_eq!(child.parents, Some([1, 2]));
        assert_ne!(child.genome, life.record(1).unwrap().genome);
        assert_ne!(child.genome, life.record(2).unwrap().genome);
        assert!(matches!(
            child.genome.origin,
            GenomeOrigin::Crossbred {
                parent_a: 1,
                parent_b: 2
            }
        ));
        let save = life.to_json().unwrap();
        assert_eq!(Life::from_json(&save).unwrap().to_json().unwrap(), save);
    }

    fn separated_courtship_families() -> (Life, [u64; 2]) {
        let mut life = Life::new(198);
        for id in 1..=4 {
            life.register(id, Form::Moth.generate(id)).unwrap();
        }
        let families = [
            location(1, -395., 0., 0.8),
            location(2, -375., 0., 0.8),
            location(3, 115., 0., 0.8),
            location(4, 135., 0., 0.8),
        ];
        for _ in 0..29 {
            life.tick(0.1, &families);
        }
        let children = [life.records()[4].id, life.records()[5].id];
        assert_eq!(life.record(children[0]).unwrap().parents, Some([1, 2]));
        assert_eq!(life.record(children[1]).unwrap().parents, Some([3, 4]));
        for _ in 0..190 {
            life.tick(
                0.1,
                &[
                    location(children[0], -385., 0.03, 0.8),
                    location(children[1], 125., 0.03, 0.8),
                ],
            );
        }
        assert!(children
            .iter()
            .all(|id| life.stage(*id) == Some(Stage::Adult)));
        (life, children)
    }

    #[test]
    fn dry_long_rendezvous_is_advice_until_real_contact_and_dwell() {
        let (mut life, [a, b]) = separated_courtship_families();
        let distant = [
            habitat_sample(a, -385., 0.8, false),
            habitat_sample(b, 125., 0.8, false),
        ];
        let checkpoint = life.to_json().unwrap();
        life.advance_trophic(0.2, &distant, |_| Some(0.8));
        assert_eq!(life.courtship_goal(a), Some(Vec2::new(-130., 0.)));
        assert_eq!(life.courtship_goal(b), life.courtship_goal(a));
        assert_eq!(
            life.to_json().unwrap(),
            checkpoint,
            "plans do not move anyone"
        );
        for _ in 0..34 {
            life.tick(
                0.1,
                &[location(a, -385., 0., 0.8), location(b, 125., 0., 0.8)],
            );
        }
        assert_eq!(life.records().len(), 6);
        assert!(life.state.mating.is_empty());

        // The ordinary 94-unit and dwell gate still controls the actual birth.
        let together = [location(a, -132., 0., 0.8), location(b, -128., 0., 0.8)];
        for _ in 0..12 {
            life.tick(0.1, &together);
        }
        assert_eq!(life.records().len(), 6);
        for _ in 0..18 {
            life.tick(0.1, &together);
        }
        let descendant = &life.records()[6];
        assert_eq!(descendant.parents, Some([a.min(b), a.max(b)]));
        assert_eq!(descendant.genome.generation, 2);
    }

    #[test]
    fn flooded_routes_kin_founders_and_out_of_range_pairs_cannot_plan_long_travel() {
        let (mut life, [a, b]) = separated_courtship_families();
        let left = habitat_sample(a, -385., 0.8, false);
        let right = habitat_sample(b, 125., 0.8, false);
        let dry = |_| Some(0.8);
        life.advance_trophic(0.2, &[left, right], dry);
        assert!(life.courtship_goal(a).is_some());
        // Nest, ends and previous halfway probes stay dry; an intervening
        // water belt cuts off every reachable direct approach.
        life.advance_trophic(0.2, &[left, right], |p| {
            (!(-337. ..=-297.).contains(&p.x)).then_some(0.8)
        });
        assert!(life.courtship_goal(a).is_none());
        life.advance_trophic(0.2, &[left, habitat_sample(b, 156., 0.8, false)], dry);
        assert!(life.courtship_goal(a).is_none(), "541 exceeds the 540 cap");

        let father = habitat_sample(1, 125., 0.8, false);
        reset_courtship_founders(&mut life, [1, 3]);
        let unrelated = habitat_sample(3, 125., 0.8, false);
        life.advance_trophic(0.2, &[left, unrelated], dry);
        assert!(
            life.courtship_goal(a).is_some(),
            "same path with an eligible non-relative"
        );
        life.advance_trophic(0.2, &[left, father], dry);
        assert!(
            life.courtship_goal(a).is_none(),
            "parent-child pair is excluded"
        );
        let founder = habitat_sample(3, -385., 0.8, false);
        life.advance_trophic(0.2, &[founder, father], dry);
        assert!(
            life.courtship_goal(3).is_none(),
            "founders retain the 185 cap"
        );
        life.advance_trophic(0.2, &[founder, habitat_sample(1, -230., 0.8, false)], dry);
        assert!(
            life.courtship_goal(3).is_some(),
            "same founders can meet locally"
        );
    }

    fn reset_courtship_founders(life: &mut Life, ids: [u64; 2]) {
        // Parents remain on cooldown after the original birth until 27s.
        for _ in 0..70 {
            life.tick(0.1, &[]);
        }
        for id in ids {
            life.adjust_energy(id, 0.25);
            life.adjust_energy(id, 0.25);
            let record = life.record(id).unwrap();
            assert_eq!(record.stage(), Stage::Adult);
            assert!(record.energy >= 0.65 && life.state.elapsed >= record.next_breed_at);
        }
    }

    #[test]
    fn nearby_pair_goes_first_even_when_a_lower_id_can_claim_the_remote_candidate() {
        let (mut life, [a, _]) = separated_courtship_families();
        reset_courtship_founders(&mut life, [3, 4]);
        let scene = [
            habitat_sample(3, -385., 0.8, false),
            habitat_sample(4, 5., 0.8, false),
            habitat_sample(a, 125., 0.8, false),
        ];
        life.advance_trophic(0.2, &scene, |_| Some(0.8));
        assert!(life.courtship_goal(3).is_none());
        assert_eq!(life.courtship_goal(4), Some(Vec2::new(65., 0.)));
        assert_eq!(life.courtship_goal(a), life.courtship_goal(4));
    }

    #[test]
    fn moving_prey_can_be_ambushed_on_open_ground_or_escape_into_refuge() {
        fn chase(hedge: bool) -> (usize, Vec2) {
            let mut life = food_chain();
            let mut hunter = Vec2::ZERO;
            let mut grazer = Vec2::new(44., 0.);
            let start = grazer;
            let cover = |p: Vec2| Some(if hedge && p.x >= 62. { 0.83 } else { 0.08 });
            let mut caught = 0;
            for _ in 0..60 {
                let sample = |id, position| TrophicSample {
                    id,
                    position,
                    cover: cover(position).unwrap(),
                    water: false,
                };
                let hits =
                    life.advance_trophic(0.2, &[sample(1, hunter), sample(2, grazer)], cover);
                caught += hits.len();
                let walk = |p: &mut Vec2, advice: Option<Tactic>| {
                    if let Some((next, speed)) = advice.and_then(|a| a.goal.map(|g| (g, a.speed))) {
                        *p += (next - *p).clamp_length_max(3. * speed);
                    }
                };
                walk(&mut hunter, life.tactic(1));
                walk(&mut grazer, life.tactic(2));
            }
            assert!(
                grazer.x > start.x + 10.,
                "the prey must actually have moved"
            );
            (caught, grazer)
        }
        let (open, _) = chase(false);
        assert!(open > 0, "the hunter must close on actual moving prey");
        let (covered, endpoint) = chase(true);
        assert_eq!(covered, 0);
        assert!(endpoint.x >= 62., "the prey must reach actual cover");
        assert!(
            grazer_signal(100., 0.5, 1., TacticMode::Stalk)
                < grazer_signal(100., 0.5, 1., TacticMode::Pursue)
        );
        assert!(
            grazer_signal(100., 0.7, 1., TacticMode::Pursue)
                < grazer_signal(100., 0.1, 1., TacticMode::Pursue)
        );
    }

    #[test]
    fn adapted_basal_metabolism_is_bounded_and_default_is_unchanged() {
        let saved = population(1).to_json().unwrap();
        let mut default = Life::from_json(&saved).unwrap();
        let mut fallback = Life::from_json(&saved).unwrap();
        let mut adapted = Life::from_json(&saved).unwrap();
        let mut cap = Life::from_json(&saved).unwrap();
        let obs = [location(1, 0., 0.015, 0.5)];
        default.tick(0.1, &obs);
        fallback.tick_with_metabolism(0.1, &obs, |_| f32::NAN);
        adapted.tick_with_metabolism(0.1, &obs, |_| -100.);
        cap.tick_with_metabolism(0.1, &obs, |_| 0.75);
        assert_eq!(default.to_json().unwrap(), fallback.to_json().unwrap());
        assert_eq!(adapted.to_json().unwrap(), cap.to_json().unwrap());
        assert!(adapted.record(1).unwrap().energy > default.record(1).unwrap().energy);
    }

    #[test]
    fn simultaneous_hunters_have_stable_priority_and_cannot_double_strike() {
        let mut a = food_chain();
        a.register(3, Form::Mantis.generate(3)).unwrap();
        a.adjust_energy(3, -0.25);
        let mut b = Life::from_json(&a.to_json().unwrap()).unwrap();
        let scene = [
            habitat_sample(1, 0., 0., false),
            habitat_sample(2, 20., 0., false),
            habitat_sample(3, 41., 0., false),
        ];
        let a_events = a.advance_trophic(0.2, &scene, |_| Some(0.));
        let reverse = [scene[2], scene[1], scene[0]];
        assert!(a_events.is_empty());
        assert!(b.advance_trophic(0.2, &reverse, |_| Some(0.)).is_empty());
        // Force both into the same contact step independent of neural weights.
        for life in [&mut a, &mut b] {
            for hunter in [1, 3] {
                life.instincts.get_mut(&hunter).unwrap().contact = 1.;
            }
        }
        let a_events = a.advance_trophic(0.2, &scene, |_| Some(0.));
        let b_events = b.advance_trophic(0.2, &reverse, |_| Some(0.));
        assert_eq!(a_events.len(), 1);
        assert_eq!(b_events.len(), 1);
        assert_eq!(a_events[0].hunter, 1);
        assert_eq!(b_events[0].hunter, 1);
        assert_eq!(a.to_json().unwrap(), b.to_json().unwrap());
    }

    #[test]
    fn sight_grid_detects_targets_across_zero_and_breaks_distance_ties_by_id() {
        let mut life = food_chain();
        life.register(3, Form::Moth.generate(3)).unwrap();
        let stand = [
            habitat_sample(1, 0., 0., false),
            habitat_sample(2, 55., 0., false),
            habitat_sample(3, -55., 0., false),
        ];
        life.advance_trophic(0.2, &stand, |_| Some(0.));
        assert_eq!(life.tactic(1).unwrap().target, Some(2));
        assert_eq!(life.tactic(2).unwrap().target, Some(1));
        assert_eq!(life.tactic(3).unwrap().target, Some(1));
        let move_left = [
            stand[0],
            habitat_sample(2, 231., 0., false),
            habitat_sample(3, -229., 0., false),
        ];
        life.advance_trophic(0.2, &move_left, |_| Some(0.));
        assert_eq!(life.tactic(1).unwrap().target, Some(3));
    }

    #[test]
    #[ignore = "isolated timing survey, not an Android runtime release gate"]
    fn profile_trophic_sight_index() {
        use std::{hint::black_box, time::Instant};
        for (count, spacing) in [(32, 102.), (64, 102.), (512, 102.), (512, 3.)] {
            let mut life = Life::with_capacity(100, count);
            let samples = (0..count as u64)
                .map(|id| {
                    let pos = Vec2::new((id % 24) as f32 * spacing, (id / 24) as f32 * spacing);
                    life.register_at(id, Form::PRISM[(id % 8) as usize].generate(id), pos)
                        .unwrap();
                    TrophicSample {
                        id,
                        position: pos,
                        cover: 0.,
                        water: false,
                    }
                })
                .collect::<Vec<_>>();
            for _ in 0..8 {
                life.advance_trophic(0.2, &samples, |_| Some(0.));
            }
            let mut times = (0..240)
                .map(|_| {
                    let start = Instant::now();
                    black_box(life.advance_trophic(0.2, black_box(&samples), |_| Some(0.)));
                    start.elapsed().as_nanos()
                })
                .collect::<Vec<_>>();
            times.sort_unstable();
            println!(
                "n={count:3} spacing={spacing:5.1} p50={:.2}us p95={:.2}us max={:.2}us",
                times[times.len() / 2] as f64 / 1_000.,
                times[times.len() * 95 / 100] as f64 / 1_000.,
                *times.last().unwrap() as f64 / 1_000.
            );
        }
    }

    #[test]
    fn checkpoint_continues_mid_encounter_and_rejects_tampered_lineage() {
        let mut before = population(2);
        let obs = [location(1, 20., 0.03, 0.8), location(2, 45., 0.03, 0.8)];
        for _ in 0..13 {
            before.tick(0.1, &obs);
        }
        let text = before.to_json().unwrap();
        let mut after = Life::from_json(&text).unwrap();
        for _ in 0..17 {
            before.tick(0.1, &obs);
            after.tick(0.1, &obs);
        }
        let exact = before.to_json().unwrap();
        assert_eq!(after.to_json().unwrap(), exact);
        let mut tampered: serde_json::Value = serde_json::from_str(&exact).unwrap();
        tampered["records"][2]["parents"][0] = 99.into();
        assert!(Life::from_json(&tampered.to_string()).is_err());
        tampered["schema"] = 2.into();
        assert!(Life::from_json(&tampered.to_string()).is_err());
    }
}
