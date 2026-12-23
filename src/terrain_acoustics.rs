//! RESONANCE path sampling for AETHERIUM's top-down geography. World waystones and feeding calls use this adapter; the memorial and language synthesizer do not.
use eidolith::{
    resonance_acoustics::{trace_acoustic_path, AcousticPath},
    worldforge::cosmogenesis::materials::CosmoMatter,
};
use noema_core::{
    aetherium::{shelter::Shelters, World, RADIUS},
    Vec2,
};

/// Cell size in AETHERIUM units, independent of camera zoom and display scale.
const CELL: f32 = 24.0;

fn tile(v: f32) -> i32 {
    // RESONANCE reads up to 16 neighboring cells. Bound world inputs before
    // integer conversion and arithmetic, including when loading old saves.
    (v.clamp(-2.0 * RADIUS, 2.0 * RADIUS) / CELL).floor() as i32
}

fn acoustic_material(world: World, shelters: &Shelters, x: i32, y: i32) -> CosmoMatter {
    let p = Vec2::new((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL);
    if (world.river(p.x) - p.y).abs() < world.river_width(p.x) {
        CosmoMatter::Water
    } else if shelters.cover(p) >= 0.64 {
        // The dense core of a canopy is a porous timber proxy for acoustics,
        // not new solid terrain or a collision wall.
        CosmoMatter::Timber
    } else {
        CosmoMatter::Air
    }
}

pub(crate) fn waystone_path(
    world: World,
    shelters: &Shelters,
    source: Vec2,
    listener: Vec2,
) -> Option<AcousticPath> {
    if !source.is_finite() || !listener.is_finite() {
        return None;
    }
    Some(trace_acoustic_path(
        tile(source.x),
        tile(source.y),
        tile(listener.x),
        tile(listener.y),
        |x, y| acoustic_material(world, shelters, x, y),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use noema_core::aetherium::DEFAULT_SEED;

    #[test]
    fn seeded_river_changes_a_live_waystone_path() {
        let world = World::new(DEFAULT_SEED);
        let shelters = Shelters::new(world);
        let x = 0.;
        let on_river = world.river(x);
        let path = |y| {
            waystone_path(
                world,
                &shelters,
                Vec2::new(x + CELL * 4., y),
                Vec2::new(x - CELL * 4., y),
            )
            .unwrap()
        };
        let wet = path(on_river);
        let dry = path(on_river - CELL * 20.);
        assert_eq!(wet.distance, dry.distance);
        assert!(wet.occluded_tiles > dry.occluded_tiles);
        assert!(wet.occlusion_gain < dry.occlusion_gain);
        assert!(wet.brightness < dry.brightness);
        assert!(wet.pan > 0.);
        assert_eq!(path(on_river), wet);
    }

    #[test]
    fn seeded_canopy_increases_reflections_without_touching_world_state() {
        let world = World::new(DEFAULT_SEED);
        let shelters = Shelters::new(world);
        let roof = shelters.canopies[0].center;
        let open = Vec2::new(world.offset.x + 2_000., world.offset.y + 2_000.);
        let enclosed = waystone_path(world, &shelters, roof, roof).unwrap();
        let outdoors = waystone_path(world, &shelters, open, open).unwrap();
        assert!(enclosed.enclosure > outdoors.enclosure);
        assert!(waystone_path(world, &shelters, Vec2::new(f32::NAN, 0.), roof).is_none());
        let far = Vec2::new(f32::MAX, f32::MIN);
        let bounded = waystone_path(world, &shelters, far, roof).unwrap();
        assert!(bounded.distance.is_finite());
        assert!((0.04..=1.0).contains(&bounded.occlusion_gain));
    }
}
