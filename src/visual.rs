//! Visual-only level of detail. These decisions do not gate simulation, input,
//! sound, saved genomes, or source attribution.
use crate::{
    creature::{to_mq, Crawler},
    persistence::QualityPreset,
};
use macroquad::prelude::*;
use noema_core::{habitat::Habitat, microfauna::Form, morph::AppendageClass, resonance};

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub min: Vec2,
    pub max: Vec2,
    pub scale: f32,
}

impl View {
    pub fn camera(camera: &Camera2D, w: f32, h: f32) -> Self {
        let a = camera.screen_to_world(Vec2::ZERO);
        let b = camera.screen_to_world(vec2(w, h));
        Self {
            min: a.min(b),
            max: a.max(b),
            scale: (w * camera.zoom.x * 0.5).abs(),
        }
    }
    pub fn intersects(self, min: Vec2, max: Vec2) -> bool {
        // Invalid geometry falls back to the original rendering path.
        !min.is_finite()
            || !max.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || (min.x <= self.max.x
                && max.x >= self.min.x
                && min.y <= self.max.y
                && max.y >= self.min.y)
    }
    pub fn around(self, pos: Vec2, radius: f32) -> bool {
        self.intersects(pos - Vec2::splat(radius), pos + Vec2::splat(radius))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    pub fine: f32,
    pub bloom: f32,
    pub spectral: f32,
}
impl Detail {
    pub const COMPACT: Self = Self {
        fine: 0.,
        bloom: 0.,
        spectral: 0.,
    };
    pub const FULL: Self = Self {
        fine: 1.,
        bloom: 1.,
        spectral: 1.,
    };
    pub fn for_form(c: &Crawler, quality: QualityPreset, view: View, focal: bool) -> Self {
        let projected = c
            .rig
            .nodes
            .iter()
            .map(|n| n.width.max(n.length))
            .fold(0., f32::max)
            * view.scale;
        Self::projected(projected, quality, focal)
    }
    fn projected(size: f32, quality: QualityPreset, focal: bool) -> Self {
        if quality == QualityPreset::Low {
            return Self::COMPACT;
        }
        let pixels = size
            + if focal { 9.0 } else { 0.0 }
            + if quality == QualityPreset::Ultra {
                10.0
            } else {
                0.0
            };
        Self {
            fine: fade(pixels, 20.0, 37.0),
            bloom: fade(pixels, 30.0, 55.0),
            spectral: fade(pixels, 45.0, 85.0),
        }
    }
    pub fn ornaments(self) -> bool {
        self.fine > 0.01
    }
}

fn fade(value: f32, lo: f32, hi: f32) -> f32 {
    let z = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);
    z * z * (3.0 - 2.0 * z)
}

pub fn body_visible(c: &Crawler, form: Form, view: View) -> bool {
    let mut low = to_mq(c.rig.centroid());
    let mut high = low;
    let mut add = |p: Vec2, r: f32| {
        low = low.min(p - Vec2::splat(r));
        high = high.max(p + Vec2::splat(r));
    };
    for node in &c.rig.nodes {
        add(to_mq(node.pos), node.width.max(node.length) + 8.0);
    }
    for limb in &c.rig.limbs {
        for p in [limb.hip_pos, limb.knee_pos, limb.ankle_pos, limb.foot_pos] {
            add(to_mq(p), 44.0);
        }
    }
    for chain in &c.rig.tendrils {
        for node in &chain.nodes {
            add(to_mq(node.pos), 45.0);
        }
    }
    for a in c
        .genome
        .morph
        .appendages
        .iter()
        .filter(|a| a.class() == AppendageClass::Flap)
    {
        if let Some(node) = c.rig.nodes.get(usize::from(a.segment)) {
            for left in [true, false] {
                for p in resonance::foil(node, a, c.phase, left, resonance::foil_aspect(form)) {
                    add(to_mq(p), 8.0);
                }
            }
        }
    }
    view.intersects(low, high)
}

const WIDTH: u32 = 420;
const HEIGHT: u32 = 240;

