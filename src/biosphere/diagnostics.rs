//! Deliberately aggregate user-selected export. No creature names, genomes,
//! individual identifiers, profile paths, raw journal, or network output.
use super::{
    engine_field::{BiomeKind, EngineField, SIDE},
    habitat::Habitat,
    life::{Life, Role},
};
use noema_core::aetherium::RADIUS;
use serde::Serialize;

const BIOMES: [BiomeKind; 11] = [
    BiomeKind::OpenWater,
    BiomeKind::Reedbank,
    BiomeKind::PearlFen,
    BiomeKind::LanternCanopy,
    BiomeKind::Sporewood,
    BiomeKind::GlassMeadow,
    BiomeKind::PrismBarrens,
    BiomeKind::BasaltWastes,
    BiomeKind::EmberSteppe,
    BiomeKind::FrostScree,
    BiomeKind::TwilightHeath,
];

#[derive(Default, Serialize)]
struct BiomeReading {
    name: &'static str,
    grid_cells: u16,
    producer_stock: u32,
    living: u16,
    grazers: u16,
    hunters: u16,
    scavengers: u16,
    living_descendants: u16,
    highest_living_genome_generation: Option<u32>,
}

#[derive(Serialize)]
struct Observation {
    schema: &'static str,
    build_revision: &'static str,
    world_seed_hex: String,
    simulated_seconds: f64,
    habitat_updates: u64,
    living: usize,
    founders_alive: usize,
    descendants_alive: usize,
    historical_births: usize,
    historical_deaths: usize,
    recovered_read_only: bool,
    recent_catches_in_journal: usize,
    biomes: [BiomeReading; BIOMES.len()],
}

pub(super) fn export(
    life: &Life,
    habitat: &Habitat,
    engine: &EngineField,
    recovered_read_only: bool,
    recent_catches_in_journal: usize,
) -> Result<String, String> {
    let mut biomes = BIOMES.map(|biome| BiomeReading {
        name: biome.name(),
        ..Default::default()
    });
    for i in 0..SIDE * SIDE {
        let x = ((i % SIDE) as f32 + 0.5) / SIDE as f32;
        let y = ((i / SIDE) as f32 + 0.5) / SIDE as f32;
        let row = &mut biomes[engine.sample(x, y).biome as usize];
        row.grid_cells += 1;
        row.producer_stock += u32::from(habitat.sample(x, y).producer);
    }
    let mut descendants_alive = 0;
    for resident in life.active_records() {
        let [x, y] = resident.position.map(|axis| axis / (2. * RADIUS) + 0.5);
        let row = &mut biomes[engine.sample(x, y).biome as usize];
        row.living += 1;
        match Role::of(&resident.genome) {
            Role::Grazer => row.grazers += 1,
            Role::Predator => row.hunters += 1,
            Role::Scavenger => row.scavengers += 1,
        }
        if resident.parents.is_some() {
            descendants_alive += 1;
            row.living_descendants += 1;
        }
        row.highest_living_genome_generation = Some(
            row.highest_living_genome_generation
                .map_or(resident.genome.generation, |old| {
                    old.max(resident.genome.generation)
                }),
        );
    }
    serde_json::to_string_pretty(&Observation {
        schema: "noema.wilds.observation.v1",
        build_revision: option_env!("NOEMA_ANDROID_REVISION").unwrap_or("local"),
        world_seed_hex: format!("{:016x}", life.world_seed()),
        simulated_seconds: life.elapsed(),
        habitat_updates: habitat.tick(),
        living: life.alive_count(),
        founders_alive: life.alive_count() - descendants_alive,
        descendants_alive,
        historical_births: life
            .records()
            .iter()
            .filter(|r| r.parents.is_some())
            .count(),
        historical_deaths: life.records().len() - life.alive_count(),
        recovered_read_only,
        recent_catches_in_journal,
        biomes,
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::Vec2;
    use noema_core::microfauna::Form;

    #[test]
    fn report_reconciles_population_and_carries_no_private_specimen_fields() {
        let mut life = Life::new(13);
        life.register_at(71, Form::Moth.generate(71), Vec2::ZERO)
            .unwrap();
        life.register_at(72, Form::Mantis.generate(72), Vec2::X * 960.)
            .unwrap();
        let text = export(&life, &Habitat::new(13), &EngineField::build(13), false, 0).unwrap();
        let report: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["living"], 2);
        assert_eq!(report["founders_alive"], 2);
        assert_eq!(report["descendants_alive"], 0);
        let rows = report["biomes"].as_array().unwrap();
        assert_eq!(rows.len(), 11);
        let sum = |key: &str| {
            rows.iter()
                .map(|row| row[key].as_u64().unwrap())
                .sum::<u64>()
        };
        assert_eq!(sum("grid_cells"), 1024);
        assert_eq!(sum("living"), 2);
        assert_eq!(sum("grazers"), 1);
        assert_eq!(sum("hunters"), 1);
        assert!(!text.contains("\"genome\"") && !text.contains("\"id\""));
        assert!(!text.contains("\"position\"") && !text.contains("\"notes\""));
    }
}
