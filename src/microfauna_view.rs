//! Clear, grounded silhouettes for the optional arthropod family. The plotted
//! points are the same simulated nodes that the interaction/audio system hits.
use crate::creature::{to_mq, Crawler};
use macroquad::prelude::*;
use noema_core::microfauna::Form;

fn mixed(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

fn stroke(a: Vec2, b: Vec2, width: f32, c: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, c);
}

pub fn draw(crawler: &Crawler, form: Form) {
    let (r, g, b) = crawler.primary_rgb();
    let (sr, sg, sb) = crawler.secondary_rgb();
    let (ar, ag, ab) = crawler.accent_rgb();
    let primary = Color::new(r, g, b, 1.0);
    let secondary = Color::new(sr, sg, sb, 1.0);
    let bright = mixed(
        Color::new(ar, ag, ab, 1.0),
        Color::new(1.0, 0.90, 0.78, 1.0),
        0.34,
    );
    let dark = Color::new(0.045, 0.027, 0.062, 1.0);
    let amber = mixed(primary, bright, 0.26);
    let outline = mixed(primary, bright, 0.60);

    if form == Form::Gnat {
        let thorax = &crawler.rig.nodes[1];
        let root = to_mq(thorax.pos);
        let axis = Vec2::from_angle(thorax.angle);
        let normal = Vec2::new(-axis.y, axis.x);
        if let Some(gene) = crawler
            .genome
            .morph
            .appendages
            .iter()
            .find(|g| g.kind == 10)
        {
            let wing = noema_core::expression::Expression::from_gene(gene);
            for side in [-1.0, 1.0] {
                let flap = (crawler.phase * wing.rate * 2.4 + wing.phase).sin();
                let span = gene.length_px()
                    * crawler.genome.anatomy.base_scale
                    * (0.72 + 0.28 * flap.abs());
                let outward = normal * side;
                let mid = root + outward * span * 0.54 + axis * span * 0.11;
                let tip = root + outward * span + axis * span * (0.28 + flap * 0.18);
                let rear = root + outward * span * 0.39 - axis * span * 0.42;
                let glaze = Color::new(
                    secondary.r * 0.67 + 0.25,
                    secondary.g * 0.67 + 0.25,
                    secondary.b * 0.67 + 0.25,
                    0.48,
                );
                draw_triangle(root, mid, tip, glaze);
                draw_triangle(root, tip, rear, glaze);
                stroke(root, mid, 1.8, bright);
                stroke(mid, tip, 1.5, bright);
                stroke(tip, rear, 1.6, outline);
                stroke(rear, root, 1.3, outline);
                stroke(root, tip, 1.2, bright);
                for vein in [0.27, 0.48, 0.70] {
                    stroke(root.lerp(tip, vein), rear.lerp(tip, vein), 0.8, outline);
                }
            }
        }
    }

    // IK, not decorative leg sprites. Excited joints brighten on the same
    // frames as the tactile chimes.
    for limb in &crawler.rig.limbs {
        let hip = to_mq(limb.hip_pos);
        let knee = to_mq(limb.knee_pos);
        let ankle = to_mq(limb.ankle_pos);
        let tip = to_mq(limb.foot_pos);
        let thick = if form == Form::Spider {
            4.7
        } else if form == Form::Gnat {
            1.9
        } else {
            3.5
        };
        stroke(hip, knee, thick + 2.0, dark);
        stroke(knee, ankle, thick + 1.0, dark);
        stroke(hip, knee, thick, amber);
        stroke(knee, ankle, thick * 0.70, primary);
        stroke(ankle, tip, thick * 0.42, outline);
        draw_circle(
            knee.x,
            knee.y,
            thick * 0.64,
            mixed(amber, WHITE, limb.excite_knee),
        );
        draw_circle(
            tip.x,
            tip.y,
            thick * 0.49,
            mixed(outline, WHITE, limb.excite_foot),
        );
    }
    for antenna in &crawler.rig.tendrils {
        for pair in antenna.nodes.windows(2) {
            let a = to_mq(pair[0].pos);
            let b = to_mq(pair[1].pos);
            stroke(a, b, 1.7, outline);
            if pair[1].excite > 0.08 {
                draw_circle(b.x, b.y, 2.2, mixed(outline, WHITE, pair[1].excite));
            }
        }
        if let Some(last) = antenna.nodes.last() {
            let p = to_mq(last.pos);
            draw_circle(p.x, p.y, if form == Form::Ant { 1.6 } else { 2.8 }, bright);
        }
    }
    for pair in crawler.rig.nodes.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        let bridge = a.width.min(b.width) * if form == Form::Ant { 0.28 } else { 0.53 };
        stroke(to_mq(a.pos), to_mq(b.pos), bridge + 2.4, dark);
        stroke(to_mq(a.pos), to_mq(b.pos), bridge, amber);
    }

    for (i, node) in crawler.rig.nodes.iter().enumerate().rev() {
        let p = to_mq(node.pos);
        let angle = node.angle.to_degrees();
        let axis = Vec2::from_angle(node.angle);
        let cross = Vec2::new(-axis.y, axis.x);
        let len = node.length * 0.54;
        let wide = node.width * 0.53;
        let shell = mixed(dark, if i == 0 { amber } else { primary }, 0.71);
        let sheen = mixed(shell, bright, 0.32 + node.excite * 0.48);
        draw_ellipse(p.x, p.y, len + 1.4, wide + 1.4, angle, dark);
        draw_ellipse(p.x, p.y, len, wide, angle, shell);
        draw_ellipse_lines(p.x, p.y, len, wide, angle, 1.25, outline);
        let hi = p - cross * wide * 0.29 + axis * len * 0.14;
        draw_ellipse(hi.x, hi.y, len * 0.72, wide * 0.42, angle, sheen);
        if form == Form::Beetle && i == 2 {
            stroke(p - axis * len * 0.91, p + axis * len * 0.91, 2.4, dark);
            for side in [-1.0, 1.0] {
                let stripe = cross * side * wide * 0.34;
                stroke(
                    p - axis * len * 0.69 + stripe,
                    p + axis * len * 0.71 + stripe,
                    1.25,
                    sheen,
                );
            }
        } else if (form == Form::Centipede || form == Form::Spider) && i > 0 {
            stroke(p - cross * wide * 0.74, p + cross * wide * 0.74, 1.7, dark);
            if form == Form::Spider {
                let mark = p - axis * len * 0.28;
                draw_triangle(
                    mark + axis * len * 0.48,
                    mark + cross * wide * 0.35,
                    mark - cross * wide * 0.35,
                    bright,
                );
            }
        }
        if i == 0 {
            let count = if form == Form::Spider { 4 } else { 2 };
            for eye in 0..count {
                let row = if eye < 2 { 0.0 } else { 0.16 };
                let side = if eye % 2 == 0 { -1.0 } else { 1.0 };
                let pupil = p + axis * len * (0.54 + row) + cross * (side * wide * (0.53 - row));
                let size = if form == Form::Gnat { 3.9 } else { 2.4 };
                draw_circle(pupil.x, pupil.y, size + 1.0, dark);
                draw_circle(pupil.x, pupil.y, size, bright);
            }
            if matches!(form, Form::Ant | Form::Centipede) {
                for side in [-1.0, 1.0] {
                    let base = p + axis * len * 0.76 + cross * side * wide * 0.48;
                    let jaw = p + axis * (len + 10.0) + cross * side * wide * 0.40;
                    stroke(base, jaw, 2.65, outline);
                    stroke(jaw, jaw - cross * side * wide * 0.30, 1.7, bright);
                }
            }
        }
    }
}

