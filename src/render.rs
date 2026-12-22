use crate::creature::{to_mq, Crawler};
use crate::persistence::{AppSettings, QualityPreset, SavedCollection};
use crate::web::KnowledgeWeb;
use macroquad::prelude::{
    draw_circle, draw_circle_lines, draw_line, draw_poly_lines, draw_rectangle,
    draw_rectangle_lines, draw_text, draw_triangle, Color, Vec2,
};
use noema_core::{
    expression::{section_profile, EndForm, Expression, Suture},
    BodyTopology, ChamberGeometry, DorsalStructure, GenomeOrigin, HeadMorphology, LinkKind,
    MaterialAppearance,
};

pub fn draw_crawler(crawler: &Crawler, web: &KnowledgeWeb, settings: &AppSettings, is_focal: bool) {
    draw_crawler_view(crawler, web, settings, is_focal, None);
}

fn draw_nerve_currents(crawler: &Crawler) {
    for link in &crawler.rig.links {
        let current = crawler.nerve.route(link.a, link.b);
        let weight = current.abs();
        if weight < 0.026 || !link.stiffness.is_finite() || link.a == link.b {
            continue;
        }
        if let (Some(a), Some(b)) = (crawler.rig.nodes.get(link.a), crawler.rig.nodes.get(link.b)) {
            let (source, sink) = if current >= 0. {
                (a.pos, b.pos)
            } else {
                (b.pos, a.pos)
            };
            let start = to_mq(source.lerp(sink, 0.20));
            let end = to_mq(source.lerp(sink, 0.73));
            let ink = Color::new(0.34, 0.99, 0.86, (weight * 1.9).min(0.95));
            draw_line(start.x, start.y, end.x, end.y, 0.6 + weight * 1.8, ink);
            draw_circle(end.x, end.y, 1.3 + weight * 3.7, ink);
        }
    }
}

