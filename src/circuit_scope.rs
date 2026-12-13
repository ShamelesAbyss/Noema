use crate::{
    audio::{NodeSoundKind, SoundEngine},
    persistence::PersistenceStore,
};
use crate::{
    creature::{to_mq, Crawler},
    navigation::wheel_units,
};
use macroquad::prelude::*;
use noema_core::{
    circuit::Circuit,
    conduction::{self, Network},
    microfauna::Form,
    morph::AppendageClass,
    resonance,
};

const MIN_SCALE: f32 = 0.15;
const MAX_SCALE: f32 = 34.0;

pub struct Scope {
    center: Vec2,
    scale: f32,
    previous: Vec2,
    selected: Option<usize>,
    circuits: Vec<Circuit>,
    age: f32,
    click_origin: Option<Vec2>,
    solo: bool,
    bridges: bool,
    network: Network,
    wave: Option<(f32, Vec<Option<u16>>)>,
    message: Option<String>,
    hover: Option<usize>,
}

impl Scope {
    pub fn new(c: &Crawler, size: Vec2, pointer: Vec2) -> Self {
        let circuits: Vec<_> = c
            .genome
            .morph
            .segments
            .iter()
            .enumerate()
            .map(|(i, g)| Circuit::generate(c.genome.seed, i, g))
            .collect();
        let network = Network::build(&circuits, &c.rig);
        let mut scope = Self {
            center: c.centroid(),
            scale: 1.0,
            previous: pointer,
            selected: None,
            circuits,
            network,
            click_origin: None,
            solo: false,
            bridges: true,
            wave: None,
            message: None,
            hover: None,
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
        self.solo = false;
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

    fn excite(&mut self, c: &Crawler, port: usize, pan: f32, audio: Option<&SoundEngine>) {
        let Some(p) = self.network.contacts.get(port) else {
            return;
        };
        self.selected = Some(p.chamber);
        self.wave = Some((self.age, self.network.arrival_hops(port, self.bridges)));
        let (voice, degree) = contact_voice(p);
        if let Some(audio) = audio.filter(|a| !a.muted) {
            audio.play_genome_sound(voice, &c.genome.sonic, degree, pan.clamp(-0.85, 0.85), 0.57);
        }
    }

    pub fn input(
        &mut self,
        c: &mut Crawler,
        size: Vec2,
        dt: f32,
        audio: &SoundEngine,
        store: &PersistenceStore,
    ) {
        self.age += dt;
        // Hold the specimen's pose, not its chamber circuit. Scope pulses run
        // the same recurrence without steering, encounters or website actions.
        c.nerve
            .advance(dt.min(0.033), c.rig.nodes.len(), &c.rig.links, 0.);
        if self.wave.as_ref().is_some_and(|(t, _)| self.age - t > 4.5) {
            self.wave = None;
        }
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
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if pointer.y > 69.0
            && pointer.y < size.y - 49.0
            && is_mouse_button_pressed(MouseButton::Left)
        {
            self.click_origin = Some(pointer);
        }
        if viewport_drag(
            &mut self.click_origin,
            pointer,
            self.previous,
            is_mouse_button_down(MouseButton::Left),
            is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Middle),
        ) {
            self.center += (self.previous - pointer) / self.scale;
        }
        if is_mouse_button_released(MouseButton::Left) && self.click_origin.take().is_some() {
            let p = self.world_at(pointer, size);
            if let Some(i) = pick_chamber(&c.rig.nodes, p) {
                if shift {
                    if let Some(port) =
                        self.network
                            .nearest(&c.rig, crate::creature::to_core(p), Some(i))
                    {
                        c.nerve.impulse(self.network.contacts[port].chamber, 0.88);
                        self.excite(
                            c,
                            port,
                            (pointer.x / size.x.max(1.0) - 0.5) * 1.7,
                            Some(audio),
                        );
                    }
                } else {
                    self.chamber(c, size, i);
                }
            }
        }
        if is_key_pressed(KeyCode::I) && self.selected.is_some() {
            self.solo = !self.solo;
        }
        if is_key_pressed(KeyCode::B) {
            self.bridges = !self.bridges;
            self.wave = None;
        }
        if is_key_pressed(KeyCode::Enter) {
            let selected = self.selected.unwrap_or(0);
            if let Some(node) = c.rig.nodes.get(selected) {
                if let Some(port) = self.network.nearest(&c.rig, node.pos, Some(selected)) {
                    c.nerve.impulse(self.network.contacts[port].chamber, 0.88);
                    self.excite(c, port, 0.0, Some(audio));
                }
            }
        }
        if is_key_pressed(KeyCode::E) {
            self.message = Some(
                match store.export_circuit(c.genome.seed, &self.register(c)) {
                    Ok(path) => format!(
                        "Saved atlas: {}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    Err(error) => format!("Atlas export failed: {error}"),
                },
            );
        }
        self.hover = if shift && pointer.y > 69.0 && pointer.y < size.y - 49.0 {
            let world = self.world_at(pointer, size);
            pick_chamber(&c.rig.nodes, world)
                .and_then(|i| {
                    self.network
                        .nearest(&c.rig, crate::creature::to_core(world), Some(i))
                })
                .filter(|&port| {
                    self.network
                        .contact_pos(&c.rig, port)
                        .is_some_and(|p| to_mq(p).distance(world) * self.scale < 44.0)
                })
        } else {
            None
        };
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

    fn register(&self, c: &Crawler) -> serde_json::Value {
        let chambers: Vec<_> = self.circuits.iter().enumerate().map(|(index, circuit)| {
            let (contacts, routes, bridges) = self.network.chamber_stats(index);
            let pose = c.rig.nodes.get(index).map(|node| serde_json::json!({
                "origin":node.pos, "angle":node.angle, "length":node.length, "width":node.width
            }));
            serde_json::json!({"index":index,"pattern":circuit.pattern.label(),"contacts":contacts,"traces":routes,"bridges":bridges,"pose":pose})
        }).collect();
        serde_json::json!({
            "schema":"noema.circuit-atlas.v1",
            "specimen": c.hex_seed(),
            "coordinate_system":"chamber-local normalized geometry; pose is a frozen runtime sample",
            "projection":{"longitudinal_scale":0.48,"transverse_scale":0.45},
            "pulse":"abstract discrete hops; not an electrical simulation",
            "chambers":chambers,
            "network": self.network,
        })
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
        let view = crate::visual::View::camera(&self.camera(size), size.x, size.y);
        for (i, (node, circuit)) in c.rig.nodes.iter().zip(&self.circuits).enumerate() {
            if (self.solo && self.selected != Some(i))
                || !view.around(to_mq(node.pos), node.width.max(node.length))
            {
                continue;
            }
            let width_px = node.width.min(node.length) * self.scale;
            let point = |uv| to_mq(conduction::project(node, uv));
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
        if self.bridges && !self.solo {
            for link in &c.rig.links {
                let current = c.nerve.route(link.a, link.b);
                let magnitude = current.abs();
                if magnitude < 0.02 {
                    continue;
                }
                let Some((from, to)) = c.rig.nodes.get(link.a).zip(c.rig.nodes.get(link.b)) else {
                    continue;
                };
                let (source, sink) = if current > 0. { (from, to) } else { (to, from) };
                let a = to_mq(source.pos.lerp(sink.pos, 0.12));
                let b = to_mq(source.pos.lerp(sink.pos, 0.88));
                let ink = Color::new(0.27, 1., 0.67, (magnitude * 2.5).clamp(0.1, 1.));
                draw_line(a.x, a.y, b.x, b.y, (1.9 + 3. * magnitude) / self.scale, ink);
                let direction = (b - a).normalize_or_zero();
                let perp = direction.perp();
                let tail = b - direction * (9. / self.scale);
                for wing in [-1., 1.] {
                    let tip = tail + perp * (wing * 4. / self.scale);
                    draw_line(b.x, b.y, tip.x, tip.y, 1.4 / self.scale, ink);
                }
            }
        }
        if let Some(node) = self.selected.and_then(|i| c.rig.nodes.get(i)) {
            let center = to_mq(node.pos);
            let outline = self
                .selected
                .map_or(WHITE, |_| Color::new(0.55, 0.95, 1.0, 0.62));
            for side in [-1.0, 1.0] {
                let x = center.x + side * node.length * 0.58;
                let y = center.y + side * node.width * 0.58;
                let len = (18.0 / self.scale).min(7.0);
                draw_line(x, y, x - side * len, y, 1.4 / self.scale, outline);
                draw_line(x, y, x, y - side * len, 1.4 / self.scale, outline);
            }
        }
        for route in &self.network.routes {
            let [a, b] = route.ports;
            let chamber_a = self.network.contacts[a].chamber;
            let chamber_b = self.network.contacts[b].chamber;
            if self.solo && (self.selected != Some(chamber_a) || self.selected != Some(chamber_b)) {
                continue;
            }
            if route.bridge && !self.bridges {
                continue;
            }
            let Some((x, y)) = self
                .network
                .contact_pos(&c.rig, a)
                .zip(self.network.contact_pos(&c.rig, b))
            else {
                continue;
            };
            let (x, y) = (to_mq(x), to_mq(y));
            if !view.intersects(x.min(y) - Vec2::splat(4.0), x.max(y) + Vec2::splat(4.0)) {
                continue;
            }
            let alpha = self
                .wave
                .as_ref()
                .map_or(0.0, |(start, hops)| match (hops[a], hops[b]) {
                    (Some(i), Some(j)) => pulse_alpha(self.age - start, i.min(j)),
                    _ => 0.0,
                });
            if route.bridge {
                for segment in [0.0, 0.25, 0.5, 0.75] {
                    let (a, b) = (x.lerp(y, segment), x.lerp(y, segment + 0.12));
                    draw_line(
                        a.x,
                        a.y,
                        b.x,
                        b.y,
                        1.25 / self.scale,
                        Color::new(0.35, 0.78, 0.92, 0.31),
                    );
                }
            }
            if alpha > 0.0 {
                draw_line(
                    x.x,
                    x.y,
                    y.x,
                    y.y,
                    2.8 / self.scale,
                    Color::new(0.78, 1.0, 0.96, alpha),
                );
            }
        }
        if let Some(point) = self.hover.and_then(|p| self.network.contact_pos(&c.rig, p)) {
            let p = to_mq(point);
            draw_circle_lines(
                p.x,
                p.y,
                6.4 / self.scale,
                1.4 / self.scale,
                Color::new(0.83, 1.0, 0.96, 0.92),
            );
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
                    .map(|c| {
                        let (contacts, traces, bridges) = self.network.chamber_stats(i);
                        format!("Chamber {:02} / {} / {contacts} contacts, {traces} traces, {bridges} bridges", i + 1, c.pattern.label())
                    })
            })
            .unwrap_or_else(|| "Whole specimen".to_string());
        draw_text(
            format!(
                "{location}  /  {:.1} px/u{}",
                self.scale,
                if self.solo { " / isolated" } else { "" }
            ),
            16.0,
            51.0,
            17.0,
            paper,
        );
        if width >= 740.0 {
            let hi = width - 22.0;
            let unit = if self.scale * 10.0 < 68.0 { 25.0 } else { 5.0 };
            let lo = hi - (unit * self.scale).min(190.0);
            draw_line(lo, 40.0, hi, 40.0, 1.2, cyan);
            for i in 0..=5 {
                let x = lo + (hi - lo) * (i as f32 / 5.0);
                draw_line(x, 36.0, x, 44.0, 1.0, cyan);
            }
            draw_text(
                format!("{:.0} world units", (hi - lo) / self.scale),
                lo,
                58.0,
                13.0,
                paper,
            );
        }
        if let Some(message) = &self.message {
            draw_text(message, width * 0.54, 25.0, 15.0, cyan);
        }
        if width >= 740.0 && height >= 380.0 {
            let x = 16.;
            let y = height - 124.;
            let mint = Color::new(0.27, 1., 0.67, 1.);
            draw_rectangle(x - 6., y - 19., 296., 63., bar);
            draw_text("MEASURED CHAMBER POTENTIAL  /  30 Hz", x, y, 14., mint);
            let count = c.rig.nodes.len().min(noema_core::morph::MAX_SEGMENTS);
            for i in 0..count {
                let value = c.nerve.level(i);
                let y0 = y + 35.;
                let col = self.selected == Some(i);
                let x0 = x + i as f32 * 15.;
                draw_rectangle(x0, y0 - 28., 9., 28., Color::new(0.18, 0.27, 0.33, 0.7));
                draw_rectangle(
                    x0,
                    y0 - 28. * value,
                    9.,
                    28. * value,
                    if col { paper } else { mint },
                );
                if col {
                    draw_rectangle_lines(x0, y0 - 28., 9., 28., 1., paper);
                }
            }
            if let Some(i) = self.selected {
                draw_text(
                    format!("{:.0}%", c.nerve.level(i) * 100.),
                    x + 238.,
                    y,
                    13.,
                    paper,
                );
            }
        }
        draw_rectangle(0.0, height - 49.0, width, 49.0, bar);
        draw_text(
            "Wheel / +/-: zoom   Drag: pan   Click / arrows: chamber   I: isolate   0: fit   Esc: return",
            16.0,
            height - 29.0,
            16.0,
            paper,
        );
        draw_text(
            "Shift-click / Enter: play and stimulate   B: bridge routes   E: export atlas",
            16.0,
            height - 10.0,
            15.0,
            cyan,
        );
    }
}

fn pulse_alpha(elapsed: f32, hops: u16) -> f32 {
    let age = elapsed - f32::from(hops) * 0.055;
    if (0.0..0.4).contains(&age) {
        (1.0 - age * 2.5).powi(2)
    } else {
        0.0
    }
}

fn contact_voice(p: &conduction::Contact) -> (NodeSoundKind, usize) {
    let x = ((p.uv.x + 1.0) * 20.0).floor() as usize;
    let y = ((p.uv.y + 1.0) * 20.0).floor() as usize;
    let voice = [
        NodeSoundKind::DigitalTick,
        NodeSoundKind::ResonantKey,
        NodeSoundKind::MembraneTone,
    ][(x + y + p.chamber) % 3];
    (voice, (x * 5 + y * 3 + p.chamber * 7) % 24)
}

fn pick_chamber(nodes: &[noema_core::BodyNode], point: Vec2) -> Option<usize> {
    nodes
        .iter()
        .enumerate()
        .filter_map(|(i, node)| {
            let delta = point - to_mq(node.pos);
            let axis = Vec2::from_angle(node.angle);
            let norm = vec2(
                delta.dot(axis) / (node.length * 0.55).max(0.1),
                delta.dot(axis.perp()) / (node.width * 0.51).max(0.1),
            );
            let distance = norm.length_squared();
            (distance <= 1.0).then_some((i, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

fn viewport_drag(
    origin: &mut Option<Vec2>,
    pointer: Vec2,
    previous: Vec2,
    left: bool,
    others: bool,
) -> bool {
    if left && origin.is_some_and(|start| start.distance(pointer) > 5.0) {
        *origin = None;
    }
    (others || (left && origin.is_none())) && previous != pointer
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
            let source = c.rig.nodes.len().saturating_sub(1);
            assert!(source > 1);
            c.nerve.impulse(source, 1.);
            c.nerve.advance(0.067, c.rig.nodes.len(), &c.rig.links, 0.);
            assert!(c.nerve.level(source) > 0.04);
            view.draw(&c, &web, &settings, size);
            get_screen_data().export_png(&path.join("symphony-live-scope.png").to_string_lossy());
            let temporary = PersistenceStore::with_root(path.join("isolated-circuit-data"));
            let atlas = temporary
                .export_circuit(c.genome.seed, &view.register(&c))
                .expect("Write native circuit atlas");
            let another = temporary
                .export_circuit(c.genome.seed, &view.register(&c))
                .expect("Keep first atlas untouched");
            assert_ne!(atlas, another);
            assert_eq!(
                std::fs::read(&atlas).unwrap(),
                std::fs::read(another).unwrap()
            );
            std::fs::copy(atlas, path.join("anima-circuit-atlas.json")).unwrap();
            let ports: Vec<_> = (0..c.rig.nodes.len())
                .filter_map(|i| view.network.nearest(&c.rig, c.rig.nodes[i].pos, Some(i)))
                .collect();
            assert!(ports.len() >= 3);
            crate::audio::capture_brush(
                &path.join("anima-contact-choir.wav"),
                |audio, frame, rate| {
                    if frame >= rate / 3 && (frame - rate / 3).is_multiple_of(rate * 2 / 3) {
                        let step = (frame - rate / 3) / (rate * 2 / 3);
                        let pan = if step.is_multiple_of(2) { -0.62 } else { 0.62 };
                        view.excite(&c, ports[step as usize % ports.len()], pan, Some(audio));
                    }
                },
            )
            .expect("Render the actual circuit contact voice in software");
        }
        view.chamber(&c, size, 1);
        if let Some(port) = view.network.nearest(&c.rig, c.rig.nodes[1].pos, Some(1)) {
            view.excite(&c, port, 0.0, None);
            view.age += 0.32;
        }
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
            click_origin: None,
            solo: false,
            bridges: true,
            network: Network::default(),
            wave: None,
            message: None,
            hover: None,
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

    #[test]
    fn click_selects_the_actual_poses_without_treating_a_drag_as_a_click() {
        let g = Form::Moth.generate(7120);
        let rig = noema_core::BodyRig::from_genome(&g, noema_core::Vec2::ZERO, 1.0);
        assert_eq!(pick_chamber(&rig.nodes, to_mq(rig.nodes[1].pos)), Some(1));
        assert_eq!(pick_chamber(&rig.nodes, vec2(-999., -999.)), None);
        let start = vec2(400., 300.);
        let mut origin = Some(start);
        assert!(!viewport_drag(
            &mut origin,
            start + vec2(1., 0.),
            start,
            true,
            false
        ));
        assert!(viewport_drag(
            &mut origin,
            start + vec2(10., 0.),
            start,
            true,
            false
        ));
        assert_eq!(origin, None);
    }

    #[test]
    fn pulses_are_local_to_their_arrival_window_and_notes_are_bounded() {
        assert_eq!(pulse_alpha(0., 1), 0.);
        assert!(pulse_alpha(0.066, 1) > 0.8);
        assert_eq!(pulse_alpha(0.55, 1), 0.);
        for (x, z) in [(-0.3, 0.2), (0.0, 0.0), (0.8, -0.2)] {
            let p = conduction::Contact {
                chamber: 2,
                uv: noema_core::Vec2::new(x, z),
            };
            assert!(contact_voice(&p).1 < 24);
        }
    }
}
