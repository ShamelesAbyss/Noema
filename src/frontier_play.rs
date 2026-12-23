//! Explicit synthetic expedition; normal app settings and saves are not opened.
use crate::{
    audio::SoundEngine,
    creature::Crawler,
    frontier_art::{draw_hud, FrontierArt},
    frontier_life::FrontierLife,
    frontier_preview::{
        surface::{Surface, PITCH, SIZE},
        travel::{Gate, Network},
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

pub(crate) mod journal;
#[cfg(target_os = "android")]
mod mobile;

const VERIFY_TICKS: u32 = 360;

fn top_down_camera(center: Vec2, scale: f32, sw: f32, sh: f32) -> Camera2D {
    Camera2D {
        target: center,
        zoom: vec2(2. * scale / sw, 2. * scale / sh),
        ..Default::default()
    }
}

pub(crate) async fn run(seed: u64, evidence: Option<PathBuf>) {
    run_mode(seed, evidence, None, false, false, None).await;
}

pub(crate) async fn run_network(seed: u64) {
    run_mode(seed, None, Some(Network::new(seed)), false, false, None).await;
}

pub(crate) async fn verify_network(seed: u64, evidence: PathBuf) {
    run_mode(
        seed,
        Some(evidence),
        Some(Network::new(seed)),
        true,
        false,
        None,
    )
    .await;
}

pub(crate) async fn verify_life(seed: u64, evidence: PathBuf) {
    run_mode(seed, Some(evidence), None, false, true, None).await;
}

const FIXTURE_WORLDS: [usize; 5] = [0, 1, 2, 1, 0];

#[derive(serde::Serialize)]
struct CrossingLeg {
    from: usize,
    to: usize,
    approach_start: [f32; 2],
    departure: [f32; 2],
    arrival: [f32; 2],
    reciprocal_gate: [f32; 2],
    material_extent: [u16; 2],
    material_distinct_count: usize,
    departed_districts: Vec<u16>,
    arrived_districts: Vec<u16>,
}

struct CrossingProof {
    topologies: [Option<Surface>; 3],
    ledgers: [BTreeSet<u16>; 3],
    legs: Vec<CrossingLeg>,
    approach_start: Vec2,
}

impl CrossingProof {
    fn target(&self, network: &Network) -> Option<Gate> {
        let to = *FIXTURE_WORLDS.get(self.legs.len() + 1)?;
        assert_eq!(network.index(), FIXTURE_WORLDS[self.legs.len()]);
        Some(
            network
                .gates()
                .find(|gate| gate.to == to)
                .expect("fixture destination must be adjacent"),
        )
    }

    fn crossed(&mut self, leg: CrossingLeg, surface: &Surface) {
        let index = self.legs.len();
        assert_eq!([leg.from, leg.to], FIXTURE_WORLDS[index..index + 2]);
        assert_eq!(leg.arrival, leg.reciprocal_gate);
        let distance =
            Vec2::from_array(leg.departure).distance(Vec2::from_array(leg.approach_start));
        if index == 0 {
            assert!(distance > PITCH / 2.);
        }
        if index == 1 || index == 3 {
            assert!(distance > PITCH * 10.);
        }
        assert_eq!(leg.material_extent, [768, 576]);
        assert!(leg.material_distinct_count > 1);
        let departed: BTreeSet<_> = leg.departed_districts.iter().copied().collect();
        assert!(!departed.is_empty());
        assert!(self.ledgers[leg.from].is_subset(&departed));
        self.ledgers[leg.from] = departed;
        assert_eq!(
            leg.arrived_districts,
            self.ledgers[leg.to].iter().copied().collect::<Vec<_>>(),
            "arrival must preserve the exact destination ledger before sampling"
        );

        if let Some(prior) = self.topologies[leg.to].as_ref() {
            assert!(surface.same_topology(prior));
        } else {
            assert!(self
                .topologies
                .iter()
                .flatten()
                .all(|prior| !surface.same_topology(prior)));
            self.topologies[leg.to] = Some(surface.clone());
        }
        self.legs.push(leg);
    }
}

async fn run_mode(
    seed: u64,
    evidence: Option<PathBuf>,
    mut network: Option<Network>,
    verify_travel: bool,
    verify_life: bool,
    mut journal: Option<journal::Session>,
) {
    let journal_fixture = journal.as_ref().and_then(|j| j.native_fixture);
    let fixture_creates = journal_fixture == Some(journal::Phase::Create);
    let fixture_reopens = journal_fixture == Some(journal::Phase::Reopen);
    let initial_seed = network.as_ref().map_or(seed, Network::seed);
    let mut surface = Surface::new(initial_seed);
    let mut art = FrontierArt::new(&surface, initial_seed);
    let bounds = vec2(SIZE[0] as f32, SIZE[1] as f32) * PITCH;
    let hydraulic =
        if evidence.is_some() && !verify_travel && !verify_life && journal_fixture.is_none() {
            Some(
                surface
                    .fixture_route()
                    .expect("fixture must cross a real hydraulic boundary"),
            )
        } else {
            None
        };
    let start = if let Some((p, _)) = hydraulic {
        Vec2::from_array(p)
    } else if verify_travel || fixture_creates {
        let [x, y] = network
            .as_ref()
            .unwrap()
            .gates()
            .find(|gate| gate.to == FIXTURE_WORLDS[1])
            .expect("initial fixture destination")
            .position;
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
    let mut proof = (verify_travel || fixture_creates).then(|| CrossingProof {
        topologies: [Some(surface.clone()), None, None],
        ledgers: std::array::from_fn(|_| BTreeSet::new()),
        legs: Vec::with_capacity(FIXTURE_WORLDS.len() - 1),
        approach_start: fixture_start,
    });
    if verify_travel || fixture_creates {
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
    let mut life = FrontierLife::default();
    let mut life_enabled = verify_life;
    let mut scale: f32 = 0.95;
    #[cfg(target_os = "android")]
    let mut touch_bar = mobile::TouchBar::new();
    loop {
        #[cfg(target_os = "android")]
        let touch = touch_bar.input();
        let command = |key| {
            #[cfg(target_os = "android")]
            {
                let action = match key {
                    KeyCode::Escape => Some(mobile::Action::Back),
                    KeyCode::M => Some(mobile::Action::Sound),
                    KeyCode::L => Some(mobile::Action::Life),
                    KeyCode::I => Some(mobile::Action::Inspect),
                    KeyCode::E => Some(mobile::Action::Cross),
                    KeyCode::F5 => Some(mobile::Action::Save),
                    _ => None,
                };
                if action.is_some() && touch.action == action && evidence.is_none() {
                    return true;
                }
            }
            is_key_pressed(key)
        };
        if command(KeyCode::Escape) {
            break;
        }
        if command(KeyCode::M) {
            frontier_audio.toggle();
        }
        if evidence.is_none() && command(KeyCode::L) {
            life_enabled = !life_enabled;
            life.clear_view();
        }
        if evidence.is_none() && life_enabled && command(KeyCode::I) {
            life.next();
        }
        let detailed_now = art.refresh();
        let synthetic_cross = detailed_now
            && (!fixture_creates || network.as_ref().is_some_and(|n| n.index() == 0))
            && proof
                .as_ref()
                .zip(network.as_ref())
                .is_some_and(|(proof, state)| {
                    proof.target(state).is_some_and(|target| {
                        state.local_count() > 0
                            && state
                                .reachable(scout.head_pos().to_array())
                                .is_some_and(|gate| gate.to == target.to)
                    })
                });
        if synthetic_cross || (evidence.is_none() && command(KeyCode::E)) {
            if let Some(network) = network.as_mut() {
                let from = network.index();
                let departure = scout.head_pos();
                let departed = proof.as_ref().map(|_| {
                    (
                        network.local_districts().iter().copied().collect(),
                        art.detailed_extent().expect("departing atlas not detailed"),
                        surface.material_count(),
                    )
                });
                if let Some(arrival) = network.cross(departure.to_array()) {
                    surface = Surface::new(network.seed());
                    art.replace(&surface, network.seed());
                    center = Vec2::from_array(arrival);
                    scout = Crawler::from_microfauna(Form::Moth, seed ^ 0x451d_931f, center);
                    if let (Some(record), Some((districts, extent, distinct))) =
                        (proof.as_mut(), departed)
                    {
                        let reverse = network
                            .gates()
                            .find(|gate| gate.to == from)
                            .expect("crossing must arrive at reciprocal gate");
                        record.crossed(
                            CrossingLeg {
                                from,
                                to: network.index(),
                                approach_start: record.approach_start.to_array(),
                                departure: departure.to_array(),
                                arrival,
                                reciprocal_gate: reverse.position,
                                material_extent: extent,
                                material_distinct_count: distinct,
                                departed_districts: districts,
                                arrived_districts: network
                                    .local_districts()
                                    .iter()
                                    .copied()
                                    .collect(),
                            },
                            &surface,
                        );
                        record.approach_start = scout.head_pos();
                    }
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
        let (sw, sh) = (screen_width().max(1.), screen_height().max(1.));
        #[cfg(target_os = "android")]
        if evidence.is_none() {
            if let Some(gesture) = touch.camera {
                let anchor = top_down_camera(center, scale, sw, sh)
                    .screen_to_world(gesture.midpoint - gesture.pan);
                scale = (scale * gesture.zoom).clamp(0.22, 2.5);
                let after =
                    top_down_camera(center, scale, sw, sh).screen_to_world(gesture.midpoint);
                center += anchor - after;
            }
            if touch_bar.follow {
                center = scout.head_pos();
            }
        }
        center = center.clamp(Vec2::ZERO, bounds);
        let camera = top_down_camera(center, scale, sw, sh);
        #[cfg(not(target_os = "android"))]
        let (pointer_screen, steering) = (
            Vec2::from(mouse_position()),
            is_mouse_button_down(MouseButton::Left),
        );
        #[cfg(target_os = "android")]
        let (pointer_screen, steering) =
            (touch.tap.unwrap_or(vec2(sw, sh) * 0.5), touch.tap.is_some());
        let target = camera.screen_to_world(pointer_screen);
        #[cfg(target_os = "android")]
        let steering = steering
            && (!life_enabled || !life.inspect_at(&camera, pointer_screen, sw.min(sh) * 0.035));
        if let Some((_, goal)) = hydraulic {
            scout.guide_to(Vec2::from_array(goal));
        } else if let Some(proof) = proof.as_ref() {
            if let Some(gate) = proof.target(network.as_ref().unwrap()) {
                scout.guide_to(Vec2::from_array(gate.position));
            }
        } else if steering && surface.sample(target.x, target.y).is_some() {
            scout.guide_to(target);
        }
        let p = scout.head_pos();
        let current_seed = network.as_ref().map_or(seed, Network::seed);
        if life_enabled {
            // Hold the synthetic observation over the actual generated spawn cell.
            life.survey(
                &surface,
                current_seed,
                if verify_life { start } else { p },
                dt,
            );
            if verify_life && fixed_ticks == 300 {
                assert!(life.inspect_first_descendant(), "no descendant to inspect");
            }
        }
        let sample = surface.sample(p.x, p.y);
        let edge = p.clamp(Vec2::splat(60.), bounds - Vec2::splat(60.)) - p;
        let mut field = MotionField::open(noema_core::Vec2::new(edge.x * 4., edge.y * 4.));
        if let Some(s) = sample {
            if let Some(network) = network.as_mut() {
                if !fixture_reopens {
                    network.visit(s.district);
                }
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
        let life_markers = if life_enabled {
            life.draw_world(view, art_phase)
        } else {
            0
        };
        draw_crawler_view(&scout, &web, &settings, true, Some(view));
        set_default_camera();
        if life_enabled {
            life.draw_hud(sw, sh);
        } else if cfg!(not(target_os = "android")) && evidence.is_none() && sw >= 390. && sh >= 330.
        {
            draw_text("L: observe ecology", sw - 181., 133., 16., WHITE);
        }
        #[cfg(target_os = "android")]
        let overlay_bottom = sh - mobile::TouchBar::reserved_height();
        #[cfg(not(target_os = "android"))]
        let overlay_bottom = sh;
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
            let y = overlay_bottom - 66.;
            draw_rectangle(
                12.,
                y - 18.,
                (sw - 24.).clamp(0., 315.),
                33.,
                Color::from_rgba(13, 9, 27, 221),
            );
            #[cfg(target_os = "android")]
            let prompt = prompt.replace("E: cross", "Cross");
            draw_text(
                &prompt,
                23.,
                y + 4.,
                18.,
                Color::from_rgba(215, 181, 255, 255),
            );
        }
        if evidence.is_none() {
            if let (Some(journal), Some(network)) = (journal.as_mut(), network.as_ref()) {
                if command(KeyCode::F5) {
                    if let Err(error) = journal.save(network) {
                        eprintln!("Frontier journal is read-only: {error}");
                    }
                }
                #[cfg(target_os = "android")]
                let status = journal.status.replace("F5: save", "Save");
                #[cfg(not(target_os = "android"))]
                let status = journal.status;
                #[cfg(target_os = "android")]
                draw_text(&status, 23., overlay_bottom - 22., 16., WHITE);
                #[cfg(not(target_os = "android"))]
                draw_text(status, 23., overlay_bottom - 22., 16., WHITE);
            }
        }
        #[cfg(target_os = "android")]
        if evidence.is_none() {
            touch_bar.draw(
                network
                    .as_ref()
                    .is_some_and(|n| n.reachable(scout.head_pos().to_array()).is_some()),
                life_enabled,
                journal.is_some(),
            );
        }
        if let Some(out) = evidence.as_ref() {
            fixed_ticks += 1;
            if let Some(phase) = journal_fixture {
                let network = network.as_ref().expect("fixture requires Frontier network");
                let ready = network.index() == 1
                    && !network.ledgers()[0].is_empty()
                    && !network.ledgers()[1].is_empty()
                    && art.detailed_extent().is_some();
                if ready {
                    assert!(network.ledgers()[2].is_empty());
                    assert!(!frontier_audio.device_opened());
                    assert_eq!(frontier_audio.callbacks(), 0);
                    let durability = if fixture_creates {
                        if let Some(p) = proof.as_ref() {
                            assert_eq!(p.legs.len(), 1);
                        }
                        match journal
                            .as_mut()
                            .expect("fixture requires journal")
                            .save(network)
                            .expect("explicitly save synthetic expedition")
                        {
                            crate::frontier_expedition_journal::Durability::Confirmed => {
                                "confirmed"
                            }
                            crate::frontier_expedition_journal::Durability::FileOnly => "file-only",
                        }
                    } else {
                        assert_eq!(
                            fixed_ticks, 1,
                            "fresh fixture must restore before any ledger update"
                        );
                        "read-only"
                    };
                    let frame = get_screen_data();
                    let path = out.join("frontier-journal.png");
                    frame.export_png(path.to_str().expect("evidence path must be UTF-8"));
                    let receipt = serde_json::json!({
                        "schema": "noema.frontier.journal.play.v1",
                        "phase": phase.label(),
                        "seed": seed,
                        "generation": crate::frontier_expedition_journal::GENERATION,
                        "settled_world_id": network.index(),
                        "district_ledgers": network.ledgers(),
                        "width": frame.width,
                        "height": frame.height,
                        "durability": durability,
                        "normal_store_opened": false,
                        "network_disabled": true,
                        "audio_device_opened": frontier_audio.device_opened(),
                        "audio_callback_count": frontier_audio.callbacks()
                    });
                    std::fs::write(out.join("frontier-journal.json"), receipt.to_string())
                        .expect("write Frontier journal receipt");
                    break;
                }
            }
            assert!(
                wall_start.elapsed().as_secs() < if verify_travel { 125 } else { 70 },
                "Frontier fixture did not settle"
            );
            if verify_life && fixed_ticks == VERIFY_TICKS {
                assert_eq!(frontier_audio.callbacks(), 0);
                assert!(!frontier_audio.device_opened());
                assert!(art.detailed_extent().is_some(), "missing material atlas");
                let frame = get_screen_data();
                let mut report = life.proof(&surface, &frame, life_markers);
                report["width"] = frame.width.into();
                report["height"] = frame.height.into();
                report["fixed_ticks"] = fixed_ticks.into();
                report["audio_device_opened"] = false.into();
                report["audio_callback_count"] = 0.into();
                let path = out.join("frontier-life.png");
                frame.export_png(path.to_str().expect("evidence path must be UTF-8"));
                std::fs::write(out.join("frontier-life.json"), report.to_string())
                    .expect("write Frontier life receipt");
                break;
            }
            let network_completed = proof
                .as_ref()
                .is_some_and(|p| p.legs.len() + 1 == FIXTURE_WORLDS.len())
                && art.detailed_extent().is_some();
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
                            "schema": "noema.frontier.network.play.v2",
                            "seed": seed,
                            "width": width,
                            "height": height,
                            "world_crossings": p.legs.len(),
                            "settled_world_id": 0,
                            "home_topology_restored": true,
                            "district_isolation_verified": true,
                            "legs": p.legs,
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
