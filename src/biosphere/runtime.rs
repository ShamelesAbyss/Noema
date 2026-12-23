//! Android Biosphere wires the real NOEMA rigs to one survival/carrion/climate state.
use super::{
    habitat::{Habitat, HabitatSample, STOCK_MAX},
    life::{Event as LifeEvent, Life, Observation, Role},
    save,
};
use crate::{
    aetherium::watch_ecology::{EventKind, Memory, WatchEcology},
    creature::Crawler,
    persistence::ActiveSpecimen,
};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{shelter::Shelters, World, RADIUS},
    profile::OrganismProfile,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const STEP: f32 = 0.05;
const MAX_NOTES: usize = 32;
const NORMAL_LIFE: usize = 8;
const FOUNDERS: usize = 32;
const POPULATION: usize = 64;
const FOOD_PORTION: u16 = 235;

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
    harvested: Vec<(u64, f32)>,
    read_only: bool,
    distant: Vec<ActiveSpecimen>,
    last_checkpoint: f64,
    pub(crate) world_clock: f32,
    offline_seconds: u64,
}

fn xy(pos: Vec2) -> (f32, f32) {
    let normalized = (pos / (2. * RADIUS) + 0.5).clamp(Vec2::ZERO, Vec2::ONE);
    (normalized.x, normalized.y)
}

fn label(crawlers: &[Crawler], id: u64) -> String {
    crawlers.iter().find(|c| c.genome.seed == id).map_or_else(
        || format!("Resident {:04X}", (id & 0xffff)),
        |c| c.display_name().to_owned(),
    )
}

