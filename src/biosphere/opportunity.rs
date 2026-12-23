//! Read-only dietary affordances. A plan is not a meal.
pub(super) const MAX_PATCHES: usize = 16;
pub(super) const MAX_PREY: usize = 64;
const MAX_REACH: f32 = 512.;
const REFUGE_COVER: f32 = 0.64;

#[derive(Clone, Copy, Debug)]
pub(super) struct Patch {
    pub(super) position: [f32; 2],
    pub(super) dry: bool,
    pub(super) plants: u16,
    pub(super) carrion: u16,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Prey {
    pub(super) id: u64,
    pub(super) position: [f32; 2],
    pub(super) eligible: bool,
    pub(super) water: bool,
    pub(super) cover: f32,
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Demand {
    pub(super) plants: u16,
    pub(super) carrion: u16,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StockOpportunity {
    pub(super) position: [f32; 2],
    pub(super) available: u16,
    pub(super) score: f32,
    pub(super) effort: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PreyOpportunity {
    pub(super) id: u64,
    pub(super) distance: f32,
    pub(super) score: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Opportunities {
    pub(super) plants: Option<StockOpportunity>,
    pub(super) carrion: Option<StockOpportunity>,
    pub(super) prey: Option<PreyOpportunity>,
}

fn distance(origin: [f32; 2], at: [f32; 2], reach: f32) -> Option<f32> {
    let dx = at[0] - origin[0];
    let dy = at[1] - origin[1];
    let squared = dx * dx + dy * dy;
    (squared.is_finite() && squared <= reach * reach).then(|| squared.sqrt())
}
fn rank(best: &mut Option<StockOpportunity>, at: [f32; 2], stock: u16, demand: u16, effort: f32) {
    if stock == 0 || demand == 0 {
        return;
    }
    let score = f32::from(stock.min(demand)) / f32::from(demand) / (1. + effort * 1.2);
    if best.is_none_or(|old| {
        score
            .total_cmp(&old.score)
            .then_with(|| old.effort.total_cmp(&effort))
            .then_with(|| old.position[0].total_cmp(&at[0]))
            .then_with(|| old.position[1].total_cmp(&at[1]))
            .is_gt()
    }) {
        *best = Some(StockOpportunity {
            position: at,
            available: stock,
            score,
            effort,
        });
    }
}
/// Bounded, deterministic selection. Observing a patch twice never creates food.
pub(super) fn observe(
    origin: [f32; 2],
    actor: u64,
    patches: &[Patch],
    prey: &[Prey],
    reach: f32,
    demand: Demand,
) -> Opportunities {
    let mut out = Opportunities::default();
    if !reach.is_finite() || reach <= 0. || !origin.into_iter().all(f32::is_finite) {
        return out;
    }
    let reach = reach.min(MAX_REACH);
    for p in patches.iter().take(MAX_PATCHES).filter(|p| p.dry) {
        let Some(d) = distance(origin, p.position, reach) else {
            continue;
        };
        let effort = (d / reach).min(1.);
        rank(&mut out.plants, p.position, p.plants, demand.plants, effort);
        rank(
            &mut out.carrion,
            p.position,
            p.carrion,
            demand.carrion,
            effort,
        );
    }
    for p in prey.iter().take(MAX_PREY) {
        if p.id == actor
            || !p.eligible
            || p.water
            || !p.cover.is_finite()
            || p.cover >= REFUGE_COVER
        {
            continue;
        }
        let Some(d) = distance(origin, p.position, reach) else {
            continue;
        };
        if out
            .prey
            .is_none_or(|old| d < old.distance || (d == old.distance && p.id < old.id))
        {
            let effort = (d / reach).min(1.);
            let score = (1. - p.cover.clamp(0., 1.)) / (1. + effort * 1.2);
            out.prey = Some(PreyOpportunity {
                id: p.id,
                distance: d,
                score,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_observations_in_reach_make_affordances() {
        let demand = Demand {
            plants: 50,
            carrion: 100,
        };
        let sparse = Patch {
            position: [0.; 2],
            dry: true,
            plants: 2,
            carrion: 80,
        };
        let prey = Prey {
            id: 2,
            position: [25., 0.],
            eligible: true,
            water: false,
            cover: 0.,
        };
        let protected = Prey {
            id: 3,
            position: [1., 0.],
            cover: 0.7,
            ..prey
        };
        let a = observe([0.; 2], 1, &[sparse], &[protected, prey], 230., demand);
        let b = observe(
            [0.; 2],
            1,
            &[sparse, sparse],
            &[prey, protected],
            230.,
            demand,
        );
        assert_eq!(a, b);
        assert_eq!(a.prey.unwrap().id, 2);
        assert!(a.plants.unwrap().score < a.carrion.unwrap().score);
        assert_eq!(a.carrion.unwrap().available, 80);
        assert_eq!(
            observe([f32::NAN, 0.], 1, &[sparse], &[prey], 230., demand),
            Opportunities::default()
        );
    }
}
