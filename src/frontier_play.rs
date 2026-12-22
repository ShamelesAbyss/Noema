//! Explicit synthetic expedition; normal app settings and saves are not opened.
use crate::{
    audio::SoundEngine,
    creature::Crawler,
    frontier_art::{draw_hud, FrontierArt},
    frontier_preview::{
        surface::{Surface, PITCH, SIZE},
        travel::Network,
    },
    frontier_sound::FrontierSound,
    lexicon::LexiconEngine,
    persistence::AppSettings,
    render::draw_crawler_view,
    visual::View,
    web::KnowledgeWeb,
};
use macroquad::prelude::*;
use noema_core::{aetherium::shelter::MotionField, microfauna::Form};
use std::{collections::BTreeSet, path::PathBuf};

const VERIFY_TICKS: u32 = 360;

fn top_down_camera(center: Vec2, scale: f32, sw: f32, sh: f32) -> Camera2D {
    Camera2D {
        target: center,
        zoom: vec2(2. * scale / sw, 2. * scale / sh),
        ..Default::default()
    }
}

pub(crate) async fn run(seed: u64, evidence: Option<PathBuf>) {
    run_mode(seed, evidence, None, false).await;
}

pub(crate) async fn run_network(seed: u64) {
    run_mode(seed, None, Some(Network::new(seed)), false).await;
}

pub(crate) async fn verify_network(seed: u64, evidence: PathBuf) {
    run_mode(seed, Some(evidence), Some(Network::new(seed)), true).await;
}

struct CrossingProof {
    original: Surface,
    crossings: u8,
    home_before: usize,
    home_return: usize,
    away: usize,
}

impl CrossingProof {
    fn crossed(&mut self, from: usize, visits: usize, network: &Network, surface: &Surface) {
        self.crossings += 1;
        assert!(visits > 0);
        match self.crossings {
            1 => {
                assert_eq!((from, network.index()), (0, 1));
                self.home_before = visits;
                assert_eq!(network.local_count(), 0);
                assert!(!surface.same_topology(&self.original));
            }
            2 => {
                assert_eq!((from, network.index()), (1, 0));
                self.away = visits;
                self.home_return = network.local_count();
                assert_eq!(self.home_before, self.home_return);
                assert!(surface.same_topology(&self.original));
            }
            _ => unreachable!("unexpected third synthetic crossing"),
        }
    }
}

