//! Android Biosphere wires the real NOEMA rigs to one survival/carrion/climate state.
use super::{
    adaptation::{Fitness, Phenotype, Pressure},
    diet_decision::{DietDecision, DietMemory, DietPolicy, DietSenses, Food},
    diet_recall::DietRecall,
    diet_snapshot::DietSnapshot,
    engine_field::{EngineField, FieldSample},
    founder,
    grazing::{bite, STOCK_PER_BITE},
    habitat::{Habitat, HabitatSample, STOCK_MAX},
    life::{Event as LifeEvent, Life, Observation, Role, Tactic, TacticMode, TrophicSample},
    opportunity::{self, Demand, Patch, Prey},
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
    profile::OrganismProfile,
    temperament::TinyBrain,
    Genome,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

const STEP: f32 = 0.05;
const MAX_NOTES: usize = 32;
const NORMAL_LIFE: usize = 8;
const FOUNDERS: usize = 32;
const POPULATION: usize = 64;
const MAX_PULSES: usize = 12;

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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    diet_memories: Vec<(u64, DietSnapshot)>,
}

struct Forager {
    policy: DietPolicy,
    brain: TinyBrain,
    memory: DietMemory,
    meals: [u32; 3],
    recall: DietRecall,
    returning: bool,
    choice: Option<DietDecision>,
    goal: Option<Vec2>,
}

impl Forager {
    fn new(genome: &Genome) -> Self {
        Self {
            policy: DietPolicy::from_genome(genome),
            brain: TinyBrain::from_genome(genome),
            memory: DietMemory::default(),
            meals: [0; 3],
            recall: DietRecall::default(),
            returning: false,
            choice: None,
            goal: None,
        }
    }
    fn intent(&self) -> Option<Food> {
        if self.returning {
            None
        } else {
            self.choice.and_then(|d| d.choice)
        }
    }

    fn consumed(&mut self, food: Food, gain: f32) -> bool {
        if !gain.is_finite() || gain <= 0. {
            return false;
        }
        let first = self.meals[food.index()] == 0;
        self.meals[food.index()] = self.meals[food.index()].saturating_add(1);
        self.memory.record_consumed(food, gain);
        first
    }
}

fn food_label(food: Food) -> &'static str {
    match food {
        Food::Graze => "Plants",
        Food::Scavenge => "Carrion",
        Food::Hunt => "Prey",
    }
}

fn diet_action(food: Food) -> &'static str {
    match food {
        Food::Graze => "Seeking plants",
        Food::Scavenge => "Seeking carrion",
        Food::Hunt => "Tracking prey",
    }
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
    foragers: BTreeMap<u64, Forager>,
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

fn rank_for_detail(order: &mut [(u64, f32)], inspected: Option<u64>) {
    // Keep an inspected, living resident from falling out of the same
    // bounded full-rig budget as the camera moves or nearby residents pass.
    order.sort_unstable_by(|a, b| {
        (inspected == Some(b.0))
            .cmp(&(inspected == Some(a.0)))
            .then_with(|| a.1.total_cmp(&b.1))
            .then_with(|| a.0.cmp(&b.0))
    });
}

#[cfg(test)]
mod detail_tests {
    use super::*;

