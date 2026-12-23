use crate::audio::{NodeSoundKind, SoundEngine};
use crate::individual::IndividualId;
use crate::lexicon::LexiconEngine;
use crate::marginalia::{Claim as SurveyClaim, Neighbors};
use crate::persistence::unix_timestamp_now;
use crate::refrain::Refrain;
use crate::wayfinder::Lead;
use crate::web::{KnowledgeWeb, WordState, WordStyle};
use ::rand::Rng;
use macroquad::prelude::{is_mouse_button_down, MouseButton, Vec2 as MqVec2};
use noema_core::behavior::{approach_edge, Intent, Opportunity};
use noema_core::dialogue::{EarMemory, Echo};
use noema_core::ear_field::{self, Reception};
use noema_core::experience::{Archive, Journal};
use noema_core::motor_pulse::MotorPulse;
use noema_core::nerve::ChamberNerve;
use noema_core::phoneme::{self, Cue, Heard};
use noema_core::propulsion::Propulsion;
use noema_core::rhythm::{self, Cadence, Listening};
use noema_core::temperament::{AuditoryContext, TinyBrain, HIDDEN};
use noema_core::trust::{Claim, TrialStep, VoiceTrial, VoiceTrust};
use noema_core::turn_floor::TurnFloor;
use noema_core::{
    BodyRig, CapabilityKind, Genome, OrganismProfile, SpecimenBundle, Vec2 as CoreVec2,
    FOUNDING_CATALOG_COUNT,
};
use std::sync::atomic::{AtomicU64, Ordering};

pub const TOTAL_CATALOG_SPECIMENS: usize = FOUNDING_CATALOG_COUNT as usize;

#[inline]
pub fn to_mq(v: CoreVec2) -> MqVec2 {
    MqVec2::new(v.x, v.y)
}

#[inline]
pub fn to_core(v: MqVec2) -> CoreVec2 {
    CoreVec2::new(v.x, v.y)
}

#[derive(Clone, Debug)]
pub struct ActiveBeam {
    pub from: MqVec2,
    pub to: MqVec2,
    pub color: (f32, f32, f32),
    pub life: f32,
    pub max_life: f32,
    pub is_jagged_arc: bool,
}

#[derive(Clone, Debug)]
pub struct SilkStrand {
    pub a: MqVec2,
    pub b: MqVec2,
    pub color: (f32, f32, f32),
    pub life: f32,
    pub max_life: f32,
}

#[derive(Clone, Debug)]
pub struct SymbioticLink {
    pub from: MqVec2,
    pub to: MqVec2,
    pub color: (f32, f32, f32),
    pub life: f32,
    pub max_life: f32,
}

const SENSORY_SLOTS: usize =
    noema_core::morph::MAX_PHYSICAL_APPENDAGES * noema_core::expression::TERMINAL_EDGE_CAPACITY;

struct ChimeVisual {
    cue: Cue,
    chamber: usize,
    remaining: f32,
    gaps: [f32; 2],
    note: usize,
}

static NEXT_VOICE_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) type PeerPosition = (u64, MqVec2);

#[derive(Clone, Copy)]
struct PendingVoice {
    speaker: u64,
    individual: IndividualId,
    phrase: phoneme::Phrase,
    remaining: f32,
}

pub struct Crawler {
    pub(crate) sensory_light: [f32; SENSORY_SLOTS],
    pub(crate) organ_light:
        [f32; noema_core::morph::MAX_SEGMENTS * noema_core::resonance::MAX_ORGANS],
    pub(crate) wing_light: [f32; 24],
    pub instance_id: usize,
    pub genome: Genome,
    pub profile: OrganismProfile,
    pub rig: BodyRig,
    pub propulsion: Propulsion,
    landed: Vec<usize>,
    pub vel: MqVec2,
    target_pos: MqVec2,
    pub intent: Intent,
    brain: TinyBrain,
    pub(crate) nerve: ChamberNerve,
    pub(crate) motor_pulse: MotorPulse,
    brain_tick: u64,
    #[cfg(target_os = "android")]
    biosphere_pace: f32,
    #[cfg(target_os = "android")]
    biosphere_waypoint_live: bool,
    pub(crate) thought: [f32; HIDDEN],
    voice_id: u64,
    pub(crate) individual_id: IndividualId,
    pub(crate) reply_evidence: Refrain,
    claim_evidence: crate::witness::Witness,
    marginalia: crate::marginalia::Marginalia,
    ear_memory: EarMemory,
    last_speaker: Option<u64>,
    last_individual: Option<IndividualId>,
    trust: VoiceTrust,
    experience: Journal,
    pacing: Listening,
    pub(crate) heard_cadence: Option<Cadence>,
    voice_trials: [Option<(VoiceTrial, Option<IndividualId>)>; 3],
    lead: Option<Lead>,
    lead_revision: Option<u64>,
    pub(crate) used_lead: Option<(MqVec2, u64, f64)>,
    heard: Option<(Heard, f32)>,
    pending_chime: Option<ChimeVisual>,
    pending_hear: Option<PendingVoice>,
    pub(crate) last_reception: Option<(Reception, f32)>,
    pub(crate) last_call: Option<(Cue, f32)>,
    pub(crate) last_heard: Option<(Cue, f32)>,
    exchanges: u32,
    guided_for: f32,
    pub phase: f32,
    pub action_cooldown: f32,
    pub active_beams: Vec<ActiveBeam>,
    pub silk_strands: Vec<SilkStrand>,
    pub orbital_word_ids: Vec<usize>,
    pub symbiotic_links: Vec<SymbioticLink>,
    pub carrying_emblem_timer: f32,
    pub carried_emblem_title: Option<String>,
    pub encounter_cooldown: f32,
    wander_timer: f32,
    curiosity_flux: f32,
    vitality_flux: f32,
}

pub(crate) fn capture_minds(path: &std::path::Path) {
    use macroquad::prelude::*;
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let mut organisms: Vec<_> = [
        noema_core::microfauna::Form::Moth,
        noema_core::microfauna::Form::Ant,
        noema_core::microfauna::Form::Beetle,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, form)| {
        let g = form.generate(42 + i as u64 * 72);
        let profile = OrganismProfile::new_for_genome(&g, 1);
        Crawler::from_genome_and_profile(
            i + 1,
            g,
            profile,
            MqVec2::new((i as f32 - 1.) * 135., -35.),
        )
    })
    .collect();
    let mut targets = Vec::new();
    for c in &mut organisms {
        let head = c.head_pos();
        c.choose_waypoint(
            head,
            Some((0, head + MqVec2::new(76., 24.))),
            8.2,
            &web,
            true,
            (None, None),
        );
        targets.push(c.target_pos);
        assert!(c.thought.iter().any(|x| x.abs() > 0.001));
    }
    assert!(targets[0].distance(targets[1]) > 1. && targets[1].distance(targets[2]) > 1.);
    let (w, h) = (screen_width(), screen_height());
    clear_background(Color::new(0.018, 0.015, 0.037, 1.0));
    set_camera(&Camera2D {
        target: MqVec2::new(0., 0.),
        zoom: MqVec2::new(0.0020, 0.0020 * w / h.max(1.)),
        ..Default::default()
    });
    for (i, c) in organisms.iter().enumerate() {
        let start = c.head_pos();
        let target = start + ((c.target_pos - start).clamp_length_max(270.));
        let ink = Color::new(0.54, 0.82, 1., 0.55);
        for l in 0..11 {
            let a = start.lerp(target, l as f32 / 11.);
            let b = start.lerp(target, (l as f32 + 0.51) / 11.);
            draw_line(a.x, a.y, b.x, b.y, 1.4, ink);
        }
        draw_circle_lines(target.x, target.y, 10., 1.3, ink);
        crate::render::draw_crawler(c, &web, &crate::persistence::AppSettings::default(), i == 0);
    }
    set_default_camera();
    draw_text(
        "NOEMA / TINY BRAIN",
        24.,
        43.,
        27.,
        Color::new(0.80, 0.74, 1., 1.),
    );
    draw_text(
        "SAME HABITAT / THREE GENOME-DERIVED PATHS",
        25.,
        66.,
        15.,
        Color::new(0.75, 0.90, 1., 1.),
    );
    crate::render::draw_inspection_overlay(&organisms[0], w, h);
    get_screen_data().export_png(&path.to_string_lossy());
}

impl Crawler {
    pub fn from_catalog_id(specimen_id: usize, spawn_pos: MqVec2) -> Self {
        let clamped = specimen_id.clamp(1, TOTAL_CATALOG_SPECIMENS) as u16;
        let genome = Genome::from_founding_id(clamped);
        let profile = OrganismProfile::new_for_genome(&genome, unix_timestamp_now());
        Self::from_genome_and_profile(clamped as usize, genome, profile, spawn_pos)
    }

    pub fn from_seed(seed: u64, spawn_pos: MqVec2) -> Self {
        let genome = Genome::from_seed(seed);
        let profile = OrganismProfile::new_for_genome(&genome, unix_timestamp_now());
        Self::from_genome_and_profile((seed as usize).max(1), genome, profile, spawn_pos)
    }

    pub(crate) fn emerge(seed: u64, spawn_pos: MqVec2) -> Self {
        Self::from_microfauna(
            noema_core::microfauna::Form::for_emergence(seed),
            seed,
            spawn_pos,
        )
    }

    pub(crate) fn from_microfauna(
        form: noema_core::microfauna::Form,
        seed: u64,
        spawn_pos: MqVec2,
    ) -> Self {
        let genome = form.generate(seed);
        let profile = OrganismProfile::new_for_genome(&genome, unix_timestamp_now());
        Self::from_genome_and_profile((seed as usize).max(1), genome, profile, spawn_pos)
    }

    /// Emit an explicit form seed only when it reconstructs the entire genome.
    pub(crate) fn copy_seed(&self) -> String {
        if let Some(form) = noema_core::microfauna::Form::identify(&self.genome) {
            if form.generate(self.genome.seed) == self.genome {
                return format!("micro:{}:{}", form.label(), self.hex_seed());
            }
        }
        self.hex_seed()
    }

    pub(crate) fn descendant(
        parent: &Genome,
        mate: &Genome,
        child_seed: u64,
        link_cadence: bool,
        at: MqVec2,
    ) -> Option<Self> {
        let genome = if link_cadence {
            rhythm::crossbreed_linked_cadence(parent, mate, child_seed)?
        } else {
            Genome::crossbreed(parent, mate, child_seed)
        };
        let profile = OrganismProfile::new_for_genome(&genome, unix_timestamp_now());
        Some(Self::from_genome_and_profile(
            (child_seed as usize).max(1),
            genome,
            profile,
            at,
        ))
    }

    pub fn from_bundle(bundle: SpecimenBundle, spawn_pos: MqVec2) -> Self {
        let id = (bundle.genome.seed as usize).max(1);
        Self::from_genome_and_profile(id, bundle.genome, bundle.profile, spawn_pos)
    }

    pub fn from_active(active: crate::persistence::ActiveSpecimen, spawn_pos: MqVec2) -> Self {
        let mut specimen = Self::from_bundle(active.bundle, spawn_pos);
        if let Some(id) = active.individual_id {
            specimen.individual_id = id;
            specimen.reply_evidence = active.reply_evidence_v1;
            specimen.claim_evidence = active.claim_evidence_v1;
        }
        specimen
    }

    pub fn to_active(&self) -> crate::persistence::ActiveSpecimen {
        crate::persistence::ActiveSpecimen::new(
            self.to_bundle(),
            self.individual_id,
            self.reply_evidence.clone(),
            self.claim_evidence.clone(),
        )
    }

    pub fn from_genome_and_profile(
        instance_id: usize,
        genome: Genome,
        profile: OrganismProfile,
        spawn_pos: MqVec2,
    ) -> Self {
        let mut rig = BodyRig::from_genome(&genome, to_core(spawn_pos), profile.growth_stage);
        rig.enable_development(&genome);
        let propulsion = Propulsion::from_genome(&genome);
        let brain = TinyBrain::from_genome(&genome);
        Self {
            brain,
            nerve: ChamberNerve::default(),
            motor_pulse: MotorPulse::default(),
            brain_tick: 0,
            #[cfg(target_os = "android")]
            biosphere_pace: 1.,
            #[cfg(target_os = "android")]
            biosphere_waypoint_live: false,
            thought: [0.; HIDDEN],
            voice_id: NEXT_VOICE_ID.fetch_add(1, Ordering::Relaxed),
            individual_id: IndividualId::fresh(),
            reply_evidence: Refrain::default(),
            claim_evidence: crate::witness::Witness::default(),
            marginalia: crate::marginalia::Marginalia::default(),
            ear_memory: EarMemory::default(),
            last_speaker: None,
            last_individual: None,
            trust: VoiceTrust::default(),
            experience: Journal::default(),
            pacing: Listening::default(),
            heard_cadence: None,
            voice_trials: [None; 3],
            lead: None,
            lead_revision: None,
            used_lead: None,
            heard: None,
            pending_chime: None,
            pending_hear: None,
            last_reception: None,
            last_call: None,
            last_heard: None,
            exchanges: 0,
            organ_light: [0.0; noema_core::morph::MAX_SEGMENTS * noema_core::resonance::MAX_ORGANS],
            wing_light: [0.0; 24],
            sensory_light: [0.0; SENSORY_SLOTS],
            instance_id,
            genome,
            profile,
            rig,
            propulsion,
            landed: Vec::with_capacity(32),
            vel: MqVec2::ZERO,
            target_pos: spawn_pos + MqVec2::new(-80.0, 20.0),
            intent: Intent::Drift,
            guided_for: 0.0,
            phase: 0.0,
            action_cooldown: 0.35,
            active_beams: Vec::with_capacity(12),
            silk_strands: Vec::with_capacity(16),
            orbital_word_ids: Vec::with_capacity(8),
            symbiotic_links: Vec::with_capacity(6),
            carrying_emblem_timer: 0.0,
            carried_emblem_title: None,
            encounter_cooldown: 0.0,
            wander_timer: 1.5,
            curiosity_flux: 0.5,
            vitality_flux: 0.65,
        }
    }

    pub fn to_bundle(&self) -> SpecimenBundle {
        SpecimenBundle::new(self.genome.clone(), self.profile.clone())
    }

    pub fn display_name(&self) -> &str {
        self.profile.display_name(&self.genome)
    }

    pub fn hex_seed(&self) -> String {
        self.genome.hex_seed()
    }

    pub fn primary_rgb(&self) -> (f32, f32, f32) {
        let c = self.genome.palette.primary;
        (c[0], c[1], c[2])
    }

    pub fn secondary_rgb(&self) -> (f32, f32, f32) {
        let c = self.genome.palette.secondary;
        (c[0], c[1], c[2])
    }

    pub fn accent_rgb(&self) -> (f32, f32, f32) {
        let c = self.genome.palette.accent;
        (c[0], c[1], c[2])
    }

    pub fn glow_rgb(&self) -> (f32, f32, f32) {
        let c = self.genome.palette.glow;
        (c[0], c[1], c[2])
    }

    pub fn mood_curiosity(&self) -> f32 {
        ((self.profile.personality.curiosity + self.curiosity_flux) * 0.5).clamp(0.1, 1.0)
    }

    pub fn mood_vitality(&self) -> f32 {
        ((self.genome.anatomy.bioluminescence + self.vitality_flux) * 0.5).clamp(0.1, 1.0)
    }

    pub fn head_pos(&self) -> MqVec2 {
        to_mq(self.rig.head_pos())
    }

    pub fn centroid(&self) -> MqVec2 {
        to_mq(self.rig.centroid())
    }

    pub fn release_all_tethers(&mut self, web: &mut KnowledgeWeb) {
        for limb in &mut self.rig.limbs {
            if let Some(wid) = limb.tethered_word_id.take() {
                if let Some(word) = web.words.get_mut(wid) {
                    if matches!(word.state, WordState::Tethered { .. }) {
                        word.state = WordState::Plucked {
                            timer: 0.0,
                            max_life: 5.5,
                            filled_highlight: false,
                        };
                    }
                }
            }
        }
        self.orbital_word_ids.clear();
    }

    pub fn guide_to(&mut self, destination: MqVec2) {
        self.marginalia.cancel();
        self.lead = None;
        self.used_lead = None;
        if destination.is_finite() {
            self.target_pos = destination;
            self.intent = Intent::Guided;
            self.guided_for = Intent::Guided.dwell_seconds();
            self.wander_timer = 0.0;
        }
    }

    pub(crate) fn ecology_waypoint(&mut self, target: MqVec2, intent: Intent, dt: f32) {
        if self.autonomy_due(dt) && target.is_finite() && intent != Intent::Guided {
            self.target_pos = target;
            self.intent = intent;
            self.wander_timer = 1.45;
        }
    }

