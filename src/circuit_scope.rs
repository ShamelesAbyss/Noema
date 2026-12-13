use crate::{
    creature::{to_mq, Crawler},
    navigation::wheel_units,
};
use macroquad::prelude::*;
use noema_core::{circuit::Circuit, microfauna::Form, morph::AppendageClass, resonance};

const MIN_SCALE: f32 = 0.15;
const MAX_SCALE: f32 = 34.0;

pub struct Scope {
    center: Vec2,
    scale: f32,
    previous: Vec2,
    selected: Option<usize>,
    circuits: Vec<Circuit>,
    age: f32,
}

impl Scope {
    pub fn new(c: &Crawler, size: Vec2, pointer: Vec2) -> Self {
        let mut scope = Self {
            center: c.centroid(),
            scale: 1.0,
            previous: pointer,
            selected: None,
            circuits: c
                .genome
                .morph
                .segments
                .iter()
                .enumerate()
                .map(|(i, g)| Circuit::generate(c.genome.seed, i, g))
                .collect(),
            age: 0.0,
        };
        scope.fit(c, size);
        scope
    }

    fn camera(&self, size: Vec2) -> Camera2D {
        Camera2D {
            target: self.center,
            zoom: Vec2::splat(2.0 * self.scale) / size.max(Vec2::ONE),
            ..Default::default()
        }
    }

    fn world_at(&self, pointer: Vec2, size: Vec2) -> Vec2 {
        self.center + (pointer - size * 0.5) / self.scale
    }

    fn fit(&mut self, c: &Crawler, size: Vec2) {
        let mut low = c.centroid();
        let mut high = low;
        let mut include = |pos: Vec2, radius: f32| {
            low = low.min(pos - Vec2::splat(radius));
            high = high.max(pos + Vec2::splat(radius));
        };
        for node in &c.rig.nodes {
            include(to_mq(node.pos), node.width.max(node.length) * 0.7);
        }
        for limb in &c.rig.limbs {
            for pos in [limb.hip_pos, limb.knee_pos, limb.ankle_pos, limb.foot_pos] {
                include(to_mq(pos), 26.0);
            }
        }
        for chain in &c.rig.tendrils {
            for node in &chain.nodes {
                include(to_mq(node.pos), 32.0);
            }
        }
        if let Some(form) = Form::identify(&c.genome) {
            for gene in c
                .genome
                .morph
                .appendages
                .iter()
                .filter(|g| g.class() == AppendageClass::Flap)
            {
                if let Some(node) = c.rig.nodes.get(usize::from(gene.segment)) {
                    for left in [true, false] {
                        for point in
                            resonance::foil(node, gene, c.phase, left, resonance::foil_aspect(form))
                        {
                            include(to_mq(point), 6.0);
                        }
                    }
                }
            }
        }
        self.selected = None;
        self.center = (low + high) * 0.5;
        self.scale = fit_scale(high - low, size);
    }

    fn chamber(&mut self, c: &Crawler, size: Vec2, index: usize) {
        if let Some(node) = c.rig.nodes.get(index) {
            self.selected = Some(index);
            self.center = to_mq(node.pos);
            self.scale =
                fit_scale(Vec2::splat(node.length.max(node.width) * 1.65), size).max(self.scale);
        }
    }

    fn zoom_at(&mut self, steps: f32, pointer: Vec2, size: Vec2) {
        if steps == 0.0 || !pointer.is_finite() || !steps.is_finite() {
            return;
        }
        let anchor = self.world_at(pointer, size);
        self.scale = (self.scale * (0.16 * steps).exp()).clamp(MIN_SCALE, MAX_SCALE);
        self.center += anchor - self.world_at(pointer, size);
    }

