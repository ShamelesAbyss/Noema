//! Geometry first: keep the mappable joints and organs visible in their own light.
use crate::creature::{to_mq, Crawler};
use macroquad::prelude::*;
use noema_core::{expression::Expression, microfauna::Form, morph::AppendageClass, resonance};

fn glow(c: Color, alpha: f32) -> Color {
    Color::new(c.r, c.g, c.b, alpha.clamp(0., 1.))
}
fn mixed(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.,
    )
}
fn neon(c: (f32, f32, f32)) -> Color {
    let peak = c.0.max(c.1).max(c.2).max(0.25);
    Color::new(
        (c.0 / peak + 0.09).min(1.),
        (c.1 / peak + 0.09).min(1.),
        (c.2 / peak + 0.09).min(1.),
        1.,
    )
}
fn stroke(a: Vec2, b: Vec2, width: f32, c: Color) {
    draw_line(a.x, a.y, b.x, b.y, width, c);
}
fn polygon(p: Vec2, a: Vec2, b: Vec2, count: usize, rot: f32, w: f32, c: Color) {
    let point = |i: usize| {
        let spin = i as f32 * std::f32::consts::TAU / count as f32 + rot;
        let (sin, cos) = spin.sin_cos();
        p + a * cos + b * sin
    };
    let first = point(0);
    let mut last = first;
    for i in 1..count {
        let next = point(i);
        stroke(last, next, w, c);
        last = next;
    }
    stroke(last, first, w, c);
}
fn jewel(p: Vec2, r: f32, sides: usize, angle: f32, c: Color) {
    polygon(
        p,
        vec2(r, 0.),
        vec2(0., r),
        sides,
        angle,
        1.26,
        glow(c, 0.94),
    );
    draw_circle(p.x, p.y, (r * 0.23).max(1.0), glow(c, 0.89));
}

fn outline(form: Form, i: usize, outer: u8) -> &'static [(f32, f32)] {
    const BOX: &[(f32, f32)] = &[
        (1., -0.74),
        (0.70, -1.),
        (-0.76, -1.),
        (-1., -0.60),
        (-1., 0.60),
        (-0.76, 1.),
        (0.70, 1.),
        (1., 0.74),
    ];
    const GEM: &[(f32, f32)] = &[
        (1.05, 0.),
        (0.55, -0.76),
        (-0.29, -1.),
        (-0.94, -0.44),
        (-1.02, 0.),
        (-0.94, 0.44),
        (-0.29, 1.),
        (0.55, 0.76),
    ];
    const LENS: &[(f32, f32)] = &[
        (1.04, -0.42),
        (0.55, -0.88),
        (-0.38, -1.),
        (-1.04, -0.45),
        (-1.04, 0.45),
        (-0.38, 1.),
        (0.55, 0.88),
        (1.04, 0.42),
    ];
    const NOTCH: &[(f32, f32)] = &[
        (1., -0.79),
        (0.24, -1.),
        (-0.66, -0.74),
        (-1.02, 0.),
        (-0.66, 0.74),
        (0.24, 1.),
        (1., 0.79),
        (0.70, 0.),
    ];
    const KITE: &[(f32, f32)] = &[
        (1.07, 0.),
        (0.10, -1.),
        (-0.50, -0.63),
        (-1.04, 0.),
        (-0.50, 0.63),
        (0.10, 1.),
    ];
    const CHISEL: &[(f32, f32)] = &[
        (1., -0.69),
        (0.42, -1.),
        (-0.90, -0.49),
        (-1.08, 0.),
        (-0.90, 0.49),
        (0.42, 1.),
        (1., 0.69),
    ];
    match (form, i) {
        (Form::Ant, 2) => KITE,
        (Form::Ant, 3) | (Form::Spider, 1) => GEM,
        (Form::Beetle, 2) | (Form::Moth, 1) => LENS,
        (Form::Centipede, 1..) => NOTCH,
        (Form::Mantis, 0) | (Form::Dragonfly, 2..) => CHISEL,
        _ => [BOX, GEM, LENS, KITE, CHISEL, NOTCH][usize::from(outer) % 6],
    }
}

