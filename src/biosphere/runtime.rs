//! Android Biosphere wires the real NOEMA rigs to one survival/carrion/climate state.
use super::{
    adaptation::{grazer_patch_score, Fitness, Phenotype, Pressure},
    engine_field::{EngineField, FieldSample},
    grazing::{bite, STOCK_PER_BITE},
    habitat::{Habitat, HabitatSample, STOCK_MAX},
    life::{Event as LifeEvent, Life, Observation, Role, Tactic, TacticMode, TrophicSample},
    refuge, save,
};
use crate::{
    aetherium::watch_ecology::{Memory, WatchEcology},
    biosphere_audio::{Kind as AudioKind, Pulse},
    creature::Crawler,
    persistence::ActiveSpecimen,
};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{shelter::Shelters, World, RADIUS},
    microfauna::Form,
    profile::OrganismProfile,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

const STEP: f32 = 0.05;
const MAX_NOTES: usize = 32;
const NORMAL_LIFE: usize = 8;
const FOUNDERS: usize = 32;
const POPULATION: usize = 64;
const MAX_PULSES: usize = 12;

// 19 grazers, 8 scavengers and 5 hunters in a standard new world. Separate
// hunters into neighboring-prey colonies; the opening Grove colony is peaceful.
const FOUNDER_ROLES: [Role; FOUNDERS] = {
    use Role::{Grazer as G, Predator as P, Scavenger as S};
    [
        G, G, S, G, G, P, G, S, S, G, G, P, G, G, S, G, G, P, G, S, S, G, G, P, G, G, S, G, G, P,
        G, S,
    ]
};

fn founder_form(role: Role, entropy: u64) -> Form {
    let forms: &[Form] = match role {
        Role::Grazer => &[Form::Moth, Form::Gnat],
        Role::Scavenger => &[Form::Ant, Form::Beetle],
        Role::Predator => &[Form::Spider, Form::Mantis, Form::Centipede, Form::Dragonfly],
    };
    forms[(entropy % forms.len() as u64) as usize]
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    habitat: String,
    life: String,
    ecology: Memory,
    profiles: Vec<ActiveSpecimen>,
    clock: f32,
    notes: Vec<String>,
    #[serde(default)]
    last_unix: u64,
}

pub(crate) struct Runtime {
    root: PathBuf,
    seed: u64,
    life: Life,
    habitat: Habitat,
    notes: Vec<String>,
    accumulator: f32,
    ticks: u64,
    environment: EngineField,
    world: World,
    phenotypes: BTreeMap<u64, Phenotype>,
    read_only: bool,
    distant: Vec<ActiveSpecimen>,
    last_checkpoint: f64,
    pub(crate) world_clock: f32,
    offline_seconds: u64,
    activity_focus: Option<(Vec2, f64)>,
    tactic_revision: u64,
    sound_pulses: Vec<Pulse>,
}

fn xy(pos: Vec2) -> (f32, f32) {
    let normalized = (pos / (2. * RADIUS) + 0.5).clamp(Vec2::ZERO, Vec2::ONE);
    (normalized.x, normalized.y)
}

