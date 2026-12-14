//! A paired spatial assay, not a replay of the Sanctuary or evolved language.
use crate::{
    behavior::{Intent, Opportunity},
    dialogue::EarMemory,
    microfauna::Form,
    phoneme::{self, Cue, Heard},
    propulsion::Propulsion,
    temperament::{AuditoryContext, TinyBrain},
    trust::{Claim, VoiceTrust},
    Genome, OrganismProfile, PersonalityVector, SplitMix64, Vec2,
};
use serde::{Deserialize, Serialize};

const DT: f32 = 1.0 / 60.0;
const STEPS: usize = 300;
const DENSITIES: [usize; 2] = [4, 10];
const STATIONS: [Vec2; 2] = [Vec2::new(-114.0, 0.0), Vec2::new(114.0, 0.0)];
const DWELL: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct GroupConfig {
    pub seed: u64,
    pub repeats: u8,
    pub epochs: u8,
}
impl Default for GroupConfig {
    fn default() -> Self {
        Self {
            seed: 0x4e4f_454d_41a1,
            repeats: 6,
            epochs: 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Movement {
    /// Number of listener-epochs with 15 consecutive in-zone steps.
    pub arrivals: u32,
    pub false_rendezvous: u32,
    /// Epochs with two listeners simultaneously satisfying the dwell gate.
    pub group_arrivals: u32,
    pub accepted_calls: u32,
    pub inspected_invites: u32,
    pub travel_millipixels: u64,
}
impl Movement {
    fn add(&mut self, rhs: Self) {
        self.arrivals += rhs.arrivals;
        self.false_rendezvous += rhs.false_rendezvous;
        self.group_arrivals += rhs.group_arrivals;
        self.accepted_calls += rhs.accepted_calls;
        self.inspected_invites += rhs.inspected_invites;
        self.travel_millipixels += rhs.travel_millipixels;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DensityReport {
    pub listeners: usize,
    pub paired_epochs: u32,
    pub listener_epochs_per_arm: u32,
    pub silent: Movement,
    pub signals_only: Movement,
    pub signals_with_memory: Movement,
    pub signals_with_evidence: Movement,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GroupReport {
    pub schema: &'static str,
    pub config: GroupConfig,
    pub physical_steps_per_epoch: usize,
    pub required_station_dwell_steps: u8,
    pub densities: [DensityReport; 2],
    pub limitations: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    Silent,
    Signals,
    Memory,
    Evidence,
}

struct Specimen {
    brain: TinyBrain,
    actuator: Propulsion,
    personality: PersonalityVector,
    speed: f32,
    phase: f32,
    bearing: Vec2,
    start: Vec2,
}

struct Listener {
    memory: EarMemory,
    trust: VoiceTrust,
    position: Vec2,
    velocity: Vec2,
    phase: f32,
    prior: Intent,
    target: Vec2,
    consecutive: [u8; 2],
    visits: [bool; 2],
    travel: f32,
}
impl Listener {
    fn new(body: &Specimen) -> Self {
        Self {
            memory: EarMemory::default(),
            trust: VoiceTrust::default(),
            position: body.start,
            velocity: Vec2::ZERO,
            phase: body.phase,
            prior: Intent::Drift,
            target: body.start,
            consecutive: [0; 2],
            visits: [false; 2],
            travel: 0.0,
        }
    }
    fn reset_motion(&mut self, body: &Specimen) {
        let memory = std::mem::take(&mut self.memory);
        let trust = std::mem::take(&mut self.trust);
        *self = Self::new(body);
        self.memory = memory;
        self.trust = trust;
    }
    fn observe_positions(&mut self) {
        for (s, station) in STATIONS.iter().enumerate() {
            if self.position.distance(*station) <= 44.0 {
                self.consecutive[s] = self.consecutive[s].saturating_add(1);
                self.visits[s] |= self.consecutive[s] >= DWELL;
            } else {
                self.consecutive[s] = 0;
            }
        }
    }
}

fn call_for(g: &Genome, active: bool, now: f64, epoch: u64) -> phoneme::Phrase {
    // Sometimes an inactive station calls exactly like an active one. This
    // is a stimulus, not evidence of creatures intending to deceive.
    let request = if active || epoch.is_multiple_of(3) {
        Intent::Explore
    } else {
        Intent::Rest
    };
    let brain = TinyBrain::from_genome(g);
    let personality = OrganismProfile::new_for_genome(g, 1).personality;
    let state = brain.choose(now, personality, Opportunity::default(), request, epoch);
    phoneme::compose(g, brain.sound_cue(request, state.hidden), state.hidden[2])
}

fn hear_sites(position: Vec2, phrases: [phoneme::Phrase; 2]) -> [Option<Heard>; 2] {
    let mut ears = std::array::from_fn(|s| {
        Heard::from_notes(phrases[s].notes, position.distance(STATIONS[s]))
    });
    // Bounded signal-representation overlap guard. It does not analyze PCM.
    if let [Some(a), Some(b)] = ears {
        if (a.strength - b.strength).abs() < 0.06 {
            ears = [None; 2];
        } else {
            ears[usize::from(a.strength > b.strength)] = None;
        }
    }
    ears
}

fn decide(
    listener: &mut Listener,
    body: &Specimen,
    age: f64,
    tick: usize,
    ordinal: u64,
    ears: [Option<Heard>; 2],
) {
    let choices = std::array::from_fn::<_, 2, _>(|s| {
        let distance = listener.position.distance(STATIONS[s]);
        let key = s as u64 + 1;
        let mut heard = ears[s].filter(|_| tick < 156).map(|mut h| {
            h.strength *= 1.0 - tick as f32 / 156.0;
            h
        });
        let mut echo = listener.memory.recall(key, age);
        if listener.trust.samples(key, Claim::Invite) > 0 {
            heard = heard.map(|h| {
                if h.cue == Cue::Invite {
                    listener.trust.temper(key, h)
                } else {
                    h
                }
            });
            let calibrated = listener.trust.temper_echo(key, echo);
            echo.channels[Cue::Invite.index()] = calibrated.channels[Cue::Invite.index()];
            echo.familiarity = calibrated.familiarity;
        }
        let appeal = heard
            .filter(|h| matches!(h.cue, Cue::Invite | Cue::Greet))
            .map_or(0.0, |h| h.strength);
        let score = distance
            - 86.0 * echo.familiarity
            - 24.0 * echo.channels[Cue::Invite.index()]
            - 38.0 * appeal;
        (score, distance, AuditoryContext { heard, echo })
    });
    let s = usize::from(choices[1].0 < choices[0].0);
    let (_, distance, context) = choices[s];
    let choice = body.brain.choose_listening(
        age,
        body.personality,
        Opportunity {
            words: true,
            familiar: false,
            familiar_landmark: false,
            neighbor_distance: Some(distance),
            current_speed: 2.0,
        },
        listener.prior,
        ordinal,
        context,
    );
    listener.prior = choice.intent;
    listener.target = match choice.intent {
        Intent::Socialize => STATIONS[s] + body.bearing * 26.0,
        Intent::Rest => listener.position,
        _ => body.start + (body.bearing + choice.heading) * 32.0,
    };
}

fn simulate(
    specimens: &[Specimen],
    speakers: &[Genome; 2],
    schedule: &[usize],
    arm: Arm,
    age_offset: f64,
) -> Movement {
    let mut totals = Movement::default();
    let mut listeners: Vec<_> = specimens.iter().map(Listener::new).collect();
    let mut positions = [Vec2::ZERO; 10];
    let mut heard = [[None; 2]; 10];
    for (epoch, &site) in schedule.iter().enumerate() {
        let now = age_offset + epoch as f64 * 5.0;
        let phrases = std::array::from_fn(|s| call_for(&speakers[s], s == site, now, epoch as u64));
        for (i, (listener, body)) in listeners.iter_mut().zip(specimens).enumerate() {
            listener.reset_motion(body);
            if arm != Arm::Silent {
                heard[i] = hear_sites(listener.position, phrases);
                for (s, cue) in heard[i].into_iter().enumerate() {
                    if let Some(cue) = cue {
                        totals.accepted_calls += 1;
                        if matches!(arm, Arm::Memory | Arm::Evidence) {
                            listener
                                .memory
                                .receive(s as u64 + 1, cue, phrases[s].spacing_ms, now);
                        }
                    }
                }
            }
        }

        let mut group_arrived = false;
        for tick in 0..STEPS {
            for (i, listener) in listeners.iter().enumerate() {
                positions[i] = listener.position;
            }
            for (i, (listener, body)) in listeners.iter_mut().zip(specimens).enumerate() {
                if tick % 60 == 0 {
                    decide(
                        listener,
                        body,
                        now + tick as f64 * f64::from(DT),
                        tick,
                        ((epoch * STEPS + tick) / 60) as u64,
                        heard[i],
                    );
                }
                listener.phase += 3.3 * body.speed * DT;
                listener.velocity = body.actuator.steer(
                    listener.velocity,
                    listener.target - listener.position,
                    listener.phase,
                    body.speed,
                    DT,
                );
                // Simultaneous snapshots avoid favoring early iteration slots.
                let mut avoidance = Vec2::ZERO;
                for (j, &other) in positions.iter().take(specimens.len()).enumerate() {
                    if i != j {
                        let gap = positions[i] - other;
                        let d2 = gap.length_squared();
                        if (0.01..576.0).contains(&d2) {
                            avoidance += gap.normalize_or_zero() * (24.0 - d2.sqrt()) * 0.85;
                        }
                    }
                }
                let motion = (listener.velocity + avoidance) * DT;
                listener.position += motion;
                listener.travel += motion.length();
                listener.observe_positions();
            }
            group_arrived |= listeners
                .iter()
                .filter(|l| l.consecutive[site] >= DWELL)
                .take(2)
                .count()
                == 2;
        }
        totals.group_arrivals += u32::from(group_arrived);
        for (listener, ears) in listeners.iter_mut().zip(heard) {
            if arm == Arm::Evidence {
                for (source, cue) in ears.into_iter().enumerate() {
                    // No ground-truth label reaches the controller until it
                    // physically inspects the same station it heard inviting.
                    if listener.visits[source] && cue.is_some_and(|h| h.cue == Cue::Invite) {
                        totals.inspected_invites += 1;
                        listener
                            .trust
                            .record(source as u64 + 1, Claim::Invite, source == site);
                    }
                }
            }
            totals.arrivals += u32::from(listener.visits[site]);
            totals.false_rendezvous += u32::from(listener.visits[1 - site]);
            totals.travel_millipixels += (listener.travel * 1000.0).round() as u64;
        }
    }
    totals
}

/// Two listener densities share founders, announcers, initial poses and
/// station event schedules. The high density has six added listeners.
pub fn run(config: GroupConfig) -> Result<GroupReport, &'static str> {
    if !(1..=32).contains(&config.repeats) || !(1..=16).contains(&config.epochs) {
        return Err("group lab requires repeats in 1..=32 and epochs in 1..=16");
    }
    let mut rng = SplitMix64::new(config.seed);
    let paired_epochs = u32::from(config.repeats) * u32::from(config.epochs);
    let mut densities = DENSITIES.map(|listeners| DensityReport {
        listeners,
        paired_epochs,
        listener_epochs_per_arm: listeners as u32 * paired_epochs,
        silent: Movement::default(),
        signals_only: Movement::default(),
        signals_with_memory: Movement::default(),
        signals_with_evidence: Movement::default(),
    });
    for repeat in 0..usize::from(config.repeats) {
        let speakers = [
            Form::Moth.generate(rng.next_u64()),
            Form::Ant.generate(rng.next_u64()),
        ];
        let first = usize::from(rng.chance(0.5));
        let schedule: Vec<_> = (0..usize::from(config.epochs))
            .map(|i| (first + i / 3) % 2)
            .collect();
        let age = f64::from(rng.range_f32(0.0, 35.0));
        let group: Vec<_> = (0..DENSITIES[1])
            .map(|i| {
                let g = Form::PRISM[(i + repeat) % Form::PRISM.len()].generate(rng.next_u64());
                let phase = rng.range_f32(0.0, std::f32::consts::TAU);
                let bearing = Vec2::from_angle(phase);
                Specimen {
                    brain: TinyBrain::from_genome(&g),
                    actuator: Propulsion::from_genome(&g),
                    personality: OrganismProfile::new_for_genome(&g, 1).personality,
                    speed: g.speed_mul,
                    phase,
                    bearing,
                    start: bearing * rng.range_f32(15.0, 60.0),
                }
            })
            .collect();
        for density in &mut densities {
            let bodies = &group[..density.listeners];
            for (arm, output) in [
                (Arm::Silent, &mut density.silent),
                (Arm::Signals, &mut density.signals_only),
                (Arm::Memory, &mut density.signals_with_memory),
                (Arm::Evidence, &mut density.signals_with_evidence),
            ] {
                output.add(simulate(bodies, &speakers, &schedule, arm, age));
            }
        }
    }
    Ok(GroupReport {
        schema: "noema.spatial-stations.v1", config, physical_steps_per_epoch: STEPS,
        required_station_dwell_steps: DWELL, densities,
        limitations: "Scripted station task with imperfect advertising; no Sanctuary replay, world evolution, or learned vocabulary. Uses production propulsion and local avoidance, not articulated collision geometry. Motion resets each five-second epoch; memory and evidence arms retain auditory traces. The evidence arm retains invite outcomes only after physically inspecting the specific inviting station. An agent can visit both sites. Epochs within a seeded group are not independent.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deterministic_density_study_preserves_paired_stimuli_and_movement_counts() {
        let config = GroupConfig {
            seed: 7,
            repeats: 2,
            epochs: 6,
        };
        let report = run(config).unwrap();
        assert_eq!(report, run(config).unwrap());
        assert_ne!(
            report.densities,
            run(GroupConfig { seed: 13, ..config }).unwrap().densities
        );
        for d in &report.densities {
            assert_eq!(d.silent.accepted_calls, 0);
            assert!(d.signals_only.accepted_calls > 0);
            assert_eq!(
                d.signals_only.accepted_calls,
                d.signals_with_memory.accepted_calls
            );
            assert_eq!(
                d.signals_only.accepted_calls,
                d.signals_with_evidence.accepted_calls
            );
            assert_eq!(d.signals_with_memory.inspected_invites, 0);
            assert!(d.signals_with_evidence.inspected_invites > 0);
            assert!(
                d.signals_with_evidence.inspected_invites <= d.signals_with_evidence.accepted_calls
            );
            assert!(d.signals_only.arrivals > 0 && d.signals_only.false_rendezvous > 0);
            for arm in [
                d.silent,
                d.signals_only,
                d.signals_with_memory,
                d.signals_with_evidence,
            ] {
                assert!(arm.travel_millipixels > 0 && arm.arrivals <= d.listener_epochs_per_arm);
                assert!(
                    arm.false_rendezvous <= d.listener_epochs_per_arm
                        && arm.group_arrivals <= d.paired_epochs
                );
            }
        }
        assert!(serde_json::to_string(&report)
            .unwrap()
            .contains("noema.spatial-stations.v1"));
    }

    #[test]
    fn only_physical_dwell_counts_as_arrival_and_config_is_bounded() {
        let g = Form::Ant.generate(19);
        let body = Specimen {
            brain: TinyBrain::from_genome(&g),
            actuator: Propulsion::from_genome(&g),
            personality: OrganismProfile::new_for_genome(&g, 1).personality,
            speed: g.speed_mul,
            phase: 0.,
            bearing: Vec2::new(1., 0.),
            start: Vec2::ZERO,
        };
        let mut agent = Listener::new(&body);
        agent.target = STATIONS[0];
        for _ in 0..DWELL {
            agent.observe_positions();
        }
        assert_eq!(agent.visits, [false; 2]);
        agent.position = STATIONS[0];
        for _ in 1..DWELL {
            agent.observe_positions();
        }
        assert_eq!(agent.visits, [false; 2]);
        agent.observe_positions();
        assert_eq!(agent.visits, [true, false]);
        assert!(run(GroupConfig {
            repeats: 0,
            ..GroupConfig::default()
        })
        .is_err());
        assert!(run(GroupConfig {
            epochs: 17,
            ..GroupConfig::default()
        })
        .is_err());
    }
}