pub struct Atmosphere {
    target: RenderTarget,
    material: Option<Material>,
    last: Option<(u32, Habitat, bool)>,
}
impl Atmosphere {
    pub fn new() -> Self {
        let target = render_target(WIDTH, HEIGHT);
        target.texture.set_filter(FilterMode::Linear);
        let material = load_material(
            ShaderSource::Glsl {
                vertex: VERTEX,
                fragment: FRAGMENT,
            },
            MaterialParams {
                uniforms: vec![UniformDesc::new("Mood", UniformType::Float4)],
                ..Default::default()
            },
        )
        .map_err(|e| eprintln!("NOEMA atmosphere: {e}"))
        .ok();
        Self {
            target,
            material,
            last: None,
        }
    }
    pub fn draw(
        &mut self,
        habitat: Habitat,
        time: f32,
        pelagic: bool,
        quality: QualityPreset,
        size: Vec2,
    ) -> bool {
        let Some(material) = &self.material else {
            return false;
        };
        if quality == QualityPreset::Low {
            return false;
        }
        let hz = match quality {
            QualityPreset::Balanced => 12.,
            QualityPreset::High => 20.,
            _ => 30.,
        };
        let tick = (time.max(0.) * hz) as u32;
        if self.last != Some((tick, habitat, pelagic)) {
            let mode = match habitat {
                Habitat::Glass => 0.,
                Habitat::VesperGyre => 1.,
                Habitat::LanternTide => 2.,
            };
            let target_camera = Camera2D {
                render_target: Some(self.target.clone()),
                ..Camera2D::from_display_rect(Rect::new(0., 0., WIDTH as f32, HEIGHT as f32))
            };
            set_camera(&target_camera);
            gl_use_material(material);
            material.set_uniform(
                "Mood",
                Vec4::new(
                    time.rem_euclid(512.),
                    mode,
                    if pelagic { 1.0 } else { 0. },
                    (size.x / size.y.max(1.)).clamp(0.55, 3.5),
                ),
            );
            draw_rectangle(0., 0., WIDTH as f32, HEIGHT as f32, WHITE);
            gl_use_default_material();
            set_default_camera();
            self.last = Some((tick, habitat, pelagic));
        } else {
            set_default_camera();
        }
        draw_texture_ex(
            &self.target.texture,
            0.,
            0.,
            WHITE,
            DrawTextureParams {
                dest_size: Some(size),
                flip_y: true,
                ..Default::default()
            },
        );
        true
    }
}
const VERTEX: &str = r#"#version 100
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
void main() { gl_Position = Projection * Model * vec4(position,1.0); }
"#;
const FRAGMENT: &str = r#"#version 100
precision mediump float;
uniform vec4 Mood;
float hash(vec2 p) { return fract(sin(dot(p,vec2(127.1,311.7)))*4375.851); }
void main() {
    vec2 uv = gl_FragCoord.xy / vec2(420.0,240.0);
    vec2 p = (uv-0.5)*vec2(Mood.w,1.0);
    float t=Mood.x*0.045;
    float bend = sin(2.4*p.x + t) * 0.16 + 0.08*sin(6.0*p.x-t*0.7);
    float veil = exp(-abs(p.y-bend)*6.5);
    float bands = pow(0.5+0.5*sin((p.y-bend)*26.0 + 2.4*p.x + t),3.0);
    float pool = exp(-2.3*dot(p-vec2(-0.56,0.22),p-vec2(-0.56,0.22)));
    float vignette=1.0-smoothstep(0.35,1.12,length(p*vec2(0.71,1.)));
    vec3 violet=vec3(0.21,0.075,0.39);
    vec3 aqua=vec3(0.035,0.26,0.31);
    vec3 pearl=vec3(0.09,0.16,0.26);
    vec3 tint= Mood.y>1.5 ? aqua : (Mood.y>0.5 ? violet : pearl);
    float braid = sin(3.1*p.x-t*0.73)*0.11 - 0.19 + 0.050*sin(8.0*p.x+t);
    float arc = exp(-abs(p.y-braid)*13.0);
    float split = exp(-abs(p.y-bend+0.11)*9.0);
    float detail=mix(0.17,0.91,Mood.z);
    vec2 cell=floor(uv*vec2(94.0,54.0));
    vec2 pellet=fract(uv*vec2(94.0,54.0))-0.5;
    float grain=step(0.976,hash(cell))*max(0.0,1.0-length(pellet)*3.0);
    vec3 color=vec3(0.012,0.014,0.026)+tint*(veil*(0.18+0.33*bands)+pool*0.36)*vignette*detail;
    vec3 ribbon = mix(aqua,violet,0.52+0.46*cos(p.x*2.0-t*0.38));
    color += ribbon * (arc*0.19+split*0.13) * vignette * Mood.z;
    color+=aqua*grain*(0.38+0.33*sin(hash(cell+3.0)*6.28+t))*detail;
    gl_FragColor=vec4(color,1.0);
}
"#;

