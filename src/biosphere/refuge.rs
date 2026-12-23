//! Cover for the synthetic ecology, shared by birth, perception, and evasion.
use noema_core::{
    aetherium::{shelter::Shelters, Region, World},
    Vec2,
};

pub(super) fn shelter(world: World, canopies: &Shelters, at: Vec2) -> f32 {
    if !at.is_finite() || world.water_ratio(at) < 1. {
        return 0.;
    }
    let region = world.region(at);
    let (base, contrast) = match region {
        Region::Forest => (0.21, 0.65),
        Region::Grove => (0.16, 0.59),
        Region::Cathedral => (0.13, 0.58),
        Region::Expanse => (0.07, 0.56),
        Region::River => unreachable!("wet cells do not provide dry shelter"),
    };
    // Low-frequency seeded ridges leave exposed corridors between pockets of
    // brush or stone. Nearby residents sample the same smooth field.
    let cycle = ((world.seed >> 32) as u32 & 0xffff) as f32 * 0.013;
    let along = (at.x * 0.015 + at.y * 0.008 + cycle).sin() * 0.5 + 0.5;
    let across = (at.y * 0.017 - at.x * 0.006 + cycle * 0.57).cos() * 0.5 + 0.5;
    let pocket = (along * across).powi(2);
    canopies.cover(at).max(base + contrast * pocket)
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::aetherium::RADIUS;

    #[test]
    fn dry_cover_is_seeded_and_spreads_outside_the_genesis_grove() {
        for seed in [0, 1, 41, u64::MAX] {
            let world = World::living(seed);
            let roofs = Shelters::new(world);
            for region in [Region::Forest, Region::Cathedral, Region::Expanse] {
                let (mut nesting, mut open) = (false, false);
                for y in -30..=30 {
                    for x in -30..=30 {
                        let p = Vec2::new(x as f32, y as f32) * (RADIUS / 30.);
                        if world.region(p) != region {
                            continue;
                        }
                        let cover = shelter(world, &roofs, p);
                        assert_eq!(cover, shelter(world, &roofs, p));
                        assert!(cover.is_finite() && (0. ..=1.).contains(&cover));
                        nesting |= cover >= 0.28;
                        open |= cover < 0.28;
                    }
                }
                assert!(nesting && open, "{seed} {region:?}");
            }
            for x in [-1000., 0., 1000.] {
                let p = Vec2::new(x, world.river(x));
                assert_eq!(shelter(world, &roofs, p), 0.);
            }
        }
    }
}
