//! Native study of a placed return, shared admission, and independent receipt.
use crate::{
    aetherium::{
        chorus::{anatomical_gain, Call, Chorus},
        forest::Forest,
        Memory,
    },
    audio::{capture_dry_brush, SoundEngine},
    creature::Crawler,
    lexicon::LexiconEngine,
    persistence::AppSettings,
    visual::View,
    web::KnowledgeWeb,
};
use macroquad::prelude::*;
use noema_core::{aetherium::World, microfauna::Form, phoneme::Cue, turn_floor::TurnFloor};
use std::path::Path;

const STEP: f32 = 0.02;

struct Fixture {
    sender: Crawler,
    listener: Crawler,
    newcomer: Crawler,
    memory: Memory,
    forest: Forest,
    chorus: Chorus,
    floor: TurnFloor,
    site: Vec2,
}

// The starting visits are deliberately placed. Neither acceptance nor the
// destination selection is scripted. Different listeners hear the same call.
impl Fixture {
    fn new(site: Vec2) -> Self {
        let memory = Memory::default();
        let forest = Forest::study_pair(World::new(memory.seed), [site, site - vec2(355., 0.)]);
        Self {
            sender: Crawler::from_microfauna(Form::Moth, 19, site),
            listener: Crawler::from_microfauna(Form::Ant, 41, site + vec2(135., 38.)),
            newcomer: Crawler::from_microfauna(Form::Spider, 71, site + vec2(107., -71.)),
            memory,
            forest,
            chorus: Chorus::default(),
            floor: TurnFloor::default(),
            site,
        }
    }

    fn prime(&mut self) {
        for _ in 0..34 {
            self.forest.visit_with_field(
                &[
                    (self.sender.individual_id, self.site),
                    (self.listener.individual_id, self.site),
                ],
                STEP,
                &mut self.memory,
                |_, _| 0.9,
                |_, _, _, _| {},
            );
        }
        self.forest
            .visit_with_field(&[], STEP, &mut self.memory, |_, _| 0.9, |_, _, _, _| {});
    }

    fn heads(&self) -> [(crate::individual::IndividualId, Vec2); 3] {
        [&self.sender, &self.listener, &self.newcomer].map(|c| (c.individual_id, c.head_pos()))
    }

    fn dwell_step(&mut self, audio: &SoundEngine) -> Option<Call> {
        let mut call = None;
        let heads = self.heads();
        let bodies = [&self.sender, &self.listener, &self.newcomer];
        let gain = |id, origin| {
            bodies
                .iter()
                .find(|c| c.individual_id == id)
                .map_or(0., |c| anatomical_gain(c, origin))
        };
        self.forest.visit_with_field(
            &heads,
            STEP,
            &mut self.memory,
            |_, _| 0.9,
            |id, site, visits, experience| {
                if id == self.sender.individual_id {
                    call = self.chorus.invite_on_return(
                        &self.sender,
                        (site, visits, experience),
                        &heads,
                        &mut self.floor,
                        (audio, 0.),
                        gain,
                    );
                }
            },
        );
        if let Some(c) = call {
            self.sender.pulse_phrase(Cue::Invite, c.phrase, 0.);
        }
        call
    }

    fn accept(&mut self) -> (usize, bool) {
        let heads = self.heads();
        let bodies = [&self.sender, &self.listener, &self.newcomer];
        let gain = |id, origin| {
            bodies
                .iter()
                .find(|c| c.individual_id == id)
                .map_or(0., |c| anatomical_gain(c, origin))
        };
        let early = self
            .chorus
            .advance(0.03, &self.memory.waymarks, &heads, gain);
        assert_eq!(early, 0);
        let accepted = (0..20)
            .map(|_| {
                self.chorus
                    .advance(STEP, &self.memory.waymarks, &heads, gain)
            })
            .sum();
        (
            accepted,
            self.chorus.hint(self.newcomer.individual_id).is_some(),
        )
    }
}

