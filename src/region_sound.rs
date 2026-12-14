//! Optional cues follow the focused companion, never the camera. A newly
//! observed region must hold for a bounded dwell before the score changes.
use noema_core::aetherium::{Region, World};
use noema_core::Vec2;

const DWELL_SECONDS: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palette {
    pub cue: u8,
    pub nature: bool,
    pub gain: f32,
}

#[derive(Default)]
pub(crate) struct RegionSound {
    companion: Option<u64>,
    playing: Option<Region>,
    candidate: Option<Region>,
    dwell: f32,
}

impl RegionSound {
    pub fn update(&mut self, world: World, at: Vec2, identity: u64, dt: f32) -> Option<Palette> {
        if self.companion != Some(identity) {
            *self = Self {
                companion: Some(identity),
                ..Self::default()
            };
        }
        if !at.x.is_finite() || !at.y.is_finite() || !dt.is_finite() {
            return self.playing.map(palette);
        }
        let region = world.region(at);
        if self.playing == Some(region) {
            self.candidate = None;
            self.dwell = 0.;
        } else if self.candidate != Some(region) {
            self.candidate = Some(region);
            self.dwell = 0.;
        } else {
            self.dwell += dt.clamp(0., 0.06);
            if self.dwell >= DWELL_SECONDS {
                self.playing = Some(region);
                self.candidate = None;
                self.dwell = 0.;
            }
        }
        self.playing.map(palette)
    }
}

fn palette(region: Region) -> Palette {
    let (cue, nature, gain) = match region {
        Region::Forest => (2, true, 0.13),
        Region::River => (1, true, 0.16),
        Region::Grove => (0, false, 0.14),
        Region::Expanse => (1, false, 0.07),
        Region::Cathedral => (2, false, 0.10),
    };
    Palette { cue, nature, gain }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_same_route_initializations_choose_prescribed_regions() {
        let world = World::new(0xa37e);
        for region in Region::ALL {
            let mut score = RegionSound::default();
            for _ in 0..25 {
                score.update(world, world.landmark(region), 12, 0.04);
            }
            assert_eq!(score.playing, Some(region));
            assert!(palette(region).gain <= 0.16);
        }
    }

    #[test]
    fn crossings_hold_current_music_and_switching_companions_starts_fresh() {
        let world = World::new(0xa37e);
        let f = world.landmark(Region::Forest);
        let r = world.landmark(Region::River);
        let mut score = RegionSound::default();
        for _ in 0..26 {
            score.update(world, f, 1, 0.03);
        }
        for i in 0..100 {
            let pos = if i % 2 == 0 { f } else { r };
            assert_eq!(
                score.update(world, pos, 1, 0.06),
                Some(palette(Region::Forest))
            );
        }
        let invalid = Vec2::new(f32::NAN, 10.);
        assert_eq!(
            score.update(world, invalid, 1, 1.0),
            Some(palette(Region::Forest))
        );
        assert_eq!(score.update(world, r, 2, 1.0), None);
        for _ in 0..25 {
            score.update(world, r, 2, 0.04);
        }
        assert_eq!(score.playing, Some(Region::River));
    }
}