    pub fn input(&mut self, c: &Crawler, size: Vec2, dt: f32) {
        self.age = (self.age + dt).rem_euclid(2400.0);
        let pointer = Vec2::from(mouse_position());
        let k = if is_key_pressed(KeyCode::Equal) {
            1.0
        } else if is_key_pressed(KeyCode::Minus) {
            -1.0
        } else {
            0.0
        };
        self.zoom_at(k, size * 0.5, size);
        self.zoom_at(wheel_units(mouse_wheel().1, cfg!(windows)), pointer, size);
        if [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
            .into_iter()
            .any(is_mouse_button_down)
            && [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
                .into_iter()
                .all(|b| !is_mouse_button_pressed(b))
        {
            self.center += (self.previous - pointer) / self.scale;
        }
        self.previous = pointer;
        if is_key_pressed(KeyCode::Key0) || is_key_pressed(KeyCode::Home) {
            self.fit(c, size);
        }
        let count = c.rig.nodes.len();
        if count > 0 {
            if is_key_pressed(KeyCode::Right) {
                self.chamber(c, size, self.selected.map_or(0, |i| (i + 1) % count));
            } else if is_key_pressed(KeyCode::Left) {
                self.chamber(
                    c,
                    size,
                    self.selected.map_or(count - 1, |i| (i + count - 1) % count),
                );
            }
        }
    }

    pub fn draw(
        &self,
        c: &Crawler,
        web: &crate::web::KnowledgeWeb,
        settings: &crate::persistence::AppSettings,
        size: Vec2,
    ) {
        set_default_camera();
        clear_background(Color::new(0.015, 0.018, 0.028, 1.0));
        set_camera(&self.camera(size));
        crate::render::draw_crawler(c, web, settings, false);
        // Optical contrast: dim the enlarged outer contour, not the new trace layer.
        let veil = ((self.scale - 2.0) * 0.065).clamp(0.0, 0.78);
        if veil > 0.0 {
            set_default_camera();
            draw_rectangle(
                0.0,
                0.0,
                size.x,
                size.y,
                Color::new(0.008, 0.013, 0.021, veil),
            );
            set_camera(&self.camera(size));
        }
        for (i, (node, circuit)) in c.rig.nodes.iter().zip(&self.circuits).enumerate() {
            let center = to_mq(node.pos);
            let axis = Vec2::from_angle(node.angle);
            let across = vec2(-axis.y, axis.x);
            let width_px = node.width.min(node.length) * self.scale;
            let point = |uv: noema_core::Vec2| {
                center + axis * (uv.x * node.length * 0.48) + across * (uv.y * node.width * 0.45)
            };
            let line = (1.65 / self.scale).clamp(0.035, 0.95);
            let palette = [
                vec3(0.28, 0.92, 0.97),
                vec3(0.96, 0.67, 0.37),
                vec3(0.78, 0.58, 1.0),
            ];
            for edge in &circuit.traces {
                let visibility = match edge.depth {
                    0 => 1.0,
                    1 => ((width_px - 76.0) / 58.0).clamp(0.0, 1.0),
                    _ => ((width_px - 170.0) / 128.0).clamp(0.0, 1.0),
                };
                if visibility <= 0.0 {
                    continue;
                }
                let a = point(edge.ends[0]);
                let b = point(edge.ends[1]);
                let rgb = palette[(i + usize::from(edge.depth)) % 3];
                let alpha = (0.78 - f32::from(edge.depth) * 0.09) * visibility;
                let ink = Color::new(rgb.x, rgb.y, rgb.z, alpha);
                draw_line(a.x, a.y, b.x, b.y, line, ink);
                if width_px > 112.0 && edge.depth < 2 {
                    draw_circle(b.x, b.y, line * 1.65, ink);
                    if edge.phase < 0.24 && width_px > 235.0 {
                        let pad = line * (2.5 + edge.phase * 4.0);
                        draw_poly_lines(
                            b.x,
                            b.y,
                            4 + u8::from(edge.depth == 1) * 2,
                            pad,
                            node.angle.to_degrees(),
                            line * 0.67,
                            ink,
                        );
                    }
                    let f = (self.age * 0.40 + edge.phase).fract();
                    if edge.phase > 0.41 && edge.phase < 0.58 {
                        let p = a.lerp(b, f);
                        draw_circle(
                            p.x,
                            p.y,
                            line * 2.15,
                            Color::new(rgb.x, rgb.y, rgb.z, 0.89 * visibility),
                        );
                    }
                }
            }
        }
        set_default_camera();
        let width = size.x;
        let height = size.y;
        let paper = Color::new(0.86, 0.93, 1.0, 1.0);
        let cyan = Color::new(0.40, 0.90, 0.94, 1.0);
        let bar = Color::new(0.015, 0.023, 0.043, 0.96);
        draw_rectangle(0.0, 0.0, width, 69.0, bar);
        draw_line(
            0.0,
            69.0,
            width,
            69.0,
            1.0,
            Color::new(0.23, 0.49, 0.59, 0.65),
        );
        draw_text("NOEMA / CIRCUIT SCOPE", 16.0, 25.0, 22.0, cyan);
        let location = self
            .selected
            .and_then(|i| {
                self.circuits
                    .get(i)
                    .map(|c| format!("Chamber {:02} / {}", i + 1, c.pattern.label()))
            })
            .unwrap_or_else(|| "Whole specimen".to_string());
        draw_text(
            format!("{location}  /  {:.1} px/u", self.scale),
            16.0,
            51.0,
            17.0,
            paper,
        );
        draw_rectangle(0.0, height - 49.0, width, 49.0, bar);
        draw_text(
            "Wheel / +/-: zoom   Drag: pan   0: fit   K / Esc: return",
            16.0,
            height - 29.0,
            16.0,
            paper,
        );
        draw_text(
            "Left / Right: hop between chambers   /   Visual anatomy study",
            16.0,
            height - 10.0,
            15.0,
            cyan,
        );
    }
}

fn fit_scale(span: Vec2, size: Vec2) -> f32 {
    let available = Vec2::new(size.x * 0.87, (size.y - 135.0).max(48.0) * 0.90);
    let scale = available / span.max(Vec2::splat(40.0));
    scale.min_element().clamp(MIN_SCALE, MAX_SCALE)
}

pub fn capture(path: &std::path::Path) {
    let mut lexicon = crate::lexicon::LexiconEngine::new();
    let web = crate::web::KnowledgeWeb::new(&mut lexicon);
    let settings = crate::persistence::AppSettings::default();
    let size = vec2(screen_width(), screen_height());
    for (form, seed, stem) in [(Form::Moth, 7120, "moth"), (Form::Beetle, 981, "beetle")] {
        let genome = form.generate(seed);
        let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1);
        let mut c = Crawler::from_genome_and_profile(1, genome, profile, Vec2::ZERO);
        c.phase = 2.8;
        let mut view = Scope::new(&c, size, size * 0.5);
        let pointer = size * vec2(0.61, 0.43);
        let anchor = view.camera(size).screen_to_world(pointer);
        assert!(anchor.distance(view.world_at(pointer, size)) < 0.05);
        view.zoom_at(1.0, pointer, size);
        assert!(anchor.distance(view.camera(size).screen_to_world(pointer)) < 0.05);
        view.fit(&c, size);
        if form == Form::Moth {
            view.draw(&c, &web, &settings, size);
            get_screen_data().export_png(&path.join("anima-scope-whole.png").to_string_lossy());
        }
        view.chamber(&c, size, 1);
        for _ in 0..3 {
            view.zoom_at(1.0, size * 0.5, size);
        }
        view.draw(&c, &web, &settings, size);
        get_screen_data().export_png(
            &path
                .join(format!("anima-scope-{stem}.png"))
                .to_string_lossy(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_preserves_cursor_anchor_and_limits_magnification() {
        let size = vec2(1280., 800.);
        let focus = vec2(420., 360.);
        let mut view = Scope {
            center: vec2(30., 80.),
            scale: 2.0,
            previous: focus,
            selected: None,
            circuits: vec![],
            age: 0.0,
        };
        let before = view.world_at(focus, size);
        view.zoom_at(5.0, focus, size);
        assert!(view.scale > 4.0);
        assert!(before.distance(view.world_at(focus, size)) < 0.05);
        view.zoom_at(1_000., focus, size);
        assert_eq!(view.scale, MAX_SCALE);
        view.zoom_at(-1_000., focus, size);
        assert_eq!(view.scale, MIN_SCALE);
        view.zoom_at(f32::NAN, focus, size);
        assert_eq!(view.scale, MIN_SCALE);
    }
}
