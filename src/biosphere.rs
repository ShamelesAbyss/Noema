#[cfg(any(target_os = "android", test))]
mod adaptation;
#[cfg(any(target_os = "android", test))]
mod diagnostics;
#[cfg(any(target_os = "android", test))]
mod diet_decision;
#[cfg(any(target_os = "android", test))]
mod diet_recall;
#[cfg(any(target_os = "android", test))]
mod diet_snapshot;
#[cfg(any(target_os = "android", test))]
mod diet_traits;
#[cfg(any(target_os = "android", test))]
pub(crate) mod engine_field;
#[cfg(target_os = "android")]
pub(crate) mod forage_view;
#[cfg(any(target_os = "android", test))]
mod founder;
#[cfg(any(target_os = "android", test))]
mod grazing;
mod habitat;
pub(crate) mod life;
#[cfg(any(target_os = "android", test))]
mod opportunity;
#[cfg(any(target_os = "android", test))]
mod refuge;
#[cfg(target_os = "android")]
pub(crate) mod runtime;
mod save;
#[cfg(test)]
mod wilds_soak;

#[cfg(test)]
mod integrated_tests {
    use super::{
        habitat::Habitat,
        life::{Life, Observation, Stage},
    };
    use macroquad::prelude::Vec2;
    use noema_core::Genome;

    #[test]
    fn producer_depletion_limits_energy_and_carrion_reenters_the_world() {
        let mut habitat = Habitat::with_hydrology(41, |x, _| if x < 0.3 { 4096 } else { 0 });
        let mut life = Life::new(41);
        let genome = Genome::from_seed(11);
        life.register_at(genome.seed, genome.clone(), Vec2::ZERO)
            .unwrap();
        let stock = habitat.sample(0.1, 0.2).producer;
        assert!(stock > 0);
        assert_eq!(habitat.graze(0.1, 0.2, stock), stock);
        assert_eq!(habitat.graze(0.1, 0.2, 400), 0);
        let at = Observation {
            id: genome.seed,
            position: Vec2::ZERO,
            food: 0.,
            shelter: 0.,
        };
        for _ in 0..2000 {
            life.tick(0.1, &[at]);
            if life.stage(genome.seed) == Some(Stage::Dead) {
                break;
            }
        }
        assert_eq!(life.stage(genome.seed), Some(Stage::Dead));
        habitat.deposit(0.1, 0.2, 760);
        let carrion = habitat.sample(0.1, 0.2).detritus;
        assert!(carrion > 0);
        assert!(habitat.scavenge(0.1, 0.2, 110) > 0);
        habitat.advance(12);
        assert!(habitat.sample(0.1, 0.2).detritus < carrion);
        let decoded = Habitat::from_json(&habitat.to_json().unwrap(), 41).unwrap();
        assert_eq!(decoded.sample(0.1, 0.2), habitat.sample(0.1, 0.2));
    }
}
