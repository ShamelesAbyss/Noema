//! Age-aware assimilation from one shared, finite producer stock.
use super::{habitat::Habitat, life::Stage};

pub(super) const STOCK_PER_BITE: u16 = 38;
const ADULT_RATION: f32 = 0.018;
// Growing grazers convert the same bite more efficiently. A sheltered juvenile
// with a full patch can reach courtship condition; barren patches give nothing.
const JUVENILE_RATION: f32 = 0.046;

pub(super) fn bite(
    habitat: &mut Habitat,
    stage: Stage,
    x: f32,
    y: f32,
    conversion: f32,
) -> (u16, f32) {
    if stage == Stage::Dead {
        return (0, 0.);
    }
    let stock = habitat.graze(x, y, STOCK_PER_BITE);
    let ration = if stage == Stage::Juvenile {
        JUVENILE_RATION
    } else {
        ADULT_RATION
    };
    let food = f32::from(stock) / f32::from(STOCK_PER_BITE) * ration * conversion;
    (stock, food)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::biosphere::life::{Event, Life, Observation};
    use macroquad::prelude::Vec2;
    use noema_core::microfauna::Form;

    #[test]
    fn stage_changes_assimilation_without_changing_stock_debit() {
        for (stage, ration) in [
            (Stage::Juvenile, JUVENILE_RATION),
            (Stage::Adult, ADULT_RATION),
            (Stage::Elder, ADULT_RATION),
        ] {
            let mut habitat = Habitat::new(41);
            habitat.seed_producers(|_, _| 2 * STOCK_PER_BITE);
            let (stock, food) = bite(&mut habitat, stage, 0.5, 0.5, 0.90);
            assert_eq!(stock, STOCK_PER_BITE);
            assert_eq!(habitat.sample(0.5, 0.5).producer, STOCK_PER_BITE);
            assert_eq!(food, ration * 0.90);
        }
    }

    #[test]
    fn partial_and_empty_patches_only_pay_for_real_stock() {
        for stage in [Stage::Juvenile, Stage::Adult] {
            let mut habitat = Habitat::new(41);
            habitat.seed_producers(|_, _| STOCK_PER_BITE / 2);
            let (stock, food) = bite(&mut habitat, stage, 0.5, 0.5, 1.);
            assert_eq!(stock, STOCK_PER_BITE / 2);
            let ration = if stage == Stage::Juvenile {
                JUVENILE_RATION
            } else {
                ADULT_RATION
            };
            assert_eq!(food, ration * 0.5);
            assert_eq!(habitat.sample(0.5, 0.5).producer, 0);
            assert_eq!(bite(&mut habitat, stage, 0.5, 0.5, 1.17), (0, 0.));
        }
        let mut habitat = Habitat::new(41);
        habitat.seed_producers(|_, _| STOCK_PER_BITE);
        assert_eq!(bite(&mut habitat, Stage::Dead, 0.5, 0.5, 1.), (0, 0.));
        assert_eq!(habitat.sample(0.5, 0.5).producer, STOCK_PER_BITE);
    }

    #[test]
    fn sheltered_juvenile_with_real_stock_reaches_courtship_energy_after_maturity() {
        let mut life = Life::new(41);
        for id in 1..=2 {
            life.register(id, Form::Moth.generate(id)).unwrap();
        }
        let observe = |id, x, food| Observation {
            id,
            position: Vec2::new(x, 0.),
            food,
            shelter: 0.70,
        };
        for _ in 0..29 {
            life.tick(0.1, &[observe(1, 0., 0.), observe(2, 20., 0.)]);
        }
        let [Event::Born { id, .. }] = life.events() else {
            panic!("expected the fixture's two parents to produce one newborn");
        };
        let id = *id;
        let dry_life = Life::from_json(&life.to_json().unwrap()).unwrap();
        let run = |mut life: Life, initial: u16| {
            let mut habitat = Habitat::new(41);
            habitat.seed_producers(|_, _| initial);
            for tick in 1..=400 {
                let food = if (tick + id).is_multiple_of(20) {
                    let stage = life.stage(id).unwrap();
                    bite(&mut habitat, stage, 0.5, 0.5, 1.).1
                } else {
                    0.
                };
                life.tick(0.05, &[observe(id, 10., food)]);
            }
            assert_eq!(life.stage(id), Some(Stage::Adult));
            assert_eq!(
                habitat.sample(0.5, 0.5).producer,
                initial.saturating_sub(20 * STOCK_PER_BITE)
            );
            life.record(id).unwrap().energy
        };
        let fed = run(life, 21 * STOCK_PER_BITE);
        assert!(fed >= 0.65, "post-maturity energy: {fed}");
        assert!(run(dry_life, 0) < 0.46);
    }
}
