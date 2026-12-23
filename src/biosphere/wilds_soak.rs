//! Policy-controlled headless soak, not the Android scheduler or renderer.
//! Uses the production world, cover, habitat budget, genetics, Life state,
//! trophic planner and checkpoints. Fixture foragers can pick stock-rich dry
//! points near their settlement; their speed/sampling are not phone tuning.

use super::{
    habitat::{Habitat, STOCK_MAX},
    life::{Event, Life, Observation, Role, TrophicSample},
    refuge,
};
use macroquad::prelude::Vec2;
use noema_core::{
    aetherium::{shelter::Shelters, Region, World, RADIUS},
    microfauna::Form,
    Vec2 as CoreVec2,
};
use std::collections::{BTreeMap, BTreeSet};

const STEP: f32 = 0.05;
const TICKS: usize = 3600;

fn core(p: Vec2) -> CoreVec2 {
    CoreVec2::new(p.x, p.y)
}

fn coordinates(p: Vec2) -> (f32, f32) {
    let p = p / (2. * RADIUS) + 0.5;
    (p.x, p.y)
}

#[derive(Debug, PartialEq)]
struct Result {
    seconds: f64,
    founders_alive: usize,
    founder_sectors: usize,
    births: usize,
    deaths: usize,
    transfers: usize,
    deepest: usize,
    highest_generation_at_end: usize,
    ending_population: usize,
    checksum: u64,
}