    /// Expose the same neural decision that moved the simulated actor in
    /// its existing anatomy and neural microscope. No saved genome or
    /// specimen state changes, and no display-only behaviour is fabricated.
    #[cfg(target_os = "android")]
    pub(crate) fn express_biosphere_instinct(
        &mut self,
        readout: noema_core::temperament::InstinctReadout,
    ) {
        let alert = readout.vigilance.max(readout.drive).clamp(0., 1.);
        if alert < 0.16 {
            return;
        }
        self.thought = readout.activation;
        self.nerve.impulse(0, alert * 0.73);
        if let Some(head) = self.rig.nodes.first_mut() {
            head.excite = head.excite.max(alert * 0.88);
        }
    }

    /// Survival routes interrupt autonomous wandering, never direct guidance.
    /// Pass None as soon as a tactic stops to discard its stale destination.
    #[cfg(target_os = "android")]
    pub(crate) fn biosphere_waypoint(&mut self, target: Option<MqVec2>) {
        if self.guided_for > 0. {
            self.biosphere_waypoint_live = false;
            return;
        }
        if let Some(destination) = target.filter(|p| p.is_finite()) {
            self.target_pos = destination;
            self.intent = Intent::Revisit;
            self.wander_timer = 0.20;
            self.biosphere_waypoint_live = true;
        } else if std::mem::take(&mut self.biosphere_waypoint_live) {
            self.target_pos = self.head_pos();
            self.intent = Intent::Drift;
            self.wander_timer = 0.;
        }
    }

    /// Temporary ecological stride bias, ignored while directly guided.
    /// Reset with None when the life system has no active tactic for this rig.
    #[cfg(target_os = "android")]
    pub(crate) fn set_biosphere_pace(&mut self, pace: Option<f32>) {
        self.biosphere_pace = pace
            .filter(|value| value.is_finite())
            .map_or(1., |value| value.clamp(0.35, 1.65));
    }

    fn light_note(&mut self, cue: Cue, chamber: usize, note: usize) {
        self.last_call = Some((cue, 2.8));
        if let Some(node) = self.rig.nodes.get_mut(chamber) {
            node.excite = 0.92;
        }
        let index = chamber * noema_core::resonance::MAX_ORGANS + note;
        if let Some(port) = self.organ_light.get_mut(index) {
            *port = 1.0;
        }
    }

    pub(crate) fn pulse_phrase(&mut self, cue: Cue, phrase: phoneme::Phrase, delay: f32) {
        let gaps = phrase.gaps().map(|ms| f32::from(ms) / 1000.);
        let mut pulse = ChimeVisual {
            cue,
            chamber: phrase.chamber,
            remaining: delay,
            gaps,
            note: 0,
        };
        if delay <= 0.0 {
            self.light_note(cue, phrase.chamber, 0);
            pulse.note = 1;
            pulse.remaining = gaps[0];
        }
        self.pending_chime = Some(pulse);
    }

    fn hear(&mut self, speaker: u64, phrase: phoneme::Phrase, dist: f32) -> Option<(Heard, Echo)> {
        self.hear_from(speaker, phrase, dist, None, None)
    }

    fn hear_from(
        &mut self,
        speaker: u64,
        phrase: phoneme::Phrase,
        dist: f32,
        position: Option<CoreVec2>,
        individual: Option<IndividualId>,
    ) -> Option<(Heard, Echo)> {
        let mut heard = Heard::from_notes(phrase.notes, dist)?;
        let reception =
            position.map_or_else(Reception::default, |p| ear_field::sample(&self.rig, p));
        heard.strength = (heard.strength * reception.gain).min(1.);
        self.last_reception = Some((reception, 2.8));
        if let Some(tip) = reception
            .chain
            .and_then(|i| self.rig.tendrils.get_mut(i))
            .and_then(|c| c.nodes.last_mut())
        {
            tip.excite = tip.excite.max(heard.strength);
        }
        self.experience.heard(speaker, phrase);
        self.heard_cadence = rhythm::classify(phrase.gaps());
        self.pacing.observe(phrase.gaps(), heard.strength);
        let motor = self.evidence_temper(speaker, individual, heard);
        self.motor_pulse.hear(phrase.gaps(), motor.strength);
        let echo =
            self.ear_memory
                .receive(speaker, heard, phrase.spacing_ms, self.profile.age_seconds);
        self.last_speaker = Some(speaker);
        self.last_individual = individual;
        if let Some(claim) = Claim::from_cue(heard.cue) {
            let duplicate = self
                .voice_trials
                .iter()
                .flatten()
                .any(|(probe, _)| probe.speaker == speaker && probe.claim == claim);
            if !duplicate {
                if let Some(slot) = self.voice_trials.iter_mut().find(|p| p.is_none()) {
                    *slot = Some((VoiceTrial::new(speaker, claim), individual));
                }
            }
        }
        self.thought = self.brain.listen(self.thought, heard, echo);
        self.nerve.impulse(reception.chamber, heard.strength * 0.78);
        self.heard = Some((heard, 2.6));
        self.last_heard = Some((heard.cue, 3.0));
        if self.guided_for <= 0.0 {
            self.wander_timer = self.wander_timer.min(0.45);
        }
        Some((heard, echo))
    }

    fn tick_signals(&mut self, dt: f32) {
        for shown in [&mut self.last_call, &mut self.last_heard] {
            if let Some((_, remaining)) = shown {
                *remaining -= dt;
                if *remaining <= 0.0 {
                    *shown = None;
                }
            }
        }
        if let Some((_, remaining)) = &mut self.heard {
            *remaining -= dt;
            if *remaining <= 0.0 {
                self.heard = None;
            }
        }
        if let Some((_, ttl)) = &mut self.last_reception {
            *ttl -= dt;
            if *ttl <= 0. {
                self.last_reception = None;
            }
        }
        if let Some(mut pulse) = self.pending_chime.take() {
            pulse.remaining -= dt;
            if pulse.remaining <= 0.0 {
                self.light_note(pulse.cue, pulse.chamber, pulse.note);
                if let Some(gap) = pulse.gaps.get(pulse.note) {
                    pulse.remaining += gap;
                }
                pulse.note += 1;
            }
            if pulse.note < 3 {
                self.pending_chime = Some(pulse);
            }
        }
    }

    /// A deferred reply carries a motif, not a frozen geometry sample.
    /// Re-resolve the exact caller when its last note arrives.
    fn tick_reception(&mut self, dt: f32, peers: &[PeerPosition]) {
        if !dt.is_finite() || dt <= 0. {
            return;
        }
        let Some(mut call) = self.pending_hear.take() else {
            return;
        };
        call.remaining -= dt;
        if call.remaining > 0. {
            self.pending_hear = Some(call);
            return;
        }
        let Some(&(_, source)) = peers.iter().find(|(id, _)| *id == call.speaker) else {
            return;
        };
        if self
            .hear_from(
                call.speaker,
                call.phrase,
                self.head_pos().distance(source),
                Some(to_core(source)),
                Some(call.individual),
            )
            .is_some()
        {
            self.reply_evidence.answered(
                self.individual_id,
                call.individual,
                self.profile.age_seconds,
            );
        }
    }

    fn ready_for_autonomy(&self) -> bool {
        self.guided_for <= 0.0 && self.wander_timer <= 0.0
    }

    pub(crate) fn begin_study_route(&mut self) {
        self.wander_timer = 0.;
    }

    pub(crate) fn committed_study_return(&self, at: MqVec2) -> bool {
        self.intent == Intent::Revisit && self.target_pos == at
    }

    pub(crate) fn autonomy_due(&self, next_dt: f32) -> bool {
        let step = next_dt.min(0.033);
        self.guided_for <= step && self.wander_timer <= step
    }

    pub(crate) fn thought_links(&self) -> [f32; HIDDEN] {
        self.brain.intent_wiring(self.intent)
    }

    pub(crate) fn voice_id(&self) -> u64 {
        self.voice_id
    }

    pub(crate) fn remembered_voice(&self) -> Echo {
        self.last_speaker.map_or(Echo::default(), |id| {
            self.ear_memory.recall(id, self.profile.age_seconds)
        })
    }

    pub(crate) fn voice_cadence(&self) -> Cadence {
        self.pacing.choose(&self.genome)
    }

    pub(crate) fn experience_archive(&self) -> Archive {
        self.experience.archive(&self.genome, unix_timestamp_now())
    }

    pub(crate) fn voice_evidence(
        &mut self,
        dt: f32,
        peers: &[PeerPosition],
        page_revision: Option<u64>,
    ) {
        if self.lead_revision != page_revision {
            self.voice_trials = [None; 3];
            self.lead = None;
            self.used_lead = None;
            self.lead_revision = page_revision;
        }
        self.tick_reception(dt, peers);
        for slot in &mut self.voice_trials {
            let Some((mut trial, individual)) = slot.take() else {
                continue;
            };
            let position = peers
                .iter()
                .find(|(id, _)| *id == trial.speaker)
                .map(|(_, p)| to_core(*p));
            match trial.advance(dt, position) {
                TrialStep::Pending => *slot = Some((trial, individual)),
                TrialStep::Cancelled => {}
                TrialStep::Measured(result) => {
                    self.trust.record(trial.speaker, trial.claim, result);
                    if let Some(peer) = individual {
                        self.claim_evidence.remember(
                            self.individual_id,
                            peer,
                            trial.claim,
                            result,
                            self.profile.age_seconds,
                        );
                    }
                    let estimate = if let Some(peer) = individual {
                        self.claim_evidence
                            .estimate(peer, trial.claim, self.profile.age_seconds)
                            .map_or(0.5, |e| e.0)
                    } else {
                        self.trust.estimate(trial.speaker, trial.claim)
                    };
                    self.experience
                        .evidence(trial.speaker, trial.claim == Claim::Invite, result);
                    if result && trial.claim == Claim::Invite && estimate > 0.58 {
                        if let Some((anchor, revision)) = trial.anchor().zip(page_revision) {
                            self.lead = Some(Lead {
                                anchor: to_mq(anchor),
                                page_revision: revision,
                                expires: self.profile.age_seconds + 5.0,
                            });
                            if self.guided_for <= 0. {
                                self.wander_timer = self.wander_timer.min(0.65);
                            }
                        }
                    }
                }
            }
        }
    }

    fn reliability(&self, voice: u64, who: Option<IndividualId>, claim: Claim) -> (f32, u8) {
        if let Some(who) = who {
            self.claim_evidence
                .estimate(who, claim, self.profile.age_seconds)
                .unwrap_or((0.5, 0))
        } else {
            (
                self.trust.estimate(voice, claim),
                self.trust.samples(voice, claim),
            )
        }
    }

    fn evidence_temper(&self, voice: u64, who: Option<IndividualId>, mut heard: Heard) -> Heard {
        if let Some(claim) = Claim::from_cue(heard.cue) {
            heard.strength *=
                ((self.reliability(voice, who, claim).0 - 0.20) / 0.60).clamp(0.05, 1.);
        }
        heard
    }

    pub(crate) fn heard_reliability(&self) -> Option<[(f32, u8); 2]> {
        let id = self.last_speaker?;
        Some(
            [Claim::Invite, Claim::Settle]
                .map(|key| self.reliability(id, self.last_individual, key)),
        )
    }

    fn choice_echo(&self, id: u64) -> Echo {
        self.trust
            .temper_echo(id, self.ear_memory.recall(id, self.profile.age_seconds))
    }

    pub(crate) fn preferred_peer(&self, peers: &[PeerPosition]) -> Option<PeerPosition> {
        let origin = self.head_pos();
        peers
            .iter()
            .copied()
            .filter(|(id, p)| *id != self.voice_id && origin.distance(*p) <= 460.)
            .min_by(|a, b| {
                let score = |&(id, pos): &PeerPosition| {
                    let echo = self.choice_echo(id);
                    origin.distance(pos)
                        - 86. * echo.familiarity
                        - 24. * echo.channels[Cue::Invite.index()]
                };
                score(a).total_cmp(&score(b))
            })
    }