    #[test]
    fn inspection_pins_only_an_existing_resident_within_the_normal_budget() {
        let mut order = (1..=10).map(|id| (id, id as f32)).collect::<Vec<_>>();
        rank_for_detail(&mut order, Some(10));
        assert_eq!(order[0].0, 10);
        assert_eq!(order[1].0, 1);
        assert_eq!(order[..NORMAL_LIFE].len(), 8);
        rank_for_detail(&mut order, Some(999));
        assert_eq!(order[0].0, 1);
        assert_eq!(order[7].0, 8);
        assert!(!order[..NORMAL_LIFE].iter().any(|r| r.0 == 10));
        rank_for_detail(&mut order, None);
        assert_eq!(order[0].0, 1);
    }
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
        let mut saved_diets = Vec::new();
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
                    let (x, y) = xy(at);
                    let genome = founder::generate(rng.next_u64(), i, environment.sample(x, y));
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
                saved_diets = s.diet_memories;
                (life, habitat, s.notes, s.clock, restored, s.last_unix)
            }
        };
        let last_checkpoint = life.elapsed();
        let phenotypes = life
            .active_records()
            .map(|r| (r.id, Phenotype::of(&r.genome)))
            .collect();
        let mut foragers: BTreeMap<_, _> = life
            .active_records()
            .map(|r| (r.id, Forager::new(&r.genome)))
            .collect();
        if saved_diets.len() > foragers.len() {
            return Err("Too many individual food memories".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for (id, saved) in saved_diets {
            if !seen.insert(id) {
                return Err("Duplicate individual food memory".into());
            }
            let forager = foragers
                .get_mut(&id)
                .ok_or("Food memory is not for a living resident")?;
            (forager.memory, forager.meals, forager.recall) = saved.restore();
        }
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
            foragers,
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
        state.visible(candidates, vec2(anchor.x, anchor.y), None);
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
                actor: id,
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

    pub(crate) fn visible(
        &mut self,
        visible: &mut Vec<Crawler>,
        camera: Vec2,
        inspected: Option<u64>,
    ) {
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
        rank_for_detail(&mut order, inspected);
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

    // A food choice is only a waypoint; no stock moves until feeding.
    pub(crate) fn target(&self, c: &Crawler) -> Option<Vec2> {
        self.foragers.get(&c.genome.seed)?.goal
    }

    pub(crate) fn diet_readout(
        &self,
        id: u64,
    ) -> Option<crate::android_panels::DietReadout<'static>> {
        let d = self.foragers.get(&id)?;
        Some(crate::android_panels::DietReadout {
            preference: food_label(d.policy.preference()),
            last_food: d.memory.last_food().map(food_label),
            action: if d.returning {
                Some("Returning to known food")
            } else {
                d.intent().map(diet_action)
            },
        })
    }

    fn consumed(&mut self, id: u64, food: Food, gain: f32, at: Vec2, crawlers: &[Crawler]) {
        let now = self.life.elapsed();
        if self.foragers.get_mut(&id).is_some_and(|d| {
            d.recall.remember_paid(food, at.to_array(), now, gain);
            d.consumed(food, gain)
        }) {
            let name = self.resident_name(crawlers, id);
            self.note(format!(
                "{name} first ate {}",
                food_label(food).to_ascii_lowercase()
            ));
            self.mark_activity(at);
        }
    }

    fn feed_at(&mut self, id: u64, at: Vec2, audible: bool, crawlers: &[Crawler]) -> f32 {
        if !self.ticks.wrapping_add(id).is_multiple_of(20)
            || self
                .life
                .record(id)
                .is_none_or(|r| r.energy <= 0. || r.energy >= 0.87 || r.death.is_some())
            || self.world.water_ratio(noema_core::Vec2::new(at.x, at.y)) < 1.
        {
            return 0.;
        }
        let Some(food) = self.foragers.get(&id).and_then(Forager::intent) else {
            return 0.;
        };
        let (x, y) = xy(at);
        let fit = self.fitness(id, at).map_or(1., |fit| fit.food_yield);
        let (taken, budget, gain, kind) = match food {
            Food::Graze => {
                let Some(stage) = self.life.stage(id) else {
                    return 0.;
                };
                let (taken, gain) = bite(&mut self.habitat, stage, x, y, fit);
                (taken, STOCK_PER_BITE, gain, AudioKind::Graze)
            }
            Food::Scavenge => {
                let taken = self.habitat.scavenge(x, y, 75);
                (
                    taken,
                    75,
                    f32::from(taken) / 75. * 0.15 * fit,
                    AudioKind::Scavenge,
                )
            }
            Food::Hunt => return 0., // Life performs the real contact transfer.
        };
        if taken > 0 {
            // Life credits 0.42 of the swallowed ration, with a reserve cap.
            self.consumed(id, food, gain * 0.42, at, crawlers);
            if audible && taken >= 10 {
                self.pulse(id, kind, at, f32::from(taken) / f32::from(budget));
            }
        }
        gain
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
            let mut observations = Vec::with_capacity(POPULATION);
            for c in crawlers.iter() {
                let head = c.head_pos();
                let id = c.genome.seed;
                let food = self.feed_at(id, head, true, crawlers);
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
                let tactic = self.life.tactic(id);
                let proposed = at + axis * 122.;
                let trial = if world.water_ratio(to_core(proposed)) >= 1. {
                    proposed
                } else {
                    at
                };
                let goal = tactic
                    .and_then(|plan| plan.goal)
                    .or_else(|| self.life.courtship_goal(id))
                    .or_else(|| self.foragers.get(&id).and_then(|d| d.goal))
                    .unwrap_or(trial);
                let exploratory_speed =
                    self.foragers
                        .get(&id)
                        .and_then(|d| d.choice)
                        .map_or(1., |d| {
                            if d.choice.is_none() {
                                0.7 + d.explore * 0.45
                            } else {
                                1.
                            }
                        });
                at += (goal - at).normalize_or_zero()
                    * STEP
                    * 15.
                    * tactic
                        .filter(|p| p.goal.is_some())
                        .map_or(exploratory_speed, |p| p.speed);

                let current = world.flow(to_core(at), self.life.elapsed() as f32);
                at = (at + vec2(current.x, current.y) * STEP)
                    .clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS));
                let food = self.feed_at(id, at, false, crawlers);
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
                        // Crossover creates an inherited policy, never a copy of either parent's memory.
                        self.foragers.insert(id, Forager::new(&genome));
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
                        self.foragers.remove(&id);
                        crawlers.retain(|c| c.genome.seed != id);
                        self.distant.retain(|p| p.bundle.genome.seed != id);
                    }
                }
            }
        }
    }

    fn choose_diets(&mut self, samples: &[TrophicSample]) {
        // Fixed simulation cadence, stable IDs and at most 64 residents.
        // Stagger choices after the first update to bound work on the phone.
        let turn = self.ticks / 4;
        let mut seen_prey = Vec::with_capacity(POPULATION);
        for sample in samples {
            let id = sample.id;
            let Some(resident) = self.life.record(id) else {
                continue;
            };
            let Some(actor) = self.foragers.get(&id) else {
                continue;
            };
            if actor.choice.is_some() && !(turn + id % 3).is_multiple_of(3) {
                continue;
            }
            let position = sample.position;
            let radius = RADIUS * 2. / super::habitat::SIDE as f32;
            let patch = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| {
                let at = (position + d * radius).clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS));
                let stock = self.climate(at);
                Patch {
                    position: at.to_array(),
                    dry: self.world.water_ratio(noema_core::Vec2::new(at.x, at.y)) >= 1.,
                    plants: stock.producer,
                    carrion: stock.detritus,
                }
            });
            seen_prey.clear();
            let mut threat: f32 = 0.;
            for other in samples {
                if other.id == id {
                    continue;
                }
                let Some(other_diet) = self.foragers.get(&other.id) else {
                    continue;
                };
                let distance_squared = position.distance_squared(other.position);
                if distance_squared > 240. * 240. {
                    continue;
                }
                if other_diet.intent() == Some(Food::Hunt)
                    && other_diet.policy.can_hunt(&actor.policy)
                {
                    threat = threat.max((1. - distance_squared.sqrt() / 240.).clamp(0., 1.));
                }
                seen_prey.push(Prey {
                    id: other.id,
                    position: other.position.to_array(),
                    eligible: other_diet.intent() != Some(Food::Hunt)
                        && actor.policy.can_hunt(&other_diet.policy),
                    water: other.water,
                    cover: other.cover,
                });
            }
            let available = opportunity::observe(
                position.to_array(),
                id,
                &patch,
                &seen_prey,
                230.,
                Demand {
                    plants: 380,
                    carrion: 210,
                },
            );
            let prior_alarm = self
                .life
                .tactic(id)
                .filter(|plan| matches!(plan.mode, TacticMode::Flee | TacticMode::Hiding))
                .map_or(0., |plan| plan.readout.vigilance);
            // Check stock only after entering sensory range of a remembered
            // location, never at a distance. A return is not a meal.
            let now = self.life.elapsed();
            let local = position.to_array();
            let arrival = [Food::Graze, Food::Scavenge].map(|food| {
                actor
                    .recall
                    .arrived_site(food, local, now)
                    .is_some_and(|at| {
                        let h = self.climate(Vec2::from_array(at));
                        if food == Food::Graze {
                            h.producer == 0
                        } else {
                            h.detritus == 0
                        }
                    })
            });
            let remembered = if !sample.water && threat < 0.45 && resident.energy < 0.65 {
                let visible_stock = available
                    .plants
                    .map_or(0., |p| p.score)
                    .max(available.carrion.map_or(0., |p| p.score));
                [Food::Graze, Food::Scavenge]
                    .into_iter()
                    .filter_map(|food| {
                        let reward = actor.memory.confidence(food);
                        let point = Vec2::from_array(actor.recall.waypoint(food, local, now)?);
                        let quarry = available.prey.map_or(0., |p| p.score);
                        let dry =
                            |p: Vec2| self.world.water_ratio(noema_core::Vec2::new(p.x, p.y)) >= 1.;
                        (visible_stock < 0.19
                            && quarry < 0.22 + 0.38 * reward
                            && dry(position.lerp(point, 0.33))
                            && dry(position.lerp(point, 0.67))
                            && dry(point))
                        .then_some((reward, point))
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, p)| p)
            } else {
                None
            };
            let Some(actor) = self.foragers.get_mut(&id) else {
                continue;
            };
            for (food, empty) in [Food::Graze, Food::Scavenge].into_iter().zip(arrival) {
                if empty {
                    actor.recall.forget_empty_on_arrival(food, local, now);
                }
            }
            actor.memory.advance(if actor.choice.is_some() {
                12. * STEP
            } else {
                4. * STEP
            });
            let decision = actor.policy.choose(
                &actor.memory,
                &actor.brain,
                DietSenses {
                    hunger: 1. - resident.energy,
                    threat,
                    refuge: sample.cover,
                    alarm_memory: prior_alarm,
                    // If forage locally collapses but a nearby cell still has stock,
                    // walking to that patch can be a better bet than switching diets.
                    plant: available.plants.map_or(0., |p| p.score),
                    carrion: available.carrion.map_or(0., |p| p.score),
                    quarry: available.prey.map_or(0., |p| p.score),
                    dry: !sample.water,
                    mature: !matches!(self.life.stage(id), Some(super::life::Stage::Juvenile)),
                },
            );
            actor.returning = remembered.is_some();
            actor.goal = remembered.or_else(|| match decision.choice {
                Some(Food::Graze) => available.plants.map(|p| Vec2::from_array(p.position)),
                Some(Food::Scavenge) => available.carrion.map(|p| Vec2::from_array(p.position)),
                _ => None,
            });
            actor.choice = Some(decision);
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
        self.choose_diets(&samples);
        self.tactic_revision = self.tactic_revision.wrapping_add(1);
        let environment = &self.environment;
        let foragers = &self.foragers;
        let catches = self.life.advance_trophic_with_diet(
            4. * STEP,
            &samples,
            |candidate| {
                let p = to_core(candidate);
                (candidate.is_finite()
                    && candidate.abs().max_element() < RADIUS
                    && world.water_ratio(p) >= 1.)
                    .then(|| {
                        let (x, y) = xy(candidate);
                        let canopy =
                            f32::from(environment.sample(x, y).canopy) / f32::from(STOCK_MAX);
                        (refuge::shelter(world, shelters, p) + canopy * 0.17).min(1.)
                    })
            },
            |id, _| {
                if foragers.get(&id).and_then(Forager::intent) == Some(Food::Hunt) {
                    Role::Predator
                } else {
                    Role::Grazer
                }
            },
            |hunter, prey| {
                foragers
                    .get(&hunter)
                    .zip(foragers.get(&prey))
                    .is_some_and(|(a, b)| a.policy.can_hunt(&b.policy))
            },
        );
        for caught in catches {
            if let Some(prey) = samples.iter().find(|entry| entry.id == caught.prey) {
                self.consumed(
                    caught.hunter,
                    Food::Hunt,
                    caught.gained,
                    prey.position,
                    crawlers,
                );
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
        let profiles: Vec<_> = bodies
            .iter()
            .map(Crawler::to_active)
            .chain(self.distant.iter().cloned())
            .collect();
        let mut ids = std::collections::BTreeSet::new();
        if profiles.len() != self.life.alive_count()
            || profiles.iter().any(|p| {
                let genome = &p.bundle.genome;
                !ids.insert(genome.seed)
                    || self
                        .life
                        .record(genome.seed)
                        .is_none_or(|r| r.death.is_some() || r.genome != *genome)
            })
        {
            return Err("Living resident profiles no longer match the ecosystem".into());
        }
        let snapshot = Snapshot {
            habitat: self.habitat.to_json()?,
            life: self.life.to_json().map_err(|e| e.to_string())?,
            ecology: watch.memorize(),
            profiles,
            clock,
            notes: self.notes.clone(),
            last_unix: now_unix(),
            diet_memories: self
                .foragers
                .iter()
                .filter(|(_, d)| d.meals != [0; 3])
                .map(|(&id, d)| (id, DietSnapshot::capture(&d.memory, d.meals, d.recall)))
                .collect(),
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