pub fn draw_crawler_view(
    crawler: &Crawler,
    web: &KnowledgeWeb,
    settings: &AppSettings,
    is_focal: bool,
    view: Option<crate::visual::View>,
) {
    let (pr, pg, pb) = crawler.primary_rgb();
    let (sr, sg, sb) = crawler.secondary_rgb();
    let (ar, ag, ab) = crawler.accent_rgb();
    let (gr, gg, gb) = crawler.glow_rgb();
    let glow_passes = settings.quality.glow_passes();

    // 1. Delicate afterimage trail
    let trail_limit = settings.quality.trail_limit();
    if settings.trail_opacity > 0.02 && !crawler.rig.trail.is_empty() && trail_limit > 0 {
        let len = crawler.rig.trail.len();
        let start = len.saturating_sub(trail_limit);
        for (idx, sample) in crawler.rig.trail.iter().skip(start).enumerate() {
            let frac = (idx + 1) as f32 / (len - start).max(1) as f32;
            let alpha = frac * 0.14 * settings.trail_opacity;
            let pos = to_mq(sample.pos);
            draw_circle_lines(
                pos.x,
                pos.y,
                (sample.radius * (0.4 + 0.5 * frac)).max(4.0),
                1.0,
                Color::new(gr, gg, gb, alpha),
            );
        }
    }

    // 2. Silk webs & symbiotic filaments
    for s in &crawler.silk_strands {
        let alpha = (1.0 - s.life / s.max_life).clamp(0.0, 1.0) * 0.65;
        let (r, g, b) = s.color;
        draw_line(s.a.x, s.a.y, s.b.x, s.b.y, 1.1, Color::new(r, g, b, alpha));
    }

    for link in &crawler.symbiotic_links {
        let alpha = (1.0 - link.life / link.max_life).clamp(0.0, 1.0);
        let (r, g, b) = link.color;
        let mid = (link.from + link.to) * 0.5
            + Vec2::new(
                (crawler.phase * 2.5).sin() * 22.0,
                (crawler.phase * 2.5).cos() * 22.0,
            );
        draw_line(
            link.from.x,
            link.from.y,
            mid.x,
            mid.y,
            1.6,
            Color::new(r, g, b, alpha * 0.78),
        );
        draw_line(
            mid.x,
            mid.y,
            link.to.x,
            link.to.y,
            1.6,
            Color::new(r, g, b, alpha * 0.78),
        );
        draw_circle(mid.x, mid.y, 3.2 * alpha, Color::new(1.0, 1.0, 1.0, alpha));
    }

    if is_focal {
        if let Some((p, revision, until)) = crawler.used_lead {
            if revision == web.revision && until > crawler.profile.age_seconds {
                let head = crawler.head_pos();
                let ink = Color::new(
                    0.70,
                    0.86,
                    1.,
                    ((until - crawler.profile.age_seconds) as f32 / 2.8).clamp(0., 1.) * 0.84,
                );
                for k in 0..9 {
                    let a = head.lerp(p, k as f32 / 9.);
                    let b = head.lerp(p, (k as f32 + 0.52) / 9.);
                    draw_line(a.x, a.y, b.x, b.y, 1., ink);
                }
                draw_circle_lines(p.x, p.y, 11., 1., ink);
                draw_text("INVITE LEAD", p.x + 12., p.y - 12., 11., ink);
            }
        }
    }

    // 3. Active energy beams & jagged arcs
    for b in &crawler.active_beams {
        let alpha = (1.0 - b.life / b.max_life).clamp(0.0, 1.0);
        let (br, bg, bb) = b.color;
        if b.is_jagged_arc {
            let steps = 6;
            let mut prev = b.from;
            let dir = b.to - b.from;
            let perp = Vec2::new(-dir.y, dir.x).normalize_or_zero();
            for s in 1..=steps {
                let frac = s as f32 / steps as f32;
                let jitter = if s == steps {
                    0.0
                } else {
                    ((crawler.phase * 19.0 + s as f32 * 4.3).sin()) * 15.0
                };
                let next = b.from + dir * frac + perp * jitter;
                draw_line(
                    prev.x,
                    prev.y,
                    next.x,
                    next.y,
                    2.6 * alpha,
                    Color::new(br, bg, bb, alpha),
                );
                draw_line(
                    prev.x,
                    prev.y,
                    next.x,
                    next.y,
                    1.1,
                    Color::new(1.0, 1.0, 1.0, alpha),
                );
                prev = next;
            }
        } else {
            if glow_passes {
                draw_line(
                    b.from.x,
                    b.from.y,
                    b.to.x,
                    b.to.y,
                    9.0 * alpha,
                    Color::new(br, bg, bb, 0.30 * alpha),
                );
            }
            draw_line(
                b.from.x,
                b.from.y,
                b.to.x,
                b.to.y,
                3.4 * alpha,
                Color::new(br, bg, bb, 0.96 * alpha),
            );
        }
    }

    // 4. Carried emblem/concept proxy
    if crawler.carrying_emblem_timer > 0.0 {
        if let Some(title) = &crawler.carried_emblem_title {
            let h = crawler.head_pos();
            let tail = h - crawler.vel.normalize_or_zero() * 58.0 + Vec2::new(0.0, -34.0);
            draw_line(h.x, h.y, tail.x, tail.y, 1.1, Color::new(ar, ag, ab, 0.55));
            let bw = (title.chars().count() as f32 * 7.5 + 18.0).clamp(48.0, 150.0);
            draw_rectangle(
                tail.x - bw * 0.5,
                tail.y - 12.0,
                bw,
                22.0,
                Color::new(0.02, 0.02, 0.04, 0.86),
            );
            draw_rectangle_lines(
                tail.x - bw * 0.5,
                tail.y - 12.0,
                bw,
                22.0,
                1.2,
                Color::new(ar, ag, ab, 0.9),
            );
            draw_text(
                title,
                tail.x - bw * 0.5 + 8.0,
                tail.y + 4.0,
                13.0,
                Color::new(0.95, 0.96, 1.0, 0.95),
            );
        }
    }

    if let Some(form) = noema_core::microfauna::Form::identify(&crawler.genome) {
        if view.is_some_and(|v| !crate::visual::body_visible(crawler, form, v)) {
            return;
        }
        let detail = view.map_or(crate::visual::Detail::FULL, |v| {
            crate::visual::Detail::for_form(crawler, settings.quality, v, is_focal)
        });
        crate::microfauna_view::draw(crawler, form, detail);
        if is_focal {
            draw_nerve_currents(crawler);
            let head = crawler.head_pos();
            draw_circle_lines(head.x, head.y, 28.0, 1.0, Color::new(ar, ag, ab, 0.38));
        }
        return;
    }

    // 5. Structural links (struts, tendons, filaments)
    for link in &crawler.rig.links {
        if link.a >= crawler.rig.nodes.len() || link.b >= crawler.rig.nodes.len() {
            continue;
        }
        let na = to_mq(crawler.rig.nodes[link.a].pos);
        let nb = to_mq(crawler.rig.nodes[link.b].pos);
        if let (Some(a), Some(b)) = (
            crawler.genome.morph.segments.get(link.a),
            crawler.genome.morph.segments.get(link.b),
        ) {
            let tissue = Suture::between(a, b);
            let span = crawler.rig.nodes[link.a]
                .width
                .min(crawler.rig.nodes[link.b].width);
            let color = Color::new((pr + sr) * 0.5, (pg + sg) * 0.5, (pb + sb) * 0.5, 0.22);
            draw_tissue(na, nb, span, tissue, color);
        }
        match link.kind {
            LinkKind::Strut => {
                if glow_passes {
                    draw_line(na.x, na.y, nb.x, nb.y, 4.5, Color::new(pr, pg, pb, 0.22));
                }
                draw_line(na.x, na.y, nb.x, nb.y, 1.8, Color::new(pr, pg, pb, 0.85));
            }
            LinkKind::Tendon => {
                draw_line(na.x, na.y, nb.x, nb.y, 1.1, Color::new(sr, sg, sb, 0.68));
            }
            LinkKind::Filament => {
                draw_line(na.x, na.y, nb.x, nb.y, 1.4, Color::new(gr, gg, gb, 0.78));
            }
        }
    }

    if is_focal {
        draw_nerve_currents(crawler);
    }

    // 6. Verlet tendrils
    let mut chain_genes = crawler
        .genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == noema_core::morph::AppendageClass::Chain)
        .flat_map(|g| std::iter::repeat_n(g, g.physical_count()));
    for tent in &crawler.rig.tendrils {
        let gene = chain_genes.next();
        if let (Some(gene), [.., prev, tip]) = (gene, tent.nodes.as_slice()) {
            draw_terminal(
                gene,
                to_mq(tip.pos),
                to_mq(tip.pos - prev.pos),
                (tip.pos.distance(prev.pos) / 13.0).clamp(0.55, 1.42),
                crawler.phase,
                Color::new(ar, ag, ab, 0.91),
            );
        }
        for i in 0..tent.nodes.len().saturating_sub(1) {
            let a = to_mq(tent.nodes[i].pos);
            let b = to_mq(tent.nodes[i + 1].pos);
            let ex = tent.nodes[i].excite.max(tent.nodes[i + 1].excite);
            let col = if ex > 0.1 {
                Color::new(1.0, 1.0, 1.0, 0.92)
            } else {
                Color::new(sr, sg, sb, 0.72)
            };
            draw_line(a.x, a.y, b.x, b.y, 1.4 + ex, col);
            if let Some(gene) = gene.filter(|g| g.kind == 6 || g.branch > 0) {
                if i > 0 && i % 2 == 0 {
                    let direction = (b - a).normalize_or_zero();
                    let normal = Vec2::new(-direction.y, direction.x);
                    for side in [-1., 1.] {
                        let tip =
                            b + direction * 7. + normal * side * (9. + gene.branch as f32 * 3.);
                        draw_line(b.x, b.y, tip.x, tip.y, 0.9, col);
                        draw_circle_lines(tip.x, tip.y, 2., 0.8, col);
                    }
                }
            }

            draw_circle_lines(
                b.x,
                b.y,
                tent.nodes[i + 1].box_size * 0.48,
                1.0,
                Color::new(pr, pg, pb, 0.78),
            );
        }
    }

    // 7. Articulated IK limbs + tethered word links
    let mut limb_genes = crawler
        .genome
        .morph
        .appendages
        .iter()
        .filter(|g| g.class() == noema_core::morph::AppendageClass::Limb)
        .flat_map(|g| std::iter::repeat_n(g, g.physical_count()));
    for limb in &crawler.rig.limbs {
        let gene = limb_genes.next();
        let hip = to_mq(limb.hip_pos);
        let knee = to_mq(limb.knee_pos);
        let ankle = to_mq(limb.ankle_pos);
        let foot = to_mq(limb.foot_pos);
        let max_ex = limb
            .excite_knee
            .max(limb.excite_ankle)
            .max(limb.excite_foot);

        if glow_passes {
            draw_line(
                hip.x,
                hip.y,
                knee.x,
                knee.y,
                4.2,
                Color::new(pr, pg, pb, 0.18),
            );
            draw_line(
                knee.x,
                knee.y,
                ankle.x,
                ankle.y,
                3.6,
                Color::new(sr, sg, sb, 0.16),
            );
        }
        let seg_col = Color::new(
            (pr + max_ex * 0.4).min(1.0),
            (pg + max_ex * 0.4).min(1.0),
            (pb + max_ex * 0.4).min(1.0),
            0.90,
        );
        draw_line(hip.x, hip.y, knee.x, knee.y, 1.8, seg_col);
        draw_line(knee.x, knee.y, ankle.x, ankle.y, 1.5, seg_col);
        draw_line(
            ankle.x,
            ankle.y,
            foot.x,
            foot.y,
            1.2,
            Color::new(ar, ag, ab, 0.92),
        );

        draw_joint_glyph(
            knee,
            4.5 + limb.excite_knee * 2.5,
            limb.joint_shape,
            Color::new(pr, pg, pb, 0.95),
        );
        draw_joint_glyph(
            ankle,
            3.5 + limb.excite_ankle * 2.0,
            (limb.joint_shape + 1) % 4,
            Color::new(sr, sg, sb, 0.92),
        );
        draw_circle(
            foot.x,
            foot.y,
            2.4 + limb.excite_foot * 2.0,
            Color::new(ar, ag, ab, 0.98),
        );

        if let Some(gene) = gene {
            draw_terminal(
                gene,
                foot,
                foot - ankle,
                ((foot - hip).length() / 105.0).clamp(0.60, 1.45),
                crawler.phase,
                Color::new(ar, ag, ab, 0.91),
            );
        }

        if let Some(wid) = limb.tethered_word_id {
            if let Some(word) = web.words.get(wid) {
                draw_line(
                    foot.x,
                    foot.y,
                    word.pos.x,
                    word.pos.y,
                    1.2,
                    Color::new(ar, ag, ab, 0.8),
                );
            }
        }
    }

    // 8. Body nodes & internal geometric chambers
    let material_fill_alpha = match crawler.genome.material {
        MaterialAppearance::LuminousWireframe => 0.14,
        MaterialAppearance::TranslucentGlass => 0.28,
        MaterialAppearance::ChitinFiligree => 0.22,
        MaterialAppearance::BioluminescentInk => 0.34,
        MaterialAppearance::PrismaticMesh => 0.20,
    };

    for (idx, node) in crawler.rig.nodes.iter().enumerate() {
        let pos = to_mq(node.pos);
        let pulse = 1.0 + (crawler.phase * 1.4 - idx as f32 * 0.4).sin() * 0.045;
        let w = node.width * pulse;
        let l = node.length * pulse;
        let ex = node.excite;

        let fill = Color::new(
            pr * 0.35 + ex * 0.35,
            pg * 0.35 + ex * 0.35,
            pb * 0.35 + ex * 0.35,
            material_fill_alpha + ex * 0.25,
        );
        let stroke = Color::new(
            (pr + ex * 0.4).min(1.0),
            (pg + ex * 0.4).min(1.0),
            (pb + ex * 0.4).min(1.0),
            0.96,
        );
        let inner_stroke = Color::new(sr, sg, sb, 0.88);

        if glow_passes {
            draw_circle_lines(
                pos.x,
                pos.y,
                (w.max(l) * 0.62).max(10.0),
                2.8,
                Color::new(gr, gg, gb, 0.16 * crawler.genome.anatomy.bioluminescence),
            );
        }

        if let Some(gene) = crawler.genome.morph.segments.get(idx) {
            let rgb = noema_core::morph::segment_color(
                &crawler.genome.morph,
                &crawler.genome.palette,
                idx,
            );
            draw_morph_segment(
                pos,
                l,
                w,
                node.angle,
                gene,
                Color::new(rgb[0], rgb[1], rgb[2], stroke.a),
                inner_stroke,
                crawler.phase + idx as f32 * 0.71,
            );
        } else {
            draw_chamber_node(
                pos,
                l,
                w,
                node.angle,
                node.style,
                crawler.genome.topology,
                fill,
                stroke,
                inner_stroke,
            );
        }

        // Dorsal ornament on primary nodes
        if idx < 3 && (idx == 0 || crawler.genome.topology != BodyTopology::RadialMedusa) {
            draw_dorsal_ornament(
                pos,
                node.angle,
                w,
                l,
                crawler.phase,
                crawler.genome.dorsal_structure,
                Color::new(sr, sg, sb, 0.78),
                Color::new(ar, ag, ab, 0.88),
            );
        }

        // Head morphology on node 0
        if idx == 0 {
            draw_head_morphology(
                pos,
                node.angle,
                w,
                l,
                crawler.phase,
                crawler.genome.head_morphology,
                Color::new(pr, pg, pb, 0.96),
                Color::new(ar, ag, ab, 0.98),
            );
        }
    }

    // A fin is a short rounded sail, while a wing has a long feathered edge.
    // Both flex from the same genes used by the force estimator.
    for gene in &crawler.genome.morph.appendages {
        if gene.class() != noema_core::morph::AppendageClass::Flap {
            continue;
        }
        let expression = Expression::from_gene(gene);
        let wing = expression.form == EndForm::Wing;
        if let Some(node) = crawler.rig.nodes.get(gene.segment as usize) {
            let sides: &[f32] = match gene.side {
                0 => &[-1.],
                1 => &[1.],
                2 => &[-1., 1.],
                _ => &[0.],
            };
            for &side in sides {
                let phase = if wing {
                    noema_core::resonance::wing_phase(gene, crawler.phase)
                } else {
                    crawler.phase * expression.rate + expression.phase
                };
                let heading = node.angle
                    + if side == 0.0 {
                        std::f32::consts::PI
                    } else {
                        side * (1.18 + phase.sin() * 0.33)
                    };
                let axis = Vec2::from_angle(heading);
                let normal = Vec2::new(-axis.y, axis.x) * if side < 0.0 { -1.0 } else { 1.0 };
                let root = to_mq(node.pos) + axis * node.width * 0.28;
                let projection = if wing { 0.78 + 0.20 * phase.sin() } else { 1.0 };
                let span = gene.length_px() * (node.width / 42.0).clamp(0.52, 1.45) * projection;
                let ribs = if wing {
                    6 + usize::from(gene.branch)
                } else {
                    4 + usize::from(gene.branch)
                };
                let mut old = root;
                for i in 0..=ribs {
                    let u = i as f32 / ribs as f32;
                    let (reach, camber) = if wing {
                        (
                            u * (1.0 - 0.15 * u),
                            (u * std::f32::consts::PI).sin() * 0.34 + u * phase.cos() * 0.24,
                        )
                    } else {
                        (
                            0.54 * (u * std::f32::consts::PI * 0.94).sin(),
                            (u - 0.12) * 0.66,
                        )
                    };
                    let flex = (phase - u * 3.7).sin() * expression.curl * u * 0.15;
                    let edge = root + axis * span * reach + normal * span * (camber + flex);
                    if i > 0 {
                        draw_triangle(root, old, edge, Color::new(ar * 0.72, ag * 0.82, ab, 0.31));
                        draw_line(
                            old.x,
                            old.y,
                            edge.x,
                            edge.y,
                            if wing { 1.7 } else { 1.25 },
                            Color::new(ar, ag, ab, 0.81),
                        );
                    }
                    if i % 2 == 1 {
                        draw_line(
                            root.x,
                            root.y,
                            edge.x,
                            edge.y,
                            0.9,
                            Color::new(sr, sg, sb, 0.52),
                        );
                        if wing {
                            let quill = edge + axis * (8.0 + expression.profile * 8.0) * u;
                            draw_line(
                                edge.x,
                                edge.y,
                                quill.x,
                                quill.y,
                                1.25,
                                Color::new(ar, ag, ab, 0.67),
                            );
                        }
                    }
                    old = edge;
                }
            }
        }
    }

    // 9. Focal companion subtle reticle
    if is_focal {
        let head = crawler.head_pos();
        let r = (crawler.rig.nodes.first().map(|n| n.width).unwrap_or(30.0) * 1.15).max(34.0);
        draw_circle_lines(head.x, head.y, r, 1.0, Color::new(ar, ag, ab, 0.38));
    }
}