    fn choose_waypoint(
        &mut self,
        head: MqVec2,
        peer: Option<PeerPosition>,
        current_speed: f32,
        web: &KnowledgeWeb,
        allowed: bool,
        navigation: (Option<Neighbors<'_>>, Option<MqVec2>),
    ) {
        let (claims, remembered_site) = navigation;
        self.marginalia.cancel();
        let len = if allowed { web.words.len() } else { 0 };
        let start = if len == 0 {
            0
        } else {
            (noema_core::SplitMix64::mix_u64(self.genome.seed ^ self.brain_tick) % len as u64)
                as usize
        };
        let familiar = (0..len.min(384))
            .map(|index| &web.words[(start + index) % len])
            .find(|word| {
                word.state == WordState::InPage
                    && !word.clean_word.is_empty()
                    && self
                        .profile
                        .favorite_words
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&word.clean_word))
            });
        let echo = peer
            .map(|(id, _)| id)
            .or(self.last_speaker)
            .map_or_else(Echo::default, |id| self.choice_echo(id));
        let choice = self.brain.choose_embodied(
            self.profile.age_seconds,
            self.profile.personality,
            Opportunity {
                words: len > 0,
                familiar: familiar.is_some(),
                familiar_landmark: remembered_site.is_some(),
                neighbor_distance: peer.map(|(_, pos)| head.distance(pos)),
                current_speed,
            },
            self.intent,
            self.brain_tick,
            (
                AuditoryContext {
                    heard: self.heard.map(|(mut cue, left)| {
                        cue.strength *= (left / 2.6).clamp(0.0, 1.0);
                        self.last_speaker.map_or(cue, |id| {
                            self.evidence_temper(id, self.last_individual, cue)
                        })
                    }),
                    echo,
                },
                self.nerve.level(0),
            ),
        );
        self.brain_tick = self.brain_tick.wrapping_add(1);
        self.thought = choice.hidden;
        self.intent = choice.intent;
        self.wander_timer = self.intent.dwell_seconds() * choice.dwell_scale;
        let heading = to_mq(choice.heading);
        self.target_pos = match self.intent {
            Intent::Revisit => familiar
                .map(|word| word.home_pos)
                .or(remembered_site)
                .unwrap_or(head),
            Intent::Explore if len > 0 => {
                if let Some((landmark, lead)) = self.lead.and_then(|l| {
                    l.target(web, head, self.profile.age_seconds)
                        .map(|w| (w.home_pos, l))
                }) {
                    self.used_lead =
                        Some((landmark, lead.page_revision, self.profile.age_seconds + 2.8));
                    self.lead = None;
                    self.target_pos = landmark;
                    return;
                }
                let suggested = head + heading * 270.;
                if let Some(target) = self.marginalia.choose(
                    web,
                    head,
                    suggested,
                    start,
                    self.profile.age_seconds,
                    self.brain_tick.is_multiple_of(4),
                    claims,
                ) {
                    self.target_pos = target;
                    return;
                }
                (0..len.min(96))
                    .map(|i| (start + i) % len)
                    .filter(|&i| {
                        !claims.is_some_and(|near| near.reserved(web.revision, i, head, false))
                    })
                    .map(|i| &web.words[i])
                    .filter(|word| word.state == WordState::InPage)
                    .min_by(|a, b| {
                        a.home_pos
                            .distance_squared(suggested)
                            .total_cmp(&b.home_pos.distance_squared(suggested))
                    })
                    .map_or(suggested, |word| word.home_pos + heading * 38.)
            }
            Intent::Socialize => peer.map_or(head, |(_, pos)| {
                to_mq(approach_edge(to_core(head), to_core(pos), self.genome.seed))
            }),
            Intent::Rest => head,
            _ => head + heading * MqVec2::new(335.0, 200.0),
        };
    }

    fn advance_nerve(&mut self, dt: f32) {
        self.nerve
            .advance(dt, self.rig.nodes.len(), &self.rig.links, self.thought[3]);
        let sensitivity = self
            .genome
            .morph
            .appendages
            .first()
            .map_or(0.54, |a| 0.45 + 0.55 * f32::from(a.speed) / 255.);
        let rhythmic =
            self.motor_pulse
                .step(dt, self.vel.length(), sensitivity, self.guided_for <= 0.);
        self.rig.set_motor_gain(self.nerve.motor_gain() * rhythmic);
        self.phase += dt * 3.3 * self.genome.speed_mul * self.rig.gait_gain();
    }

    fn voice_contacts(&mut self, audio: &SoundEngine, center_x: f32, half_w: f32) {
        let sparse = audio.sparse_contacts();
        for &i in &self.landed {
            let limb = &self.rig.limbs[i];
            let chamber = limb.node_idx;
            let residual = self.nerve.level(chamber);
            let reach = (limb.rest_reach / 130.).clamp(0., 1.);
            self.nerve.impulse(chamber, 0.42 + reach * 0.27);
            let pan = ((limb.foot_pos.x - center_x) / half_w.max(200.)).clamp(-0.9, 0.9);
            if audio.allow_soft_contact() {
                audio.play_genome_sound(
                    NodeSoundKind::Footstep,
                    &self.genome.sonic,
                    limb.pitch_idx,
                    pan,
                    (0.27 + self.vel.length() * 0.002 + residual * 0.23).clamp(0.27, 0.72)
                        * if sparse { 0.58 } else { 1. },
                );
            }
            if !sparse && i.is_multiple_of(2) && residual > 0.32 {
                if let Some(node) = self.rig.nodes.get(chamber) {
                    audio.play_genome_sound(
                        NodeSoundKind::SpineChamber,
                        &self.genome.sonic,
                        node.pitch_idx,
                        pan,
                        0.15 + residual * 0.18,
                    );
                }
            }
        }
    }

    pub(crate) fn survey_claim(&self, page: &KnowledgeWeb) -> Option<SurveyClaim> {
        if self.guided_for > 0. || self.intent != Intent::Explore {
            return None;
        }
        self.marginalia.claim(
            page,
            self.head_pos(),
            self.profile.age_seconds,
            self.individual_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        mouse_world: MqVec2,
        mouse_vel: MqVec2,
        is_focal: bool,
        web: &mut KnowledgeWeb,
        lexicon: &mut LexiconEngine,
        audio: &SoundEngine,
        camera_center: MqVec2,
        camera_half_width: f32,
        environment: noema_core::aetherium::shelter::MotionField,
        knowledge_interaction: bool,
        nearest_peer: Option<PeerPosition>,
        survey_claims: &[Option<SurveyClaim>],
        remembered_site: Option<MqVec2>,
    ) {
        let dt_c = dt.min(0.033);
        self.tick_signals(dt_c);
        let now_unix = unix_timestamp_now();
        self.profile.age_seconds += dt_c as f64;
        self.profile.last_seen_unix = now_unix;

        self.advance_nerve(dt_c);
        self.action_cooldown = (self.action_cooldown - dt_c).max(0.0);
        self.encounter_cooldown = (self.encounter_cooldown - dt_c).max(0.0);
        self.carrying_emblem_timer = (self.carrying_emblem_timer - dt_c).max(0.0);
        if self.carrying_emblem_timer <= 0.0 {
            self.carried_emblem_title = None;
        }
        self.wander_timer -= dt_c;
        self.guided_for = (self.guided_for - dt_c).max(0.0);

        for b in &mut self.active_beams {
            b.life += dt_c;
        }
        self.active_beams.retain(|b| b.life < b.max_life);

        for s in &mut self.silk_strands {
            s.life += dt_c;
        }
        self.silk_strands.retain(|s| s.life < s.max_life);

        for link in &mut self.symbiotic_links {
            link.life += dt_c;
        }
        self.symbiotic_links.retain(|l| l.life < l.max_life);

        let h_pos = self.head_pos();
        if is_focal && mouse_world.length_squared() > 1.0 && is_mouse_button_down(MouseButton::Left)
        {
            self.guide_to(mouse_world);
        }
        let near = Neighbors {
            owner: self.individual_id,
            claims: survey_claims,
        };
        if knowledge_interaction && self.guided_for <= 0. && self.intent == Intent::Explore {
            // Yield only a duplicate survey. Manual and Wayfinder routes have no claim.
            if let Some(target) = self.marginalia.yield_duplicate(
                web,
                h_pos,
                self.target_pos,
                self.profile.age_seconds,
                near,
            ) {
                self.target_pos = target;
            }
            self.marginalia.observe(
                web,
                h_pos,
                self.profile.age_seconds,
                &self.profile.favorite_words,
            );
        } else {
            self.marginalia.cancel();
        }
        if self.ready_for_autonomy() {
            self.choose_waypoint(
                h_pos,
                nearest_peer,
                environment.flow.length(),
                web,
                knowledge_interaction,
                (Some(near), remembered_site),
            );
        }

        let speed_mul = self.genome.speed_mul;
        #[cfg(target_os = "android")]
        let speed_mul = if self.guided_for > 0. {
            speed_mul
        } else {
            speed_mul * self.biosphere_pace
        };
        self.vel = to_mq(self.propulsion.steer(
            to_core(self.vel),
            to_core(self.target_pos - h_pos),
            self.phase,
            speed_mul,
            dt_c,
        ));

        self.rig.update_kinematics_into(
            &self.genome,
            dt_c,
            self.phase,
            environment.transport(to_core(self.vel)),
            self.profile.growth_stage,
            &mut self.landed,
        );

        let pan_head =
            ((h_pos.x - camera_center.x) / camera_half_width.max(200.0)).clamp(-0.9, 0.9);
        self.voice_contacts(audio, camera_center.x, camera_half_width);
        for &l_idx in &self.landed {
            let limb = &self.rig.limbs[l_idx];
            if self
                .genome
                .has_capability(CapabilityKind::CymaticSculptor)
                .is_some()
                && l_idx.is_multiple_of(2)
            {
                web.spawn_shockwave(to_mq(limb.foot_pos), 44.0, self.primary_rgb());
            }
        }

        if knowledge_interaction {
            // Shadow carve under body nodes
            for node in &self.rig.nodes {
                let n_pos = to_mq(node.pos);
                let shadow_rad = (node.width * 2.2).max(58.0);
                for w in &mut web.words {
                    if w.state == WordState::InPage {
                        let d = w.pos.distance(n_pos);
                        if d < shadow_rad {
                            let carve = (1.0 - d / shadow_rad).powf(1.2);
                            if carve > w.shadow_carve {
                                w.shadow_carve = carve;
                            }
                        }
                    }
                }
            }

            // Update limb tethers
            let mut rng = ::rand::thread_rng();
            for l_idx in 0..self.rig.limbs.len() {
                let Some(wid) = self.rig.limbs[l_idx].tethered_word_id else {
                    continue;
                };
                self.rig.limbs[l_idx].tether_timer += dt_c;
                let foot = to_mq(self.rig.limbs[l_idx].foot_pos);
                let node_ang = self.rig.nodes[self.rig.limbs[l_idx].node_idx].angle;
                let fwd = MqVec2::new(node_ang.cos(), node_ang.sin());
                let right = MqVec2::new(-fwd.y, fwd.x);
                let side = self.rig.limbs[l_idx].side;

                if wid < web.words.len() {
                    let target_hold = foot + right * (side * 22.0);
                    web.words[wid].pos =
                        web.words[wid].pos.lerp(target_hold, (dt_c * 9.0).min(1.0));
                    web.words[wid].angle = (self.phase * 1.5 + l_idx as f32).sin() * 0.36;

                    if self.rig.limbs[l_idx].tether_timer > 1.7 {
                        let fling_dir = right * side + fwd * rng.gen_range(-0.6_f32..0.6_f32);
                        web.words[wid].vel =
                            fling_dir.normalize_or_zero() * rng.gen_range(65.0_f32..140.0_f32);
                        web.words[wid].ang_vel = rng.gen_range(-2.2_f32..2.2_f32);
                        web.words[wid].state = WordState::Plucked {
                            timer: 0.0,
                            max_life: rng.gen_range(5.5_f32..8.5_f32),
                            filled_highlight: rng.gen_bool(0.28),
                        };
                        let absorbed = web.words[wid].clean_word.clone();
                        lexicon.absorb_plucked_word(&mut rng, &absorbed);
                        self.profile.record_word(&absorbed, now_unix);
                        self.rig.limbs[l_idx].tethered_word_id = None;
                    }
                } else {
                    self.rig.limbs[l_idx].tethered_word_id = None;
                }
            }

            // Execute modular composable capabilities
            self.update_capabilities(dt_c, pan_head, web, lexicon, audio, now_unix);
        }

        // Tactile pointer brushing
        let mouse_speed = mouse_vel.length();
        let brush_intensity = (0.35 + mouse_speed * 0.0025).clamp(0.35, 1.45);
        let pan_mouse =
            ((mouse_world.x - camera_center.x) / camera_half_width.max(200.0)).clamp(-0.9, 0.9);
        let mouse_c = to_core(mouse_world);
        let mouse_vel_c = to_core(mouse_vel);

        let micro = noema_core::microfauna::Form::identify(&self.genome);
        let chamber_played = micro.and_then(|form| {
            let stroke = noema_core::resonance::BrushStroke::new(
                mouse_c - mouse_vel_c * dt.max(0.001),
                mouse_c,
            );
            self.play_resonators(form, stroke, dt_c, pan_mouse, brush_intensity, audio)
        });
        for (s_i, node) in self.rig.nodes.iter_mut().enumerate() {
            let hit_r = (node.width * 0.55).max(16.0);
            if chamber_played != Some(s_i)
                && node.pos.distance(mouse_c) < hit_r
                && node.excite < 0.45
            {
                node.excite = 1.0;
                node.pos += mouse_vel_c * 0.015;
                let kind = if s_i == 0 {
                    NodeSoundKind::OcularCore
                } else {
                    NodeSoundKind::SpineChamber
                };
                audio.play_genome_sound(
                    kind,
                    &self.genome.sonic,
                    node.pitch_idx,
                    pan_mouse,
                    brush_intensity,
                );
            }
        }

        for limb in &mut self.rig.limbs {
            if limb.knee_pos.distance(mouse_c) < 16.0 && limb.excite_knee < 0.45 {
                limb.excite_knee = 1.0;
                limb.touch_offset += mouse_vel_c * 0.025 + CoreVec2::new(0.0, limb.side * 8.0);
                audio.play_genome_sound(
                    NodeSoundKind::LegJoint,
                    &self.genome.sonic,
                    limb.pitch_idx,
                    pan_mouse,
                    brush_intensity,
                );
            }
            if micro.is_some() && limb.ankle_pos.distance(mouse_c) < 8.0 && limb.excite_ankle < 0.45
            {
                limb.excite_ankle = 1.0;
                audio.play_genome_sound(
                    NodeSoundKind::LegJoint,
                    &self.genome.sonic,
                    limb.pitch_idx + 11,
                    pan_mouse,
                    brush_intensity * 0.8,
                );
            }
            if limb.foot_pos.distance(mouse_c) < 16.0 && limb.excite_foot < 0.45 {
                limb.excite_foot = 1.0;
                audio.play_genome_sound(
                    NodeSoundKind::LegJoint,
                    &self.genome.sonic,
                    (limb.pitch_idx + 5) % 16,
                    pan_mouse,
                    brush_intensity,
                );
            }
        }

        for tent in &mut self.rig.tendrils {
            for node in &mut tent.nodes {
                if node.pos.distance(mouse_c) < 16.0 && node.excite < 0.45 {
                    node.excite = 1.0;
                    node.vel += mouse_vel_c * 0.4;
                    audio.play_genome_sound(
                        NodeSoundKind::TentacleBead,
                        &self.genome.sonic,
                        node.pitch_idx,
                        pan_mouse,
                        brush_intensity,
                    );
                }
            }
        }

        self.curiosity_flux = (self.phase * 0.25).sin() * 0.25 + 0.6;
        self.vitality_flux = (self.phase * 0.35 + 1.1).cos() * 0.25 + 0.65;
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_resonators(
        &mut self,
        form: noema_core::microfauna::Form,
        stroke: noema_core::resonance::BrushStroke,
        dt: f32,
        pan: f32,
        pressure: f32,
        audio: &SoundEngine,
    ) -> Option<usize> {
        use noema_core::{morph::AppendageClass, resonance};
        for level in self
            .organ_light
            .iter_mut()
            .chain(&mut self.wing_light)
            .chain(&mut self.sensory_light)
        {
            *level = (*level - dt * 3.1).max(0.0);
        }
        let mut closest = None;
        for (i, (node, gene)) in self
            .rig
            .nodes
            .iter()
            .zip(&self.genome.morph.segments)
            .enumerate()
        {
            let (organs, count) = resonance::chambers(node, gene, i, self.phase);
            for (j, organ) in organs.into_iter().take(count).enumerate() {
                if let Some(score) = stroke.score(organ.at, (organ.radius * 0.76).max(2.6)) {
                    if closest
                        .as_ref()
                        .is_none_or(|(_, _, _, other)| resonance::better_contact(score, *other))
                    {
                        closest = Some((i, j, organ, score));
                    }
                }
            }
        }
        if let Some((i, j, note, _)) = closest {
            let slot = i * resonance::MAX_ORGANS + j;
            if self.organ_light[slot] < 0.40 {
                self.organ_light[slot] = 1.0;
                let sound = [
                    NodeSoundKind::ResonantKey,
                    NodeSoundKind::DigitalTick,
                    NodeSoundKind::OcularCore,
                ][note.voice];
                audio.play_genome_sound(
                    sound,
                    &self.genome.sonic,
                    note.pitch,
                    pan,
                    pressure * 0.72,
                );
            }
        } else {
            let mut wing = None;
            for (j, gene) in self
                .genome
                .morph
                .appendages
                .iter()
                .filter(|g| g.class() == AppendageClass::Flap)
                .take(4)
                .enumerate()
            {
                let Some(node) = self.rig.nodes.get(gene.segment as usize) else {
                    continue;
                };
                for left in [true, false] {
                    let frame =
                        resonance::foil(node, gene, self.phase, left, resonance::foil_aspect(form));
                    for (k, at) in resonance::wing_notes(frame).into_iter().enumerate() {
                        let id = j * 6 + usize::from(!left) * 3 + k;
                        if let Some(score) = stroke.score(at, 7.0) {
                            if wing.as_ref().is_none_or(|(_, _, other)| {
                                resonance::better_contact(score, *other)
                            }) {
                                wing = Some((
                                    id,
                                    (j * 7 + k * 5 + usize::from(!left) * 2) % 24,
                                    score,
                                ));
                            }
                        }
                    }
                }
            }
            if let Some((id, pitch, _)) = wing {
                if self.wing_light[id] < 0.40 {
                    self.wing_light[id] = 1.0;
                    audio.play_genome_sound(
                        NodeSoundKind::MembraneTone,
                        &self.genome.sonic,
                        pitch,
                        pan,
                        pressure * 0.62,
                    );
                }
            } else {
                self.play_sensory_tips(stroke, pan, pressure, audio);
            }
        }
        closest.map(|(node, _, _, _)| node)
    }

    fn play_sensory_tips(
        &mut self,
        stroke: noema_core::resonance::BrushStroke,
        pan: f32,
        pressure: f32,
        audio: &SoundEngine,
    ) {
        use noema_core::{expression::TERMINAL_EDGE_CAPACITY, resonance};
        let mut selected = None;
        for (i, (chain, gene)) in self
            .rig
            .tendrils
            .iter()
            .zip(resonance::chain_genes(&self.genome))
            .enumerate()
        {
            let Some(crown) = resonance::sensory_crown(chain, gene, self.phase) else {
                continue;
            };
            for (j, edge) in crown.edges().iter().enumerate() {
                let Some(tip) = resonance::sensory_tip(edge, gene, i, j, self.phase) else {
                    continue;
                };
                if let Some(score) = stroke.score(tip.at, tip.radius) {
                    if selected
                        .as_ref()
                        .is_none_or(|(_, _, other)| resonance::better_contact(score, *other))
                    {
                        selected = Some((i * TERMINAL_EDGE_CAPACITY + j, tip, score));
                    }
                }
            }
        }
        if let Some((slot, tip, _)) = selected {
            if let Some(level) = self
                .sensory_light
                .get_mut(slot)
                .filter(|level| **level < 0.40)
            {
                *level = 1.0;
                let voice = [
                    NodeSoundKind::DigitalTick,
                    NodeSoundKind::ResonantKey,
                    NodeSoundKind::MembraneTone,
                ][tip.voice];
                audio.play_genome_sound(voice, &self.genome.sonic, tip.pitch, pan, pressure * 0.54);
            }
        }
    }

    fn update_capabilities(
        &mut self,
        dt_c: f32,
        pan_head: f32,
        web: &mut KnowledgeWeb,
        lexicon: &mut LexiconEngine,
        audio: &SoundEngine,
        now_unix: u64,
    ) {
        let mut rng = ::rand::thread_rng();
        let h_pos = self.head_pos();
        let center = self.centroid();
        let primary = self.primary_rgb();
        let secondary = self.secondary_rgb();
        let accent = self.accent_rgb();

        // Continuous orbital attraction if the organism holds OrbitalAttractor
        if let Some(aff) = self.genome.has_capability(CapabilityKind::OrbitalAttractor) {
            self.orbital_word_ids.retain(|&wid| {
                wid < web.words.len() && matches!(web.words[wid].state, WordState::Plucked { .. })
            });

            if self.orbital_word_ids.len() < 4 && self.action_cooldown <= 0.0 && rng.gen_bool(0.35)
            {
                for (i, w) in web.words.iter_mut().enumerate() {
                    if w.state == WordState::InPage
                        && w.style != WordStyle::SectionHeader
                        && w.pos.distance(center) < 115.0 * aff.max(0.6)
                    {
                        w.chip_rgb = if i.is_multiple_of(2) {
                            primary
                        } else {
                            secondary
                        };
                        w.state = WordState::Plucked {
                            timer: 0.0,
                            max_life: 7.5,
                            filled_highlight: i.is_multiple_of(4),
                        };
                        let clean = w.clean_word.clone();
                        lexicon.absorb_plucked_word(&mut rng, &clean);
                        self.profile.record_word(&clean, now_unix);
                        self.orbital_word_ids.push(i);
                        self.action_cooldown = 0.22;
                        audio.play_genome_sound(
                            NodeSoundKind::TentacleBead,
                            &self.genome.sonic,
                            i % 16,
                            pan_head,
                            0.72,
                        );
                        break;
                    }
                }
            }

            for &wid in &self.orbital_word_ids {
                let w = &mut web.words[wid];
                let d = w.pos.distance(center).max(12.0);
                if d < 220.0 {
                    let to_c = (center - w.pos) / d;
                    let tangent = MqVec2::new(-to_c.y, to_c.x);
                    let orbit_force = tangent * 230.0 + to_c * ((d - 84.0) * 3.4);
                    w.vel = w.vel.lerp(orbit_force, (dt_c * 4.5).min(1.0));
                    w.angle = tangent.y.atan2(tangent.x);
                }
            }
        }

        if self.action_cooldown > 0.0 {
            return;
        }

        // Cycle through modular capabilities probabilistically weighted by affinity
        let cap_idx = rng.gen_range(0..self.genome.capabilities.len());
        let cap = self.genome.capabilities[cap_idx];
        if !rng.gen_bool((cap.affinity as f64).clamp(0.2, 0.95)) {
            self.action_cooldown = 0.14;
            return;
        }

        match cap.kind {
            CapabilityKind::WordPlucker => {
                let mut burst_pos = None;
                for (i, w) in web.words.iter_mut().enumerate() {
                    if w.state == WordState::InPage
                        && w.style != WordStyle::SectionHeader
                        && w.pos.distance(h_pos) < 88.0
                    {
                        let push = (w.pos - h_pos).normalize_or_zero();
                        w.vel = push * rng.gen_range(120.0_f32..240.0_f32) + self.vel * 0.35;
                        w.ang_vel = rng.gen_range(-3.8_f32..3.8_f32);
                        w.chip_rgb = accent;
                        w.state = WordState::Plucked {
                            timer: 0.0,
                            max_life: rng.gen_range(4.5_f32..7.5_f32),
                            filled_highlight: rng.gen_bool(0.35),
                        };
                        let clean = w.clean_word.clone();
                        lexicon.absorb_plucked_word(&mut rng, &clean);
                        self.profile.record_word(&clean, now_unix);
                        burst_pos = Some((i, w.pos));
                        self.action_cooldown = 0.28;
                        break;
                    }
                }
                if let Some((i, b_pos)) = burst_pos {
                    web.spawn_burst(b_pos, accent, 8, 130.0);
                    audio.play_genome_sound(
                        NodeSoundKind::WordShatter,
                        &self.genome.sonic,
                        i % 16,
                        pan_head,
                        0.85,
                    );
                }
            }
            CapabilityKind::SilkWeaver => {
                // Anchor luminous silk strands across nearby words or limb tips
                let mut candidates = Vec::new();
                for w in &web.words {
                    if w.state == WordState::InPage && w.pos.distance(center) < 170.0 {
                        candidates.push(w.pos);
                        if candidates.len() >= 6 {
                            break;
                        }
                    }
                }
                if candidates.len() >= 2 && self.silk_strands.len() < 16 {
                    let a = candidates[rng.gen_range(0..candidates.len())];
                    let b = candidates[rng.gen_range(0..candidates.len())];
                    if a.distance(b) > 22.0 {
                        self.silk_strands.push(SilkStrand {
                            a,
                            b,
                            color: secondary,
                            life: 0.0,
                            max_life: 5.5,
                        });
                    }
                }
                // Also tether a word to a free limb if available
                for (l_idx, limb) in self.rig.limbs.iter_mut().enumerate() {
                    if limb.tethered_word_id.is_some() {
                        continue;
                    }
                    let foot = to_mq(limb.foot_pos);
                    for (w_i, w) in web.words.iter_mut().enumerate() {
                        if w.state == WordState::InPage
                            && w.style != WordStyle::SectionHeader
                            && w.pos.distance(foot) < 42.0
                        {
                            w.chip_rgb = primary;
                            w.state = WordState::Tethered {
                                crawler_id: self.instance_id,
                                limb_idx: l_idx,
                            };
                            limb.tethered_word_id = Some(w_i);
                            limb.tether_timer = 0.0;
                            limb.excite_foot = 1.0;
                            audio.play_genome_sound(
                                NodeSoundKind::TentacleBead,
                                &self.genome.sonic,
                                w_i % 16,
                                pan_head,
                                0.78,
                            );
                            break;
                        }
                    }
                    if limb.tethered_word_id.is_some() {
                        break;
                    }
                }
                self.action_cooldown = 0.30;
            }
            CapabilityKind::ArcResonator => {
                let count = web.words.len();
                for w_i in 0..count {
                    if web.words[w_i].state == WordState::InPage
                        && web.words[w_i].style == WordStyle::BodyText
                        && web.words[w_i].pos.distance(h_pos) < 145.0
                        && rng.gen_bool(0.32)
                    {
                        let w_pos = web.words[w_i].pos;
                        let prev_w = if w_i >= 1 {
                            Some(web.words[w_i - 1].text.as_str())
                        } else {
                            None
                        };
                        let pp_w = if w_i >= 2 {
                            Some(web.words[w_i - 2].text.as_str())
                        } else {
                            None
                        };
                        let curr_w = web.words[w_i].text.clone();
                        let mutated =
                            lexicon.mutate_word_in_context(&mut rng, pp_w, prev_w, &curr_w);
                        let word = &mut web.words[w_i];
                        word.text = mutated;
                        word.clean_word = word
                            .text
                            .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
                            .to_string();
                        word.width =
                            (word.text.chars().count() as f32 * word.font_size * 0.49).max(12.0);
                        word.link_target = None;
                        word.mutate_flash = 1.0;

                        self.active_beams.push(ActiveBeam {
                            from: h_pos,
                            to: w_pos,
                            color: secondary,
                            life: 0.0,
                            max_life: 0.22,
                            is_jagged_arc: true,
                        });
                        web.spawn_burst(w_pos, secondary, 8, 120.0);
                        audio.play_genome_sound(
                            NodeSoundKind::ArcZap,
                            &self.genome.sonic,
                            w_i % 16,
                            pan_head,
                            0.8,
                        );
                        self.action_cooldown = 0.26;
                        break;
                    }
                }
            }
            CapabilityKind::ThermalEtcher => {
                let mut hit_info: Option<(usize, MqVec2, bool)> = None;
                for (i, w) in web.words.iter_mut().enumerate() {
                    if w.state == WordState::InPage
                        && w.style != WordStyle::SectionHeader
                        && w.pos.distance(h_pos) > 35.0
                        && w.pos.distance(h_pos) < 200.0
                        && rng.gen_bool(0.28)
                    {
                        let w_pos = w.pos;
                        w.heat += 0.65;
                        self.rig.nodes[0].excite = 1.0;
                        self.active_beams.push(ActiveBeam {
                            from: h_pos,
                            to: w_pos,
                            color: accent,
                            life: 0.0,
                            max_life: 0.26,
                            is_jagged_arc: false,
                        });
                        let vaporized = w.heat >= 1.0;
                        if vaporized {
                            let clean = w.clean_word.clone();
                            lexicon.absorb_plucked_word(&mut rng, &clean);
                            self.profile.record_word(&clean, now_unix);
                            w.state = WordState::Vaporized {
                                timer: 0.0,
                                respawn_time: rng.gen_range(8.0_f32..14.0_f32),
                            };
                        }
                        hit_info = Some((i, w_pos, vaporized));
                        self.action_cooldown = 0.34;
                        break;
                    }
                }
                if let Some((i, w_pos, vaporized)) = hit_info {
                    web.spawn_burst(w_pos, accent, 12, 160.0);
                    if vaporized {
                        web.spawn_shockwave(w_pos, 46.0, accent);
                    }
                    audio.play_genome_sound(
                        NodeSoundKind::LaserBeam,
                        &self.genome.sonic,
                        i % 16,
                        pan_head,
                        0.9,
                    );
                }
            }
            CapabilityKind::CymaticSculptor => {
                web.spawn_shockwave(center, 68.0, primary);
                for w in &mut web.words {
                    if w.state == WordState::InPage && w.pos.distance(center) < 95.0 {
                        w.box_excite = 0.9;
                        w.chip_rgb = primary;
                        w.tether_anchor = Some(center);
                    }
                }
                audio.play_genome_sound(
                    NodeSoundKind::SpineChamber,
                    &self.genome.sonic,
                    0,
                    pan_head,
                    0.75,
                );
                self.action_cooldown = 0.45;
            }
            CapabilityKind::ImageCarrier | CapabilityKind::HyperlinkExplorer => {
                // Highlight and carry a conceptual emblem/link badge from nearby link tokens
                for (i, w) in web.words.iter_mut().enumerate() {
                    if w.state == WordState::InPage
                        && (w.style == WordStyle::Hyperlink || w.style == WordStyle::SemanticAccent)
                        && w.pos.distance(h_pos) < 165.0
                    {
                        w.box_excite = 1.0;
                        w.box_filled = true;
                        w.chip_rgb = accent;
                        w.tether_anchor = Some(h_pos);
                        self.carried_emblem_title = Some(w.clean_word.clone());
                        self.carrying_emblem_timer = 3.8;
                        audio.play_genome_sound(
                            NodeSoundKind::OcularCore,
                            &self.genome.sonic,
                            i % 16,
                            pan_head,
                            0.7,
                        );
                        self.action_cooldown = 0.55;
                        break;
                    }
                }
            }
            CapabilityKind::OrbitalAttractor | CapabilityKind::SymbioticCommunicator => {
                self.action_cooldown = 0.25;
            }
        }
    }
}

/// A short-lived, reciprocal meeting influence. It is distinct from
/// claim trust and never saved with a genome or copied to descendants.
#[derive(Clone, Copy)]
pub(crate) struct AccordLink {
    pub a: MqVec2,
    pub b: MqVec2,
    pub strength: f32,
    pub clearance: f32,
}

pub(crate) fn advance_accord(crawlers: &mut [Crawler], dt: f32) -> [Option<AccordLink>; 8] {
    let mut links = [None; 8];
    if !dt.is_finite() || dt <= 0. {
        return links;
    }
    let n = crawlers.len().min(links.len());
    let active = |c: &Crawler| c.intent == Intent::Socialize && c.guided_for <= 0.;
    let mut picks: [Option<(usize, f32)>; 8] = [None; 8];
    for a in 0..n {
        for b in a + 1..n {
            let (one, two) = (&crawlers[a], &crawlers[b]);
            let d = one.head_pos().distance(two.head_pos());
            if !active(one) || !active(two) || !(128. ..=310.).contains(&d) {
                continue;
            }
            let echo = |c: &Crawler, peer| c.ear_memory.recall(peer, c.profile.age_seconds);
            let (left, right) = (echo(one, two.voice_id), echo(two, one.voice_id));
            let live = left.familiarity.min(right.familiarity);
            let durable = one
                .reply_evidence
                .strength(two.individual_id, one.profile.age_seconds)
                .min(
                    two.reply_evidence
                        .strength(one.individual_id, two.profile.age_seconds),
                );
            let strength = live.max(durable);
            if strength <= 0.22 {
                continue;
            }
            for (from, to) in [(a, b), (b, a)] {
                if picks[from].is_none_or(|(prev, old)| {
                    strength > old
                        || (strength == old
                            && crawlers[to].individual_id < crawlers[prev].individual_id)
                }) {
                    picks[from] = Some((to, strength));
                }
            }
        }
    }
    let scale = 36. * dt.min(0.033);
    for a in 0..n {
        let Some((b, strength)) = picks[a] else {
            continue;
        };
        if b <= a || !picks[b].is_some_and(|(target, _)| target == a) {
            continue;
        }
        let head_a = crawlers[a].head_pos();
        let head_b = crawlers[b].head_pos();
        let delta = head_b - head_a;
        let clearance = crawlers[..n]
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != a && *i != b)
            .map(|(_, bystander)| corridor_clearance(head_a, head_b, bystander.head_pos()))
            .fold(1.0_f32, f32::min);
        let correction = harbor_pull(
            delta,
            crawlers[a].vel,
            crawlers[b].vel,
            scale * clearance,
            strength,
        );
        if correction == MqVec2::ZERO {
            continue;
        }
        crawlers[a].vel += correction;
        crawlers[b].vel -= correction;
        links[a] = Some(AccordLink {
            a: head_a,
            b: head_b,
            strength,
            clearance,
        });
    }
    links
}