/// Reproducible artwork from the same production layers and posed wireframes.
pub fn capture_scene(path: &std::path::Path) {
    use crate::{lexicon::LexiconEngine, persistence::AppSettings, web::KnowledgeWeb};
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = AppSettings::default();
    let size = vec2(screen_width(), screen_height());
    let mut sky = Atmosphere::new();
    clear_background(Color::new(0.020, 0.018, 0.030, 1.));
    let sky_ok = sky.draw(Habitat::VesperGyre, 6.0, true, settings.quality, size);
    assert!(sky_ok, "Native shader fixture could not load");
    let camera = Camera2D {
        target: Vec2::ZERO,
        zoom: vec2(0.0030, 0.0030 * size.x / size.y.max(1.0)),
        ..Default::default()
    };
    set_camera(&camera);
    let view = View::camera(&camera, size.x, size.y);
    crate::draw_current(Habitat::VesperGyre, 6.0, Some(view));
    let specimens = [
        (Form::Moth, 7120, vec2(-197., -17.), 1.53_f32),
        (Form::Dragonfly, 7128, vec2(53., -93.), 0.84_f32),
        (Form::Mantis, 985, vec2(88., 93.), 0.83_f32),
    ];
    for (i, (form, seed, at, scale)) in specimens.into_iter().enumerate() {
        let mut g = form.generate(seed);
        g.anatomy.base_scale = scale;
        let profile = noema_core::OrganismProfile::new_for_genome(&g, 1);
        let mut c = Crawler::from_genome_and_profile(i + 1, g, profile, at);
        c.phase = 3.8 + i as f32 * 0.7;
        crate::render::draw_crawler_view(&c, &web, &settings, i == 0, Some(view));
    }
    set_default_camera();
    let caption = Color::new(0.72, 0.86, 1., 0.92);
    draw_text("NOEMA / VESPER GYRE", 30., 44., 26., caption);
    draw_text(
        "NATIVE HABITAT STUDY / PROCEDURAL WIREFRAMES",
        32.,
        65.,
        14.,
        caption,
    );
    get_screen_data().export_png(&path.to_string_lossy());
}