fn draw_tissue(a: Vec2, b: Vec2, span: f32, tissue: Suture, pigment: Color) {
    let distance = a.distance(b);
    if !distance.is_finite() || !span.is_finite() || distance < 8.0 {
        return;
    }
    let direction = (b - a).normalize_or_zero();
    let across = Vec2::new(-direction.y, direction.x);
    let width = (span * tissue.span()).clamp(1.0, distance * 0.37);
    let x = a.lerp(b, 0.17);
    let y = a.lerp(b, 0.83);
    let ridge = x.lerp(y, 0.46);
    let rim = Color::new(pigment.r, pigment.g, pigment.b, 0.57);
    for side in [-1.0, 1.0] {
        let bend = across * width * side;
        let start = x + bend * 0.67;
        let end = y + bend * 0.84;
        let middle = ridge
            + bend
                * match tissue {
                    Suture::Cable => 0.42,
                    Suture::Mantle => 0.46,
                    Suture::Gimbal => 1.10,
                    Suture::Lattice => 0.85,
                };
        draw_triangle(start, middle, ridge, pigment);
        draw_triangle(start, ridge, x, pigment);
        draw_triangle(middle, end, y, pigment);
        draw_triangle(middle, y, ridge, pigment);
        draw_line(start.x, start.y, middle.x, middle.y, 1.2, rim);
        draw_line(middle.x, middle.y, end.x, end.y, 1.2, rim);
        if tissue == Suture::Lattice {
            let brace = ridge - bend * 0.66;
            draw_line(start.x, start.y, brace.x, brace.y, 0.9, rim);
            draw_line(brace.x, brace.y, end.x, end.y, 0.9, rim);
        } else if tissue == Suture::Gimbal {
            draw_circle_lines(middle.x, middle.y, (width * 0.23).max(2.0), 1.0, rim);
        }
    }
}

