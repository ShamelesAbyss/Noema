//! Native motion evidence using the player-visible rig, propulsion and renderer.
use crate::{
    creature::{to_core, to_mq, Crawler},
    lexicon::LexiconEngine,
    persistence::AppSettings,
    web::KnowledgeWeb,
};
use macroquad::prelude::*;
use noema_core::{microfauna::Form, morph::AppendageClass, resonance, OrganismProfile};

const FORMS: [Form; 4] = [Form::Ant, Form::Centipede, Form::Spider, Form::Dragonfly];
const LABELS: [&str; 4] = [
    "ANT / ALTERNATING TRIPODS",
    "CENTIPEDE / TRAVELING STEP WAVE",
    "SPIDER / ALTERNATING LEG GROUPS",
    "DRAGONFLY / FLIGHT AND TUCKED FEET",
];

fn specimen(form: Form, i: usize) -> Crawler {
    let dna = form.generate(7120 + i as u64 * 1201);
    let profile = OrganismProfile::new_for_genome(&dna, 1);
    Crawler::from_genome_and_profile(i + 1, dna, profile, Vec2::ZERO)
}

fn tick(c: &mut Crawler, t: f32, landed: &mut Vec<usize>) {
    let dir = Vec2::from_angle(0.24 * (0.95 * t).sin());
    let target = c.head_pos() + dir * 255.;
    c.phase += (3.3 / 60.) * c.genome.speed_mul;
    c.vel = to_mq(c.propulsion.steer(
        to_core(c.vel),
        to_core(target - c.head_pos()),
        c.phase,
        c.genome.speed_mul,
        1. / 60.,
    ));
    c.rig.update_kinematics_into(
        &c.genome,
        1. / 60.,
        c.phase,
        to_core(c.vel),
        c.profile.growth_stage,
        landed,
    );
}

pub fn pulse_audit(path: &std::path::Path) {
    use noema_core::{motor_pulse::MotorPulse, phoneme, BodyRig, Vec2 as Core};
    let mut results = Vec::new();
    for (form, name) in [
        (Form::Ant, "Ant"),
        (Form::Centipede, "Centipede"),
        (Form::Dragonfly, "Dragonfly"),
    ] {
        let g = form.generate(82);
        let template = BodyRig::from_genome(&g, Core::ZERO, 1.);
        let mut arms = Vec::new();
        let mut reference = Vec::new();
        for (label, spacing) in [("silent", 0), ("quick", 80), ("slow", 175)] {
            let mut rig = template.clone();
            let mut pulse = MotorPulse::default();
            let mut landed = Vec::new();
            let mut events = Vec::new();
            let mut lower = 1_f32;
            let mut upper = 1_f32;
            let mut bone_error = 0_f32;
            for frame in 0..360 {
                if spacing > 0 && frame % 120 == 0 {
                    let mut phrase = phoneme::compose(&g, phoneme::Cue::Greet, 0.);
                    phrase.spacing_ms = spacing;
                    assert!(pulse.hear(phrase.gaps(), 0.88));
                }
                let gain = pulse.step(1. / 60., 86., 0.85, true);
                lower = lower.min(gain);
                upper = upper.max(gain);
                rig.set_motor_gain(gain);
                rig.update_kinematics_into(
                    &g,
                    1. / 60.,
                    frame as f32 * 0.055,
                    Core::new(86., 0.),
                    1.,
                    &mut landed,
                );
                for &limb in &landed {
                    events.push((frame, limb));
                }
                for l in &rig.limbs {
                    let reach = l.rest_reach.max(1.);
                    bone_error = bone_error
                        .max((l.hip_pos.distance(l.knee_pos) - reach * 0.70).abs())
                        .max((l.knee_pos.distance(l.ankle_pos) - reach * 0.61).abs())
                        .max((l.ankle_pos.distance(l.foot_pos) - reach * 0.15).abs());
                }
            }
            let frame_mean =
                events.iter().map(|(f, _)| *f as f32).sum::<f32>() / events.len().max(1) as f32;
            if label == "silent" {
                reference.clone_from(&events);
            }
            assert!(
                bone_error < 0.015
                    && (0.935..=1.065).contains(&lower)
                    && (0.935..=1.065).contains(&upper)
            );
            if name == "Dragonfly" {
                assert!(events.is_empty());
            } else if label != "silent" {
                assert!(!events.is_empty() && events != reference);
            }
            arms.push(serde_json::json!({"arm":label,"footfalls":events.len(),"same_contact_frames_as_silent":events==reference,
                "mean_contact_frame":frame_mean,"gain_min":lower,"gain_max":upper,"max_bone_error":bone_error,
                "sample_first_contacts": events.into_iter().take(12).collect::<Vec<_>>() }));
        }
        results.push(serde_json::json!({"name":name,"arms":arms}));
    }
    let audit = serde_json::json!({"schema":"noema.motor-pulse.v1","frames":360,"physics_hz":60,
        "forms":results,"claim":"Rate modulation in a scripted matched-motion assay; not phase synchronization."});
    std::fs::write(path, serde_json::to_vec_pretty(&audit).unwrap()).unwrap();
}