/// Native contact sheet used by the executable capture. Fixed fixture seeds
/// make it reproducible; J in the normal app picks fresh seeds instead.
pub fn capture_families(path: &str) {
    use crate::{lexicon::LexiconEngine, persistence::AppSettings, web::KnowledgeWeb};
    use noema_core::{OrganismProfile, Vec2 as CoreVec};

    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let mut specimens: Vec<_> = Form::ALL
        .iter()
        .enumerate()
        .map(|(i, form)| {
            let seed = 0x3547_CA23_6B01_4CA9_u64.wrapping_add(i as u64 * 111_971);
            let genome = form.generate(seed);
            let profile = OrganismProfile::new_for_genome(&genome, 100 + i as u64);
            Crawler::from_genome_and_profile(i + 1, genome, profile, Vec2::ZERO)
        })
        .collect();
    let targets: Vec<_> = (0..Form::ALL.len())
        .map(|_| render_target(455, 300))
        .collect();
    let mut contacts = Vec::with_capacity(32);
    for (i, (specimen, target)) in specimens.iter_mut().zip(&targets).enumerate() {
        for frame in 0..140 {
            specimen.phase = frame as f32 * 0.085 + i as f32 * 0.73;
            specimen.rig.update_kinematics_into(
                &specimen.genome,
                1.0 / 60.0,
                specimen.phase,
                CoreVec::new(-33.0, 0.0),
                1.39,
                &mut contacts,
            );
        }
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        let mut include = |p: CoreVec, radius: f32| {
            min = min.min(to_mq(p) - Vec2::splat(radius));
            max = max.max(to_mq(p) + Vec2::splat(radius));
        };
        for node in &specimen.rig.nodes {
            include(
                node.pos,
                node.width.max(node.length) * if i == 4 { 2.6 } else { 0.71 },
            );
        }
        for limb in &specimen.rig.limbs {
            for point in [limb.hip_pos, limb.foot_pos, limb.ankle_pos, limb.knee_pos] {
                include(point, 8.0);
            }
        }
        for antenna in &specimen.rig.tendrils {
            for point in &antenna.nodes {
                include(point.pos, 9.0);
            }
        }
        let span = (max - min).max(Vec2::splat(70.0));
        let ratio = 455.0 / 300.0;
        let zoom = (1.62 / span.x).min(1.62 / (span.y * ratio));
        set_camera(&Camera2D {
            target: (min + max) * 0.5,
            zoom: vec2(zoom, zoom * ratio),
            render_target: Some(target.clone()),
            ..Default::default()
        });
        clear_background(Color::new(0.066, 0.047, 0.085, 1.0));
        crate::render::draw_crawler(specimen, &web, &settings, false);
    }
    set_default_camera();
    clear_background(Color::new(0.027, 0.020, 0.040, 1.0));
    let sw = screen_width();
    let sh = screen_height();
    let scale = (sw / 1480.0).min(sh / 940.0);
    let x0 = (sw - 1480.0 * scale) * 0.5;
    let y0 = (sh - 940.0 * scale) * 0.5;
    let lilac = Color::new(0.77, 0.67, 0.89, 1.0);
    let paper = Color::new(0.97, 0.89, 0.83, 1.0);
    // Pre-cache glyphs so first-time font atlas growth cannot invalidate
    // early labels already queued in this one-frame capture.
    for size in [16.0_f32, 18.0, 19.0, 21.0, 22.0, 24.0, 27.0, 42.0] {
        let _ = measure_text(
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 /+.-",
            None,
            (size * scale) as u16,
            1.0,
        );
    }
    let label = |text: &str, x: f32, y: f32, size: f32, c| {
        draw_text(text, x0 + x * scale, y0 + y * scale, size * scale, c);
    };
    label("NOEMA / MICROFAUNA", 30.0, 52.0, 42.0, paper);
    label(
        "Five body plans. Endless room for variation.",
        32.0,
        82.0,
        22.0,
        lilac,
    );
    for (i, (specimen, target)) in specimens.iter().zip(&targets).enumerate() {
        let x = 32.0 + (i % 3) as f32 * 477.0;
        let y = 108.0 + (i / 3) as f32 * 380.0;
        draw_texture_ex(
            &target.texture,
            x0 + x * scale,
            y0 + y * scale,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(455.0 * scale, 300.0 * scale)),
                flip_y: true,
                ..Default::default()
            },
        );
        draw_rectangle_lines(
            x0 + x * scale,
            y0 + y * scale,
            455.0 * scale,
            300.0 * scale,
            1.3,
            Color::new(0.36, 0.26, 0.49, 0.9),
        );
        label(
            &format!("0{}  {}", i + 1, Form::ALL[i].label()),
            x,
            y + 328.0,
            24.0,
            paper,
        );
        label(
            &format!(
                "{} legs   /   {}",
                specimen.rig.limbs.len(),
                specimen.hex_seed()
            ),
            x,
            y + 351.0,
            16.0,
            lilac,
        );
    }
    label("A LITTLE FIELD GUIDE", 988.0, 546.0, 27.0, paper);
    label("J       add the next body plan", 989.0, 589.0, 21.0, lilac);
    label(
        "Shift+J generate another of the same kind",
        989.0,
        628.0,
        19.0,
        lilac,
    );
    label("F5      save the full DNA", 989.0, 667.0, 21.0, lilac);
    label(
        "Brush individual joints and chambers to play.",
        989.0,
        726.0,
        18.0,
        paper,
    );
    label(
        "Rendered by NOEMA's native creature engine.",
        32.0,
        902.0,
        16.0,
        lilac,
    );
    get_screen_data().export_png(path);
}