/// Fixed native stress fixture, not a claimed GPU or user's desktop benchmark.
/// Measures CPU command submission plus a separate wall-frame interval.
pub async fn benchmark(path: &std::path::Path) {
    use crate::{
        lexicon::LexiconEngine,
        persistence::AppSettings,
        web::{FetchedWikiPage, KnowledgeWeb},
    };
    use std::time::Instant;
    let mut lexicon = LexiconEngine::new();
    let mut web = KnowledgeWeb::new(&mut lexicon);
    let paragraph = "A copper violet instrument carries light through a garden of articulated organisms. A mathematical body follows the slow current while narrow chambers hold a constellation of contact points.";
    web.load_full_wiki_article(
        FetchedWikiPage {
            title: "Deterministic rendering workload (not Wikipedia content)".into(),
            extract: (0..90).map(|_| paragraph).collect::<Vec<_>>().join("\n\n"),
            linked_titles: Vec::new(),
        },
        &mut lexicon,
    );
    let settings = AppSettings::default();
    let crawlers: Vec<_> = Form::PRISM
        .into_iter()
        .enumerate()
        .map(|(i, form)| {
            let genome = form.generate(9251 + i as u64 * 812);
            let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1);
            Crawler::from_genome_and_profile(
                i + 1,
                genome,
                profile,
                vec2(
                    -420.0 + (i % 4) as f32 * 330.,
                    -240. + (i / 4) as f32 * 570.,
                ),
            )
        })
        .collect();
    let mut sky = Atmosphere::new();
    let w = screen_width();
    let h = screen_height();
    let mut sets = [Vec::new(), Vec::new(), Vec::new()];
    let mut frame_sets = [Vec::new(), Vec::new(), Vec::new()];
    for round in 0..6 {
        // Reverse the second repeat to reduce ordering and warm-up effects.
        let mode = [0, 1, 2, 2, 1, 0][round];
        let tuned = mode != 0;
        for i in 0..96 {
            let begin = Instant::now();
            let time = i as f32 / 60.;
            let camera = Camera2D {
                target: vec2((time * 2.2).sin() * 350., (time * 1.8).cos() * 420.),
                zoom: vec2(0.0023, 0.0023 * w / h),
                ..Default::default()
            };
            clear_background(Color::new(0.020, 0.018, 0.030, 1.));
            if mode == 2 {
                sky.draw(
                    Habitat::VesperGyre,
                    time,
                    false,
                    settings.quality,
                    vec2(w, h),
                );
            }
            set_camera(&camera);
            let view = tuned.then(|| View::camera(&camera, w, h));
            crate::draw_current(Habitat::VesperGyre, time, view);
            web.draw(&lexicon, crawlers[0].primary_rgb(), view);
            for (j, c) in crawlers.iter().enumerate() {
                crate::render::draw_crawler_view(c, &web, &settings, j == 0, view);
            }
            let submit = begin.elapsed().as_secs_f64() * 1000.0;
            next_frame().await;
            if i >= 16 {
                sets[mode].push(submit);
                frame_sets[mode].push(begin.elapsed().as_secs_f64() * 1000.0);
            }
        }
    }
    fn summarize(samples: &mut [f64]) -> serde_json::Value {
        samples.sort_by(f64::total_cmp);
        serde_json::json!({"count":samples.len(),"p50":samples[samples.len()/2],"p95":samples[samples.len()*95/100]})
    }
    let record = serde_json::json!({
        "schema":"noema.visual-benchmark.v1","dimensions":[w,h],"organisms":crawlers.len(),"tokens":web.words.len(),
        "reference":"draw all words and full wireframes, old flat backdrop",
        "optimized":"viewport clipping, size-aware detail, flat article backdrop",
        "atmospheric":"same optimized scene with the optional cached atmosphere enabled",
        "reference_submission_ms":summarize(&mut sets[0]),"optimised_submission_ms":summarize(&mut sets[1]),
        "reference_frame_ms":summarize(&mut frame_sets[0]),"optimised_frame_ms":summarize(&mut frame_sets[1]),
        "atmospheric_submission_ms":summarize(&mut sets[2]),"atmospheric_frame_ms":summarize(&mut frame_sets[2]),
        "limits":"Native wall times include frame pacing and the current graphics backend, not comparable to other hardware."
    });
    std::fs::write(path, serde_json::to_vec_pretty(&record).unwrap())
        .expect("Write visual benchmark");
    println!("{record}");
}