impl Runtime {
    pub(crate) fn open(
        root: PathBuf,
        world: World,
        ecology: &mut WatchEcology,
        candidates: &mut Vec<Crawler>,
    ) -> Result<Self, String> {
        let seed = world.seed;
        let environment = EngineField::build(seed);
        let opened = save::load::<Snapshot>(&root, seed).map_err(|e| e.to_string())?;
        let recovered = matches!(&opened, save::Open::Recovered(_));
        let (life, habitat, notes, world_clock, distant, last_unix) = match opened {
            save::Open::Fresh => {
                let mut life = Life::with_capacity(seed, POPULATION);
                let mut habitat = Habitat::with_hydrology(seed, |x, y| {
                    let px = (x - 0.5) * 2. * RADIUS;
                    let py = (y - 0.5) * 2. * RADIUS;
                    let banks = world.water_ratio(noema_core::Vec2::new(px, py));
                    ((1. - (banks - 0.65).max(0.) * 0.54).clamp(0., 1.) * f32::from(STOCK_MAX))
                        as u16
                });
                habitat.seed_producers(|x, y| environment.sample(x, y).initial_producer());
                let sites = habitat.field_founder_sites(
                    FOUNDERS.max(candidates.len()),
                    world,
                    &environment,
                );
                if sites.len() != FOUNDERS.max(candidates.len()) {
                    return Err("Could not find enough dry habitat for fresh founders".into());
                }
                let mut distant = Vec::with_capacity(POPULATION);
                let mut profiles = candidates.drain(..).map(|c| c.to_active());
                let mut rng = noema_core::SplitMix64::new(seed ^ 0x4f55_544c_414e_4453);
                for (i, at) in sites.into_iter().enumerate() {
                    let at = vec2(at.x, at.y);
                    if let Some(existing) = profiles.next() {
                        let genome = &existing.bundle.genome;
                        life.register_at(genome.seed, genome.clone(), at)?;
                        distant.push(existing);
                        continue;
                    }
                    let role = FOUNDER_ROLES[i % FOUNDERS];
                    let form = founder_form(role, rng.next_u64());
                    let genome = form.generate(rng.next_u64());
                    life.register_at(genome.seed, genome.clone(), at)?;
                    let profile = OrganismProfile::new_for_genome(&genome, 0);
                    let genome_seed = genome.seed;
                    distant.push(ActiveSpecimen::new(
                        noema_core::profile::SpecimenBundle::new(genome, profile),
                        crate::individual::IndividualId::biosphere(seed, genome_seed),
                        Default::default(),
                        Default::default(),
                    ));
                }
                (life, habitat, Vec::new(), 0., distant, 0)
            }
            save::Open::Current(s) | save::Open::Recovered(s) => {
                let life = Life::from_json(&s.life)?;
                if life.world_seed() != seed
                    || s.profiles.len() > POPULATION
                    || !s.clock.is_finite()
                    || s.notes.len() > MAX_NOTES
                    || s.notes.iter().any(|note| note.len() > 512)
                {
                    return Err("Invalid Biosphere checkpoint bounds".into());
                }
                let habitat = Habitat::from_json(&s.habitat, seed)?;
                ecology.restore(s.ecology).map_err(str::to_owned)?;
                let mut restored: Vec<ActiveSpecimen> = Vec::with_capacity(POPULATION);
                for mut specimen in s.profiles {
                    let id = specimen.bundle.genome.seed;
                    let r = life
                        .record(id)
                        .filter(|r| r.death.is_none())
                        .ok_or("Saved profile does not belong to an active resident")?;
                    if specimen.bundle.genome != r.genome
                        || restored.iter().any(|c| c.bundle.genome.seed == id)
                    {
                        return Err("Saved Biosphere profiles and exact genomes disagree".into());
                    }
                    let stable = specimen.bundle.genome.clone();
                    specimen.bundle.validate_and_migrate()?;
                    if specimen.bundle.genome != stable {
                        return Err("Unexpected native genome change during load".into());
                    }
                    restored.push(specimen);
                }
                if restored.len() != life.alive_count() {
                    return Err("Missing active Biosphere resident record".into());
                }
                candidates.clear();
                (life, habitat, s.notes, s.clock, restored, s.last_unix)
            }
        };
        let last_checkpoint = life.elapsed();
        let phenotypes = life
            .active_records()
            .map(|r| (r.id, Phenotype::of(&r.genome)))
            .collect();
        let mut state = Self {
            root,
            seed,
            life,
            habitat,
            notes,
            accumulator: 0.,
            ticks: 0,
            environment,
            world,
            phenotypes,
            read_only: recovered,
            distant,
            last_checkpoint,
            activity_focus: None,
            tactic_revision: 0,
            sound_pulses: Vec::with_capacity(MAX_PULSES),
            world_clock,
            offline_seconds: if recovered || last_unix == 0 {
                0
            } else {
                now_unix().saturating_sub(last_unix)
            },
        };
        let anchor = world.landmark(noema_core::aetherium::Region::Grove);
        state.visible(candidates, vec2(anchor.x, anchor.y));
        Ok(state)
    }

    pub(crate) fn offline_offer(&self) -> Option<(u64, u32)> {
        (self.offline_seconds >= 90).then(|| {
            (
                self.offline_seconds,
                self.offline_seconds.saturating_mul(2).min(120) as u32,
            )
        })
    }

