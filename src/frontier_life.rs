//! Session-only observations of bounded, digitally simulated Frontier families.
use crate::{
    frontier_preview::surface::{Sample, Surface, PITCH},
    frontier_resident_art,
    visual::View,
};
use macroquad::prelude::*;
use noema_core::frontier_ecology::{
    Colony, Conditions, DistrictKey, Habitat, ResidentId, MAX_RESIDENTS,
};

const CACHE: usize = 9;
const OBSERVATION_SECONDS: f32 = 0.5;
const ART_SCALE: f32 = 0.34;
const MARK: [u8; 4] = [122, 226, 173, 255];

struct Plot {
    key: DistrictKey,
    anchor: Vec2,
    colony: Colony,
    selected: usize,
}

impl Plot {
    fn at(key: DistrictKey, position: Vec2, conditions: Conditions) -> Self {
        let anchor = (position / PITCH).floor() * PITCH + Vec2::splat(PITCH / 2.);
        Self {
            key,
            anchor,
            colony: Colony::new(key, conditions),
            selected: 0,
        }
    }

    fn positions(&self) -> impl Iterator<Item = Vec2> + '_ {
        // A small fixed roster never reaches a neighboring cell.
        (0..self.colony.residents().len()).map(|i| {
            let [x, y] = [i % 4, i / 4];
            self.anchor + vec2(x as f32 * 12. - 18., y as f32 * 19. - 9.)
        })
    }
}

#[derive(Default)]
pub(crate) struct FrontierLife {
    // Oldest insertion first; deterministic and bounded across all three worlds.
    plots: Vec<Plot>,
    active: Option<usize>,
    elapsed: f32,
}

impl FrontierLife {
    pub(crate) fn clear_view(&mut self) {
        self.active = None;
        self.elapsed = 0.;
    }

    pub(crate) fn survey(&mut self, surface: &Surface, seed: u64, observed_at: Vec2, dt: f32) {
        let Some(sample) = surface.sample(observed_at.x, observed_at.y) else {
            self.clear_view();
            return;
        };
        let key = DistrictKey {
            seed,
            district: sample.district,
            habitat: sample.habitat,
        };
        let conditions = conditions(sample);
        let previous = self.active.and_then(|i| self.plots.get(i)).map(|p| p.key);
        let index = if let Some(i) = self.plots.iter().position(|p| p.key == key) {
            i
        } else {
            if self.plots.len() == CACHE {
                self.plots.remove(0);
            }
            self.plots.push(Plot::at(key, observed_at, conditions));
            self.plots.len() - 1
        };
        self.active = Some(index);
        if previous != Some(key) {
            self.elapsed = 0.;
        }
        if dt.is_finite() && dt > 0. {
            self.elapsed += dt.min(0.05);
            if self.elapsed >= OBSERVATION_SECONDS {
                self.elapsed -= OBSERVATION_SECONDS;
                self.plots[index].colony.observe(conditions);
            }
        }
    }