async fn run_mode(
    seed: u64,
    evidence: Option<PathBuf>,
    mut network: Option<Network>,
    verify_travel: bool,
) {
    let mut surface = Surface::new(seed);
    let mut art = FrontierArt::new(&surface, seed);
    let bounds = vec2(SIZE[0] as f32, SIZE[1] as f32) * PITCH;
    let hydraulic = if evidence.is_some() && !verify_travel {
        Some(
            surface
                .fixture_route()
                .expect("fixture must cross a real hydraulic boundary"),
        )
    } else {
        None
    };
    let mut proof = verify_travel.then(|| CrossingProof {
        original: surface.clone(),
        crossings: 0,
        home_before: 0,
        home_return: 0,
        away: 0,
    });
    let start = if let Some((p, _)) = hydraulic {
        Vec2::from_array(p)
    } else if verify_travel {
        let [x, y] = network.as_ref().unwrap().gates().next().unwrap().position;
        // Start outside the interaction radius; genuine steering must approach.
        vec2(x - PITCH * 2.2, y)
    } else {
        Vec2::from_array(surface.spawn())
    };
    let wall_start = std::time::Instant::now();
    if evidence.is_some() {
        // Preserve fixed-duration hydraulic evidence at full materials.
        while !art.refresh() {
            assert!(
                wall_start.elapsed().as_secs() < 15,
                "Frontier detailed initial atlas missing"
            );
            next_frame().await;
        }
    }
    let mut center = start;
    let mut fixed_ticks = 0;
    let mut nonzero_current_ticks = 0;
    let mut scout = Crawler::from_microfauna(Form::Moth, seed ^ 0x451d_931f, center);
    let fixture_start = scout.head_pos();
    if verify_travel {
        assert!(network
            .as_ref()
            .unwrap()
            .reachable(fixture_start.to_array())
            .is_none());
    }

    let mut visited = BTreeSet::new();
    let mut lexicon = LexiconEngine::new();
    let mut web = KnowledgeWeb::isolated(&mut lexicon);
    let settings = AppSettings::default();
    let audio = SoundEngine::disconnected(0., true);
    let mut frontier_audio = FrontierSound::new(evidence.is_none());
    let mut art_phase = 0.;
    let mut scale: f32 = 0.95;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::M) {
            frontier_audio.toggle();
        }
        let detailed_now = art.refresh();
        let synthetic_cross = proof.as_ref().is_some_and(|proof| proof.crossings < 2)
            && detailed_now
            && network.as_ref().is_some_and(|state| {
                state.local_count() > 0 && state.reachable(scout.head_pos().to_array()).is_some()
            });
        if synthetic_cross || (evidence.is_none() && is_key_pressed(KeyCode::E)) {
            if let Some(network) = network.as_mut() {
                let (from, visits) = (network.index(), network.local_count());
                let departure = scout.head_pos();
                if let Some(arrival) = network.cross(departure.to_array()) {
                    if proof.as_ref().is_some_and(|p| p.crossings == 0) {
                        assert!(departure.distance(fixture_start) > PITCH / 2.);
                    }
                    surface = Surface::new(network.seed());
                    art.replace(&surface, network.seed());
                    if let Some(record) = proof.as_mut() {
                        record.crossed(from, visits, network, &surface);
                    }
                    center = Vec2::from_array(arrival);
                    scout = Crawler::from_microfauna(Form::Moth, seed ^ 0x451d_931f, center);
                }
            }
        }
        let dt = if evidence.is_some() {
            1. / 60.
        } else {
            get_frame_time().clamp(0., 0.033)
        };
        art_phase = (art_phase + dt).rem_euclid(40.);
        let (_, wheel) = mouse_wheel();
        scale = (scale * (1.0 + wheel.clamp(-8., 8.) * 0.08)).clamp(0.22, 2.5);
        let down = |k| if is_key_down(k) { 1. } else { 0. };
        center += vec2(
            down(KeyCode::D) - down(KeyCode::A),
            down(KeyCode::S) - down(KeyCode::W),
        ) * (dt * 430. / scale);
        if evidence.is_some() || is_key_down(KeyCode::F) {
            center = scout.head_pos();
        }
        center = center.clamp(Vec2::ZERO, bounds);
        let (sw, sh) = (screen_width().max(1.), screen_height().max(1.));
        let camera = top_down_camera(center, scale, sw, sh);
        let target = camera.screen_to_world(Vec2::from(mouse_position()));
        if let Some((_, goal)) = hydraulic {
            scout.guide_to(Vec2::from_array(goal));
        } else if let Some(proof) = proof.as_ref() {
            if proof.crossings < 2 {
                let gate = network.as_ref().unwrap().gates().next().unwrap();
                scout.guide_to(Vec2::from_array(gate.position));
            }
        } else if is_mouse_button_down(MouseButton::Left)
            && surface.sample(target.x, target.y).is_some()
        {
            scout.guide_to(target);
        }
        let p = scout.head_pos();
        let sample = surface.sample(p.x, p.y);
        let edge = p.clamp(Vec2::splat(60.), bounds - Vec2::splat(60.)) - p;
        let mut field = MotionField::open(noema_core::Vec2::new(edge.x * 4., edge.y * 4.));
        if let Some(s) = sample {
            if let Some(network) = network.as_mut() {
                network.visit(s.district);
            } else {
                visited.insert(s.district);
            }
            if hydraulic.is_some() && s.flow != [0.; 2] {
                nonzero_current_ticks += 1;
            }
            field.flow.x += s.flow[0];
            field.flow.y += s.flow[1];
            field.shade = s.shade;
        }
        scout.update(
            dt,
            target,
            Vec2::ZERO,
            false,
            &mut web,
            &mut lexicon,
            &audio,
            center,
            sw / (2. * scale),
            field,
            false,
            None,
            &[],
            None,
        );

        frontier_audio.tick(
            &surface,
            network.as_ref().map_or(seed, Network::seed),
            scout.head_pos().to_array(),
            &scout.genome.sonic,
            dt,
        );

        clear_background(Color::from_rgba(7, 12, 24, 255));
        set_camera(&camera);
        let view = View::camera(&camera, sw, sh);
        art.refresh();
        art.draw(&view, art_phase);
        if let Some(network) = network.as_ref() {
            for gate in network.gates() {
                let [x, y] = gate.position;
                draw_circle_lines(x, y, 31., 3., Color::from_rgba(215, 181, 255, 220));
                draw_circle_lines(x, y, 49., 1.5, Color::from_rgba(146, 104, 230, 140));
                draw_text(Network::gate_name(gate), x - 44., y - 52., 19., WHITE);
            }
        }
        draw_crawler_view(&scout, &web, &settings, true, Some(view));
        set_default_camera();
        draw_hud(
            sw,
            sh,
            sample.map_or("edge", |s| s.name),
            network.as_ref().map_or(visited.len(), Network::local_count),
            Some(frontier_audio.status_label()),
        );
        if let Some(network) = network.as_ref() {
            let prompt = network.reachable(scout.head_pos().to_array()).map_or_else(
                || format!("{} / Seek the violet gate", network.name()),
                |gate| {
                    format!(
                        "{} / E: cross to {}",
                        network.name(),
                        Network::gate_name(gate)
                    )
                },
            );
            let y = sh - 66.;
            draw_rectangle(
                12.,
                y - 18.,
                (sw - 24.).clamp(0., 315.),
                33.,
                Color::from_rgba(13, 9, 27, 221),
            );
            draw_text(
                prompt,
                23.,
                y + 4.,
                18.,
                Color::from_rgba(215, 181, 255, 255),
            );
        }
        if let Some(out) = evidence.as_ref() {
            fixed_ticks += 1;
            assert!(
                wall_start.elapsed().as_secs() < 70,
                "Frontier fixture did not settle"
            );
            let network_completed =
                proof.as_ref().is_some_and(|p| p.crossings == 2) && art.detailed_extent().is_some();
            let hydraulic_completed = hydraulic.is_some() && fixed_ticks == VERIFY_TICKS;
            if network_completed || hydraulic_completed {
                assert_eq!(frontier_audio.callbacks(), 0);
                assert!(!frontier_audio.device_opened());
                let [atlas_w, atlas_h] =
                    art.detailed_extent().expect("final material atlas missing");
                let frame = get_screen_data();
                let width = frame.width;
                let height = frame.height;
                assert!(width >= 480 && height >= 320);
                let (stem, report) = if let Some(p) = proof.as_ref() {
                    assert_eq!(network.as_ref().unwrap().index(), 0);
                    (
                        "frontier-network",
                        serde_json::json!({
                            "schema": "noema.frontier.network.play.v1",
                            "seed": seed,
                            "width": width,
                            "height": height,
                            "world_crossings": p.crossings,
                            "settled_world_id": 0,
                            "home_topology_restored": true,
                            "district_isolation_verified": true,
                            "home_districts_before": p.home_before,
                            "home_districts_return": p.home_return,
                            "away_districts": p.away,
                            "material_atlas_width": atlas_w,
                            "material_atlas_height": atlas_h,
                            "material_distinct_count": surface.material_count(),
                            "audio_device_opened": frontier_audio.device_opened(),
                            "audio_callback_count": frontier_audio.callbacks(),
                            "network_disabled": true,
                            "normal_store_opened": false,
                        }),
                    )
                } else {
                    let end = scout.head_pos();
                    assert!(end.is_finite() && end.distance(start) >= PITCH / 4.);
                    assert!(
                        visited.len() >= 2,
                        "scout did not cross the generated district seam"
                    );
                    assert!(
                        nonzero_current_ticks > 0,
                        "scout did not experience generated water flow"
                    );
                    (
                        "frontier",
                        serde_json::json!({
                            "schema": "noema.frontier.play.v1",
                            "seed": seed,
                            "width": width,
                            "height": height,
                            "fixed_ticks": fixed_ticks,
                            "start": [start.x, start.y],
                            "end": [end.x, end.y],
                            "visited_districts": visited.len(),
                            "nonzero_current_ticks": nonzero_current_ticks,
                            "frontier_material_atlas": "detailed",
                            "material_atlas_width": atlas_w,
                            "material_atlas_height": atlas_h,
                            "material_distinct_count": surface.material_count(),
                            "network_disabled": true,
                            "normal_store_opened": false,
                            "audio_mode": frontier_audio.status_label(),
                            "audio_callbacks": frontier_audio.callbacks(),
                            "audio_device_opened": frontier_audio.device_opened(),
                            "audio_callback_count": frontier_audio.callbacks(),
                        }),
                    )
                };
                let path = out.join(format!("{stem}.png"));
                frame.export_png(path.to_str().expect("evidence path must be UTF-8"));
                std::fs::write(out.join(format!("{stem}.json")), report.to_string())
                    .expect("write Frontier qualification receipt");
                break;
            }
        }
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::camera::Camera;

    #[test]
    fn top_down_screen_matrix_keeps_left_right_and_near_far() {
        let center = vec2(705., 911.);
        for (width, height) in [(800., 600.), (1919., 375.), (300., 1200.)] {
            let camera = top_down_camera(center, 0.95, width, height);
            let matrix = camera.matrix();
            let origin = matrix.transform_point3(center.extend(0.));
            let east = matrix.transform_point3((center + vec2(PITCH, 0.)).extend(0.));
            let south = matrix.transform_point3((center + vec2(0., PITCH)).extend(0.));
            assert!(origin.length() < 0.001);
            assert!(east.x > origin.x);
            assert!(south.y < origin.y);
        }
    }
}