impl Runtime {
    pub(crate) fn open(
        root: PathBuf,
        world: World,
        ecology: &mut WatchEcology,
        candidates: &mut Vec<Crawler>,
    ) -> Result<Self, String> {
        let seed = world.seed;
        let opened = save::load::<Snapshot>(&root, seed).map_err(|e| e.to_string())?;
        let recovered = matches!(&opened, save::Open::Recovered(_));
        let (life, habitat, notes, world_clock, distant, last_unix) = match opened {
            save::Open::Fresh => {
                let mut life = Life::with_capacity(seed, POPULATION);
                for c in candidates.iter() {
                    life.register_at(c.genome.seed, c.genome.clone(), c.head_pos())?;
                }
                let habitat = Habitat::with_hydrology(seed, |x, y| {
                    let px = (x - 0.5) * 2. * RADIUS;
                    let py = (y - 0.5) * 2. * RADIUS;
                    let banks = world.water_ratio(noema_core::Vec2::new(px, py));
                    ((1. - (banks - 0.65).max(0.) * 0.54).clamp(0., 1.) * f32::from(STOCK_MAX))
                        as u16
                });
                let mut distant = Vec::with_capacity(POPULATION);
                // Seed genuine individuals in other habitats without allocating
                // a render rig, audio nodes, or a world-sized visible scene.
                let mut rng = noema_core::SplitMix64::new(seed ^ 0x4f55_544c_414e_4453);
                for i in candidates.len()..FOUNDERS {
                    let form = noema_core::microfauna::Form::PRISM[i % 8];
                    let generated = rng.next_u64();
                    let genome = form.generate(generated);
                    let region = noema_core::aetherium::Region::ALL[i % 5];
                    let anchor = world.landmark(region);
                    let at = vec2(
                        anchor.x + rng.range_f32(-320., 320.),
                        anchor.y + rng.range_f32(-260., 260.),
                    );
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
        let mut state = Self {
            root,
            seed,
            life,
            habitat,
            notes,
            accumulator: 0.,
            ticks: 0,
            harvested: Vec::with_capacity(NORMAL_LIFE),
            read_only: recovered,
            distant,
            last_checkpoint,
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
        let ran = self.habitat.advance(ticks.min(120));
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

    pub(crate) fn population(&self) -> usize {
        self.life.alive_count()
    }

    pub(crate) fn visible(&mut self, visible: &mut Vec<Crawler>, camera: Vec2) {
        let mut order = self
            .life
            .records()
            .iter()
            .filter(|r| r.death.is_none())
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

    pub(crate) fn latest_note(&self) -> Option<&str> {
        self.notes.last().map(String::as_str)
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

    pub(crate) fn prepare(&self, watch: &mut WatchEcology, crawlers: &[Crawler]) {
        watch.set_diet(|voice| {
            crawlers
                .iter()
                .find(|c| c.voice_id() == voice)
                .is_some_and(|c| self.life.role(c.genome.seed) == Some(Role::Grazer))
        });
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
            Role::Grazer => None,
            Role::Predator => self
                .life
                .records()
                .iter()
                .filter(|r| {
                    r.death.is_none() && r.id != me.id && self.life.role(r.id) == Some(Role::Grazer)
                })
                .map(|r| Vec2::from_array(r.position))
                .filter(|p| p.distance_squared(head) <= 420_f32.powi(2))
                .min_by(|a, b| {
                    a.distance_squared(head)
                        .total_cmp(&b.distance_squared(head))
                }),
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

    // State advances in fixed ticks, with a frame cap. Any extra elapsed wall
    // time is deliberately not simulated while the application is backgrounded.
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        watch: &WatchEcology,
        crawlers: &mut Vec<Crawler>,
        world: World,
        shelters: &Shelters,
    ) {
        if dt <= 0. || self.read_only {
            return;
        }
        for event in watch.events().iter().filter(|e| e.kind == EventKind::Fed) {
            if let Some(c) = crawlers.iter().find(|c| c.voice_id() == event.actor) {
                if self.life.role(c.genome.seed) != Some(Role::Grazer) {
                    continue;
                }
                let (x, y) = xy(event.at);
                let actual = self.habitat.graze(x, y, FOOD_PORTION);
                if actual > 0 {
                    self.harvested.push((
                        c.genome.seed,
                        f32::from(actual) / f32::from(FOOD_PORTION) * 0.44,
                    ));
                }
            }
        }
        self.accumulator = (self.accumulator + dt).min(0.25);
        while self.accumulator + 1e-6 >= STEP {
            self.accumulator -= STEP;
            self.ticks = self.ticks.saturating_add(1);
            if self.ticks.is_multiple_of(10) {
                self.habitat.advance(1);
            }
            if self.ticks.is_multiple_of(20) {
                self.food_web(crawlers, world, shelters);
            }
            let mut observations = crawlers
                .iter()
                .map(|c| {
                    let head = c.head_pos();
                    Observation {
                        id: c.genome.seed,
                        position: head,
                        food: self
                            .harvested
                            .iter()
                            .filter(|(id, _)| *id == c.genome.seed)
                            .map(|(_, food)| food)
                            .sum(),
                        shelter: shelters.cover(noema_core::Vec2::new(head.x, head.y)),
                    }
                })
                .collect::<Vec<_>>();
            // Distant individuals take short deterministic steps. They do
            // not build full visual rigs or emit offscreen audio.
            for p in &self.distant {
                let id = p.bundle.genome.seed;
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
                let at_best = neighbors
                    .into_iter()
                    .filter(|p| p.abs().max_element() < RADIUS)
                    .max_by_key(|p| {
                        let h = self.climate(*p);
                        if role == Role::Scavenger {
                            h.detritus
                        } else {
                            h.producer
                        }
                    })
                    .unwrap_or(at);
                if at_best != at {
                    at += (at_best - at).normalize_or_zero() * STEP * 15.;
                }
                let current = world.flow(to_core(at), self.life.elapsed() as f32);
                at = (at + vec2(current.x, current.y) * STEP)
                    .clamp(Vec2::splat(-RADIUS), Vec2::splat(RADIUS));
                let (x, y) = xy(at);
                let food = if self.ticks.is_multiple_of(20) && r.energy < 0.84 {
                    match role {
                        Role::Grazer => f32::from(self.habitat.graze(x, y, 95)) / 95. * 0.025,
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
                    shelter: shelters.cover(to_core(at)),
                });
            }
            self.harvested.clear();
            self.life.tick(STEP, &observations);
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
                        let a = label(crawlers, parents[0]);
                        let b = label(crawlers, parents[1]);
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
                        let _ = position;
                    }
                    LifeEvent::Died { id, position } => {
                        let (x, y) = xy(position);
                        self.habitat.deposit(x, y, 760);
                        self.note(format!(
                            "{} died; remains enrich the soil",
                            label(crawlers, id)
                        ));
                        crawlers.retain(|c| c.genome.seed != id);
                        self.distant.retain(|p| p.bundle.genome.seed != id);
                    }
                }
            }
        }
    }

    fn food_web(&mut self, crawlers: &[Crawler], world: World, shelters: &Shelters) {
        for me in crawlers {
            let id = me.genome.seed;
            let head = me.head_pos();
            let (x, y) = xy(head);
            if self
                .life
                .record(id)
                .is_none_or(|r| r.energy < 0.08 || r.energy > 0.82)
            {
                continue;
            }
            match self.life.role(id) {
                Some(Role::Predator) => {
                    let prey = crawlers
                        .iter()
                        .filter(|c| {
                            c.genome.seed != id
                                && self.life.role(c.genome.seed) == Some(Role::Grazer)
                        })
                        .filter(|c| c.head_pos().distance_squared(head) < 52_f32.powi(2))
                        .min_by(|a, b| {
                            a.head_pos()
                                .distance_squared(head)
                                .total_cmp(&b.head_pos().distance_squared(head))
                        });
                    if let Some(prey) = prey {
                        let p = prey.head_pos();
                        let roof = shelters.cover(noema_core::Vec2::new(p.x, p.y));
                        let water = world.water_ratio(noema_core::Vec2::new(p.x, p.y)) < 1.;
                        let transferred = if roof < 0.58 && !water {
                            -self
                                .life
                                .adjust_energy(prey.genome.seed, -0.11)
                                .unwrap_or(0.)
                        } else {
                            0.
                        };
                        if transferred > 0. {
                            self.life.adjust_energy(id, transferred * 0.68);
                            self.note(format!(
                                "{} caught {}",
                                me.display_name(),
                                prey.display_name()
                            ));
                        } else {
                            self.life.adjust_energy(id, -0.022);
                        }
                    }
                }
                Some(Role::Scavenger) => {
                    let taken = self.habitat.scavenge(x, y, 155);
                    if taken > 0 {
                        self.life.adjust_energy(id, f32::from(taken) / 155. * 0.16);
                        self.note(format!("{} scavenged remains", me.display_name()));
                    }
                }
                _ => (),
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
        let (dw, fs) = fit(detail, 19);
        draw_text(detail, (w - dw) * 0.5, h * 0.48, fs, SKYBLUE);
        draw_text(
            "Tap to return to the world library",
            20.,
            h * 0.68,
            18.,
            WHITE,
        );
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