    pub(crate) fn apply_offline(
        &mut self,
        watch: &WatchEcology,
        present: &[Crawler],
        clock: f32,
        ticks: u32,
    ) -> Result<(), String> {
        // An explicit snapshot preserves the unadvanced world as the previous
        // checkpoint. This preview advances only climate/soil, not births,
        // deaths, or actual creature trajectories.
        let old = self.habitat.to_json()?;
        let ran = self
            .habitat
            .advance_wilds(ticks.min(120), &self.environment);
        self.note(format!(
            "Estimated soil and weather recovery ({ran} ticks); residents unchanged"
        ));
        if let Err(e) = self.checkpoint(watch, present, clock, true) {
            self.habitat = Habitat::from_json(&old, self.seed)?;
            self.notes.pop();
            return Err(e);
        }
        self.offline_seconds = 0;
        Ok(())
    }

    fn resident_name(&self, crawlers: &[Crawler], id: u64) -> String {
        if let Some(crawler) = crawlers.iter().find(|c| c.genome.seed == id) {
            return crawler.display_name().to_owned();
        }
        if let Some(specimen) = self.distant.iter().find(|p| p.bundle.genome.seed == id) {
            return specimen
                .bundle
                .profile
                .display_name(&specimen.bundle.genome)
                .to_owned();
        }
        format!("Resident {:04X}", id & 0xffff)
    }