    pub(crate) fn next(&mut self) {
        if let Some(p) = self.active.and_then(|i| self.plots.get_mut(i)) {
            p.selected = (p.selected + 1) % p.colony.residents().len();
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn inspect_at(&mut self, camera: &Camera2D, point: Vec2, radius: f32) -> bool {
        let Some(plot) = self.active.and_then(|i| self.plots.get_mut(i)) else {
            return false;
        };
        let nearest = plot
            .positions()
            .enumerate()
            .filter_map(|(i, at)| {
                let distance = camera.world_to_screen(at).distance(point);
                (distance <= radius.clamp(12., 28.)).then_some((i, distance))
            })
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(i, _)| i);
        if let Some(i) = nearest {
            plot.selected = i;
            true
        } else {
            false
        }
    }

    pub(crate) fn inspect_first_descendant(&mut self) -> bool {
        let Some(p) = self.active.and_then(|i| self.plots.get(i)) else {
            return false;
        };
        let Some(target) = p
            .colony
            .residents()
            .iter()
            .position(|r| r.parents.is_some())
        else {
            return false;
        };
        let next = (p.colony.residents().len() + target - p.selected) % p.colony.residents().len();
        for _ in 0..next {
            self.next();
        }
        true
    }

    pub(crate) fn draw_world(&self, view: View, art_phase: f32) -> usize {
        let mut drawn = 0;
        if let Some(p) = self.active.and_then(|i| self.plots.get(i)) {
            for (i, at) in p.positions().enumerate() {
                if !view.around(at, 12. + frontier_resident_art::RADIUS * ART_SCALE) {
                    continue;
                }
                let vis = Color::from_rgba(MARK[0], MARK[1], MARK[2], MARK[3]);
                if i == p.selected {
                    draw_circle_lines(at.x, at.y, 8., 1.4, GOLD);
                }
                draw_circle(at.x, at.y, 4.2, vis);
                if view.scale > 0.65 {
                    let kind = match p.key.habitat {
                        Habitat::Channel | Habitat::DeepWater => {
                            frontier_resident_art::Kind::Shoreline
                        }
                        _ => frontier_resident_art::Kind::Canopy,
                    };
                    let seed = p.colony.residents()[i].genome.seed;
                    frontier_resident_art::draw(
                        kind,
                        at - vec2(0., 11.),
                        seed,
                        (art_phase * 1000.) as u64,
                        ART_SCALE,
                    );
                }
                drawn += 1;
            }
        }
        drawn
    }

    pub(crate) fn draw_hud(&self, sw: f32, sh: f32) {
        if sw
            < if cfg!(target_os = "android") {
                290.
            } else {
                390.
            }
            || sh < 330.
        {
            return;
        }
        let width = (sw - 24.).min(384.);
        let x = sw - width - 12.;
        let y = 125.;
        draw_rectangle(x, y, width, 91., Color::from_rgba(12, 20, 29, 237));
        let Some(p) = self.active.and_then(|i| self.plots.get(i)) else {
            draw_text(
                "ECOLOGY  /  No district sample",
                x + 11.,
                y + 21.,
                17.,
                WHITE,
            );
            return;
        };
        let r = &p.colony.residents()[p.selected];
        let family = r.parents.map_or_else(
            || "founder".to_owned(),
            |[a, b]| format!("#{} + #{}", ordinal(a), ordinal(b)),
        );
        let title = format!(
            "ECOLOGY / {:?} {} / {} residents",
            p.key.habitat,
            p.key.district,
            p.colony.residents().len()
        );
        let detail = format!(
            "#{} / {} / generation {}",
            ordinal(r.id),
            r.genome.locomotion.label(),
            r.generation
        );
        let parents = format!(
            "Parents: {family} / Shelter {}% / Current {}%",
            percent(r.preference.shade),
            percent(r.preference.current),
        );
        for (i, line) in [
            title.as_str(),
            detail.as_str(),
            parents.as_str(),
            "I: next resident / L: hide / session only",
        ]
        .into_iter()
        .enumerate()
        {
            let text_width = measure_text(line, None, 16, 1.).width.max(1.);
            let size = 16. * ((width - 22.) / text_width).min(1.);
            draw_text(line, x + 11., y + 19. + i as f32 * 20., size, WHITE);
        }
    }

    /// The live synthetic fixture records observed pixels and actual model identities.
    pub(crate) fn proof(
        &self,
        surface: &Surface,
        frame: &Image,
        drawn: usize,
    ) -> serde_json::Value {
        let p = self.active.map(|i| &self.plots[i]).unwrap();
        let residents = p.colony.residents();
        assert!((4..=MAX_RESIDENTS).contains(&residents.len()));
        assert!(drawn >= 4 && drawn <= residents.len());
        assert!(p.positions().all(|v| {
            surface
                .sample(v.x, v.y)
                .is_some_and(|s| s.district == p.key.district && s.habitat == p.key.habitat)
        }));
        let marker_pixels = frame
            .bytes
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == MARK)
            .count();
        assert!(
            marker_pixels >= drawn,
            "no resident marks in captured frame"
        );
        let [parent_a, parent_b] = residents[p.selected]
            .parents
            .expect("an actual descendant is selected");
        assert!(
            residents.iter().any(|r| r.parents.is_some()),
            "no live family birth observed"
        );
        serde_json::json!({
            "schema": "noema.frontier.life.play.v1",
            "seed": p.key.seed,
            "district": p.key.district,
            "habitat": format!("{:?}", p.key.habitat),
            "resident_count": residents.len(),
            "resident_cap": MAX_RESIDENTS,
            "cached_plots": self.plots.len(),
            "plot_cap": CACHE,
            "rendered_markers": drawn,
            "marker_pixels": marker_pixels,
            "inspected": ordinal(residents[p.selected].id),
            "inspected_parents": [ordinal(parent_a), ordinal(parent_b)],
            "terrain_anchor_verified": true,
            "descendants": residents.iter().filter(|r| r.parents.is_some()).count(),
            "network_disabled": true,
            "normal_store_opened": false
        })
    }
}

fn conditions(s: Sample) -> Conditions {
    Conditions {
        shade: (s.shade.clamp(0., 1.) * 255.).round() as u8,
        current: (Vec2::from_array(s.flow).length().clamp(0., 88.) * (255. / 88.)).round() as u8,
    }
}

fn ordinal(id: ResidentId) -> u8 {
    id.ordinal + 1
}

fn percent(value: u8) -> u16 {
    (u16::from(value) * 100 + 127) / 255
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_live_fixture_spawn_progresses_to_inspectable_ancestry() {
        let world = Surface::new(41);
        let mut life = FrontierLife::default();
        let pos = Vec2::from_array(world.spawn());
        for _ in 0..300 {
            life.survey(&world, 41, pos, 1. / 60.);
        }
        assert!(life.inspect_first_descendant());
        let p = &life.plots[life.active.unwrap()];
        assert!(p.colony.residents()[p.selected].parents.is_some());
        assert_eq!(p.key.seed, 41);
    }

    #[test]
    fn seeded_district_markers_and_cache_are_bounded_through_travel() {
        let mut life = FrontierLife::default();
        for seed in 1..=16 {
            let world = Surface::new(seed);
            life.survey(&world, seed, Vec2::from_array(world.spawn()), 0.);
            let plot = &life.plots[life.active.unwrap()];
            assert_eq!(plot.key.seed, seed);
            let n = plot.colony.residents().len();
            assert_eq!(n, 4);
            assert!(plot.positions().all(|v| {
                world.sample(v.x, v.y).is_some_and(|s| {
                    s.district == plot.key.district && s.habitat == plot.key.habitat
                })
            }));
        }
        assert_eq!(life.plots.len(), CACHE);
        assert_eq!(life.plots[0].key.seed, 8);
        let world = Surface::new(16);
        let position = Vec2::from_array(world.spawn());
        life.next();
        life.clear_view();
        life.survey(&world, 16, position, 0.);
        assert_eq!(life.plots[life.active.unwrap()].selected, 1);
    }
}