/// Solved-head clearance from a finite meeting segment, not a collision system.
fn corridor_clearance(a: MqVec2, b: MqVec2, other: MqVec2) -> f32 {
    let route = b - a;
    let length_sq = route.length_squared();
    if !length_sq.is_finite() || length_sq <= 0. || !other.is_finite() {
        return 0.;
    }
    let fraction = ((other - a).dot(route) / length_sq).clamp(0., 1.);
    let distance = (other - (a + route * fraction)).length();
    if !distance.is_finite() {
        return 0.;
    }
    let t = ((distance - 24.) / 72.).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Only budget the inward impulse Accord adds. Existing motion is not braked,
/// and other steering and collision systems still own the world trajectory.
fn harbor_pull(delta: MqVec2, left: MqVec2, right: MqVec2, scale: f32, strength: f32) -> MqVec2 {
    let gap = delta.length();
    if !(128. ..=310.).contains(&gap) || !left.is_finite() || !right.is_finite() {
        return MqVec2::ZERO;
    }
    let axis = delta / gap;
    let approach = (left - right).dot(axis);
    if !approach.is_finite() {
        return MqVec2::ZERO;
    }
    let room = ((gap - 128.) / 60.).clamp(0., 1.);
    // Equal and opposite impulses change relative speed by twice this amount.
    let budget = ((48. * room - approach) * 0.5).max(0.);
    axis * (scale * room * strength).min(budget)
}

/// Coordinates peer-to-peer spatial awareness, harmonic encounters, and symbiotic filaments.
pub fn interact_with_peers(
    crawlers: &mut [Crawler],
    floor: &mut TurnFloor,
    audio: &SoundEngine,
    cam_center: MqVec2,
    cam_half_w: f32,
) {
    let count = crawlers.len();
    if count < 2 {
        return;
    }
    let now_unix = unix_timestamp_now();

    for i in 0..count {
        for j in (i + 1)..count {
            let pos_a = crawlers[i].centroid();
            let pos_b = crawlers[j].centroid();
            let delta = pos_b - pos_a;
            let dist = delta.length();

            if dist < 110.0 && dist > 1.0 {
                // Gentle personal space separation
                let push = (delta / dist) * ((110.0 - dist) * 0.45);
                crawlers[i].vel -= push * 0.04;
                crawlers[j].vel += push * 0.04;
            }

            if dist < 240.0
                && crawlers[i].encounter_cooldown <= 0.0
                && crawlers[j].encounter_cooldown <= 0.0
            {
                let a_comm = crawlers[i]
                    .genome
                    .has_capability(CapabilityKind::SymbioticCommunicator)
                    .is_some();
                let b_comm = crawlers[j]
                    .genome
                    .has_capability(CapabilityKind::SymbioticCommunicator)
                    .is_some();

                if (a_comm || b_comm || dist < 140.0)
                    && floor.admit(to_core(pos_a.lerp(pos_b, 0.5)))
                {
                    let (ar, ag, ab) = crawlers[i].glow_rgb();
                    let (br, bg, bb) = crawlers[j].glow_rgb();
                    let col = ((ar + br) * 0.5, (ag + bg) * 0.5, (ab + bb) * 0.5);
                    crawlers[i].symbiotic_links.push(SymbioticLink {
                        from: pos_a,
                        to: pos_b,
                        color: col,
                        life: 0.0,
                        max_life: 1.4,
                    });
                    crawlers[i].encounter_cooldown = 4.2;
                    crawlers[j].encounter_cooldown = 4.2;

                    let name_b = crawlers[j].display_name().to_string();
                    let name_a = crawlers[i].display_name().to_string();
                    crawlers[i].profile.record_encounter(&name_b, now_unix);
                    crawlers[j].profile.record_encounter(&name_a, now_unix);

                    let pan = |x: f32| (x - cam_center.x) / cam_half_w.max(200.0);
                    let (left, right) = crawlers.split_at_mut(j);
                    let a = &mut left[i];
                    let b = &mut right[0];
                    let cycle = a.exchanges.wrapping_add(b.exchanges);
                    a.exchanges = a.exchanges.wrapping_add(1);
                    if cycle % 5 == 4 {
                        // The earlier musical duets still play on some encounters.
                        audio.encounter(
                            (&a.genome, pan(pos_a.x)),
                            (&b.genome, pan(pos_b.x)),
                            1.0 - dist / 240.0,
                        );
                    } else if cycle.is_multiple_of(2) {
                        exchange_tones(a, b, dist, pan(pos_a.x), pan(pos_b.x), audio);
                    } else {
                        exchange_tones(b, a, dist, pan(pos_b.x), pan(pos_a.x), audio);
                    }
                }
            }
        }
    }
}

fn exchange_tones(
    a: &mut Crawler,
    b: &mut Crawler,
    dist: f32,
    pan_a: f32,
    pan_b: f32,
    audio: &SoundEngine,
) -> (phoneme::Phrase, Option<phoneme::Phrase>) {
    let cue = a.brain.sound_cue(a.intent, a.thought);
    let partner = a.ear_memory.recall(b.voice_id, a.profile.age_seconds);
    let call = partner
        .sync_pulse(phoneme::compose(&a.genome, cue, a.thought[2]))
        .with_cadence(a.voice_cadence());
    a.pulse_phrase(cue, call, 0.0);
    let reply = b
        .hear_from(
            a.voice_id,
            call,
            dist,
            Some(to_core(a.head_pos())),
            Some(a.individual_id),
        )
        .and_then(|(heard, echo)| {
            b.brain
                .sing_back(heard, b.intent, b.thought, echo)
                .map(|cue| (cue, echo))
        })
        .map(|(cue, echo)| {
            let phrase = echo
                .sync_pulse(phoneme::compose(&b.genome, cue, b.thought[4]))
                .with_cadence(b.voice_cadence());
            // The answer is sampled by the first creature's listener, too.
            let starts = f32::from(call.response_start_ms()) / 1000.;
            b.pulse_phrase(cue, phrase, starts);
            a.pending_hear = Some(PendingVoice {
                speaker: b.voice_id,
                individual: b.individual_id,
                phrase,
                remaining: starts + f32::from(phrase.offset_ms(2)) * 0.001,
            });
            phrase
        });
    audio.tone_exchange(
        (&a.genome.sonic, pan_a, call),
        reply.map(|p| (&b.genome.sonic, pan_b, p)),
    );
    (call, reply)
}

fn wayfinder_fixture(page: &KnowledgeWeb) -> (Crawler, Crawler, MqVec2) {
    use noema_core::microfauna::Form;
    let landmark = page
        .words
        .iter()
        .find(|w| !w.clean_word.is_empty())
        .unwrap()
        .home_pos;
    let left = Form::Ant.generate(226);
    let right = Form::Moth.generate(276);
    let mut receiver = Crawler::from_genome_and_profile(
        1,
        left.clone(),
        OrganismProfile::new_for_genome(&left, 1),
        landmark - MqVec2::new(132., -56.),
    );
    let sender = Crawler::from_genome_and_profile(
        2,
        right.clone(),
        OrganismProfile::new_for_genome(&right, 1),
        landmark,
    );
    receiver.profile.age_seconds = 9.;
    let p = &mut receiver.profile.personality;
    p.curiosity = 1.;
    p.contemplation = 0.;
    p.sociability = 0.;
    p.boldness = 0.;
    p.playfulness = 0.;
    let positions = [(sender.voice_id, landmark)];
    receiver.voice_evidence(0., &positions, Some(page.revision));
    receiver
        .hear(
            sender.voice_id,
            phoneme::compose(&sender.genome, Cue::Invite, 0.1),
            132.,
        )
        .unwrap();
    for _ in 0..20 {
        receiver.voice_evidence(0.1, &positions, Some(page.revision));
    }
    (receiver, sender, landmark)
}

pub(crate) fn capture_turn_floor(out: &std::path::Path) {
    let mut crawlers = [0., 44., 104., 148., -550., -505., 560., 604.]
        .into_iter()
        .map(|x| Crawler::from_seed(334, MqVec2::new(x, 0.)))
        .collect::<Vec<_>>();
    let mut floor = TurnFloor::default();
    let mut snapshots = Vec::new();
    crate::audio::capture_brush(
        &out.join("symphony-local-turns.wav"),
        |audio, frame, rate| {
            if frame == rate / 4 || frame == rate * 3 / 4 || frame == rate * 3 / 2 {
                interact_with_peers(&mut crawlers, &mut floor, audio, MqVec2::ZERO, 780.);
                if frame == rate * 3 / 4 {
                    crate::sound_scope::capture(&floor, &crawlers, out);
                }
                let zones: Vec<_> = floor.active().map(|turn| {
                    serde_json::json!({"x":turn.center.x,"y":turn.center.y,"remaining_ms":turn.left * 1000.})
                }).collect();
                snapshots.push(
                    serde_json::json!({"frame":frame,"playing_zones":floor.occupancy(),"zones":zones,
                "served":crawlers.iter().map(|c| c.encounter_cooldown>0.).collect::<Vec<_>>() }),
                );
            }
            if frame.is_multiple_of(rate / 100) {
                floor.advance(0.01);
            }
        },
    )
    .expect("Render actual peer calls under the local turn budget");
    assert_eq!(snapshots.len(), 3);
    assert_eq!(snapshots[0]["playing_zones"], 3);
    assert_eq!(
        snapshots[0]["served"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v.as_bool() == Some(true))
            .count(),
        6
    );
    assert_eq!(snapshots[1]["served"], snapshots[0]["served"]);
    assert!(snapshots[2]["served"]
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v.as_bool() == Some(true)));
    let report = serde_json::json!({"schema":"noema.turn-floor.v1","snapshot_count":3,
        "snapshots":snapshots,"policy":"nearby callers wait without acquiring their cooldown; disjoint distant zones may overlap"});
    std::fs::write(
        out.join("symphony-local-turns.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

/// Exercise the real receipt, on-disk restore and movement paths in an isolated
/// fixture. Deliberately schedule known phrases to make the controls comparable.
pub(crate) fn capture_refrain(out: &std::path::Path) {
    let mk = |x| Crawler::from_seed(334, MqVec2::new(x, 0.));
    let mut peers = [mk(0.), mk(180.), mk(285.)];
    let contacts = [
        (peers[0].voice_id, peers[0].head_pos()),
        (peers[1].voice_id, peers[1].head_pos()),
    ];
    let ids = peers.each_ref().map(|c| c.individual_id);
    for one in &mut peers {
        one.intent = Intent::Socialize;
    }
    let stage = |listener: &mut Crawler, source: usize, t: f64, ears: &[PeerPosition]| {
        listener.profile.age_seconds = t;
        listener.pending_hear = Some(PendingVoice {
            speaker: contacts[source].0,
            individual: ids[source],
            phrase: phoneme::compose(&listener.genome, Cue::Greet, 0.),
            remaining: 0.1,
        });
        listener.tick_reception(0.11, ears);
    };
    // One missing and one out-of-range source do not earn credit.
    stage(&mut peers[0], 1, 0., &[]);
    let far = [(contacts[1].0, MqVec2::new(700., 0.))];
    stage(&mut peers[0], 1, 1., &far);
    assert!(peers[0].reply_evidence.is_empty());
    for age in [5., 10., 15.] {
        stage(&mut peers[0], 1, age, &contacts);
    }
    let one_way = advance_accord(&mut peers, 0.033).iter().flatten().count();
    for age in [5., 10., 15.] {
        stage(&mut peers[1], 0, age, &contacts);
    }
    let before = advance_accord(&mut peers, 0.033).iter().flatten().count();
    let store =
        crate::persistence::PersistenceStore::with_root(out.join("refrain-fixture-storage"));
    let collection = crate::persistence::SavedCollection {
        active_sanctuary: peers.iter().map(Crawler::to_active).collect(),
        ..Default::default()
    };
    store.save_collection(&collection).unwrap();
    let restored = store.load_collection().unwrap();
    let mut restored: Vec<_> = restored
        .active_sanctuary
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let mut c = Crawler::from_active(a, MqVec2::new([0., 180., 285.][i], 0.));
            c.intent = Intent::Socialize;
            c
        })
        .collect();
    for (i, c) in restored.iter().enumerate() {
        assert_eq!(c.individual_id, ids[i]);
        assert!(c.remembered_voice().meetings == 0 && c.pending_hear.is_none());
    }
    assert_ne!(restored[0].voice_id, contacts[0].0);
    assert_ne!(restored[1].voice_id, contacts[1].0);
    let after = advance_accord(&mut restored, 0.033);
    let restored_strength = after.iter().flatten().next().unwrap().strength;
    let unrecognized_copy = restored[2].vel.length();
    for c in &mut restored {
        c.profile.age_seconds += crate::refrain::RETENTION;
    }
    let expired = advance_accord(&mut restored, 0.033)
        .iter()
        .flatten()
        .count();
    assert_eq!(
        [one_way, before, after.iter().flatten().count(), expired],
        [0, 1, 1, 0]
    );
    assert_eq!(unrecognized_copy, 0.);
    let data = serde_json::json!({
        "schema": "noema.refrain.v1",
        "one_way_links": one_way,
        "before_restart_links": before,
        "after_restart_links": after.iter().flatten().count(),
        "after_expiry_links": expired,
        "fresh_routing_handles": true,
        "transient_hearing_restored": false,
        "same_dna_control_velocity": unrecognized_copy,
        "restored_strength": restored_strength
    });
    std::fs::write(
        out.join("symphony-refrain.json"),
        serde_json::to_vec_pretty(&data).unwrap(),
    )
    .unwrap();
}

fn harbor_witness(out: &std::path::Path) -> serde_json::Value {
    // Same-DNA animals are deliberately symmetric in anatomy and height.
    let make = |x| {
        let mut c = Crawler::from_seed(334, MqVec2::new(x, 0.));
        c.intent = Intent::Socialize;
        c
    };
    let mut trio = [make(0.), make(180.), make(-180.)];
    let ids = trio.each_ref().map(|c| c.individual_id);
    for (index, known) in [(0, 1), (0, 2), (1, 0), (2, 0)] {
        for age in [2., 5., 8.] {
            trio[index]
                .reply_evidence
                .answered(ids[index], ids[known], age);
        }
        trio[index].profile.age_seconds = 8.;
    }
    let before = advance_accord(&mut trio, 0.033);
    let expected = if ids[1] < ids[2] { 1 } else { 2 };
    let partner = |peers: &[Crawler]| {
        peers
            .iter()
            .position(|c| c.individual_id == ids[expected])
            .unwrap()
    };
    let first_amount = trio[partner(&trio)].vel.length();
    assert!(first_amount > 0.2 && before.iter().flatten().count() == 1);
    assert_eq!(trio[3 - expected].vel, MqVec2::ZERO);

    let store = crate::persistence::PersistenceStore::with_root(out.join("harbor-fixture-storage"));
    let collection = crate::persistence::SavedCollection {
        active_sanctuary: trio.iter().rev().map(Crawler::to_active).collect(),
        ..Default::default()
    };
    store.save_collection(&collection).unwrap();
    let mut reopened: Vec<_> = store
        .load_collection()
        .unwrap()
        .active_sanctuary
        .into_iter()
        .zip([-180., 180., 0.])
        .map(|(active, x)| {
            let mut c = Crawler::from_active(active, MqVec2::new(x, 0.));
            c.intent = Intent::Socialize;
            c
        })
        .collect();
    let after = advance_accord(&mut reopened, 0.033);
    let reopened_amount = reopened[partner(&reopened)].vel.length();
    assert!(after.iter().flatten().count() == 1 && (first_amount - reopened_amount).abs() < 1e-5);
    let anchor = reopened
        .iter()
        .position(|c| c.individual_id == ids[0])
        .unwrap();
    let other = partner(&reopened);
    let axis = (reopened[other].head_pos() - reopened[anchor].head_pos()).normalize_or_zero();
    for c in &mut reopened {
        c.vel = MqVec2::ZERO;
    }
    reopened[anchor].vel = axis * 40.;
    reopened[other].vel = -axis * 40.;
    let prior = reopened.iter().map(|c| c.vel).collect::<Vec<_>>();
    let fast = advance_accord(&mut reopened, 0.033)
        .iter()
        .flatten()
        .count();
    assert!(fast == 0 && reopened.iter().zip(prior).all(|(c, v)| c.vel == v));

    // A controlled projected-velocity boundary case, not a collision study.
    let delta = MqVec2::new(158., 0.);
    let almost = MqVec2::new(23.9, 19.);
    let impulse = harbor_pull(delta, almost, MqVec2::ZERO, 36. * 0.033, 0.36);
    let old = 2. * (36. * 0.033 * 0.5 * 0.36) + almost.x;
    let new = 2. * impulse.x + almost.x;
    serde_json::json!({
        "schema": "noema.harbor.v1",
        "tie_stable_after_restart_and_order_reversal": true,
        "new_voice_handles": reopened.iter().all(|c| !trio.iter().any(|p| p.voice_id == c.voice_id)),
        "resting_pull": first_amount,
        "reopened_pull": reopened_amount,
        "already_closing_links": fast,
        "projected_closing_speed_before": almost.x,
        "old_projected_closing_speed": old,
        "new_projected_closing_speed": new,
        "closing_budget": 24.,
        "lateral_impulse": impulse.y,
    })
}

pub(crate) fn capture_witness(out: &std::path::Path) {
    let at = |x| MqVec2::new(x, 0.);
    let mut listener = Crawler::from_seed(142, at(0.));
    let source = Crawler::from_seed(711, at(100.));
    let clone = Crawler::from_seed(711, at(100.));
    let source_id = source.individual_id;
    let trial = |c: &mut Crawler, cue, t, excursion, present| {
        c.profile.age_seconds = t;
        c.hear_from(
            source.voice_id,
            phoneme::compose(&source.genome, cue, 0.),
            100.,
            None,
            Some(source_id),
        )
        .unwrap();
        for tick in 0..20 {
            let peers = [(source.voice_id, at(100. + excursion * tick as f32 / 19.))];
            c.voice_evidence(0.1, if present { &peers } else { &[] }, None);
        }
    };
    for t in [5., 10., 15., 20.] {
        trial(&mut listener, Cue::Invite, t, 120., true);
        trial(&mut listener, Cue::Settle, t + 2., 8., true);
    }
    trial(&mut listener, Cue::Invite, 24., 0., false);
    let before = listener.heard_reliability().unwrap();
    let store =
        crate::persistence::PersistenceStore::with_root(out.join("witness-fixture-storage"));
    store
        .save_collection(&crate::persistence::SavedCollection {
            active_sanctuary: [&listener, &source, &clone]
                .into_iter()
                .map(Crawler::to_active)
                .collect(),
            ..Default::default()
        })
        .unwrap();
    let saved = store.load_collection().unwrap();
    let mut trio = saved
        .active_sanctuary
        .into_iter()
        .zip([0., 100., 100.])
        .map(|(a, x)| Crawler::from_active(a, at(x)));
    let mut after = trio.next().unwrap();
    let original = trio.next().unwrap();
    let impostor = trio.next().unwrap();
    let no_heard_cue_on_reopen =
        after.heard.is_none() && after.heard_reliability().is_none() && after.lead.is_none();
    let invite = phoneme::compose(&source.genome, Cue::Invite, 0.);
    let witness = |c: &mut Crawler, peer: &Crawler| {
        c.hear_from(peer.voice_id, invite, 100., None, Some(peer.individual_id))
            .unwrap();
        c.heard_reliability().unwrap()
    };
    let restored = witness(&mut after, &original);
    let unheard_weight = |c: &Crawler, peer: &Crawler, cue: Cue| {
        let p = phoneme::compose(&peer.genome, cue, 0.);
        let heard = Heard::from_notes(p.notes, 100.).unwrap();
        c.evidence_temper(peer.voice_id, Some(peer.individual_id), heard)
            .strength
            / heard.strength
    };
    let influence = [
        unheard_weight(&after, &original, Cue::Invite),
        unheard_weight(&after, &original, Cue::Settle),
        unheard_weight(&after, &impostor, Cue::Invite),
    ];
    assert!(influence[0] < 0.06 && influence[1] > 0.99 && (influence[2] - 0.5).abs() < 1e-5);
    let unknown = witness(&mut after, &impostor);
    let portable = serde_json::to_vec(&after.to_bundle()).unwrap();
    let mut portable_copy =
        Crawler::from_bundle(serde_json::from_slice(&portable).unwrap(), at(0.));
    let copied = witness(&mut portable_copy, &original);
    after.profile.age_seconds += crate::witness::RETENTION;
    let expired = witness(&mut after, &original);
    assert_eq!(before, restored);
    assert_eq!([unknown, copied, expired], [[(0.5, 0); 2]; 3]);
    assert_eq!([before[0].1, before[1].1], [4, 4]);
    assert!(before[0].0 < 0.2 && before[1].0 > 0.8);
    assert!(no_heard_cue_on_reopen && original.voice_id != source.voice_id);
    std::fs::write(
        out.join("symphony-witness.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "schema": "noema.witness.v1",
            "before":before,"reopened":restored,"same_dna_stranger":unknown,
            "portable_copy":copied,"expired":expired,
            "no_heard_cue_on_reopen":no_heard_cue_on_reopen,
            "fresh_routing_handle":original.voice_id != source.voice_id,
            "cue_influence":influence,
            "social_familiarity_written":!after.reply_evidence.is_empty()
        }))
        .unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_breathing_room(out: &std::path::Path) {
    let make = |x, y| {
        let mut c = Crawler::from_seed(334, MqVec2::new(x, y));
        c.intent = Intent::Socialize;
        c
    };
    let mut peers = [make(0., 0.), make(200., 0.), make(100., 150.)];
    let origins = peers.each_ref().map(|c| c.individual_id);
    for (i, j) in [(0, 1), (1, 0)] {
        for age in [2., 4., 6.] {
            peers[i]
                .reply_evidence
                .answered(origins[i], origins[j], age);
        }
        peers[i].profile.age_seconds = 6.;
    }

    let stages: Vec<_> = [150., 60., 0., 150.]
        .into_iter()
        .map(|offset| {
            let guest = make(100., offset);
            // Move the same specimen identity, with the same genome and no relationship.
            peers[2].rig = guest.rig;
            let carrying = MqVec2::new(0., 7.);
            peers[0].vel = MqVec2::ZERO;
            peers[1].vel = MqVec2::ZERO;
            peers[2].vel = carrying;
            let links = advance_accord(&mut peers, 0.033);
            let edge = links.iter().flatten().next();
            assert_eq!(peers[2].vel, carrying);
            assert_eq!(peers[0].vel + peers[1].vel, MqVec2::ZERO);
            assert_eq!(peers[2].individual_id, origins[2]);
            assert!(peers[2].reply_evidence.is_empty());
            serde_json::json!({
                "offset": offset,
                "link_count": links.iter().flatten().count(),
                "pull": peers[0].vel.length(),
                "clearance": edge.map(|e| e.clearance),
                "untouched_bystander_velocity": true,
            })
        })
        .collect();
    std::fs::write(
        out.join("symphony-breathing-room.json"),
        serde_json::to_vec_pretty(
            &serde_json::json!({"schema":"noema.breathing-room.v1","stages":stages}),
        )
        .unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_harbor(out: &std::path::Path) {
    std::fs::write(
        out.join("symphony-harbor.json"),
        serde_json::to_vec_pretty(&harbor_witness(out)).unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_accord(out: &std::path::Path) {
    use noema_core::microfauna::Form;
    let new = |form: Form, seed, x, y| {
        let g = form.generate(seed);
        let p = OrganismProfile::new_for_genome(&g, 1);
        let mut c = Crawler::from_genome_and_profile(seed as usize, g, p, MqVec2::new(x, y));
        c.intent = Intent::Socialize;
        c
    };
    let mut c = [
        new(Form::Ant, 81, -122., -48.),
        new(Form::Moth, 61, 134., -48.),
        new(Form::Moth, 61, 102., 128.),
    ];
    let voices = c.each_ref().map(|one| one.voice_id);
    let calls = c
        .each_ref()
        .map(|one| phoneme::compose(&one.genome, Cue::Greet, 0.));
    let train = |listener: &mut Crawler, id, phrase| {
        for age in [0., 4., 8.] {
            listener.profile.age_seconds = age;
            listener.hear(id, phrase, 90.).unwrap();
        }
    };
    train(&mut c[0], voices[1], calls[1]);
    let one_way = advance_accord(&mut c, 0.033).iter().flatten().count();
    train(&mut c[1], voices[0], calls[0]);
    let old = c.each_ref().map(|one| one.vel);
    let active = advance_accord(&mut c, 0.033);
    let first = (c[0].vel - old[0]).length();
    let second = (c[1].vel - old[1]).length();
    let third = (c[2].vel - old[2]).length();
    assert_eq!(one_way, 0);
    assert_eq!(active.iter().flatten().count(), 1);
    assert!(first > 0.1 && (first - second).abs() < 0.00001 && third == 0.);
    c[1].guided_for = 1.;
    let guided = advance_accord(&mut c, 0.033).iter().flatten().count();
    assert_eq!(guided, 0);
    let witness = serde_json::json!({
        "schema": "noema.accord.v1", "one_way_links": one_way, "mutual_links": 1,
        "guided_links": guided, "velocity_delta": [first,second,third],
        "familiarity": active.iter().flatten().next().unwrap().strength
    });
    std::fs::write(
        out.join("symphony-accord.json"),
        serde_json::to_vec_pretty(&witness).unwrap(),
    )
    .unwrap();
    crate::sound_scope::capture_accord(&c, &active, out);
}

pub(crate) fn capture_aural_field(out: &std::path::Path) {
    use macroquad::prelude::*;
    use noema_core::microfauna::Form;
    let g = Form::Moth.generate(61);
    let profile = OrganismProfile::new_for_genome(&g, 1);
    let mut receiver = Crawler::from_genome_and_profile(1, g.clone(), profile, MqVec2::ZERO);
    let origin = receiver.head_pos();
    let probes: Vec<_> = (0..32)
        .map(|i| {
            let pos = origin + MqVec2::from_angle(i as f32 * std::f32::consts::TAU / 32.) * 165.;
            (pos, ear_field::sample(&receiver.rig, to_core(pos)))
        })
        .collect();
    let strong = probes
        .iter()
        .max_by(|a, b| a.1.gain.total_cmp(&b.1.gain))
        .unwrap();
    let weak = probes
        .iter()
        .min_by(|a, b| a.1.gain.total_cmp(&b.1.gain))
        .unwrap();
    assert!(strong.1.chain.is_some() && strong.1.gain > weak.1.gain + 0.10);
    let source = phoneme::compose(&g, Cue::Greet, 0.);
    let (heard, _) = receiver
        .hear_from(391, source, 165., Some(to_core(strong.0)), None)
        .unwrap();
    receiver
        .nerve
        .advance(0.067, receiver.rig.nodes.len(), &receiver.rig.links, 0.);
    assert!(receiver.nerve.level(strong.1.chamber) > 0.);
    let mut lex = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lex);
    let (w, h) = (screen_width(), screen_height());
    clear_background(Color::new(0.013, 0.012, 0.025, 1.));
    set_camera(&Camera2D {
        target: origin + MqVec2::new(45., 0.),
        zoom: MqVec2::new(0.0028, 0.0028 * w / h.max(1.)),
        ..Default::default()
    });
    draw_circle_lines(
        origin.x,
        origin.y,
        165.,
        0.8,
        Color::new(0.45, 0.46, 0.72, 0.38),
    );
    for &(pos, ear) in &probes {
        let point = pos + (pos - origin).normalize_or_zero() * (ear.gain - 0.7) * 46.;
        let shade = Color::new(0.49, 0.88, 1., ((ear.gain - 0.67) * 2.).clamp(0.15, 0.95));
        draw_line(pos.x, pos.y, point.x, point.y, 1.4, shade);
        draw_circle(point.x, point.y, 1.2, shade);
    }
    crate::render::draw_crawler(
        &receiver,
        &web,
        &crate::persistence::AppSettings::default(),
        true,
    );
    for (label, (xy, ear), ink) in [
        ("STRONG", *strong, Color::new(0.48, 1., 0.8, 1.)),
        ("WEAK", *weak, Color::new(0.83, 0.65, 1., 1.)),
    ] {
        draw_circle_lines(xy.x, xy.y, 8., 2., ink);
        draw_text(
            format!("{label} {:.3}", ear.gain),
            xy.x + 12.,
            xy.y - 9.,
            12.,
            ink,
        );
    }
    set_default_camera();
    draw_text(
        "NOEMA  /  AURAL FIELD",
        26.,
        50.,
        30.,
        Color::new(0.76, 0.73, 1., 1.),
    );
    draw_text(
        "32 EQUAL-DISTANCE SOURCES  /  SOLVED ANTENNA POSE",
        27.,
        77.,
        16.,
        Color::new(0.55, 0.94, 0.91, 1.),
    );
    get_screen_data().export_png(&out.join("symphony-aural-field.png").to_string_lossy());
    let evidence = serde_json::json!({"schema":"noema.ear-field.v1","probe_count":32,"distance":165,
        "strong_gain":strong.1.gain,"weak_gain":weak.1.gain,"strong_chain":strong.1.chain,
        "injected_chamber":strong.1.chamber,"chamber_level":receiver.nerve.level(strong.1.chamber),"heard":heard.cue.label()});
    std::fs::write(
        out.join("symphony-aural-field.json"),
        serde_json::to_vec_pretty(&evidence).unwrap(),
    )
    .unwrap();
}

/// Matched replay of real desktop motion and encounter recording, without a device.
pub(crate) fn waymark_trials(out: &std::path::Path) -> Result<serde_json::Value, String> {
    use crate::aetherium::{forest::Forest, Memory};
    use crate::persistence::{PersistenceStore, SavedCollection};
    use noema_core::{
        aetherium::{shelter::Shelters, World},
        microfauna::Form,
    };
    const STEP: f32 = 0.02;
    const FRAMES: u32 = 360;
    let mut results = Vec::new();
    let audio = SoundEngine::disconnected(0., true);
    for form in [Form::Ant, Form::Moth, Form::Centipede, Form::Spider] {
        for seed in [7, 19, 41, 71] {
            let mut original = Memory::default();
            let world = World::new(original.seed);
            let shelters = Shelters::new(world);
            let empty = crate::trail::Trail::default();
            let mut forest = Forest::from_trail(world, &empty);
            let stone = forest.next().ok_or("Missing natural stone")?;
            let site = forest.chosen().ok_or("No selected stone")?.id;
            let mut first = Crawler::from_microfauna(form, seed, stone);
            first.profile.age_seconds = 7.;
            first.profile.personality.contemplation = 1.;
            first.profile.personality.boldness = 0.05;
            first.profile.personality.playfulness = 0.05;
            first.guide_to(stone);
            let mut lexicon = LexiconEngine::new();
            let mut web = KnowledgeWeb::new(&mut lexicon);
            let tick = |c: &mut Crawler,
                        m: &mut Memory,
                        web: &mut KnowledgeWeb,
                        lex: &mut LexiconEngine,
                        remembered| {
                let at = c.head_pos();
                let sample = crate::aetherium::environment(world, &shelters, at, m.clock, true);
                c.update(
                    STEP,
                    MqVec2::splat(9000.),
                    MqVec2::ZERO,
                    false,
                    web,
                    lex,
                    &audio,
                    stone,
                    400.,
                    sample,
                    false,
                    None,
                    &[],
                    remembered,
                );
                m.advance(STEP);
            };
            for _ in 0..42 {
                tick(&mut first, &mut original, &mut web, &mut lexicon, None);
                forest.visit(
                    &[(first.individual_id, first.head_pos())],
                    STEP,
                    &mut original,
                    |_, _, _| {},
                );
            }
            if original.waymarks.visits(first.individual_id, site) != 1 {
                return Err(format!(
                    "{} {seed}: expected one physical visit",
                    form.label()
                ));
            }
            let store = PersistenceStore::with_root(out.join(format!("{}-{seed}", form.label())));
            let mut collection = SavedCollection::default();
            collection.active_sanctuary.push(first.to_active());
            store.save_collection(&collection)?;
            store.save_aetherium(&original)?;
            let loaded = store
                .load_collection()?
                .active_sanctuary
                .into_iter()
                .next()
                .ok_or("Missing companion")?;
            let saved = store.load_aetherium()?;
            let spawn = stone + MqVec2::new(155., -36.);
            let mut cases = Vec::new();
            for access in [false, true] {
                let mut c = Crawler::from_active(loaded.clone(), spawn);
                let mut forest = Forest::from_trail(world, &empty);
                let mut memory = saved.clone();
                if c.individual_id != first.individual_id
                    || memory.waymarks.visits(c.individual_id, site) != 1
                {
                    return Err("Waymark or identity failed native persistence readback".into());
                }
                c.wander_timer = 0.;
                let mut nearest = c.head_pos().distance(stone);
                let mut chose = None;
                let mut second = None;
                let mut lexicon = LexiconEngine::new();
                let mut web = KnowledgeWeb::new(&mut lexicon);
                for frame in 1..=FRAMES {
                    let remembered = (access && c.autonomy_due(STEP))
                        .then(|| {
                            memory
                                .waymarks
                                .nearby(c.individual_id, c.head_pos(), |id| forest.landmark(id))
                                .map(|(_, p)| p)
                        })
                        .flatten();
                    tick(&mut c, &mut memory, &mut web, &mut lexicon, remembered);
                    if remembered.is_some() && c.intent == Intent::Revisit && c.target_pos == stone
                    {
                        chose.get_or_insert(frame);
                    }
                    nearest = nearest.min(c.head_pos().distance(stone));
                    forest.visit(
                        &[(c.individual_id, c.head_pos())],
                        STEP,
                        &mut memory,
                        |_, s, visits| {
                            if s.id == site && visits == 2 {
                                second.get_or_insert(frame);
                            }
                        },
                    );
                }
                cases.push(
                    serde_json::json!({"recall_enabled":access,"first_choice_step":chose,
                    "second_visit_step":second,"nearest_distance":nearest,
                    "saved_first_visit":true,"persisted_identity":true, "step_ms":20}),
                );
            }
            results.push(serde_json::json!({"form":form.label(),"seed":seed,"arms": cases}));
        }
    }
    Ok(
        serde_json::json!({"schema":"noema.waymark-trials.v1","steps_per_arm":FRAMES,"cases":results}),
    )
}

pub(crate) fn capture_wayfinder(out: &std::path::Path) {
    use macroquad::prelude::*;
    let mut lexicon = LexiconEngine::new();
    let page = KnowledgeWeb::new(&mut lexicon);
    let (mut receiver, sender, landmark) = wayfinder_fixture(&page);
    let head = receiver.head_pos();
    receiver.choose_waypoint(
        head,
        Some((sender.voice_id, landmark)),
        0.,
        &page,
        true,
        (None, None),
    );
    assert_eq!(receiver.intent, Intent::Explore);
    assert_eq!(receiver.target_pos, landmark);
    assert!(receiver.used_lead.is_some());
    let (w, h) = (screen_width(), screen_height());
    clear_background(Color::new(0.017, 0.015, 0.032, 1.));
    set_camera(&Camera2D {
        target: head.lerp(landmark, 0.45),
        zoom: MqVec2::new(0.0035, 0.0035 * w / h.max(1.)),
        ..Default::default()
    });
    for word in page
        .words
        .iter()
        .filter(|w| w.pos.distance(landmark) < 132.)
    {
        draw_text(
            &word.text,
            word.pos.x,
            word.pos.y,
            11.,
            Color::new(0.45, 0.54, 0.67, 0.65),
        );
    }
    let settings = crate::persistence::AppSettings::default();
    crate::render::draw_crawler(&receiver, &page, &settings, true);
    crate::render::draw_crawler(&sender, &page, &settings, false);
    set_default_camera();
    draw_text(
        "NOEMA  /  WAYFINDER",
        28.,
        49.,
        31.,
        Color::new(0.82, 0.76, 1., 1.),
    );
    draw_text(
        "SYNTHETIC HABITAT  /  THE TONE POINTS TO A PLACE, NOT A WORD",
        29.,
        76.,
        17.,
        Color::new(0.58, 0.89, 0.97, 1.),
    );
    get_screen_data().export_png(&out.join("symphony-wayfinder.png").to_string_lossy());
}

pub(crate) fn capture_symphony(out: &std::path::Path) {
    use macroquad::prelude::*;
    use noema_core::microfauna::Form;
    let mut lexicon = LexiconEngine::new();
    let web = KnowledgeWeb::new(&mut lexicon);
    let settings = crate::persistence::AppSettings::default();
    let mut specimens: Vec<_> = [
        (Form::Ant, 81, -270., 38.),
        (Form::Centipede, 102, 154., 108.),
        (Form::Dragonfly, 143, 125., -190.),
    ]
    .into_iter()
    .map(|(form, seed, x, y)| {
        let genome = form.generate(seed);
        let profile = OrganismProfile::new_for_genome(&genome, 1);
        Crawler::from_genome_and_profile(seed as usize, genome, profile, MqVec2::new(x, y))
    })
    .collect();
    let mut footsteps = [0; 3];
    let mut peak_motor = [1.0_f32; 3];
    let mut routed_ticks = [0; 3];
    let mut strongest = 0_f32;
    let mut snapshotted = false;
    crate::audio::capture_brush(&out.join("symphony-nervures.wav"), |audio, frame, rate| {
        if !frame.is_multiple_of(rate / 60) {
            return;
        }
        let dt = 1. / 60.;
        let peers =
            std::array::from_fn::<_, 3, _>(|i| (specimens[i].voice_id, specimens[i].head_pos()));
        for (i, c) in specimens.iter_mut().enumerate() {
            c.tick_reception(dt, &peers);
            c.advance_nerve(dt);
            c.tick_signals(dt);
            c.vel = MqVec2::new(86., if i == 1 { -16. } else { 12. });
            c.rig.update_kinematics_into(
                &c.genome,
                dt,
                c.phase,
                to_core(c.vel),
                c.profile.growth_stage,
                &mut c.landed,
            );
            footsteps[i] += c.landed.len();
            peak_motor[i] = peak_motor[i].max(c.nerve.motor_gain());
            if c.rig
                .links
                .iter()
                .any(|l| c.nerve.route(l.a, l.b).abs() > 0.026)
            {
                routed_ticks[i] += 1;
            }
            c.voice_contacts(audio, 0., 420.);
        }
        if frame == rate {
            let (left, right) = specimens.split_at_mut(1);
            exchange_tones(&mut left[0], &mut right[1], 129., -0.6, 0.6, audio);
        }
        let energy = specimens
            .iter()
            .flat_map(|c| c.rig.links.iter().map(|l| c.nerve.route(l.a, l.b).abs()))
            .fold(0.0_f32, f32::max);
        if frame > rate && energy > strongest + 0.015 {
            strongest = energy;
            let (w, h) = (screen_width(), screen_height());
            clear_background(Color::new(0.012, 0.011, 0.022, 1.));
            set_camera(&Camera2D {
                target: MqVec2::new(-20., -54.),
                zoom: MqVec2::new(0.0017, 0.0017 * w / h.max(1.)),
                ..Default::default()
            });
            for c in &specimens {
                crate::render::draw_crawler(c, &web, &settings, true);
            }
            set_default_camera();
            draw_text(
                "NOEMA  /  NERVURES",
                29.,
                49.,
                30.,
                Color::new(0.75, 0.71, 1., 1.),
            );
            draw_text(
                "AQUA  /  MEASURED ACTIVITY ON ANATOMICAL LINKS",
                30.,
                76.,
                16.,
                Color::new(0.42, 0.94, 0.80, 1.),
            );
            for (row, (name, c)) in ["ANT", "CENTIPEDE", "DRAGONFLY"]
                .into_iter()
                .zip(&specimens)
                .enumerate()
            {
                let y = 160. + row as f32 * 104.;
                draw_line(
                    30.,
                    y + 9.,
                    246.,
                    y + 9.,
                    1.,
                    Color::new(0.28, 0.22, 0.44, 1.),
                );
                draw_text(name, 30., y, 18., Color::new(0.83, 0.78, 0.96, 1.));
                for j in 0..c.rig.nodes.len() {
                    let level = c.nerve.level(j);
                    let x = 31. + j as f32 * 10.;
                    draw_rectangle(
                        x,
                        y + 45. - level * 29.,
                        6.,
                        2. + level * 29.,
                        Color::new(0.30, 0.97, 0.81, 0.38 + level * 0.62),
                    );
                }
                draw_text(
                    format!("CHAMBERS  /  DRIVE {:.3}", c.nerve.motor_gain()),
                    30.,
                    y + 66.,
                    14.,
                    Color::new(0.68, 0.81, 0.90, 1.),
                );
            }
            get_screen_data().export_png(&out.join("symphony-nervures.png").to_string_lossy());
            snapshotted = true;
        }
    })
    .expect("Render the actual chamber and contact mix");
    assert!(
        snapshotted && footsteps[0] > 1 && footsteps[1] > 1 && footsteps[2] == 0,
        "contacts: {footsteps:?}"
    );
    assert!(peak_motor[0] > 1.0 && peak_motor[1] > 1.0);
    let audit = serde_json::json!({"schema":"noema.nervures.v1","fixture_hz":60,"nerve_hz":30,
        "footfalls":footsteps,"peak_motor":peak_motor,"routed_ticks":routed_ticks});
    std::fs::write(
        out.join("symphony-nervures.json"),
        serde_json::to_vec_pretty(&audit).unwrap(),
    )
    .unwrap();
    let report = noema_core::signal_lab::run(Default::default()).expect("Run default paired assay");
    std::fs::write(
        out.join("symphony-signal-lab.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    let group = noema_core::group_lab::run(Default::default()).expect("Run the spatial assay");
    std::fs::write(
        out.join("symphony-group-lab.json"),
        serde_json::to_vec_pretty(&group).unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_cantus(out: &std::path::Path) {
    use noema_core::microfauna::Form;
    let origin = MqVec2::ZERO;
    let mut a = Form::Ant.generate(467);
    let mut b = Form::Ant.generate(41392);
    a.morph.segments[0].flex = 60;
    a.morph.appendages[0].speed = 72;
    b.morph.segments[0].flex = 172;
    b.morph.appendages[0].speed = 176;
    let make_parent = |g: Genome| {
        let profile = OrganismProfile::new_for_genome(&g, 1);
        Crawler::from_genome_and_profile(1, g, profile, origin)
    };
    let mut a = make_parent(a);
    let mut b = make_parent(b);
    let inherited = [a.voice_cadence(), b.voice_cadence()];
    assert_eq!(inherited, [Cadence::QuickStart, Cadence::LateStart]);
    let base = phoneme::compose(&a.genome, Cue::Invite, 0.);
    for _ in 0..13 {
        a.hear(b.voice_id, base.with_cadence(Cadence::LateStart), 24.)
            .unwrap();
        b.hear(a.voice_id, base.with_cadence(Cadence::QuickStart), 24.)
            .unwrap();
    }
    a.profile.record_word("parentword", 2);
    b.profile.record_habitat("Parent habitat", 2);
    let learned = [a.voice_cadence(), b.voice_cadence()];
    assert_eq!(learned, [Cadence::LateStart, Cadence::QuickStart]);
    assert!(!a.experience_archive().observations().is_empty());
    assert!(!b.experience_archive().observations().is_empty());
    let a_before = a.to_bundle();
    let b_before = b.to_bundle();
    let mut linked = [0; 3];
    let mut ordinary = [0; 3];
    let mut novel_link_count = 0;
    let mut samples = Vec::new();
    let mut portable_dna = None;
    for seed in 900..932 {
        let c = Crawler::descendant(&a.genome, &b.genome, seed, true, origin).unwrap();
        let normal = Crawler::descendant(&a.genome, &b.genome, seed, false, origin).unwrap();
        assert_ne!(c.individual_id, a.individual_id);
        assert_ne!(c.individual_id, b.individual_id);
        assert!(c.experience_archive().observations().is_empty());
        assert!(c.profile.favorite_words.is_empty() && c.profile.habitats_visited.is_empty());
        assert!(c.heard_cadence.is_none() && c.last_speaker.is_none());
        assert_eq!(c.profile.age_seconds, 0.);
        let cadence = c.voice_cadence();
        let normal_cadence = normal.voice_cadence();
        linked[Cadence::ALL.iter().position(|&x| x == cadence).unwrap()] += 1;
        ordinary[Cadence::ALL
            .iter()
            .position(|&x| x == normal_cadence)
            .unwrap()] += 1;
        let emitted = phoneme::compose(&c.genome, Cue::Invite, 0.).with_cadence(cadence);
        assert_eq!(rhythm::classify(emitted.gaps()), Some(cadence));
        assert_eq!(phoneme::decode(emitted.notes), Some(Cue::Invite));
        let original = &normal.genome;
        let mut restored_loci = c.genome.clone();
        restored_loci.morph.segments[0].flex = original.morph.segments[0].flex;
        restored_loci.morph.appendages[0].speed = original.morph.appendages[0].speed;
        assert_eq!(&restored_loci, original);
        let bundle =
            SpecimenBundle::from_json_str(&c.to_bundle().to_json_pretty().unwrap()).unwrap();
        if portable_dna.is_none() && cadence != normal_cadence {
            let mut sample = bundle.clone();
            // Keep generated evidence byte-stable; no user's profile is read.
            sample.profile = OrganismProfile::new_for_genome(&sample.genome, 1);
            portable_dna = Some(sample.to_json_pretty().unwrap());
        }
        let reopened = Crawler::from_bundle(bundle, origin);
        assert_eq!(reopened.genome, c.genome);
        assert_eq!(reopened.voice_cadence(), cadence);
        if cadence != normal_cadence {
            novel_link_count += 1;
            if !samples.iter().any(|(style, _)| *style == cadence) {
                samples.push((cadence, emitted.gaps()));
            }
        }
    }
    assert_eq!(linked[1], 0);
    assert!(linked[0] > 0 && linked[2] > 0 && ordinary[1] > 0 && novel_link_count > 0);
    assert_eq!(
        a.to_bundle().to_json_pretty().unwrap(),
        a_before.to_json_pretty().unwrap()
    );
    assert_eq!(
        b.to_bundle().to_json_pretty().unwrap(),
        b_before.to_json_pretty().unwrap()
    );
    let other = Form::Moth.generate(992);
    assert!(Crawler::descendant(&a.genome, &other, 55, true, origin).is_none());
    assert!(Crawler::descendant(&a.genome, &other, 55, false, origin).is_some());
    let report = serde_json::json!({
        "schema":"noema.cantus.v1", "seeds":32,
        "parent_genetic":inherited.map(Cadence::label), "parent_learned":learned.map(Cadence::label),
        "linked_counts":linked,"ordinary_counts":ordinary,"changed_cadence":novel_link_count,
        "examples":samples.into_iter().map(|(c,gaps)| serde_json::json!([c.label(),gaps])).collect::<Vec<_>>(),
        "parents_unchanged":true,"new_identity_and_empty_experience":true,
        "bundle_round_trip":true,"unrelated_rejected":true,"portable_dna":portable_dna.unwrap()
    });
    std::fs::write(
        out.join("symphony-cantus.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_rhythm(out: &std::path::Path) {
    use noema_core::microfauna::Form;
    let mut totals = [0; 3];
    for (i, form) in Form::PRISM.into_iter().cycle().take(32).enumerate() {
        let g = form.generate(i as u64 + 400);
        let phrase = phoneme::compose(&g, Cue::Invite, 0.1);
        let mut early = Listening::default();
        let mut late = Listening::default();
        let unexposed = Listening::default();
        for _ in 0..13 {
            early.observe(phrase.with_cadence(Cadence::QuickStart).gaps(), 0.9);
            late.observe(phrase.with_cadence(Cadence::LateStart).gaps(), 0.9);
        }
        totals[0] += usize::from(early.choose(&g) == Cadence::QuickStart);
        totals[1] += usize::from(late.choose(&g) == Cadence::LateStart);
        totals[2] += usize::from(unexposed.choose(&g) == Listening::inherited(&g));
    }
    assert_eq!(totals, [32, 32, 32]);
    let mut a = Crawler::from_seed(311, MqVec2::ZERO);
    let mut b = Crawler::from_seed(311, MqVec2::ZERO);
    let base = phoneme::compose(&a.genome, Cue::Invite, 0.);
    for _ in 0..13 {
        a.hear(b.voice_id, base.with_cadence(Cadence::QuickStart), 24.)
            .unwrap();
        b.hear(a.voice_id, base.with_cadence(Cadence::LateStart), 24.)
            .unwrap();
    }
    let left = base.with_cadence(a.voice_cadence());
    let right = base.with_cadence(b.voice_cadence());
    assert_eq!(left.notes, right.notes);
    assert_ne!(left.offset_ms(1), right.offset_ms(1));
    let audition = |audio: &SoundEngine, frame, rate| {
        if frame == rate / 2 || frame == rate * 5 / 2 {
            audio.tone_exchange(
                (&a.genome.sonic, -0.72, left),
                Some((&b.genome.sonic, 0.72, right)),
            );
        }
    };
    crate::audio::capture_brush(&out.join("symphony-rhythm.wav"), audition)
        .expect("Synthesize the actual timing contrast");
    let report = serde_json::json!({"schema":"noema.rhythm-weave.v1","paired_genomes":32,
        "quick_start_matches":totals[0],"late_start_matches":totals[1],"control_inherited":totals[2],
        "pitch_cue":phoneme::decode(left.notes).unwrap().label(),"pitches_hz":left.notes,
        "emitter_gaps_ms":[left.gaps(),right.gaps()],
        "limitation":"Scripted repeated exposure; not spontaneous communication conventions."});
    std::fs::write(
        out.join("symphony-rhythm.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_palimpsest(out: &std::path::Path) {
    let mut recipient = Crawler::from_seed(711, MqVec2::ZERO);
    let speaker = Crawler::from_seed(142, MqVec2::new(140., 0.));
    let phrase = phoneme::compose(&speaker.genome, Cue::Invite, 0.2);
    assert!(recipient.hear(speaker.voice_id, phrase, 140.).is_some());
    for _ in 0..20 {
        recipient.voice_evidence(0.1, &[(speaker.voice_id, speaker.head_pos())], None);
    }
    let store =
        crate::persistence::PersistenceStore::with_root(out.join("isolated-experience-data"));
    let archive = recipient.experience_archive();
    let first = store
        .export_experience(&archive)
        .expect("export experience v1");
    let second = store
        .export_experience(&archive)
        .expect("reserve a separate version");
    assert_ne!(first, second);
    assert_eq!(
        std::fs::read(&first).unwrap(),
        std::fs::read(second).unwrap()
    );
    let fresh = Crawler::from_seed(711, MqVec2::ZERO);
    assert!(fresh.last_heard.is_none() && fresh.experience_archive().observations().is_empty());
    let reviewed = store
        .review_experience(&fresh.genome)
        .expect("read archive in fresh specimen");
    assert_eq!(reviewed.observations().len(), 2);
    let recovered = reviewed
        .latest_phrase()
        .expect("recover a real heard motif");
    assert_eq!(recovered.notes, phrase.notes);
    crate::audio::capture_brush(
        &out.join("symphony-palimpsest.wav"),
        |audio, frame, rate| {
            if frame == rate / 2 || frame == rate * 2 {
                audio.tone_exchange((&fresh.genome.sonic, 0., recovered), None);
            }
        },
    )
    .expect("Audition the reloaded motif through the native mixer");
    assert!(
        fresh.last_heard.is_none()
            && fresh.last_call.is_none()
            && fresh.experience_archive().observations().is_empty()
    );
    let fixture = recipient.experience.archive(&recipient.genome, 1);
    std::fs::write(
        out.join("symphony-palimpsest.json"),
        fixture.encode().unwrap(),
    )
    .unwrap();
}

pub(crate) fn capture_tone_exchange(path: &std::path::Path) -> serde_json::Value {
    let mut a = Crawler::from_seed(711, MqVec2::new(-75., 0.));
    let mut b = Crawler::from_seed(142, MqVec2::new(66., 16.));
    let exchanges = [
        (Intent::Explore, Intent::Drift),
        (Intent::Socialize, Intent::Revisit),
        (Intent::Rest, Intent::Rest),
    ];
    let mut calls = Vec::new();
    let mut marks = Vec::new();
    crate::audio::capture_brush(path, |audio, frame, rate| {
        if frame.is_multiple_of(rate / 100) {
            let peers = [(a.voice_id, a.head_pos()), (b.voice_id, b.head_pos())];
            for crawler in [&mut a, &mut b] {
                crawler.tick_reception(0.01, &peers);
                crawler.tick_signals(0.01);
                crawler.profile.age_seconds += 0.01;
            }
        }
        let start = rate / 3;
        let spacing = rate * 13 / 10;
        if frame >= start && (frame - start).is_multiple_of(spacing) {
            let i = ((frame - start) / spacing) as usize;
            if let Some(&(intent_a, intent_b)) = exchanges.get(i) {
                a.intent = intent_a;
                b.intent = intent_b;
                let (outgoing, answer) = exchange_tones(&mut a, &mut b, 134., -0.65, 0.63, audio);
                let onset = |phrase:phoneme::Phrase, delay:u16| [0,1,2].map(|note| frame + u32::from(phrase.offset_ms(note)+delay)*rate/1000);
                marks.push(serde_json::json!({
                    "call": {"cue":a.last_call.unwrap().0.label(), "start_frames":onset(outgoing,0)},
                    "reply": answer.map(|p| serde_json::json!({"cue":b.pending_chime.as_ref().unwrap().cue.label(),
                        "start_frames":onset(p,outgoing.response_start_ms())}))
                }));
                calls.push((
                    a.last_call.unwrap().0,
                    b.last_heard.unwrap().0,
                    b.pending_chime.as_ref().unwrap().cue,
                ));
            }
        }
    })
    .expect("Render real native exchange");
    assert_eq!(calls.len(), exchanges.len());
    assert!(calls.iter().all(|(call, heard, _)| call == heard));
    assert_eq!(calls[2].2, Cue::Settle);
    assert_eq!(a.remembered_voice().meetings, 3);
    assert_eq!(b.remembered_voice().meetings, 3);
    serde_json::json!({"sample_rate":44100,"exchanges":marks})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_cadence_link_keeps_learned_state_out_of_descendants() {
        let out = std::env::temp_dir().join(format!(
            "noema-cantus-{}-{}",
            std::process::id(),
            IndividualId::fresh().short()
        ));
        std::fs::create_dir(&out).unwrap();
        capture_cantus(&out);
        std::fs::remove_file(out.join("symphony-cantus.json")).unwrap();
        std::fs::remove_dir(out).unwrap();
    }

    #[test]
    fn active_restore_keeps_identity_without_reusing_the_runtime_voice() {
        let a = Crawler::from_seed(334, MqVec2::ZERO);
        let clone = Crawler::from_seed(334, MqVec2::ZERO);
        let again = Crawler::from_active(a.to_active(), MqVec2::ZERO);
        assert_eq!(a.genome, clone.genome);
        assert_eq!(a.individual_id, again.individual_id);
        assert_ne!(a.individual_id, clone.individual_id);
        assert_ne!(a.voice_id, again.voice_id);
    }

    #[test]
    fn only_reciprocally_familiar_social_specimens_draw_each_other_closer() {
        let make = |x| Crawler::from_seed(334, MqVec2::new(x, 0.));
        let mut c = [make(0.), make(180.), make(270.)];
        for one in &mut c {
            one.intent = Intent::Socialize;
        }
        let trained = |listener: &mut Crawler, id| {
            let heard = Heard::from_notes(Cue::Greet.encode(240.), 35.).unwrap();
            for t in [0., 4., 8.] {
                listener.ear_memory.receive(id, heard, 120, t);
            }
            listener.profile.age_seconds = 8.;
        };
        let (a, b) = (c[0].voice_id, c[1].voice_id);
        trained(&mut c[0], b);
        assert!(advance_accord(&mut c, 0.033).iter().all(Option::is_none));
        trained(&mut c[1], a);
        let v = c.each_ref().map(|one| one.vel);
        let links = advance_accord(&mut c, 0.033);
        let report = links[0].unwrap();
        assert_eq!(links.iter().flatten().count(), 1);
        assert!(report.strength >= 0.43);
        let kick = c[0].vel - v[0];
        assert!(kick.length() > 0.3 && kick.length() < 1.2 && kick.x > 0.);
        assert!((kick + c[1].vel - v[1]).length() < 0.0001);
        assert_eq!(v[2], c[2].vel);
        c[1].guided_for = 1.;
        assert!(advance_accord(&mut c, 0.033).iter().all(Option::is_none));
        c[1].guided_for = 0.;
        c[0].profile.age_seconds = 41.;
        assert!(advance_accord(&mut c, 0.033).iter().all(Option::is_none));
    }

    #[test]
    fn corridor_tapers_smoothly_and_checks_only_the_finite_meeting_segment() {
        let a = MqVec2::ZERO;
        let b = MqVec2::new(180., 0.);
        for side in [-1., 1.] {
            assert_eq!(corridor_clearance(a, b, MqVec2::new(100., 24. * side)), 0.);
            assert_eq!(corridor_clearance(a, b, MqVec2::new(100., 60. * side)), 0.5);
            assert_eq!(corridor_clearance(a, b, MqVec2::new(100., 96. * side)), 1.);
        }
        assert_eq!(corridor_clearance(a, b, MqVec2::new(290., 0.)), 1.);
        assert_eq!(corridor_clearance(a, a, MqVec2::new(60., 0.)), 0.);
        assert_eq!(corridor_clearance(a, b, MqVec2::new(f32::NAN, 0.)), 0.);
        let slope = |y| corridor_clearance(a, b, MqVec2::new(90., y));
        assert!((24..96).all(|y| slope(y as f32) < slope((y + 1) as f32)));
    }

    #[test]
    fn harbor_limits_added_closing_speed_and_leaves_lateral_motion_alone() {
        let gap = MqVec2::new(158., 0.);
        let v = MqVec2::new(23.9, 100.);
        let impulse = harbor_pull(gap, v, MqVec2::ZERO, 1.188, 0.36);
        assert!(impulse.x > 0. && (v.x + 2. * impulse.x - 24.).abs() < 1e-5);
        assert_eq!(impulse.y, 0.);
        for speed in [24., 40., f32::NAN, f32::INFINITY] {
            assert_eq!(
                harbor_pull(gap, MqVec2::new(speed, 0.), MqVec2::ZERO, 1., 0.4),
                MqVec2::ZERO
            );
        }
        assert_eq!(
            harbor_pull(MqVec2::new(128., 0.), MqVec2::ZERO, MqVec2::ZERO, 1., 0.4),
            MqVec2::ZERO
        );
        assert_eq!(
            harbor_pull(MqVec2::new(311., 0.), MqVec2::ZERO, MqVec2::ZERO, 1., 0.4),
            MqVec2::ZERO
        );
        assert!(harbor_pull(gap, MqVec2::new(-40., 0.), MqVec2::ZERO, 1., 0.4).x > 0.);
    }

    #[test]
    fn a_delayed_reply_uses_the_current_caller_and_solved_head_distance() {
        use noema_core::microfauna::Form;
        let genome = Form::Moth.generate(61);
        let profile = OrganismProfile::new_for_genome(&genome, 1);
        let make =
            || Crawler::from_genome_and_profile(1, genome.clone(), profile.clone(), MqVec2::ZERO);
        let phrase = phoneme::compose(&genome, Cue::Greet, 0.);
        let pending = PendingVoice {
            speaker: 391,
            individual: IndividualId::fresh(),
            phrase,
            remaining: 0.5,
        };
        let mut c = make();
        let head = c.head_pos();
        let inside = head + MqVec2::new(24., 0.);
        c.pending_hear = Some(pending);
        c.tick_reception(0.25, &[(391, inside)]);
        assert_eq!(c.remembered_voice().meetings, 0);
        c.tick_reception(0.26, &[(391, inside)]);
        assert_eq!(c.remembered_voice().meetings, 1);
        let expected = ear_field::sample(&c.rig, to_core(inside));
        assert_eq!(c.last_reception.unwrap().0.chamber, expected.chamber);
        c.tick_reception(1., &[(391, inside)]);
        assert_eq!(c.remembered_voice().meetings, 1);
        for different in [
            vec![],
            vec![(392, inside)],
            vec![(391, head + MqVec2::new(260., 0.))],
        ] {
            let mut c = make();
            c.pending_hear = Some(pending);
            c.tick_reception(0.25, &[(391, inside)]);
            c.tick_reception(0.26, &different);
            c.tick_reception(1., &[(391, inside)]);
            assert!(c.pending_hear.is_none());
            assert!(c.last_heard.is_none() && c.last_reception.is_none());
            assert_eq!(c.remembered_voice().meetings, 0);
        }
    }

    #[test]
    fn catalog_boundaries_and_specimen_generation_are_deterministic() {
        assert_eq!(TOTAL_CATALOG_SPECIMENS, 1_111);
        let c0 = Crawler::from_catalog_id(0, MqVec2::ZERO);
        assert_eq!(c0.instance_id, 1);
        let c_over = Crawler::from_catalog_id(TOTAL_CATALOG_SPECIMENS + 1, MqVec2::ZERO);
        assert_eq!(c_over.instance_id, TOTAL_CATALOG_SPECIMENS);

        let first = Crawler::from_catalog_id(847, MqVec2::new(12.0, -9.0));
        let second = Crawler::from_catalog_id(847, MqVec2::new(12.0, -9.0));
        assert_eq!(first.genome, second.genome);
        assert_eq!(first.rig.nodes.len(), second.rig.nodes.len());
        assert!(!first.rig.nodes.is_empty());
        assert!(first.genome.sonic.root_freq.is_finite());
    }

    #[test]
    fn a_pointer_waypoint_gates_autonomy_until_the_manual_window_ends() {
        let mut c = Crawler::from_seed(194, MqVec2::ZERO);
        let target = MqVec2::new(99., 45.);
        c.guide_to(target);
        assert!(!c.ready_for_autonomy());
        assert_eq!(c.intent, Intent::Guided);
        assert_eq!(c.target_pos, target);
        c.guided_for = 0.0;
        assert!(c.ready_for_autonomy());
    }

    #[test]
    fn received_phrases_expire_and_dont_override_a_manual_waypoint() {
        let mut c = Crawler::from_seed(142, MqVec2::ZERO);
        let destination = MqVec2::new(80., 30.);
        c.guide_to(destination);
        let phrase = phoneme::compose(&c.genome, Cue::Invite, 0.);
        assert!(c.hear(2, phrase, 100.).is_some());
        assert_eq!(c.target_pos, destination);
        assert!(!c.ready_for_autonomy());
        c.tick_signals(3.1);
        assert!(c.heard.is_none() && c.last_heard.is_none());
        assert!(c.hear(4, phrase, 300.).is_none());
        assert_eq!(c.ear_memory.recall(4, c.profile.age_seconds).meetings, 0);
    }

    #[test]
    fn familiar_caller_changes_attention_and_reply_without_confusing_duplicate_dna() {
        let mut listener = Crawler::from_seed(142, MqVec2::ZERO);
        let caller = Crawler::from_seed(711, MqVec2::ZERO);
        let stranger = Crawler::from_seed(711, MqVec2::ZERO);
        assert_ne!(caller.voice_id, stranger.voice_id);
        let origin = listener.head_pos();
        let peer_positions = [
            (caller.voice_id, origin + MqVec2::new(126., 0.)),
            (stranger.voice_id, origin + MqVec2::new(100., 0.)),
        ];
        assert_eq!(
            listener.preferred_peer(&peer_positions).unwrap().0,
            stranger.voice_id
        );
        let phrase = phoneme::compose(&caller.genome, Cue::Invite, 0.3);
        let (heard, first) = listener.hear(caller.voice_id, phrase, 90.).unwrap();
        let quiet = [0.; HIDDEN];
        assert_eq!(
            listener.brain.sing_back(heard, Intent::Drift, quiet, first),
            Some(Cue::Greet)
        );
        for t in [4., 8., 12., 16., 20.] {
            listener.profile.age_seconds = t;
            listener.hear(caller.voice_id, phrase, 90.).unwrap();
            for _ in 0..20 {
                listener.voice_evidence(0.1, &peer_positions, None);
            }
        }
        assert!(listener.trust.estimate(caller.voice_id, Claim::Invite) > 0.75);
        assert_eq!(listener.trust.samples(stranger.voice_id, Claim::Invite), 0);
        let repeat = listener.remembered_voice();
        assert_eq!(repeat.meetings, 6);
        assert_eq!(
            listener.preferred_peer(&peer_positions).unwrap().0,
            caller.voice_id
        );
        assert_eq!(
            listener
                .brain
                .sing_back(heard, Intent::Drift, quiet, repeat),
            Some(Cue::Invite)
        );
        assert_eq!(
            listener
                .brain
                .sing_back(heard, Intent::Drift, listener.thought, repeat),
            Some(Cue::Invite)
        );
        listener.profile.age_seconds = 53.;
        assert_eq!(
            listener.preferred_peer(&peer_positions).unwrap().0,
            stranger.voice_id
        );
    }
    #[test]
    fn moving_caller_is_observed_even_when_listener_does_not_follow() {
        let mut listener = Crawler::from_seed(142, MqVec2::ZERO);
        let caller = Crawler::from_seed(711, MqVec2::ZERO);
        let phrase = phoneme::compose(&caller.genome, Cue::Invite, 0.3);
        listener.guide_to(MqVec2::new(-70., 25.));
        for _ in 0..4 {
            listener.hear(caller.voice_id, phrase, 90.).unwrap();
            for tick in 0..20 {
                listener.voice_evidence(
                    0.1,
                    &[(caller.voice_id, MqVec2::new(100. + 6. * tick as f32, 0.))],
                    None,
                );
            }
        }
        assert_eq!(listener.intent, Intent::Guided);
        assert_eq!(listener.trust.samples(caller.voice_id, Claim::Invite), 4);
        assert!(listener.trust.estimate(caller.voice_id, Claim::Invite) < 0.25);
        assert!(listener.trust.estimate(caller.voice_id, Claim::Settle) == 0.5);
        assert_eq!(listener.last_heard.unwrap().0, Cue::Invite);
    }
    #[test]
    fn scoped_waymark_trials_use_persisted_native_state() {
        let unique = IndividualId::fresh().short();
        let root = std::env::temp_dir().join(format!("noema-waymarks-{unique}"));
        std::fs::create_dir(&root).expect("Create isolated synthetic trial directory");
        let report = waymark_trials(&root).expect("Run native waymark trials");
        let cases = report["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 16);
        let completed = |arm: usize| {
            cases
                .iter()
                .filter(|case| {
                    let rows = case["arms"].as_array().expect("Matched trial arms");
                    rows.get(arm)
                        .is_some_and(|row: &serde_json::Value| !row["second_visit_step"].is_null())
                })
                .count()
        };
        assert!(completed(1) >= 14 && completed(1) >= completed(0) + 8);
        println!("{}", report);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn learned_geometry_changes_a_real_controller_choice_without_a_page() {
        use noema_core::microfauna::Form;
        let page = KnowledgeWeb::new(&mut LexiconEngine::new());
        let target = MqVec2::new(150., 0.);
        let mut learned_routes = 0;
        for form in [Form::Ant, Form::Moth, Form::Centipede, Form::Spider] {
            for seed in 1..=32 {
                let mut c = Crawler::from_microfauna(form, seed, MqVec2::ZERO);
                c.profile.age_seconds = 7.;
                c.profile.personality.contemplation = 1.;
                c.profile.personality.boldness = 0.05;
                c.profile.personality.playfulness = 0.05;
                c.wander_timer = 0.01;
                assert!(!c.ready_for_autonomy());
                assert!(c.autonomy_due(0.02));
                let head = c.head_pos();
                let original = c.intent;
                let ordinal = c.brain_tick;
                c.choose_waypoint(head, None, 0., &page, false, (None, None));
                assert_ne!(c.intent, Intent::Revisit);
                c.intent = original;
                c.brain_tick = ordinal;
                c.choose_waypoint(head, None, 0., &page, false, (None, Some(target)));
                if c.intent == Intent::Revisit {
                    assert_eq!(c.target_pos, target);
                    learned_routes += 1;
                }
                c.guide_to(-target);
                assert!(!c.autonomy_due(0.02));
                assert_eq!(c.target_pos, -target);
            }
        }
        assert!(learned_routes > 0);
        println!("{learned_routes}/128 matched controller fixtures selected the permitted return");
    }

    #[test]
    fn only_a_verified_position_can_lead_an_exploring_creature_and_guidance_wins() {
        let mut lex = LexiconEngine::new();
        let page = KnowledgeWeb::new(&mut lex);
        let (mut receiver, sender, landmark) = wayfinder_fixture(&page);
        assert!(receiver.lead.is_some());
        let head = receiver.head_pos();
        receiver.choose_waypoint(
            head,
            Some((sender.voice_id, landmark)),
            0.,
            &page,
            true,
            (None, None),
        );
        assert_eq!(receiver.intent, Intent::Explore);
        assert_eq!(receiver.target_pos, landmark);
        assert!(receiver.lead.is_none());
        let manual = head + MqVec2::new(-70., 20.);
        receiver.guide_to(manual);
        assert_eq!(receiver.target_pos, manual);
        assert!(receiver.used_lead.is_none());
    }
}