    pub(crate) fn instinct_label(&self, id: u64) -> Option<&'static str> {
        if self.life.courtship_goal(id).is_some() {
            return Some("Seeking a nest");
        }
        Some(match self.life.tactic(id)?.mode {
            TacticMode::Scout => "Surveying",
            TacticMode::Stalk => "Stalking",
            TacticMode::Pursue => "Pursuing",
            TacticMode::Flee => "Evading",
            TacticMode::Hiding => "Taking cover",
            TacticMode::Recover => "Recovering",
        })
    }

    pub(crate) fn observation_report(&self) -> Result<String, String> {
        let recent_catches = self
            .notes
            .iter()
            .filter(|note| note.contains(" caught ") && note.ends_with("% energy)"))
            .count();
        super::diagnostics::export(
            &self.life,
            &self.habitat,
            &self.environment,
            self.read_only,
            recent_catches,
        )
    }

    pub(crate) fn population(&self) -> usize {
        self.life.alive_count()
    }

    pub(crate) fn living_lineages(&self) -> super::life::LivingLineages {
        self.life.living_lineages()
    }

    pub(crate) async fn extinct_history(&self, archived: bool) {
        let history = self.life.historical_lineages();
        let census = format!("{} founders · {} births", history.founders, history.births);
        let duration = format!(
            "Local generation {} · {:.0}s of simulated life",
            history.deepest_local_generation,
            self.life.elapsed(),
        );
        let status = if archived {
            "This world’s history remains in the World Library."
        } else {
            "The final state could not be saved."
        };
        passage_lines("This ecosystem went extinct", &[&census, &duration, status]).await;
    }

    pub(crate) fn resident_positions(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.life
            .active_records()
            .map(|record| Vec2::from_array(record.position))
    }

    pub(crate) fn activity_focus(&self) -> Option<Vec2> {
        self.activity_focus
            .filter(|(_, at)| self.life.elapsed() - *at <= 120.)
            .map(|(position, _)| position)
    }

    fn mark_activity(&mut self, at: Vec2) {
        self.activity_focus = Some((at, self.life.elapsed()));
    }

    fn pulse(&mut self, id: u64, kind: AudioKind, at: Vec2, strength: f32) {
        if self.sound_pulses.len() == MAX_PULSES {
            return;
        }
        if let Some(record) = self.life.record(id) {
            self.sound_pulses.push(Pulse {
                kind,
                at,
                sonic: record.genome.sonic,
                strength,
            });
        }
    }

    pub(crate) fn drain_pulses(&mut self) -> impl Iterator<Item = Pulse> + '_ {
        self.sound_pulses.drain(..)
    }

    pub(crate) fn tactic_revision(&self) -> u64 {
        self.tactic_revision
    }

    pub(crate) fn tactic(&self, id: u64) -> Option<Tactic> {
        self.life.tactic(id)
    }

    pub(crate) fn visible(&mut self, visible: &mut Vec<Crawler>, camera: Vec2) {
        let mut order = self
            .life
            .active_records()
            .map(|r| {
                // Resident hysteresis helps avoid swapping full rigs at each
                // small camera change across an equal-distance boundary.
                let near = visible.iter().any(|c| c.genome.seed == r.id);
                let distance =
                    Vec2::from_array(r.position).distance(camera) - if near { 95. } else { 0. };
                (r.id, distance)
            })
            .collect::<Vec<_>>();
        order.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        order.truncate(NORMAL_LIFE);
        let mut i = 0;
        while i < visible.len() {
            if order.iter().any(|&(id, _)| id == visible[i].genome.seed) {
                i += 1;
            } else {
                let c = visible.swap_remove(i);
                if self
                    .life
                    .record(c.genome.seed)
                    .is_some_and(|r| r.death.is_none())
                {
                    self.distant.push(c.to_active());
                }
            }
        }
        for (id, _) in order {
            if let Some(ix) = self.distant.iter().position(|p| p.bundle.genome.seed == id) {
                let stored = self.distant.swap_remove(ix);
                if let Some(r) = self.life.record(id) {
                    visible.push(Crawler::from_active(stored, Vec2::from_array(r.position)));
                }
            }
        }
    }

    pub(crate) fn record_view(&self, id: u64) -> Option<(Role, &'static str, f32)> {
        use super::life::Stage;
        let age = match self.life.stage(id)? {
            Stage::Juvenile => "juvenile",
            Stage::Adult => "mature",
            Stage::Elder => "elder",
            Stage::Dead => "extinct",
        };
        Some((self.life.role(id)?, age, self.life.record(id)?.energy))
    }

    pub(crate) fn palette_atlas(&self) -> Vec<u8> {
        let width = super::engine_field::SIDE;
        let mut rgba = Vec::with_capacity(4 * width * width);
        for i in 0..width * width {
            let x = ((i % width) as f32 + 0.5) / width as f32;
            let y = ((i / width) as f32 + 0.5) / width as f32;
            let field = self.environment.sample(x, y);
            rgba.extend_from_slice(&field.palette);
            rgba.push((u32::from(field.canopy) * 255 / u32::from(STOCK_MAX)) as u8);
        }
        rgba
    }

    pub(crate) fn engine_sample(&self, at: Vec2) -> FieldSample {
        let (x, y) = xy(at);
        self.environment.sample(x, y)
    }

    fn fitness(&self, id: u64, at: Vec2) -> Option<Fitness> {
        self.fitness_in(id, at, self.climate(at))
    }

    fn fitness_in(&self, id: u64, at: Vec2, climate: HabitatSample) -> Option<Fitness> {
        let field = self.engine_sample(at);
        Some(self.phenotypes.get(&id)?.evaluate(Pressure {
            warmth: f32::from(field.warmth) / f32::from(STOCK_MAX),
            moisture: f32::from(climate.moisture) / f32::from(STOCK_MAX),
            canopy: f32::from(field.canopy) / f32::from(STOCK_MAX),
            fertility: f32::from(field.fertility) / f32::from(STOCK_MAX),
        }))
    }

    pub(crate) fn local_fit(&self, id: u64) -> Option<f32> {
        let record = self.life.record(id)?;
        self.fitness(id, Vec2::from_array(record.position))
            .map(|fitness| fitness.score)
    }

    fn shelter_at(&self, shelters: &Shelters, at: Vec2) -> f32 {
        let p = noema_core::Vec2::new(at.x, at.y);
        if self.world.water_ratio(p) < 1. {
            return 0.;
        }
        let baseline = refuge::shelter(self.world, shelters, p);
        let canopy = f32::from(self.engine_sample(at).canopy) / f32::from(STOCK_MAX);
        (baseline + canopy * 0.17).min(1.)
    }

    pub(crate) fn courtship_goal(&self, id: u64) -> Option<Vec2> {
        self.life.courtship_goal(id)
    }

    pub(crate) fn climate(&self, pos: Vec2) -> HabitatSample {
        let (x, y) = xy(pos);
        self.habitat.sample(x, y)
    }

    pub(crate) fn notes(&self) -> &[String] {
        &self.notes
    }

    pub(crate) fn phase_label(&self, pos: Vec2) -> &'static str {
        use super::habitat::Season;
        let climate = self.climate(pos);
        if climate.drought {
            return "Drought";
        }
        match climate.season {
            Season::Bloom => "Bloom",
            Season::Warm => "Warm",
            Season::Harvest => "Harvest",
            Season::Frost => "Frost",
        }
    }

    pub(crate) fn descendants(&self, id: u64) -> (Option<[u64; 2]>, usize) {
        (
            self.life.record(id).and_then(|r| r.parents),
            self.life
                .records()
                .iter()
                .filter(|r| r.parents.is_some_and(|p| p.contains(&id)))
                .count(),
        )
    }

    fn note(&mut self, text: String) {
        if self.notes.len() == MAX_NOTES {
            self.notes.remove(0);
        }
        self.notes
            .push(format!("{}s: {}", self.life.elapsed().floor() as u64, text));
    }

    pub(crate) fn prepare(&self, watch: &mut WatchEcology) {
        // Retain chorus without a second food budget from six display sites.
        watch.set_diet(|_| false);
        watch.apply_climate(|at| {
            let soil = self.climate(at);
            (f32::from(soil.moisture) * 0.45 + f32::from(soil.producer) * 0.55)
                / f32::from(STOCK_MAX)
        });
    }

    // Returns a terrain-aware pursuit or scavenging waypoint, never a teleport.
    pub(crate) fn target(&self, c: &Crawler) -> Option<Vec2> {
        let me = self.life.record(c.genome.seed)?;
        if me.energy > 0.77 {
            return None;
        }
        let head = c.head_pos();
        match self.life.role(me.id)? {
            Role::Predator => None,
            Role::Grazer => self.forage_goal(me.id, head),
            Role::Scavenger => {
                let here = self.climate(head);
                if here.detritus >= 90 {
                    return Some(head);
                }
                let delta = RADIUS * 2. / super::habitat::SIDE as f32;
                [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                    .map(|dir| {
                        (head + dir * delta).clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS))
                    })
                    .into_iter()
                    .filter(|at| self.climate(*at).detritus >= 90)
                    .max_by_key(|p| self.climate(*p).detritus)
            }
        }
    }

    fn forage_goal(&self, id: u64, head: Vec2) -> Option<Vec2> {
        let delta = RADIUS * 2. / super::habitat::SIDE as f32;
        self.best_grazer_patch(
            id,
            head,
            [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .map(|d| (head + d * delta).clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS))),
        )
    }

    fn best_grazer_patch(
        &self,
        id: u64,
        start: Vec2,
        candidates: impl IntoIterator<Item = Vec2>,
    ) -> Option<Vec2> {
        candidates
            .into_iter()
            .filter(|&p| self.world.water_ratio(noema_core::Vec2::new(p.x, p.y)) >= 1.)
            .filter_map(|at| {
                let local = self.climate(at);
                let fit = self.fitness_in(id, at, local);
                Some((
                    grazer_patch_score(local.producer, at.distance(start), fit)?,
                    at,
                ))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    }

    fn graze(&mut self, id: u64, at: Vec2, audible: bool) -> f32 {
        if !self.ticks.wrapping_add(id).is_multiple_of(20)
            || self.life.record(id).is_none_or(|r| r.energy >= 0.87)
            || self.world.water_ratio(noema_core::Vec2::new(at.x, at.y)) < 1.
        {
            return 0.;
        }
        let (x, y) = xy(at);
        let conversion = self.fitness(id, at).map_or(1., |fit| fit.food_yield);
        let Some(stage) = self.life.stage(id) else {
            return 0.;
        };
        let (stock, food) = bite(&mut self.habitat, stage, x, y, conversion);
        if audible && stock >= 10 {
            self.pulse(
                id,
                AudioKind::Graze,
                at,
                f32::from(stock) / f32::from(STOCK_PER_BITE),
            );
        }
        food
    }

    // State advances in fixed ticks, with a frame cap. Any extra elapsed wall
    // time is deliberately not simulated while the application is backgrounded.
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        crawlers: &mut Vec<Crawler>,
        world: World,
        shelters: &Shelters,
    ) {
        if dt <= 0. || self.read_only {
            return;
        }
        self.accumulator = (self.accumulator + dt).min(0.25);
        while self.accumulator + 1e-6 >= STEP {
            self.accumulator -= STEP;
            self.ticks = self.ticks.saturating_add(1);
            if self.ticks.is_multiple_of(10) {
                self.habitat.advance_wilds(1, &self.environment);
            }
            if self.ticks.is_multiple_of(4) {
                self.advance_trophic(crawlers, world, shelters);
            }
            if self.ticks.is_multiple_of(20) {
                self.feed_scavengers(crawlers);
            }
            let mut observations = Vec::with_capacity(POPULATION);
            for c in crawlers.iter() {
                let head = c.head_pos();
                let id = c.genome.seed;
                let food = if self.life.role(id) == Some(Role::Grazer) {
                    self.graze(id, head, true)
                } else {
                    0.
                };
                observations.push(Observation {
                    id,
                    position: head,
                    food,
                    shelter: self.shelter_at(shelters, head),
                });
            }
            // Distant individuals take short deterministic steps. They do
            // not build full visual rigs or emit offscreen audio.
            for index in 0..self.distant.len() {
                let id = self.distant[index].bundle.genome.seed;
                let Some(r) = self.life.record(id).filter(|r| r.death.is_none()) else {
                    continue;
                };
                let mut at = Vec2::from_array(r.position);
                let to_core = |p: Vec2| noema_core::Vec2::new(p.x, p.y);
                let coarse_turn = self.ticks / 20;
                let mut rng = noema_core::SplitMix64::new(id ^ coarse_turn);
                let axis = Vec2::from_angle(rng.range_f32(0., std::f32::consts::TAU));
                let neighbors = [at, at + axis * 122., at - axis * 122.];
                let role = self.life.role(id).unwrap_or(Role::Grazer);
                let tactic = self.life.tactic(id);
                let goal = tactic
                    .and_then(|plan| plan.goal)
                    .or_else(|| self.life.courtship_goal(id))
                    .unwrap_or_else(|| {
                        let dry_neighbors = neighbors
                            .into_iter()
                            .filter(|p| p.abs().max_element() < RADIUS);
                        if role == Role::Grazer && r.energy < 0.77 {
                            if let Some(patch) =
                                self.best_grazer_patch(id, at, dry_neighbors.clone())
                            {
                                return patch;
                            }
                        }
                        dry_neighbors
                            .filter(|p| world.water_ratio(to_core(*p)) >= 1. || *p == at)
                            .max_by_key(|p| {
                                let h = self.climate(*p);
                                if role == Role::Scavenger {
                                    h.detritus
                                } else {
                                    h.producer
                                }
                            })
                            .unwrap_or(at)
                    });
                at += (goal - at).normalize_or_zero()
                    * STEP
                    * 15.
                    * tactic.map_or(1., |plan| plan.speed);

                let current = world.flow(to_core(at), self.life.elapsed() as f32);
                at = (at + vec2(current.x, current.y) * STEP)
                    .clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS));
                let (x, y) = xy(at);
                let food = if self.ticks.wrapping_add(id).is_multiple_of(20) && r.energy < 0.84 {
                    match role {
                        Role::Grazer => self.graze(id, at, false),
                        Role::Scavenger => f32::from(self.habitat.scavenge(x, y, 75)) / 75. * 0.11,
                        Role::Predator => 0.,
                    }
                } else {
                    0.
                };
                observations.push(Observation {
                    id,
                    position: at,
                    food,
                    shelter: self.shelter_at(shelters, at),
                });
            }
            let mut modifiers = [(0, 1.); POPULATION];
            for (slot, observation) in modifiers.iter_mut().zip(&observations) {
                *slot = (
                    observation.id,
                    self.fitness(observation.id, observation.position)
                        .map_or(1., |value| value.metabolism),
                );
            }
            let modifiers = &mut modifiers[..observations.len()];
            modifiers.sort_unstable_by_key(|&(id, _)| id);
            self.life.tick_with_metabolism(STEP, &observations, |id| {
                modifiers
                    .binary_search_by_key(&id, |&(id, _)| id)
                    .map_or(1., |i| modifiers[i].1)
            });
            for c in crawlers.iter_mut() {
                if let Some(growth) = self.life.growth(c.genome.seed) {
                    c.profile.growth_stage = growth;
                }
            }
            for event in self.life.events().to_vec() {
                match event {
                    LifeEvent::Born {
                        id,
                        parents,
                        genome,
                        position,
                    } => {
                        let genome = *genome;
                        self.phenotypes.insert(id, Phenotype::of(&genome));
                        let a = self.resident_name(crawlers, parents[0]);
                        let b = self.resident_name(crawlers, parents[1]);
                        let mut profile = OrganismProfile::new_for_genome(&genome, 0);
                        profile.growth_stage = self.life.growth(id).unwrap_or(1.);
                        let name = profile.display_name(&genome).to_owned();
                        self.note(format!("{name} hatched near {a} and {b}"));
                        self.distant.push(ActiveSpecimen::new(
                            noema_core::profile::SpecimenBundle::new(genome, profile),
                            crate::individual::IndividualId::biosphere(self.seed, id),
                            Default::default(),
                            Default::default(),
                        ));
                        self.mark_activity(position);
                        self.pulse(id, AudioKind::Hatch, position, 0.85);
                    }
                    LifeEvent::Died { id, position } => {
                        let (x, y) = xy(position);
                        self.habitat.deposit(x, y, 760);
                        self.mark_activity(position);
                        self.note(format!(
                            "{} died; remains enrich the soil",
                            self.resident_name(crawlers, id)
                        ));
                        self.phenotypes.remove(&id);
                        crawlers.retain(|c| c.genome.seed != id);
                        self.distant.retain(|p| p.bundle.genome.seed != id);
                    }
                }
            }
        }
    }

    fn advance_trophic(&mut self, crawlers: &[Crawler], world: World, shelters: &Shelters) {
        let to_core = |p: Vec2| noema_core::Vec2::new(p.x, p.y);
        let mut samples = Vec::with_capacity(POPULATION);
        // Near and distant residents take part in the same hunt. Full motion
        // rigs only supply fresher positions for the currently visible subset.
        for record in self.life.active_records() {
            let position = crawlers
                .iter()
                .find(|c| c.genome.seed == record.id)
                .map_or(Vec2::from_array(record.position), Crawler::head_pos);
            samples.push(TrophicSample {
                id: record.id,
                position,
                cover: self.shelter_at(shelters, position),
                water: world.water_ratio(to_core(position)) < 1.,
            });
        }
        self.tactic_revision = self.tactic_revision.wrapping_add(1);
        let environment = &self.environment;
        for caught in self.life.advance_trophic(4. * STEP, &samples, |candidate| {
            let p = to_core(candidate);
            (candidate.is_finite()
                && candidate.abs().max_element() < RADIUS
                && world.water_ratio(p) >= 1.)
                .then(|| {
                    let (x, y) = xy(candidate);
                    let canopy = f32::from(environment.sample(x, y).canopy) / f32::from(STOCK_MAX);
                    (refuge::shelter(world, shelters, p) + canopy * 0.17).min(1.)
                })
        }) {
            if let Some(prey) = samples.iter().find(|entry| entry.id == caught.prey) {
                self.mark_activity(prey.position);
                self.pulse(
                    caught.hunter,
                    AudioKind::Strike,
                    prey.position,
                    (caught.energy * 7.).clamp(0., 1.),
                );
            }
            self.note(format!(
                "{} caught {} ({}% energy)",
                self.resident_name(crawlers, caught.hunter),
                self.resident_name(crawlers, caught.prey),
                (caught.energy * 100.).round() as u32,
            ));
        }
    }

    fn feed_scavengers(&mut self, crawlers: &[Crawler]) {
        for me in crawlers {
            let id = me.genome.seed;
            if self.life.role(id) != Some(Role::Scavenger)
                || self
                    .life
                    .record(id)
                    .is_none_or(|r| r.energy < 0.08 || r.energy > 0.82)
            {
                continue;
            }
            let head = me.head_pos();
            let (x, y) = xy(head);
            let taken = self.habitat.scavenge(x, y, 155);
            if taken > 0 {
                self.life.adjust_energy(id, f32::from(taken) / 155. * 0.16);
                self.mark_activity(head);
                self.pulse(id, AudioKind::Scavenge, head, f32::from(taken) / 155.);
                self.note(format!("{} scavenged remains", me.display_name()));
            }
        }
    }

    pub(crate) fn checkpoint(
        &mut self,
        watch: &WatchEcology,
        bodies: &[Crawler],
        clock: f32,
        force: bool,
    ) -> Result<(), String> {
        if self.read_only || (!force && self.life.elapsed() - self.last_checkpoint < 12.) {
            return Ok(());
        }
        let snapshot = Snapshot {
            habitat: self.habitat.to_json()?,
            life: self.life.to_json().map_err(|e| e.to_string())?,
            ecology: watch.memorize(),
            profiles: bodies
                .iter()
                .map(Crawler::to_active)
                .chain(self.distant.iter().cloned())
                .collect(),
            clock,
            notes: self.notes.clone(),
            last_unix: now_unix(),
        };
        save::checkpoint(&self.root, self.seed, &snapshot).map_err(|e| e.to_string())?;
        self.last_checkpoint = self.life.elapsed();
        Ok(())
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) async fn offline_choice(seconds: u64, ticks: u32) -> bool {
    let mut pressed: Option<(u64, bool)> = None;
    let mut armed = false;
    loop {
        clear_background(Color::from_rgba(14, 20, 36, 255));
        let w = screen_width();
        let h = screen_height();
        let width = (w - 28.).min(520.);
        let x = (w - width) * 0.5;
        let top = (h * 0.30).max(18.);
        draw_text("WHILE YOU WERE AWAY", x, top, 24., WHITE);
        draw_text(
            &format!(
                "Away: {} min   /   Preview: {ticks} soil ticks",
                seconds / 60
            ),
            x,
            top + 29.,
            16.,
            SKYBLUE,
        );
        draw_text(
            "No creatures age, breed, or die in this preview.",
            x,
            top + 52.,
            (width / 23.).clamp(12., 18.),
            WHITE,
        );
        let full = Rect::new(x, top + 68., width, 48.);
        let skip = Rect::new(x, top + 122., width, 48.);
        for (b, label) in [
            (full, "Apply estimated weather and soil changes"),
            (skip, "Resume unchanged"),
        ] {
            draw_rectangle(b.x, b.y, b.w, b.h, Color::from_rgba(33, 47, 77, 255));
            draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.2, SKYBLUE);
            draw_text(
                label,
                b.x + 10.,
                b.y + 29.,
                (b.w / 22.).clamp(12., 18.),
                WHITE,
            );
        }
        let points = touches();
        let dpi = macroquad::window::screen_dpi_scale().max(1.);
        for t in &points {
            let p = t.position / dpi;
            match t.phase {
                TouchPhase::Started if armed && pressed.is_none() => {
                    pressed = if full.contains(p) {
                        Some((t.id, true))
                    } else if skip.contains(p) {
                        Some((t.id, false))
                    } else {
                        None
                    };
                }
                TouchPhase::Ended => {
                    if let Some((id, apply)) = pressed.take() {
                        if t.id == id && (if apply { full } else { skip }).contains(p) {
                            return apply;
                        }
                    }
                }
                TouchPhase::Cancelled => pressed = None,
                _ => (),
            }
        }
        if points.is_empty() {
            armed = true;
        }
        next_frame().await;
    }
}