pub struct FrameMeter {
    pub enabled: bool,
    samples: [f32; 120],
    cursor: usize,
    count: usize,
    since_report: f32,
    label: String,
}
impl Default for FrameMeter {
    fn default() -> Self {
        Self {
            enabled: false,
            samples: [0.; 120],
            cursor: 0,
            count: 0,
            since_report: 0.,
            label: String::new(),
        }
    }
}
impl FrameMeter {
    pub fn observe(&mut self, dt: f32) {
        if !self.enabled || !dt.is_finite() || dt <= 0. {
            return;
        }
        self.samples[self.cursor] = dt * 1000.;
        self.cursor = (self.cursor + 1) % self.samples.len();
        self.count = (self.count + 1).min(self.samples.len());
        self.since_report += dt;
        if self.since_report >= 0.5 {
            self.since_report = 0.;
            let mut buf = self.samples;
            let data = &mut buf[..self.count];
            data.sort_by(f32::total_cmp);
            self.label = format!(
                "FRAME   {:.1} ms median    {:.1} ms p95    {:.1} ms max",
                data[self.count / 2],
                data[self.count * 95 / 100],
                data[self.count - 1]
            );
        }
    }
    pub fn draw(&self, width: f32) {
        if self.enabled {
            let span = (width - 8.).clamp(1., 425.);
            let x = (width - span - 8.).max(0.);
            draw_rectangle(x, 8., span, 25., Color::new(0.012, 0.020, 0.031, 0.94));
            draw_text(
                if self.label.is_empty() {
                    "Measuring frame pace..."
                } else {
                    &self.label
                },
                x + 8.,
                26.,
                16.,
                Color::new(0.6, 0.92, 0.94, 1.),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn view_keeps_edges_and_handles_invalid_bounds_safely() {
        let v = View {
            min: vec2(-10., -10.),
            max: vec2(10., 10.),
            scale: 1.,
        };
        assert!(v.around(vec2(12., 0.), 2.));
        assert!(!v.around(vec2(12.1, 0.), 2.));
        assert!(v.around(vec2(f32::NAN, 0.), 2.));
        assert!(v.intersects(vec2(-20., -2.), vec2(20., 2.)));
    }

    #[test]
    fn culling_keeps_a_visible_wing_and_compact_mode_keeps_the_outline() {
        let genome = Form::Moth.generate(345);
        let profile = noema_core::OrganismProfile::new_for_genome(&genome, 1);
        let c = Crawler::from_genome_and_profile(1, genome, profile, Vec2::ZERO);
        let foil = c
            .genome
            .morph
            .appendages
            .iter()
            .find(|a| a.class() == AppendageClass::Flap)
            .unwrap();
        let end = to_mq(
            resonance::foil(
                &c.rig.nodes[usize::from(foil.segment)],
                foil,
                c.phase,
                true,
                resonance::foil_aspect(Form::Moth),
            )[2],
        );
        let narrow = View {
            min: end - Vec2::ONE,
            max: end + Vec2::ONE,
            scale: 0.27,
        };
        assert!(body_visible(&c, Form::Moth, narrow));
        let far = View {
            min: vec2(-8000., -8000.),
            max: vec2(-7999., -7999.),
            scale: 1.,
        };
        assert!(!body_visible(&c, Form::Moth, far));
        assert_eq!(
            Detail::for_form(&c, QualityPreset::Low, narrow, true),
            Detail::COMPACT
        );
        assert_eq!(
            Detail::for_form(
                &c,
                QualityPreset::Ultra,
                View {
                    scale: 4.,
                    ..narrow
                },
                true
            ),
            Detail::FULL
        );
    }

    #[test]
    fn thin_detail_reveals_gradually_and_only_close_up() {
        for quality in [
            QualityPreset::Balanced,
            QualityPreset::High,
            QualityPreset::Ultra,
        ] {
            let a = Detail::projected(0., quality, false);
            let b = Detail::projected(28., quality, false);
            let c = Detail::projected(120., quality, false);
            assert_eq!(a, Detail::COMPACT);
            assert!(b.fine > 0. && b.bloom < 1. && b.spectral == 0.);
            assert_eq!(c, Detail::FULL);
            for p in 0..120 {
                let a = Detail::projected(p as f32, quality, false);
                let b = Detail::projected(p as f32 + 1., quality, false);
                assert!((0.0..0.1).contains(&(b.fine - a.fine)));
                assert!((0.0..0.065).contains(&(b.bloom - a.bloom)));
            }
        }
    }
}