pub fn draw(c: &Crawler, form: Form, detail: crate::visual::Detail) {
    let wire = |a, b, w, c, level, halo| {
        if halo && detail.bloom > 0.01 {
            stroke(a, b, w + 2.9, glow(c, level * 0.13 * detail.bloom));
        }
        stroke(a, b, w, glow(c, level));
    };
    let palette = [
        neon(c.primary_rgb()),
        neon(c.secondary_rgb()),
        neon(c.accent_rgb()),
        neon(c.glow_rgb()),
    ];
    let pale = Color::new(0.86, 0.97, 1., 1.);
    let outline_c = palette[0];
    // Membranes: a near-transparent surface threaded with ribs and interstitial panes.
    for (j, gene) in c
        .genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == AppendageClass::Flap)
        .enumerate()
    {
        let Some(node) = c.rig.nodes.get(gene.segment as usize) else {
            continue;
        };
        for left in [true, false] {
            let frame = resonance::foil(node, gene, c.phase, left, resonance::foil_aspect(form));
            let [r, l, t, b] = frame.map(to_mq);
            let main = palette[(j + 1) % 4];
            let counter = palette[(j + 2) % 4];
            draw_triangle(r, l, t, glow(main, 0.043));
            draw_triangle(r, t, b, glow(counter, 0.033));
            // Angle-dependent, transparent spectral panes. Their borders are
            // carried by the real wing oscillator, not a separate animation.
            if detail.spectral > 0.01 {
                let axis = (t - r).normalize_or_zero();
                let stroke_phase = resonance::wing_stroke(gene, c.phase);
                let incidence = (axis.dot(vec2(0.44, -0.90)) * 0.52 + stroke_phase * 0.31 + 0.17)
                    .clamp(-1., 1.);
                let near = r.lerp(t, 0.40 + 0.13 * incidence.abs());
                let far = r.lerp(t, 0.80);
                let cool = mixed(counter, palette[(j + 3) % 4], (incidence + 1.) * 0.5);
                let warm = mixed(main, palette[3], (1. - incidence) * 0.42);
                draw_triangle(
                    near,
                    l.lerp(t, 0.58),
                    t,
                    glow(cool, detail.spectral * (0.055 + incidence.abs() * 0.078)),
                );
                draw_triangle(
                    near,
                    t,
                    b.lerp(t, 0.45),
                    glow(warm, detail.spectral * 0.065),
                );
                wire(near, far, 0.85, cool, detail.spectral * 0.66, false);
            }
            for (x, y) in [(r, l), (l, t), (t, b), (b, r)] {
                wire(x, y, 1.4, main, 0.82, true);
            }
            wire(r, t, 1.2, counter, 0.86, true);
            // Primary veins never change spacing. Secondary strands fade in
            // between them instead of replacing the old step count at a cutoff.
            for n in 0..4 {
                let f = (n as f32 + 0.5) / 4.0;
                let knot = r.lerp(t, f * 0.80 + 0.03);
                wire(knot, l.lerp(t, f), 0.76, counter, 0.60, false);
                wire(knot, b.lerp(t, f), 0.76, main, 0.59, false);
            }
            if detail.ornaments() {
                for n in 1..=usize::from(gene.joints).clamp(2, 6) {
                    let f = (n as f32 - 0.07) / (usize::from(gene.joints).clamp(2, 6) + 1) as f32;
                    let knot = r.lerp(t, f * 0.80 + 0.08);
                    wire(
                        knot,
                        l.lerp(t, f),
                        0.64,
                        palette[3],
                        0.47 * detail.fine,
                        false,
                    );
                    wire(knot, b.lerp(t, f), 0.64, counter, 0.44 * detail.fine, false);
                }
            }
            for (i, pt) in resonance::wing_notes(frame).into_iter().enumerate() {
                let ex = c
                    .wing_light
                    .get(j * 6 + usize::from(!left) * 3 + i)
                    .copied()
                    .unwrap_or(0.);
                jewel(
                    to_mq(pt),
                    3.0 + ex * 4.,
                    4,
                    c.phase * 0.48 + i as f32,
                    mixed(counter, pale, ex * 0.75),
                );
            }
        }
    }
    // Thin articulated skeletal limbs; shafts carry a second offset tendon and
    // joints show their actual hit points rather than decorative sprites.
    let mut limb_genes = c
        .genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == AppendageClass::Limb)
        .flat_map(|g| std::iter::repeat_n(g, g.physical_count()));
    for (i, limb) in c.rig.limbs.iter().enumerate() {
        let pigment = palette[(i / 2 + 1) % 4];
        let alt = palette[(i / 2 + 2) % 4];
        let hip = to_mq(limb.hip_pos);
        let knee = to_mq(limb.knee_pos);
        let ankle = to_mq(limb.ankle_pos);
        let foot = to_mq(limb.foot_pos);
        for (j, (a, b)) in [(hip, knee), (knee, ankle), (ankle, foot)]
            .into_iter()
            .enumerate()
        {
            wire(a, b, if j == 0 { 1.55 } else { 1.14 }, pigment, 0.92, true);
            let stem = (b - a).normalize_or_zero();
            let cross = vec2(-stem.y, stem.x) * limb.side * (2.2 + j as f32 * 0.7);
            let mid = a.lerp(b, 0.43) + cross;
            if detail.ornaments() {
                wire(a, mid, 0.7, alt, 0.70 * detail.fine, false);
                wire(mid, b, 0.7, alt, 0.70 * detail.fine, false);
            }
        }
        for (j, (p, ex)) in [
            (knee, limb.excite_knee),
            (ankle, limb.excite_ankle),
            (foot, limb.excite_foot),
        ]
        .into_iter()
        .enumerate()
        {
            jewel(
                p,
                4.0 - j as f32 * 0.6 + ex * 2.,
                3 + (i + j) % 4,
                c.phase * 0.23 + j as f32,
                mixed(alt, pale, ex),
            );
        }
        if let Some(gene) = limb_genes.next().filter(|g| g.kind == 9) {
            let e = Expression::from_gene(gene);
            let scaffold = e.terminal(limb.foot_pos, limb.foot_pos - limb.ankle_pos, 1.10, c.phase);
            for bone in scaffold.edges() {
                wire(to_mq(bone.a), to_mq(bone.b), 1.4, alt, 0.94, true);
                if bone.terminal {
                    jewel(to_mq(bone.b), 3.2, 3, c.phase, pigment);
                }
            }
        }
    }

    for (i, (chain, gene)) in c
        .rig
        .tendrils
        .iter()
        .zip(resonance::chain_genes(&c.genome))
        .enumerate()
    {
        let ink = palette[(i + 2) % 4];
        for (j, pair) in chain.nodes.windows(2).enumerate() {
            let [a, b] = [to_mq(pair[0].pos), to_mq(pair[1].pos)];
            wire(a, b, 1.2, ink, 0.92, true);
            let ex = pair[1].excite;
            jewel(
                b,
                (2.7 - j as f32 * 0.13).max(1.5) + ex * 3.0,
                4 + (j % 3),
                c.phase * 0.55 + j as f32,
                mixed(ink, pale, ex),
            );
        }
        if let Some(scaffold) = resonance::sensory_crown(chain, gene, c.phase) {
            for (j, edge) in scaffold.edges().iter().enumerate() {
                let tip = resonance::sensory_tip(edge, gene, i, j, c.phase);
                let ex = c.sensory_light[i * noema_core::expression::TERMINAL_EDGE_CAPACITY + j];
                let pigment = mixed(
                    palette[(usize::from(gene.hue) + j + i) % 4],
                    pale,
                    ex * 0.87,
                );
                wire(
                    to_mq(edge.a),
                    to_mq(edge.b),
                    0.75 + ex * 0.65,
                    outline_c,
                    0.80,
                    ex > 0.25,
                );
                if let Some(tip) = tip {
                    let at = to_mq(tip.at);
                    let r = tip.radius * (0.83 + 0.17 * tip.beat + ex * 0.32);
                    polygon(
                        at,
                        vec2(r * 1.38, 0.),
                        vec2(0., r * 1.38),
                        usize::from(tip.sides),
                        -tip.angle * 0.61,
                        0.67,
                        glow(pigment, 0.48 + ex * 0.27),
                    );
                    jewel(at, r, usize::from(tip.sides), tip.angle, pigment);
                }
            }
        }
    }

    // Rhythmic two-rail connectors leave black negative space between chambers.
    for (i, pair) in c.rig.nodes.windows(2).enumerate() {
        let [a, b] = [to_mq(pair[0].pos), to_mq(pair[1].pos)];
        let axis = (b - a).normalize_or_zero();
        let cross = vec2(-axis.y, axis.x) * pair[0].width.min(pair[1].width) * 0.18;
        let k = 0.69 + 0.19 * (c.phase * 0.7 + i as f32).sin();
        wire(a + cross, b + cross, 0.9, palette[(i + 1) % 4], k, false);
        wire(a - cross, b - cross, 0.9, palette[(i + 3) % 4], k, false);
        wire(a - cross, b + cross, 0.74, outline_c, 0.54, false);
    }

    for (i, (node, gene)) in c
        .rig
        .nodes
        .iter()
        .zip(&c.genome.morph.segments)
        .enumerate()
        .rev()
    {
        let p = to_mq(node.pos);
        let axis = Vec2::from_angle(node.angle);
        let normal = vec2(-axis.y, axis.x);
        let phase = c.phase + i as f32 * 0.59;
        let len = node.length * 0.58;
        let wide = node.width * (0.52 + phase.sin() * 0.035);
        let border = outline(form, i, gene.outer);
        let shell = mixed(palette[i % 4], pale, node.excite * 0.62);
        let rim = palette[(i + 1) % 4];
        let gear = palette[(i + 2) % 4];
        let point = |x: f32, y: f32| {
            let (x, y) = noema_core::expression::section_profile(gene, x, y, phase);
            p + axis * x * len + normal * y * wide
        };
        for e in 0..border.len() {
            let (x, y) = border[e];
            let (xx, yy) = border[(e + 1) % border.len()];
            let (a, b) = (point(x, y), point(xx, yy));
            // No opaque hull. Sparse luminous seams retain intersections.
            draw_triangle(p, a, b, glow(shell, 0.026 + node.excite * 0.036));
            let rim_light = if detail.spectral > 0.01 {
                let edge = (b - a).normalize_or_zero();
                let incidence = edge.perp().dot(vec2(-0.41, -0.91)).max(0.).powi(2);
                mixed(
                    shell,
                    mixed(rim, pale, 0.30),
                    incidence * detail.spectral * 0.63,
                )
            } else {
                shell
            };
            wire(a, b, 1.50, rim_light, 0.92, true);
            wire(
                point(x * 0.81, y * 0.81),
                point(xx * 0.81, yy * 0.81),
                0.75,
                rim,
                0.73,
                false,
            );
            if e % 2 == 0 {
                wire(a, point(x * 0.68, y * 0.68), 0.82, rim, 0.69, false);
            }
            if e % 3 == 0 {
                jewel(a, 2.2, 4, phase * 0.25, gear);
            }
        }
        let folds = usize::from(gene.partition).clamp(1, 5);
        for k in 0..folds {
            let x = -0.75 + (k + 1) as f32 * 1.50 / (folds + 1) as f32;
            let tilt = phase.sin() * 0.07 + f32::from(gene.angle) / 255. * 0.11;
            wire(
                point(x - tilt, -0.70),
                point(x + tilt, 0.70),
                0.72,
                rim,
                0.48,
                false,
            );
        }
        for layer in 0..if detail.ornaments() {
            usize::from(gene.layers).clamp(2, 4)
        } else {
            2
        } {
            let shrink = 0.59 - layer as f32 * 0.12;
            let rotation =
                phase * (0.24 + layer as f32 * 0.14) * if layer % 2 == 0 { 1. } else { -1. };
            let sides = 3 + (usize::from(gene.inner) + layer * 2) % 7;
            polygon(
                p,
                axis * len * shrink,
                normal * wide * shrink,
                sides,
                rotation,
                0.88,
                glow(
                    palette[(layer + i + 1) % 4],
                    (0.72 - layer as f32 * 0.10) * if layer < 2 { 1.0 } else { detail.fine },
                ),
            );
        }
        let (organs, count) = resonance::chambers(node, gene, i, c.phase);
        for (j, organ) in organs.into_iter().take(count).enumerate() {
            let center = to_mq(organ.at);
            let receive = c.organ_light[i * resonance::MAX_ORGANS + j];
            let pigment = mixed(palette[(organ.voice + 1) % 4], pale, receive * 0.85);
            wire(p, center, 0.65, pigment, 0.47, false);
            // Secondary chamber around a rotating, individually pitched core.
            if detail.ornaments() {
                polygon(
                    center,
                    vec2(organ.radius * 1.37, 0.),
                    vec2(0., organ.radius * 1.18),
                    usize::from(organ.sides),
                    -organ.angle * 0.53,
                    0.70,
                    glow(pigment, 0.63 * detail.fine),
                );
            }
            jewel(
                center,
                organ.radius * (0.78 + receive * 0.40),
                usize::from(organ.sides),
                organ.angle,
                pigment,
            );
        }
        if form == Form::Beetle && i == 2 {
            wire(point(-0.92, 0.), point(0.96, 0.), 1.40, rim, 0.90, true);
            for side in [-1., 1.] {
                wire(
                    point(0.78, side * 0.18),
                    point(-0.52, side * 0.66),
                    0.92,
                    shell,
                    0.74,
                    false,
                );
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
        "Five body plans. Faceted shells and hinged limbs.",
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

/// Actual desktop portraits, one full canvas per specimen. No reference
/// images, compositing, or painted specimen geometry enter this path.
pub async fn capture_prism(directory: &std::path::Path) {
    use crate::{lexicon::LexiconEngine, persistence::AppSettings, web::KnowledgeWeb};
    use noema_core::{OrganismProfile, Vec2 as CoreVec};
    let specs = [
        (
            "01-Relay-Ant",
            "Relay Ant",
            Form::Ant,
            0xAF64_295D_782C_105B,
        ),
        (
            "02-Nacre-Shield",
            "Nacre Shield",
            Form::Beetle,
            0x21FA_D2C7_BA37_6625,
        ),
        (
            "03-Vesper-Coil",
            "Vesper Coil",
            Form::Centipede,
            0xC42E_B863_1702_8291,
        ),
        (
            "04-Sideral-Octave",
            "Sideral Octave",
            Form::Spider,
            0xA138_30BC_662D_E4A2,
        ),
        (
            "05-Glass-Carrier",
            "Glass Carrier",
            Form::Gnat,
            0x9B2F_77C3_DA63_1E51,
        ),
        (
            "06-Lumen-Mantis",
            "Lumen Mantis",
            Form::Mantis,
            0x4A7C_E541_399F_B6C0,
        ),
        (
            "07-Orbital-Moth",
            "Orbital Moth",
            Form::Moth,
            0x541D_C6E9_0B81_A72E,
        ),
        (
            "08-Prism-Darter",
            "Prism Darter",
            Form::Dragonfly,
            0xDE22_617F_5948_8C09,
        ),
        (
            "09-Night-Loom",
            "Night Loom",
            Form::Spider,
            0x4D8A_C9B3_20EA_070E,
        ),
        (
            "10-Harmonic-Spiral",
            "Harmonic Spiral",
            Form::Centipede,
            0x9E15_1CAB_E3A8_5362,
        ),
    ];
    std::fs::create_dir_all(directory).expect("Create isolated portrait directory");
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let mut landed = Vec::with_capacity(32);
    for (i, (file, name, form, seed)) in specs.into_iter().enumerate() {
        let genome = form.generate(seed);
        let mut profile = OrganismProfile::new_for_genome(&genome, 100 + i as u64);
        profile.custom_name = Some(name.to_owned());
        let mut c = Crawler::from_genome_and_profile(i + 1, genome, profile, vec2(0., 0.));
        let direction = [2.81, 3.38, 2.67, 3.55, 2.88, 3.66, 2.79, 3.32, 2.60, 3.55][i];
        let velocity = CoreVec::from_angle(direction) * 38.;
        for frame in 0..160 {
            c.phase = frame as f32 * 0.072 + i as f32 * 0.73;
            let velocity =
                velocity.rotate((frame as f32 * 0.037).sin() * if i == 9 { 0.72 } else { 0.18 });
            c.rig
                .update_kinematics_into(&c.genome, 1. / 60., c.phase, velocity, 1.39, &mut landed);
        }
        if form == Form::Moth {
            let portrait_phase = c.phase;
            let path = directory.join("Open-Circuits-Brush.wav");
            crate::audio::capture_brush(&path, |audio, frame, rate| {
                let beat = rate * 8 / 19;
                if frame < rate / 3 || !(frame - rate / 3).is_multiple_of(beat) {
                    return;
                }
                let note = (frame - rate / 3) / beat;
                if note > 9 {
                    return;
                }
                c.phase += 0.32;
                if note >= 8 {
                    let mut tips = Vec::new();
                    for (i, (chain, gene)) in c
                        .rig
                        .tendrils
                        .iter()
                        .zip(resonance::chain_genes(&c.genome))
                        .enumerate()
                    {
                        if let Some(crown) = resonance::sensory_crown(chain, gene, c.phase) {
                            tips.extend(crown.edges().iter().enumerate().filter_map(
                                |(j, edge)| {
                                    resonance::sensory_tip(edge, gene, i, j, c.phase)
                                        .map(|tip| tip.at)
                                },
                            ));
                        }
                    }
                    c.sensory_light.fill(0.0);
                    let pan = if note == 8 { -0.65 } else { 0.65 };
                    if note == 9 {
                        tips.reverse();
                    }
                    for point in tips {
                        c.play_resonators(
                            form,
                            resonance::BrushStroke::new(point, point),
                            0.42,
                            pan,
                            0.95,
                            audio,
                        );
                        if c.sensory_light.contains(&1.0) {
                            return;
                        }
                    }
                    panic!("No reachable terminal in the native antenna sound fixture");
                }
                let point = if note < 6 {
                    let idx = (note as usize / 2).min(c.rig.nodes.len() - 1);
                    let (organs, n) = resonance::chambers(
                        &c.rig.nodes[idx],
                        &c.genome.morph.segments[idx],
                        idx,
                        c.phase,
                    );
                    organs[note as usize % n].at
                } else {
                    let gene = c
                        .genome
                        .morph
                        .appendages
                        .iter()
                        .find(|gene| gene.class() == AppendageClass::Flap)
                        .unwrap();
                    let frame = resonance::foil(
                        &c.rig.nodes[gene.segment as usize],
                        gene,
                        c.phase,
                        note.is_multiple_of(2),
                        resonance::foil_aspect(form),
                    );
                    resonance::wing_notes(frame)[note as usize % 3]
                };
                let pan = if note.is_multiple_of(2) { -0.58 } else { 0.58 };
                let offset = noema_core::Vec2::new(8., 0.);
                let stroke = resonance::BrushStroke::new(point - offset, point + offset);
                c.play_resonators(form, stroke, 0.42, pan, 0.95, audio);
            })
            .expect("Render scripted brush through the native FM mixer");
            c.phase = portrait_phase;
            c.organ_light.fill(0.0);
            c.wing_light.fill(0.0);
            c.sensory_light.fill(0.0);
        }
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        let mut include = |x: CoreVec, r: f32| {
            min = min.min(to_mq(x) - Vec2::splat(r));
            max = max.max(to_mq(x) + Vec2::splat(r));
        };
        for node in &c.rig.nodes {
            include(node.pos, node.width.max(node.length) * 0.66 + 7.);
        }
        for limb in &c.rig.limbs {
            for pos in [limb.hip_pos, limb.knee_pos, limb.ankle_pos, limb.foot_pos] {
                include(pos, 38.);
            }
        }
        for chain in &c.rig.tendrils {
            for node in &chain.nodes {
                include(node.pos, 30.);
            }
        }
        for foil in c
            .genome
            .morph
            .appendages
            .iter()
            .filter(|g| g.class() == AppendageClass::Flap)
        {
            if let Some(node) = c.rig.nodes.get(foil.segment as usize) {
                for left in [true, false] {
                    for pos in
                        resonance::foil(node, foil, c.phase, left, resonance::foil_aspect(form))
                    {
                        include(pos, 16.);
                    }
                }
            }
        }
        let span = (max - min).max(Vec2::splat(65.));
        let (w, h) = (screen_width(), screen_height());
        let aspect = w / h.max(1.);
        let zoom = (1.88 / span.x).min(1.63 / (span.y * aspect));
        set_camera(&Camera2D {
            target: (min + max) * 0.5,
            zoom: vec2(zoom, zoom * aspect),
            ..Default::default()
        });
        clear_background(BLACK);
        crate::render::draw_crawler(&c, &web, &settings, false);
        set_default_camera();
        let paper = Color::new(0.81, 0.83, 0.90, 1.0);
        let sub = Color::new(0.45, 0.58, 0.69, 1.0);
        let line = format!(
            "SPECIMEN {:02} / {}-INSPIRED GRAMMAR  /  {}",
            i + 1,
            form.label().to_uppercase(),
            c.hex_seed()
        );
        let _ = measure_text(name, None, 34, 1.);
        let _ = measure_text(&line, None, 16, 1.);
        let _ = measure_text("NOEMA / OPEN CIRCUITS / NATIVE ANATOMY STUDY", None, 14, 1.);
        draw_text(name, 37., 50., 34., paper);
        draw_text(&line, 39., 76., 16., sub);
        draw_text(
            "NOEMA / OPEN CIRCUITS / NATIVE ANATOMY STUDY",
            39.,
            h - 29.,
            14.,
            sub,
        );
        get_screen_data().export_png(&directory.join(format!("{file}.png")).to_string_lossy());
        std::fs::write(
            directory.join(format!("{file}.noema.json")),
            c.to_bundle().to_json_pretty().unwrap(),
        )
        .unwrap();
        next_frame().await;
    }
}