pub(crate) async fn passage(title: &str, detail: &str) {
    passage_lines(title, &[detail]).await;
}

async fn passage_lines(title: &str, details: &[&str]) {
    // Require release so the previous screen's touch cannot automatically exit.
    let mut armed = false;
    loop {
        clear_background(Color::from_rgba(14, 20, 36, 255));
        let w = screen_width();
        let h = screen_height();
        let fit = |line: &str, size: u16| {
            let width = measure_text(line, None, size, 1.).width;
            let f = f32::from(size) * ((w - 38.) / width.max(1.)).clamp(0.05, 1.);
            (width * f / f32::from(size), f)
        };
        let (tw, fs) = fit(title, 29);
        draw_text(title, (w - tw) * 0.5, h * 0.4, fs, WHITE);
        let line_step = (h * 0.075).min(27.);
        for (i, detail) in details.iter().enumerate() {
            let (dw, fs) = fit(detail, 19);
            draw_text(
                detail,
                (w - dw) * 0.5,
                h * 0.48 + i as f32 * line_step,
                fs,
                SKYBLUE,
            );
        }
        let back = "Tap to return to the hub";
        let (bw, fs) = fit(back, 18);
        draw_text(back, (w - bw) * 0.5, h * 0.74, fs, WHITE);
        let down = touches().iter().any(|t| {
            matches!(
                t.phase,
                TouchPhase::Started | TouchPhase::Moved | TouchPhase::Stationary
            )
        });
        if armed && down {
            return;
        }
        if !down {
            armed = true;
        }
        next_frame().await;
    }
}
