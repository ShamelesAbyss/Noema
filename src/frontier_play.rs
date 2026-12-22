//! Explicit synthetic expedition; normal app settings and saves are not opened.
use crate::{
    audio::SoundEngine,
    creature::Crawler,
    frontier_preview::surface::{Surface, PITCH, SIZE},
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
    let surface = Surface::new(seed);
    let map = Texture2D::from_rgba8(SIZE[0] as u16, SIZE[1] as u16, &surface.colors());
    map.set_filter(FilterMode::Nearest);
    let bounds = vec2(SIZE[0] as f32, SIZE[1] as f32) * PITCH;
    let fixture = evidence.as_ref().map(|_| {
        surface
            .fixture_route()
            .expect("fixture must cross a real hydraulic boundary")
    });
    let start = fixture.map_or_else(
        || Vec2::from_array(surface.spawn()),
        |(p, _)| Vec2::from_array(p),
    );
    let mut center = start;
    let mut fixed_ticks = 0;
    let mut nonzero_current_ticks = 0;
    let mut scout = Crawler::from_microfauna(Form::Moth, seed ^ 0x451d_931f, center);
    let mut visited = BTreeSet::new();
    let mut lexicon = LexiconEngine::new();
    let mut web = KnowledgeWeb::isolated(&mut lexicon);
    let settings = AppSettings::default();
    let audio = SoundEngine::disconnected(0., true);
    let mut scale: f32 = 0.95;
    loop {
        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        let dt = if fixture.is_some() {
            1. / 60.
        } else {
            get_frame_time().clamp(0., 0.033)
        };
        let (_, wheel) = mouse_wheel();
        scale = (scale * (1.0 + wheel.clamp(-8., 8.) * 0.08)).clamp(0.22, 2.5);
        let down = |k| if is_key_down(k) { 1. } else { 0. };
        center += vec2(
            down(KeyCode::D) - down(KeyCode::A),
            down(KeyCode::S) - down(KeyCode::W),
        ) * (dt * 430. / scale);
        if fixture.is_some() || is_key_down(KeyCode::F) {
            center = scout.head_pos();
        }
        center = center.clamp(Vec2::ZERO, bounds);
        let (sw, sh) = (screen_width().max(1.), screen_height().max(1.));
        let camera = top_down_camera(center, scale, sw, sh);
        let target = camera.screen_to_world(Vec2::from(mouse_position()));
        if let Some((_, goal)) = fixture {
            scout.guide_to(Vec2::from_array(goal));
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
            visited.insert(s.district);
            if fixture.is_some() && s.flow != [0.; 2] {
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

        clear_background(Color::from_rgba(7, 12, 24, 255));
        set_camera(&camera);
        draw_texture_ex(
            &map,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(bounds),
                ..Default::default()
            },
        );
        draw_crawler_view(
            &scout,
            &web,
            &settings,
            true,
            Some(View::camera(&camera, sw, sh)),
        );
        set_default_camera();
        draw_rectangle(0., 0., sw, 76., Color::from_rgba(10, 12, 22, 238));
        draw_text(
            format!(
                "NOEMA / FRONTIER  ~  {}  /  {} districts surveyed",
                sample.map_or("edge", |s| s.name),
                visited.len()
            ),
            18.,
            29.,
            25.,
            WHITE,
        );
        draw_text(
            "Hold click to guide  |  WASD pan  |  Wheel zoom  |  Hold F to follow  |  Esc exit",
            18.,
            57.,
            19.,
            LIGHTGRAY,
        );
        if let Some(out) = evidence.as_ref() {
            fixed_ticks += 1;
            if fixed_ticks == VERIFY_TICKS {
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
                let frame = get_screen_data();
                let width = frame.width;
                let height = frame.height;
                assert!(width >= 320 && height >= 240);
                let path = out.join("frontier.png");
                frame.export_png(path.to_str().expect("evidence path must be UTF-8"));
                let report = serde_json::json!({
                    "schema": "noema.frontier.play.v1",
                    "seed": seed,
                    "width": width,
                    "height": height,
                    "fixed_ticks": fixed_ticks,
                    "start": [start.x, start.y],
                    "end": [end.x, end.y],
                    "visited_districts": visited.len(),
                    "nonzero_current_ticks": nonzero_current_ticks,
                    "network_disabled": true,
                    "normal_store_opened": false,
                });
                std::fs::write(out.join("frontier.json"), report.to_string())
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