pub(crate) fn qualify(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir(dir)?;
    let mut runs = Vec::new();
    for (name, muted) in [("chorus-call.wav", false), ("muted.wav", true)] {
        let mut fixture = Fixture::new(Vec2::ZERO);
        fixture.prime();
        let mut proof = None;
        capture_dry_brush(&dir.join(name), muted, |audio, frame, rate| {
            let step_frames = rate / 50;
            if frame < rate / 4 || !(frame - rate / 4).is_multiple_of(step_frames) {
                return;
            }
            if let Some(call) = fixture.dwell_step(audio) {
                assert!(proof.is_none(), "Standing still must not repeat the call");
                proof = Some((frame, call));
            }
        })?;
        let (frame, call) = proof.expect("Real second dwell must admit one call");
        let (accepted, newcomer) = fixture.accept();
        assert_eq!((accepted, newcomer), (1, false));
        assert_eq!(
            fixture.chorus.hint(fixture.listener.individual_id),
            Some(call.site)
        );
        assert_eq!(
            fixture
                .memory
                .waymarks
                .visits(fixture.listener.individual_id, 1),
            1
        );
        assert_eq!(
            fixture
                .memory
                .waymarks
                .visits(fixture.newcomer.individual_id, 1),
            0
        );
        runs.push(serde_json::json!({
            "muted": muted, "call_at_frame": frame, "notes_hz": call.phrase.notes,
            "offsets_ms": [0, call.phrase.offset_ms(1), call.phrase.offset_ms(2)],
            "favorable_return_count":fixture.memory.waymarks.visits(fixture.sender.individual_id, 1),
            "acceptances": accepted, "unfamiliar_accepted": newcomer,
        }));
    }
    std::fs::write(
        dir.join("chorus-receipt.json"),
        serde_json::json!({"schema":"noema.chorus-receipt.v1", "runs":runs}).to_string(),
    )
}

pub(crate) async fn capture_panel(path: &str) {
    assert!(!Path::new(path).exists(), "Use a new capture path");
    let size = vec2(screen_width(), screen_height());
    let mut f = Fixture::new(vec2(size.x * 0.49, size.y * 0.52));
    f.prime();
    let audio = SoundEngine::disconnected(0., true);
    let calls = (0..36).filter_map(|_| f.dwell_step(&audio)).count();
    assert_eq!(calls, 1);
    assert_eq!(f.accept(), (1, false));
    let settings = AppSettings::default();
    let mut lex = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lex);
    let view = View {
        min: Vec2::ZERO,
        max: size,
        scale: 1.,
    };
    let draw = || {
        clear_background(Color::from_rgba(11, 8, 22, 255));
        let left = size.x * 0.08;
        let violet = Color::from_rgba(218, 193, 255, 255);
        draw_text(
            "AETERNA / WAYSTONE CHORUS",
            left,
            size.y * 0.13,
            35.,
            violet,
        );
        draw_text(
            "The tone is an invitation. Experience decides what it means.",
            left,
            size.y * 0.20,
            23.,
            LIGHTGRAY,
        );
        f.forest.draw(view, 0., &f.memory);
        crate::sound_scope::draw_world(&f.floor, view);
        for c in [&f.sender, &f.listener, &f.newcomer] {
            crate::render::draw_crawler_view(c, &web, &settings, false, Some(view));
        }
        draw_text(
            "1 corroborated receipt   /   1 unfamiliar listener did not accept",
            left,
            size.y * 0.85,
            23.,
            violet,
        );
        draw_text(
            "NATIVE RENDER / PLACED DWELL STUDY",
            left,
            size.y * 0.92,
            16.,
            GRAY,
        );
    };
    draw();
    next_frame().await;
    draw();
    let pixels = get_screen_data();
    let p = (f.site - vec2(110., 80.)).max(Vec2::ZERO);
    let q = (f.site + vec2(210., 100.)).min(size);
    let lit = (p.y as u32..q.y as u32)
        .flat_map(|y| (p.x as u32..q.x as u32).map(move |x| (x, y)))
        .filter(|&(x, y)| pixels.get_pixel(x, y).r > 0.22)
        .count();
    assert!(lit > 120, "Study geometry was not rendered");
    pixels.export_png(path);
}