pub fn audit(path: &std::path::Path) {
    let mut results = Vec::new();
    for (i, form) in FORMS.into_iter().enumerate() {
        let mut c = specimen(form, i);
        let mut landed = Vec::new();
        let mut footfalls = vec![0_u32; c.rig.limbs.len()];
        let mut plants = vec![0_u32; c.rig.limbs.len()];
        let mut knee_min = f32::INFINITY;
        let mut knee_max = 0.0_f32;
        let mut step_groups = std::collections::BTreeSet::new();
        let mut wing_min = f32::INFINITY;
        let mut wing_max = 0.0_f32;
        let mut thrust_low = f32::INFINITY;
        let mut thrust_high = 0.0_f32;
        let mut before = c.rig.limbs.iter().map(|l| l.foot_pos).collect::<Vec<_>>();
        for f in 0..420 {
            tick(&mut c, f as f32 / 60.0, &mut landed);
            if f < 60 {
                continue;
            }
            for &id in &landed {
                footfalls[id] += 1;
            }
            let mut mask = 0_u32;
            for (j, l) in c.rig.limbs.iter().enumerate() {
                assert!(
                    l.foot_pos.is_finite() && l.knee_pos.is_finite() && l.ankle_pos.is_finite()
                );
                if l.is_stepping {
                    mask |= 1 << j;
                } else if l.foot_pos.distance(before[j]) < 0.0001 {
                    plants[j] += 1;
                }
                if j == 0 {
                    let bend = (l.knee_pos - l.hip_pos)
                        .normalize_or_zero()
                        .dot((l.ankle_pos - l.knee_pos).normalize_or_zero());
                    knee_min = knee_min.min(bend + 1.0);
                    knee_max = knee_max.max(bend + 1.0);
                }
                before[j] = l.foot_pos;
            }
            step_groups.insert(mask);
            if let Some(gene) = c
                .genome
                .morph
                .appendages
                .iter()
                .find(|g| g.class() == AppendageClass::Flap)
            {
                let points = resonance::foil(
                    &c.rig.nodes[usize::from(gene.segment)],
                    gene,
                    c.phase,
                    true,
                    resonance::foil_aspect(form),
                );
                let spread = points[0].distance(points[2]);
                wing_min = wing_min.min(spread);
                wing_max = wing_max.max(spread);
                let drive = c.propulsion.flight_effort(c.phase);
                thrust_low = thrust_low.min(drive);
                thrust_high = thrust_high.max(drive);
            }
        }
        if form.airborne() {
            assert!(footfalls.iter().all(|&count| count == 0));
            assert!(wing_max - wing_min > 10.0 && thrust_high - thrust_low > 0.2);
        } else {
            assert!(
                footfalls.iter().all(|&count| count >= 3),
                "{form:?} lost a foot: {footfalls:?}"
            );
            assert!(
                plants.iter().all(|&count| count >= 12),
                "{form:?} did not hold each foot: {plants:?}"
            );
            assert!(step_groups.len() >= 4 && knee_max - knee_min > 0.08);
        }
        results.push(serde_json::json!({
            "name":form.label(),"footfalls":footfalls,"planted_samples":plants,
            "step_configurations":step_groups.len(),"wing_span_range":if form.airborne(){Some(wing_max-wing_min)}else{None},
            "flight_effort_range":if form.airborne(){Some(thrust_high-thrust_low)}else{None}
        }));
    }
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&serde_json::json!({
            "schema":"noema.motion-audit.v1","sample_hz":60,"samples":360,"specimens":results
        }))
        .unwrap(),
    )
    .expect("Write native motion audit");
}

pub async fn capture(folder: &std::path::Path, frames: usize) {
    std::fs::create_dir_all(folder).expect("Create motion showcase directory");
    audit(&folder.join("anima-motion-audit.json"));
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let mut specimens: Vec<_> = FORMS
        .into_iter()
        .enumerate()
        .map(|(i, f)| specimen(f, i))
        .collect();
    let w = screen_width();
    let h = screen_height();
    let mut tiles = Vec::new();
    for _ in 0..4 {
        tiles.push(render_target(720, 421));
    }
    let mut landed = Vec::with_capacity(24);
    for n in 0..(frames * 2 + 84) {
        for c in &mut specimens {
            tick(c, n as f32 / 60., &mut landed);
        }
        if n < 84 || !n.is_multiple_of(2) {
            continue;
        }
        for (i, (c, tile)) in specimens.iter().zip(&tiles).enumerate() {
            let zoom = if i == 1 { 0.0028 } else { 0.0041 };
            let center = c.centroid() + vec2(38. * (n as f32 * 0.03).cos(), 0.);
            set_camera(&Camera2D {
                target: center,
                zoom: vec2(zoom, zoom * 720. / 421.),
                render_target: Some(tile.clone()),
                ..Default::default()
            });
            clear_background(Color::new(0.018, 0.015, 0.04, 1.0));
            for row in -2..=2 {
                let y = row as f32 * 60.;
                let start = (center.x / 62.).floor() * 62. - 315.;
                for col in 0..11 {
                    let x = start + 62. * col as f32;
                    draw_circle(x, y, 1.25, Color::new(0.36, 0.34, 0.51, 0.51));
                }
            }
            crate::render::draw_crawler(c, &web, &settings, false);
        }
        set_default_camera();
        clear_background(Color::new(0.012, 0.013, 0.028, 1.0));
        let tile_w = (w - 37.) / 2.;
        let tile_h = (h - 108.) / 2.;
        for (i, tile) in tiles.iter().enumerate() {
            let x = 12. + (i % 2) as f32 * (tile_w + 13.);
            let y = 57. + (i / 2) as f32 * (tile_h + 26.);
            draw_texture_ex(
                &tile.texture,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(tile_w, tile_h - 19.)),
                    flip_y: true,
                    ..Default::default()
                },
            );
            draw_text(
                LABELS[i],
                x + 9.,
                y + 19.,
                16.,
                Color::new(0.75, 0.87, 1.0, 1.),
            );
        }
        draw_text(
            "NOEMA / LIVING GAIT",
            20.,
            35.,
            27.,
            Color::new(0.86, 0.78, 0.98, 1.0),
        );
        get_screen_data().export_png(
            &folder
                .join(format!("frame-{:04}.png", (n - 84) / 2))
                .to_string_lossy(),
        );
        next_frame().await;
    }
}