fn draw_terminal(
    gene: &noema_core::morph::AppendageGene,
    root: Vec2,
    tangent: Vec2,
    scale: f32,
    phase: f32,
    color: Color,
) {
    let expression = Expression::from_gene(gene);
    let scaffold = expression.terminal(
        noema_core::Vec2::new(root.x, root.y),
        noema_core::Vec2::new(tangent.x, tangent.y),
        scale,
        phase,
    );
    for edge in scaffold.edges() {
        draw_line(edge.a.x, edge.a.y, edge.b.x, edge.b.y, edge.width, color);
        if edge.terminal
            && matches!(
                expression.form,
                EndForm::Whisker | EndForm::Crown | EndForm::Suckers | EndForm::Pad
            )
        {
            let radius = edge.width
                * if expression.form == EndForm::Pad {
                    1.20
                } else {
                    0.85
                };
            draw_circle(
                edge.b.x,
                edge.b.y,
                radius.max(1.2),
                Color::new(color.r, color.g, color.b, 0.69),
            );
        }
    }
}

/// Draw the quantized genome directly: silhouette, nested membranes, partitions and sensors.
#[allow(clippy::too_many_arguments)]
fn draw_morph_segment(
    center: Vec2,
    length: f32,
    width: f32,
    angle: f32,
    gene: &noema_core::morph::SegmentGene,
    stroke: Color,
    inner: Color,
    phase: f32,
) {
    let axis = Vec2::from_angle(angle);
    let normal = Vec2::new(-axis.y, axis.x);
    let breath = 1.0 + (0.025 + f32::from(gene.membrane.min(3)) * 0.018) * phase.sin();
    let point = |x: f32, y: f32| {
        // Rigid compartments, domes, pleats and keels keep distinct profiles.
        let (x, y) = section_profile(gene, x, y, phase);
        center + axis * (x * length * 0.5) + normal * (y * width * 0.5 * breath)
    };
    let outline: &[(f32, f32)] = match gene.outer {
        0 => &[(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)],
        1 => &[(-1., 0.), (0., -1.), (1., 0.), (0., 1.)],
        2 => &[
            (-1., 0.),
            (-0.5, -1.),
            (0.5, -1.),
            (1., 0.),
            (0.5, 1.),
            (-0.5, 1.),
        ],
        4 => &[
            (-1., -0.45),
            (-0.9, -0.75),
            (-0.65, -0.95),
            (-0.4, -1.),
            (0.4, -1.),
            (0.65, -0.95),
            (0.9, -0.75),
            (1., -0.45),
            (1., 0.45),
            (0.9, 0.75),
            (0.65, 0.95),
            (0.4, 1.),
            (-0.4, 1.),
            (-0.65, 0.95),
            (-0.9, 0.75),
            (-1., 0.45),
        ],
        3 => &[
            (-1., -0.45),
            (-0.55, -1.),
            (0.55, -1.),
            (1., -0.45),
            (1., 0.45),
            (0.55, 1.),
            (-0.55, 1.),
            (-1., 0.45),
        ],
        5 => &[
            (-1., -1.),
            (0., -0.55),
            (1., -1.),
            (0.5, 0.),
            (1., 1.),
            (0., 0.55),
            (-1., 1.),
            (-0.5, 0.),
        ],
        6 => &[(-1., 0.), (0.4, -1.), (1., 0.), (0.4, 1.)],
        7 => &[(-1., -1.), (1., -0.55), (1., 0.55), (-1., 1.)],
        _ => &[(-1., -1.), (1., 0.), (-1., 1.)],
    };
    for layer in 0..gene.layers {
        let scale = 1.0 - layer as f32 * 0.18;
        for i in 0..outline.len() {
            let (x, y) = outline[i];
            let (nx, ny) = outline[(i + 1) % outline.len()];
            let a = point(x * scale, y * scale);
            let b = point(nx * scale, ny * scale);
            if layer == 0 {
                draw_triangle(
                    center,
                    a,
                    b,
                    Color::new(stroke.r, stroke.g, stroke.b, gene.alpha() * 0.34),
                );
                let shoulder = (phase + i as f32 * 0.44).cos().max(0.0);
                let shimmer = 0.12 + 0.17 * shoulder;
                if gene.membrane == 1 || gene.membrane == 3 {
                    let aa = center.lerp(a, 0.81);
                    let bb = center.lerp(b, 0.81);
                    let seam = Color::new(inner.r, inner.g, inner.b, 0.24 + shoulder * 0.16);
                    draw_triangle(a, b, bb, seam);
                    draw_triangle(a, bb, aa, seam);
                }
                draw_triangle(
                    center + normal * (width * 0.07),
                    center.lerp(a, 0.77),
                    center.lerp(b, 0.77),
                    Color::new(
                        stroke.r * 0.65 + inner.r * 0.35,
                        stroke.g * 0.65 + inner.g * 0.35,
                        stroke.b * 0.65 + inner.b * 0.35,
                        shimmer,
                    ),
                );
            }
            draw_line(
                a.x,
                a.y,
                b.x,
                b.y,
                if layer == 0 { 1.6 } else { 0.8 },
                if layer == 0 {
                    stroke
                } else {
                    Color::new(inner.r, inner.g, inner.b, 0.36)
                },
            );
        }
    }
    for i in 0..gene.partition {
        let x = -0.75 + 1.5 * (i + 1) as f32 / (gene.partition + 1) as f32;
        let a = point(x, -0.65);
        let b = point(x, 0.65);
        draw_line(a.x, a.y, b.x, b.y, 0.8, inner);
    }
    if gene.inner > 0 {
        draw_poly_lines(
            center.x,
            center.y,
            3 + gene.inner,
            width.min(length) * 0.22,
            angle.to_degrees(),
            1.,
            inner,
        );
    }
    for i in 0..gene.organelle {
        let t = i as f32 * 2.39996;
        let p = point(t.cos() * 0.5, t.sin() * 0.5);
        draw_circle_lines(p.x, p.y, 2. + gene.density as f32, 0.8, inner);
    }
    for i in 0..gene.ornament {
        let x = -0.8 + (i as f32 + 0.5) * 1.6 / gene.ornament as f32;
        for side in [-1., 1.] {
            let a = point(x, side);
            let b = point(x + 0.08, side * 1.28);
            draw_line(a.x, a.y, b.x, b.y, 1., inner);
        }
    }
    for i in 0..gene.sensory {
        let t = (i as f32 + 0.5) / gene.sensory as f32 * std::f32::consts::TAU;
        let p = point(t.cos() * 0.9, t.sin() * 0.9);
        draw_circle(p.x, p.y, 2., stroke);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_chamber_node(
    center: Vec2,
    length: f32,
    width: f32,
    angle: f32,
    style: ChamberGeometry,
    topology: BodyTopology,
    fill: Color,
    stroke: Color,
    inner: Color,
) {
    let use_hex = matches!(
        style,
        ChamberGeometry::HexFrame | ChamberGeometry::PrismLattice
    ) || matches!(topology, BodyTopology::FractalLattice);

    if matches!(
        style,
        ChamberGeometry::ConcentricRing
            | ChamberGeometry::VesicleCluster
            | ChamberGeometry::AstrolabeArc
    ) || matches!(
        topology,
        BodyTopology::RadialMedusa | BodyTopology::PolyCoreColony
    ) {
        let r = (width.max(length) * 0.5).max(8.0);
        if fill.a > 0.01 {
            draw_circle(center.x, center.y, r, fill);
        }
        draw_circle_lines(center.x, center.y, r, 1.6, stroke);
        draw_circle_lines(center.x, center.y, r * 0.58, 1.1, inner);
        if style == ChamberGeometry::VesicleCluster {
            for k in 0..3 {
                let a = angle + k as f32 * (std::f32::consts::TAU / 3.0);
                let p = center + Vec2::from_angle(a) * (r * 0.42);
                draw_circle_lines(p.x, p.y, r * 0.24, 1.0, inner);
            }
        }
        return;
    }

    if use_hex {
        let r = (width.max(length) * 0.54).max(9.0);
        draw_poly_lines(center.x, center.y, 6, r, angle.to_degrees(), 1.6, stroke);
        draw_poly_lines(
            center.x,
            center.y,
            6,
            r * 0.56,
            (angle + 0.5).to_degrees(),
            1.1,
            inner,
        );
        return;
    }

    draw_rotated_rect(center, length, width, angle, fill, stroke, 1.6);

    match style {
        ChamberGeometry::HollowRect | ChamberGeometry::RibbedCompartment => {
            draw_rotated_rect(
                center,
                length * 0.58,
                width * 0.58,
                angle,
                Color::new(0.0, 0.0, 0.0, 0.0),
                inner,
                1.1,
            );
        }
        ChamberGeometry::DualCell => {
            let fwd = Vec2::from_angle(angle) * (length * 0.18);
            draw_rotated_rect(
                center + fwd,
                length * 0.34,
                width * 0.54,
                angle,
                fill,
                inner,
                1.0,
            );
            draw_rotated_rect(
                center - fwd,
                length * 0.34,
                width * 0.54,
                angle,
                fill,
                inner,
                1.0,
            );
        }
        ChamberGeometry::CrossCore => {
            let fwd = Vec2::from_angle(angle) * (length * 0.45);
            let right = Vec2::from_angle(angle).perp() * (width * 0.45);
            draw_line(
                center.x - fwd.x,
                center.y - fwd.y,
                center.x + fwd.x,
                center.y + fwd.y,
                1.2,
                inner,
            );
            draw_line(
                center.x - right.x,
                center.y - right.y,
                center.x + right.x,
                center.y + right.y,
                1.2,
                inner,
            );
        }
        ChamberGeometry::NestedDiamond => {
            draw_rotated_rect(
                center,
                length * 0.52,
                width * 0.52,
                angle + std::f32::consts::FRAC_PI_4,
                fill,
                inner,
                1.2,
            );
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_dorsal_ornament(
    pos: Vec2,
    angle: f32,
    width: f32,
    length: f32,
    phase: f32,
    dorsal: DorsalStructure,
    sec: Color,
    acc: Color,
) {
    let fwd = Vec2::from_angle(angle);
    let right = fwd.perp();
    match dorsal {
        DorsalStructure::None => {}
        DorsalStructure::WireframeWings => {
            let flap = (phase * 2.4).sin() * 0.25;
            for side in [-1.0_f32, 1.0_f32] {
                let tip =
                    pos + right * (side * (width * 1.45)) - fwd * (length * 0.55 + flap * 16.0);
                let base_a = pos + fwd * (length * 0.25);
                let base_b = pos - fwd * (length * 0.35);
                draw_line(base_a.x, base_a.y, tip.x, tip.y, 1.3, sec);
                draw_line(base_b.x, base_b.y, tip.x, tip.y, 1.1, acc);
            }
        }
        DorsalStructure::LateralFins => {
            for side in [-1.0_f32, 1.0_f32] {
                let a = pos + right * (side * width * 0.5);
                let b = pos + right * (side * width * 1.05) - fwd * (length * 0.45);
                draw_line(a.x, a.y, b.x, b.y, 1.5, sec);
            }
        }
        DorsalStructure::OrbitingSatellites => {
            for k in 0..2 {
                let a = phase * 1.6 + k as f32 * std::f32::consts::PI;
                let p = pos + Vec2::from_angle(a) * (width * 0.88 + 10.0);
                draw_circle_lines(p.x, p.y, 4.0, 1.2, acc);
            }
        }
        DorsalStructure::DorsalSpikes => {
            for side in [-1.0_f32, 1.0_f32] {
                let tip = pos + right * (side * (width * 0.82)) + fwd * 4.0;
                draw_line(pos.x, pos.y, tip.x, tip.y, 1.4, acc);
            }
        }
        DorsalStructure::ResonantHalo => {
            draw_circle_lines(
                pos.x,
                pos.y,
                width * 0.92 + (phase * 2.0).sin() * 3.0,
                1.0,
                sec,
            );
        }
        DorsalStructure::CiliaFringe => {
            for side in [-1.0_f32, 1.0_f32] {
                for c in -1..=1 {
                    let base =
                        pos + fwd * (c as f32 * length * 0.28) + right * (side * width * 0.5);
                    let tip = base + right * (side * (9.0 + (phase * 3.0 + c as f32).sin() * 3.0));
                    draw_line(base.x, base.y, tip.x, tip.y, 1.0, sec);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_head_morphology(
    pos: Vec2,
    angle: f32,
    width: f32,
    length: f32,
    phase: f32,
    head: HeadMorphology,
    pri: Color,
    acc: Color,
) {
    let fwd = Vec2::from_angle(angle);
    let right = fwd.perp();
    match head {
        HeadMorphology::TwinOcular => {
            for side in [-1.0_f32, 1.0_f32] {
                let eye = pos + fwd * (length * 0.28) + right * (side * width * 0.26);
                draw_circle_lines(eye.x, eye.y, 4.5, 1.4, acc);
                draw_circle(eye.x, eye.y, 1.8, Color::new(1.0, 1.0, 1.0, 0.95));
            }
        }
        HeadMorphology::CyclopsLens => {
            let eye = pos + fwd * (length * 0.24);
            draw_circle_lines(eye.x, eye.y, 7.2, 1.6, acc);
            draw_circle(eye.x, eye.y, 2.8, Color::new(1.0, 1.0, 1.0, 0.98));
        }
        HeadMorphology::ArachnidCluster => {
            for i in -2_i32..=2 {
                let eye =
                    pos + fwd * (length * 0.34 - (i.abs() as f32) * 2.5) + right * (i as f32 * 4.5);
                draw_circle(eye.x, eye.y, 1.9, acc);
            }
        }
        HeadMorphology::MandiblePincers => {
            let snap = (phase * 3.2).sin().abs() * 0.22;
            for side in [-1.0_f32, 1.0_f32] {
                let base = pos + fwd * (length * 0.45) + right * (side * width * 0.25);
                let mid = base + fwd * 12.0 + right * (side * (6.0 - snap * 8.0));
                let tip = mid + fwd * 10.0 - right * (side * (4.0 + snap * 6.0));
                draw_line(base.x, base.y, mid.x, mid.y, 2.2, pri);
                draw_line(mid.x, mid.y, tip.x, tip.y, 1.8, acc);
            }
        }
        HeadMorphology::CrescentCrest | HeadMorphology::TriProngCrown => {
            for p_i in -1..=1 {
                let prong =
                    pos + fwd * (length * 0.52 + 12.0) + right * (p_i as f32 * width * 0.34);
                draw_line(pos.x, pos.y, prong.x, prong.y, 1.8, acc);
                draw_circle(prong.x, prong.y, 2.5, Color::new(1.0, 1.0, 1.0, 0.95));
            }
        }
        HeadMorphology::AntennaArray | HeadMorphology::AcousticDish => {
            for side in [-1.0_f32, 1.0_f32] {
                let tip = pos + fwd * (length * 0.65) + right * (side * width * 0.55);
                draw_line(pos.x, pos.y, tip.x, tip.y, 1.4, pri);
                draw_circle_lines(tip.x, tip.y, 3.2, 1.1, acc);
            }
        }
        HeadMorphology::SensorHalo => {
            let center = pos + fwd * (length * 0.3);
            draw_circle_lines(center.x, center.y, width * 0.46, 1.2, acc);
        }
    }
}

fn draw_joint_glyph(pos: Vec2, radius: f32, shape: u8, col: Color) {
    match shape % 4 {
        0 => draw_circle_lines(pos.x, pos.y, radius, 1.2, col),
        1 => draw_rectangle_lines(
            pos.x - radius,
            pos.y - radius,
            radius * 2.0,
            radius * 2.0,
            1.2,
            col,
        ),
        2 => draw_poly_lines(pos.x, pos.y, 4, radius * 1.1, 45.0, 1.2, col),
        _ => draw_circle(pos.x, pos.y, radius * 0.55, col),
    }
}

pub fn draw_rotated_rect(
    center: Vec2,
    length: f32,
    width: f32,
    angle: f32,
    fill: Color,
    stroke: Color,
    stroke_thickness: f32,
) {
    let c = angle.cos();
    let s = angle.sin();
    let forward = Vec2::new(c, s) * (length * 0.5);
    let right = Vec2::new(-s, c) * (width * 0.5);

    let p0 = center + forward + right;
    let p1 = center + forward - right;
    let p2 = center - forward - right;
    let p3 = center - forward + right;

    if fill.a > 0.01 {
        draw_triangle(p0, p1, p2, fill);
        draw_triangle(p0, p2, p3, fill);
    }
    draw_line(p0.x, p0.y, p1.x, p1.y, stroke_thickness, stroke);
    draw_line(p1.x, p1.y, p2.x, p2.y, stroke_thickness, stroke);
    draw_line(p2.x, p2.y, p3.x, p3.y, stroke_thickness, stroke);
    draw_line(p3.x, p3.y, p0.x, p0.y, stroke_thickness, stroke);
}

pub fn draw_inspection_overlay(crawler: &Crawler, sw: f32, sh: f32) {
    // The desktop anatomy sheet is fixed-width. On phones, keep a
    // lightweight field card on-screen instead of clipping the full sheet.
    #[cfg(target_os = "android")]
    if sw < 440. || sh < 580. {
        use macroquad::prelude::{measure_text, WHITE};

        let width = (sw - 24.).clamp(1., 412.);
        let x = (sw - width - 12.).max(0.);
        let y = if sh < 370. { 12. } else { 94. };
        let (r, g, b) = crawler.primary_rgb();
        let ink = Color::new(r, g, b, 0.95);
        draw_rectangle(x, y, width, 118., Color::new(0.035, 0.024, 0.081, 0.97));
        draw_rectangle_lines(x, y, width, 118., 1.4, ink);
        let lines = [
            crawler.display_name().to_string(),
            format!(
                "{}  /  generation {}",
                crawler.hex_seed(),
                crawler.genome.generation
            ),
            format!(
                "{} · {}",
                crawler.genome.topology.label(),
                crawler.genome.material.label()
            ),
            format!(
                "{} · {:.0} Hz",
                crawler.intent.label(),
                crawler.genome.sonic.root_freq
            ),
        ];
        for (i, line) in lines.iter().enumerate() {
            let mut end = line.len();
            let size = if i == 0 { 20 } else { 15 };
            while measure_text(&line[..end], None, size, 1.).width > width - 24. && end > 0 {
                end = line[..end]
                    .char_indices()
                    .next_back()
                    .map_or(0, |(index, _)| index);
            }
            draw_text(
                &line[..end],
                x + 12.,
                y + 25. + i as f32 * 23.,
                size as f32,
                if i == 0 { ink } else { WHITE },
            );
        }
        return;
    }
    let (pr, pg, pb) = crawler.primary_rgb();
    let panel_w = 370.0;
    let panel_h = (sh - 200.0).min(590.0);
    let x = sw - panel_w - 20.0;
    let y = 124.0;

    draw_rectangle(
        x,
        y,
        panel_w,
        panel_h,
        Color::new(0.025, 0.025, 0.045, 0.94),
    );
    draw_rectangle_lines(x, y, panel_w, panel_h, 1.3, Color::new(pr, pg, pb, 0.85));

    let mut cy = y + 26.0;
    draw_text(
        format!("ANATOMICAL SPECIMEN // {}", crawler.display_name()),
        x + 14.0,
        cy,
        16.0,
        Color::new(pr, pg, pb, 1.0),
    );
    cy += 22.0;

    let origin_str = match crawler.genome.origin {
        GenomeOrigin::FoundingCatalog { catalog_id } => {
            format!("Origin: Founding Catalog #{catalog_id:04}")
        }
        GenomeOrigin::Procedural => "Origin: Infinite Procedural".to_string(),
        GenomeOrigin::Mutated { parent_seed, rate } => {
            format!("Mutated from 0x{parent_seed:016X} ({:.0}%)", rate * 100.0)
        }
        GenomeOrigin::Crossbred { parent_a, parent_b } => {
            format!("Hybrid 0x{parent_a:08X} x 0x{parent_b:08X}")
        }
    };

    let mut chimera = [0_u8; 12];
    for gene in &crawler.genome.morph.appendages {
        chimera[usize::from(gene.kind % 12)] += gene.physical_count() as u8;
    }
    let anatomy_line = chimera
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .take(3)
        .map(|(id, count)| format!("{}×{}", noema_core::morph::APPENDAGE_NAMES[id], count))
        .collect::<Vec<_>>()
        .join(" / ");
    let lines = [
        format!(
            "Seed: {} (v{})",
            crawler.hex_seed(),
            crawler.genome.generator_version
        ),
        format!(
            "Individual: {} | reply partners: {}",
            crawler.individual_id.short(),
            crawler
                .reply_evidence
                .active_partners(crawler.profile.age_seconds)
        ),
        origin_str,
        format!("Topology: {}", crawler.genome.topology.label()),
        format!(
            "Generation: {} | Pattern: {} | Appendages: {}",
            crawler.genome.generation,
            crawler.genome.morph.pattern + 1,
            crawler.genome.morph.physical_appendages()
        ),
        format!(
            "Drive: {} | inertia {:.2}",
            crawler.genome.locomotion.label(),
            crawler.propulsion.inertia()
        ),
        format!("Material: {}", crawler.genome.material.label()),
        format!("Anatomy: {anatomy_line}"),
        format!("Current intent: {}", crawler.intent.label()),
        format!(
            "Nodes: {} | Limbs: {} | Tendrils: {}",
            crawler.rig.nodes.len(),
            crawler.rig.limbs.len(),
            crawler.rig.tendrils.len()
        ),
        format!(
            "Sonic: {} | {:.1} Hz | Scale #{}",
            crawler.genome.sonic.timbre.label(),
            crawler.genome.sonic.root_freq,
            crawler.genome.sonic.scale_id + 1
        ),
        format!(
            "Personality: {} | Harvested: {} words",
            crawler.profile.personality.dominant_trait_label(),
            crawler.profile.words_harvested
        ),
    ];

    for line in &lines {
        let preview: String = line.chars().take(46).collect();
        draw_text(
            &preview,
            x + 14.0,
            cy,
            13.5,
            Color::new(0.88, 0.90, 0.96, 0.94),
        );
        cy += 19.0;
    }

    if cy + 29.0 < y + panel_h {
        let label = if crawler.intent == noema_core::behavior::Intent::Guided {
            "TINY BRAIN / MANUAL"
        } else {
            "TINY BRAIN / CHOICE"
        };
        draw_text(
            label,
            x + 14.0,
            cy + 5.0,
            11.5,
            Color::new(0.73, 0.80, 0.96, 1.0),
        );
        let weights = crawler.thought_links();
        let out = Vec2::new(x + 288., cy + 5.);
        for (i, (value, weight)) in crawler.thought.iter().zip(weights).enumerate() {
            let from = Vec2::new(x + 150. + (i / 2) as f32 * 25., cy + (i % 2) as f32 * 12.);
            let signal = (value * weight).abs().clamp(0., 1.);
            let mut hue = if weight >= 0. {
                Color::new(0.42, 0.94, 1., 1.)
            } else {
                Color::new(0.91, 0.56, 1., 1.)
            };
            hue.a = 0.10 + signal * 0.85;
            draw_line(from.x, from.y, out.x, out.y, 0.65 + signal, hue);
            hue.a = 0.40 + value.abs() * 0.60;
            draw_circle(from.x, from.y, 2.7 + 2.4 * value.abs(), hue);
        }
        draw_circle_lines(out.x, out.y, 5.5, 1.0, Color::new(0.73, 0.94, 1.0, 0.86));
        cy += 21.;
    }
    if cy + 14.0 < y + panel_h && (crawler.last_call.is_some() || crawler.last_heard.is_some()) {
        let sent = crawler.last_call.map_or("...", |(cue, _)| cue.label());
        let heard = crawler.last_heard.map_or("...", |(cue, _)| cue.label());
        draw_text(
            format!("TONES / sent: {sent} / heard: {heard}"),
            x + 14.0,
            cy + 2.0,
            12.0,
            Color::new(0.62, 0.92, 0.93, 1.0),
        );
        cy += 15.0;
    }
    if cy + 14.0 < y + panel_h {
        draw_text(
            format!(
                "NERVE / head {:.0}% / gait {:.3} / pulse {:.3}",
                crawler.nerve.level(0) * 100.,
                crawler.rig.gait_gain(),
                crawler.motor_pulse.gain()
            ),
            x + 14.,
            cy + 2.,
            12.,
            Color::new(0.52, 0.95, 0.83, 1.),
        );
        cy += 15.;
    }
    let echo = crawler.remembered_voice();
    if cy + 14.0 < y + panel_h && echo.meetings > 0 {
        draw_text(
            format!(
                "ECHO / {} calls / bond {:.0}% / {:.0} ms",
                echo.meetings,
                echo.familiarity * 100.,
                echo.pulse_ms
            ),
            x + 14.0,
            cy + 2.0,
            12.0,
            Color::new(0.83, 0.73, 1.0, 1.0),
        );
        cy += 15.0;
    }
    if cy + 14. < y + panel_h && crawler.heard_cadence.is_some() {
        let heard = crawler.heard_cadence.map_or("—", |style| style.label());
        draw_text(
            format!(
                "RHYTHM / voice {} / heard {heard}",
                crawler.voice_cadence().label()
            ),
            x + 14.,
            cy + 2.,
            12.,
            Color::new(0.70, 0.90, 0.78, 1.),
        );
        cy += 15.;
    }
    if cy + 14. < y + panel_h {
        if let Some((ear, _)) = crawler.last_reception {
            let source = ear
                .chain
                .map_or_else(|| "head".to_string(), |i| format!("antenna {}", i + 1));
            draw_text(
                format!("RECEPTION / {source} / gain {:.2}", ear.gain),
                x + 14.,
                cy + 2.,
                12.,
                Color::new(0.70, 0.92, 1., 1.),
            );
            cy += 15.;
        }
    }
    if let Some([(invite, n_invite), (settle, n_settle)]) = crawler.heard_reliability() {
        if cy + 14. < y + panel_h && (n_invite > 0 || n_settle > 0) {
            draw_text(
                format!(
                    "EVIDENCE / invite {:.0}% ({})  settle {:.0}% ({})",
                    invite * 100.,
                    n_invite,
                    settle * 100.,
                    n_settle
                ),
                x + 14.,
                cy + 2.,
                12.,
                Color::new(0.87, 0.80, 1., 1.),
            );
            cy += 15.;
        }
    }
    cy += 6.0;
    draw_text(
        "MODULAR CAPABILITIES:",
        x + 14.0,
        cy,
        13.5,
        Color::new(pr, pg, pb, 0.95),
    );
    cy += 18.0;
    for cap in &crawler.genome.capabilities {
        draw_text(
            format!("- {} ({:.0}%)", cap.kind.label(), cap.affinity * 100.0),
            x + 18.0,
            cy,
            13.0,
            Color::new(0.82, 0.86, 0.94, 0.92),
        );
        cy += 17.0;
    }

    cy += 8.0;
    draw_text(
        "MEMORY JOURNAL:",
        x + 14.0,
        cy,
        13.5,
        Color::new(pr, pg, pb, 0.95),
    );
    cy += 18.0;
    for mem in crawler.profile.memories.iter().rev().take(8) {
        if cy > y + panel_h - 18.0 {
            break;
        }
        let preview: String = mem.detail.chars().take(46).collect();
        draw_text(
            format!("> {preview}"),
            x + 16.0,
            cy,
            12.5,
            Color::new(0.72, 0.76, 0.86, 0.88),
        );
        cy += 16.0;
    }
}

pub fn draw_gallery_overlay(
    collection: &SavedCollection,
    crawlers: &[Crawler],
    focal_idx: usize,
    _sw: f32,
    sh: f32,
) {
    let pw = 420.0;
    let ph = (sh - 200.0).min(560.0);
    let x = 20.0;
    let y = 124.0;
    let (pr, pg, pb) = crawlers[focal_idx].primary_rgb();

    draw_rectangle(x, y, pw, ph, Color::new(0.025, 0.025, 0.045, 0.94));
    draw_rectangle_lines(x, y, pw, ph, 1.3, Color::new(pr, pg, pb, 0.85));

    let mut cy = y + 26.0;
    draw_text(
        format!(
            "SANCTUARY & PERSONAL COLLECTION ({} saved)",
            collection.specimens.len()
        ),
        x + 14.0,
        cy,
        15.5,
        Color::new(pr, pg, pb, 1.0),
    );
    cy += 20.0;
    draw_text(
        "Active Sanctuary Organisms (click on canvas or +/- to add/remove):",
        x + 14.0,
        cy,
        12.5,
        Color::new(0.68, 0.72, 0.84, 0.88),
    );
    cy += 20.0;

    for (idx, c) in crawlers.iter().enumerate() {
        let marker = if idx == focal_idx { ">" } else { " " };
        let star = if c.profile.favorite { "*" } else { " " };
        draw_text(
            format!(
                "{marker} [{star}] {} | {} | {}",
                c.display_name(),
                c.genome.topology.label(),
                c.hex_seed()
            ),
            x + 14.0,
            cy,
            13.0,
            if idx == focal_idx {
                Color::new(1.0, 1.0, 1.0, 1.0)
            } else {
                Color::new(0.80, 0.84, 0.92, 0.88)
            },
        );
        cy += 18.0;
    }

    cy += 10.0;
    draw_text(
        "SAVED COLLECTION (Press 7/8/9 to summon top 3, or I to import .noema.json):",
        x + 14.0,
        cy,
        12.5,
        Color::new(pr, pg, pb, 0.95),
    );
    cy += 18.0;

    for (idx, bundle) in collection.specimens.iter().take(14).enumerate() {
        if cy > y + ph - 22.0 {
            break;
        }
        let name = bundle.profile.display_name(&bundle.genome);
        let fav = if bundle.profile.favorite { "*" } else { "-" };
        draw_text(
            format!(
                "{}. [{fav}] {} ({}) - {}",
                idx + 1,
                name,
                bundle.genome.topology.label(),
                bundle.seed_hex
            ),
            x + 16.0,
            cy,
            12.8,
            Color::new(0.84, 0.87, 0.94, 0.90),
        );
        cy += 17.0;
    }
}

pub fn draw_lineage_overlay(
    focal: &Crawler,
    collection: &SavedCollection,
    active: &[Crawler],
    sw: f32,
    sh: f32,
) {
    let w = (sw - 24.0).clamp(260.0, 660.0);
    let h = (sh - 140.0).clamp(190.0, 480.0);
    let x = (sw - w) * 0.5;
    let y = (sh - h) * 0.5;
    let violet = Color::new(0.76, 0.59, 0.98, 0.97);
    draw_rectangle(x, y, w, h, Color::new(0.045, 0.029, 0.08, 0.97));
    draw_rectangle_lines(x, y, w, h, 1.5, violet);
    draw_text("ANCESTRY // F11", x + 16.0, y + 25.0, 17.0, violet);
    draw_text(
        format!(
            "{}  |  generation {}",
            focal.display_name(),
            focal.genome.generation
        ),
        x + 16.0,
        y + 50.0,
        15.0,
        WHITE_PAPER,
    );
    let find = |seed| {
        active
            .iter()
            .find(|c| c.genome.seed == seed)
            .map(|c| &c.genome)
            .or_else(|| {
                collection
                    .specimens
                    .iter()
                    .chain(
                        collection
                            .active_sanctuary
                            .iter()
                            .map(|active| &active.bundle),
                    )
                    .find(|b| b.genome.seed == seed)
                    .map(|b| &b.genome)
            })
    };
    let lookup = |seed| {
        if seed == focal.genome.seed {
            Some(&focal.genome)
        } else {
            find(seed)
        }
    };
    let edges = noema_core::lineage::ancestry(&focal.genome, lookup);
    let rows = ((h - 106.0) / 22.0).floor() as usize;
    for (i, edge) in edges.iter().take(rows).enumerate() {
        let yy = y + 79.0 + i as f32 * 22.0;
        let xx = x + 20.0 + f32::from(edge.depth.saturating_sub(1)) * 12.0;
        draw_circle(
            xx,
            yy - 4.0,
            3.0,
            if edge.parent_present {
                violet
            } else {
                GRAY_PAPER
            },
        );
        let detail = if w > 510.0 {
            format!(
                "{:016X} <= {:016X} · {}",
                edge.child_seed,
                edge.parent_seed,
                if edge.traversed_before {
                    "seen"
                } else if edge.parent_present {
                    "saved"
                } else {
                    "not in collection"
                }
            )
        } else {
            format!(
                "Parent {:016X} · {}",
                edge.parent_seed,
                if edge.parent_present {
                    "saved"
                } else {
                    "unsaved"
                }
            )
        };
        draw_text(detail, xx + 12.0, yy, 13.0, WHITE_PAPER);
    }
    let footer = if edges.is_empty() {
        "No parent recorded in this DNA.".into()
    } else if edges.len() > rows {
        format!("Showing {} of {} recorded links", rows, edges.len())
    } else {
        "Records only. Missing DNA is not recreated from a seed.".into()
    };
    draw_text(footer, x + 16.0, y + h - 14.0, 12.0, GRAY_PAPER);
}

const WHITE_PAPER: Color = Color::new(0.93, 0.89, 0.98, 0.96);
const GRAY_PAPER: Color = Color::new(0.62, 0.60, 0.71, 0.95);

pub fn draw_settings_overlay(settings: &AppSettings, primary: (f32, f32, f32), sw: f32, sh: f32) {
    let mw = 460.0;
    let mh = 255.0;
    let mx = (sw - mw) * 0.5;
    let my = (sh - mh) * 0.5;
    let (pr, pg, pb) = primary;

    draw_rectangle(mx, my, mw, mh, Color::new(0.03, 0.025, 0.06, 0.96));
    draw_rectangle_lines(mx, my, mw, mh, 1.5, Color::new(pr, pg, pb, 0.9));

    draw_text(
        "NOEMA SANCTUARY SETTINGS (F2 to close)",
        mx + 18.0,
        my + 28.0,
        16.0,
        Color::new(pr, pg, pb, 1.0),
    );
    let rows = [
        format!("[Q] Quality Preset: {}", settings.quality.label()),
        format!("[F6 / F7] UI Scale: {:.0}%", settings.ui_scale * 100.0),
        format!(
            "[ [ / ] ] Master Volume: {:.0}%  (Muted: {})",
            settings.master_volume * 100.0,
            if settings.muted { "Yes" } else { "No" }
        ),
        format!(
            "[+ / -] Max Sanctuary Organisms: {}",
            settings.max_organisms
        ),
        format!(
            "[H] Minimal Observation Mode: {}",
            if settings.minimal_hud { "On" } else { "Off" }
        ),
        format!(
            "Trail Opacity: {:.0}% (saved automatically)",
            settings.trail_opacity * 100.0
        ),
    ];
    for (i, r) in rows.iter().enumerate() {
        draw_text(
            r,
            mx + 22.0,
            my + 66.0 + i as f32 * 28.0,
            14.5,
            Color::new(0.90, 0.92, 0.98, 0.95),
        );
    }
}

pub fn quality_preset_names_used() -> usize {
    QualityPreset::ALL.len()
}