fn soak(seed: u64) -> Result {
    let world = World::living(seed);
    let shelters = Shelters::new(world);
    let cover = |p: Vec2| refuge::shelter(world, &shelters, core(p));
    let dry = |p: Vec2| p.abs().max_element() < RADIUS && world.water_ratio(core(p)) >= 1.;
    let mut habitat = Habitat::with_hydrology(seed, |x, y| {
        let p = Vec2::new(x - 0.5, y - 0.5) * (2. * RADIUS);
        ((1. - (world.water_ratio(core(p)) - 0.65).max(0.) * 0.54).clamp(0., 1.)
            * f32::from(STOCK_MAX)) as u16
    });
    let mut life = Life::with_capacity(seed, 64);
    let mut district = BTreeMap::new();
    let mut founder_sectors = BTreeSet::new();
    let mut checksum = 0_u64;
    for (i, region) in [
        Region::Forest,
        Region::Grove,
        Region::Expanse,
        Region::Cathedral,
    ]
    .into_iter()
    .enumerate()
    {
        let landmark = world.landmark(region);
        let anchor = Vec2::new(landmark.x, landmark.y);
        let mut choices = Vec::new();
        for x in -7..=7 {
            for y in -7..=7 {
                let p = anchor + Vec2::new(x as f32, y as f32) * 40.;
                if dry(p) && world.region(core(p)) == region {
                    let (x, y) = coordinates(p);
                    let c = cover(p);
                    if (0.42..0.64).contains(&c) {
                        choices.push((habitat.sample(x, y).producer, p));
                    }
                }
            }
        }
        let patch = choices
            .into_iter()
            .max_by_key(|(stock, _)| *stock)
            .unwrap()
            .1;
        founder_sectors.insert((
            ((patch.x + RADIUS) / 900.).floor() as i32,
            ((patch.y + RADIUS) / 900.).floor() as i32,
        ));
        for j in 0..8 {
            let id = (i * 8 + j + 1) as u64;
            let form = match j {
                0..=5 => {
                    if j % 2 == 0 {
                        Form::Moth
                    } else {
                        Form::Gnat
                    }
                }
                6 => Form::Beetle,
                _ => Form::Mantis,
            };
            let offset = Vec2::from_angle(j as f32 * std::f32::consts::TAU / 8.);
            let radius = match form {
                Form::Mantis => 160.,
                Form::Beetle => 65.,
                _ => 28.,
            };
            let p = patch + offset * radius;
            let p = if dry(p) { p } else { patch };
            district.insert(id, patch);
            life.register_at(id, form.generate(id), p).unwrap();
            checksum = checksum.rotate_left(5)
                ^ u64::from(p.x.to_bits())
                ^ (u64::from(p.y.to_bits()) << 32);
        }
    }
    let mut births = 0;
    let mut deaths = 0;
    let mut transfers = 0;
    let mut deepest = 0;
    let mut observations = Vec::with_capacity(64);
    let mut samples = Vec::with_capacity(64);
    for tick in 1..=TICKS {
        if tick.is_multiple_of(10) {
            habitat.advance(1);
        }
        if tick.is_multiple_of(4) {
            samples.clear();
            samples.extend(
                life.records()
                    .iter()
                    .filter(|r| r.death.is_none())
                    .map(|r| {
                        let position = Vec2::from_array(r.position);
                        TrophicSample {
                            id: r.id,
                            position,
                            cover: cover(position),
                            water: !dry(position),
                        }
                    }),
            );
            transfers += life
                .advance_trophic(STEP * 4., &samples, |p| dry(p).then(|| cover(p)))
                .len();
        }
        observations.clear();
        for r in life.records().iter().filter(|r| r.death.is_none()) {
            let mut p = Vec2::from_array(r.position);
            let patch = district[&r.id];
            let role = life.role(r.id).unwrap();
            let tactic = life.tactic(r.id);
            let goal = tactic.and_then(|t| t.goal).unwrap_or_else(|| {
                // Keep a few nearby peers within the same basin to make
                // successive generations possible; each basin is isolated.
                let phase = (r.id % 499) as f32 + (tick / 200) as f32;
                let radius = match role {
                    Role::Predator => 145.,
                    Role::Scavenger => 70.,
                    Role::Grazer if r.energy >= 0.68 => 25.,
                    Role::Grazer => 175.,
                };
                let options = [
                    patch + Vec2::from_angle(phase) * radius,
                    patch + Vec2::from_angle(phase + 1.6) * radius,
                    patch + Vec2::from_angle(phase - 1.6) * radius,
                    patch,
                ];
                options
                    .into_iter()
                    .filter(|q| dry(*q))
                    .max_by(|a, b| {
                        let value = |q: Vec2| {
                            let (x, y) = coordinates(q);
                            let sample = habitat.sample(x, y);
                            match role {
                                Role::Grazer if r.energy >= 0.68 => cover(q) * 800.,
                                Role::Grazer => f32::from(sample.producer) - q.distance(p) * 1.1,
                                Role::Scavenger => f32::from(sample.detritus),
                                Role::Predator => -cover(q) * 400.,
                            }
                        };
                        value(*a).total_cmp(&value(*b))
                    })
                    .unwrap_or(p)
            });
            let delta = goal - p;
            let speed = tactic.map_or(1., |t| t.speed);
            let candidate = p + delta.normalize_or_zero() * delta.length().min(speed * STEP * 22.);
            if dry(candidate) {
                p = candidate;
            }
            let food = if (tick as u64).wrapping_add(r.id).is_multiple_of(20) && r.energy < 0.88 {
                let (x, y) = coordinates(p);
                match role {
                    Role::Grazer => f32::from(habitat.graze(x, y, 17)) * 0.00175,
                    Role::Scavenger => f32::from(habitat.scavenge(x, y, 45)) * 0.0018,
                    Role::Predator => 0.,
                }
            } else {
                0.
            };
            observations.push(Observation {
                id: r.id,
                position: p,
                shelter: cover(p),
                food,
            });
        }
        life.tick(STEP, &observations);
        for event in life.events() {
            match *event {
                Event::Born {
                    id,
                    parents,
                    ref genome,
                    ..
                } => {
                    births += 1;
                    deepest = deepest.max(genome.generation as usize);
                    district.insert(id, district[&parents[0]]);
                }
                Event::Died { position, .. } => {
                    deaths += 1;
                    let (x, y) = coordinates(position);
                    habitat.deposit(x, y, 760);
                }
            }
        }
    }
    let save = life.to_json().unwrap();
    let loaded = Life::from_json(&save).unwrap();
    assert_eq!(loaded.world_seed(), seed);
    assert_eq!(loaded.alive_count(), life.alive_count());
    assert_eq!(loaded.records().len(), life.records().len());
    for (before, after) in life.records().iter().zip(loaded.records()) {
        assert_eq!(before.id, after.id);
        assert_eq!(before.genome, after.genome);
        assert_eq!(before.parents, after.parents);
        assert_eq!(before.death.is_some(), after.death.is_some());
        assert!((before.energy - after.energy).abs() < 0.000001);
        assert!(
            Vec2::from_array(before.position).distance(Vec2::from_array(after.position)) < 0.001
        );
    }
    let environment = habitat.to_json().unwrap();
    assert_eq!(Habitat::from_json(&environment, seed).unwrap(), habitat);
    let living = life.records().iter().filter(|r| r.death.is_none());
    Result {
        seconds: life.elapsed(),
        founders_alive: living.clone().filter(|r| r.parents.is_none()).count(),
        founder_sectors: founder_sectors.len(),
        births,
        deaths,
        transfers,
        deepest,
        highest_generation_at_end: living
            .map(|r| r.genome.generation as usize)
            .max()
            .unwrap_or(0),
        ending_population: life.alive_count(),
        checksum,
    }
}

#[test]
fn independent_seeded_settlements_turn_over_without_restocking() {
    let first = soak(1);
    let other = soak(771);
    eprintln!("policy-controlled native ecology 1: {first:?}; 771: {other:?}");
    assert_eq!(first, soak(1), "replay of the same policy and seed");
    assert_ne!(first.checksum, other.checksum);
    for sample in [first, other] {
        assert!(sample.seconds > 160.);
        assert!(sample.founder_sectors >= 4);
        assert_eq!(sample.founders_alive, 0);
        assert!(sample.deaths >= 32);
        assert!(sample.births >= 8);
        assert!(sample.highest_generation_at_end >= 2);
        assert!(sample.ending_population > 0 && sample.ending_population <= 64);
    }
}
