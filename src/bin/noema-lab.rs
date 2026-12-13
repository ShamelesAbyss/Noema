//! Batch the spatial-station assay without touching any Sanctuary data.
//! Report order and content depend on the experiment design, not thread count.
use noema_core::{
    group_lab::{self, DensityReport, GroupConfig, GroupReport, Movement},
    SplitMix64,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
    thread,
    time::Instant,
};
mod study_archive;

const MAX_STUDIES: u16 = 128;
const MAX_WORKERS: u8 = 8;
const MAX_EPOCHS_TOTAL: usize = 2_048;
const MAX_CONFIG_BYTES: u64 = 4_096;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    initial_seed: u64,
    scenarios: u16,
    workers: u8,
    repeats: u8,
    epochs: u8,
}

impl Default for Config {
    fn default() -> Self {
        let base = GroupConfig::default();
        Self {
            initial_seed: base.seed,
            scenarios: 8,
            workers: 2,
            repeats: base.repeats,
            epochs: base.epochs,
        }
    }
}

/// Omit execution settings: e.g. using four workers neither changes the
/// design nor makes an otherwise identical report hash differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Design {
    initial_seed: u64,
    scenarios: u16,
    repeats: u8,
    epochs: u8,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Scenario {
    ordinal: u16,
    experiment: GroupReport,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct ArmTotal {
    arrivals: u64,
    false_rendezvous: u64,
    group_arrivals: u64,
    accepted_calls: u64,
    inspected_invites: u64,
    travel_millipixels: u64,
}
impl ArmTotal {
    fn add(&mut self, arm: Movement) {
        self.arrivals += u64::from(arm.arrivals);
        self.false_rendezvous += u64::from(arm.false_rendezvous);
        self.group_arrivals += u64::from(arm.group_arrivals);
        self.accepted_calls += u64::from(arm.accepted_calls);
        self.inspected_invites += u64::from(arm.inspected_invites);
        self.travel_millipixels += arm.travel_millipixels;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
struct DensityTotal {
    listeners: usize,
    epochs_per_arm: u64,
    listener_epochs_per_arm: u64,
    silent: ArmTotal,
    signals_only: ArmTotal,
    signals_with_memory: ArmTotal,
    signals_with_evidence: ArmTotal,
}

impl DensityTotal {
    fn combine(&mut self, report: &DensityReport) {
        self.listeners = report.listeners;
        self.epochs_per_arm += u64::from(report.paired_epochs);
        self.listener_epochs_per_arm += u64::from(report.listener_epochs_per_arm);
        self.silent.add(report.silent);
        self.signals_only.add(report.signals_only);
        self.signals_with_memory.add(report.signals_with_memory);
        self.signals_with_evidence.add(report.signals_with_evidence);
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Report {
    schema: &'static str,
    design: Design,
    totals: [DensityTotal; 2],
    scenarios: Vec<Scenario>,
    limitations: &'static str,
}

fn run(config: Config) -> Result<Report, &'static str> {
    if !(1..=MAX_STUDIES).contains(&config.scenarios)
        || !(1..=MAX_WORKERS).contains(&config.workers)
        || !(1..=32).contains(&config.repeats)
        || !(1..=16).contains(&config.epochs)
    {
        return Err("multiverse requires 1..=128 scenarios, 1..=8 workers, 1..=32 repeats and 1..=16 epochs");
    }
    let count = usize::from(config.scenarios);
    if count * usize::from(config.repeats) * usize::from(config.epochs) > MAX_EPOCHS_TOTAL {
        return Err("multiverse study exceeds 2048 scenario × repeat × epoch combinations");
    }
    let mut rng = SplitMix64::new(config.initial_seed);
    let seeds: Vec<_> = (0..count).map(|_| rng.next_u64()).collect();
    let run_one = |i: usize, seed: u64| {
        group_lab::run(GroupConfig {
            seed,
            repeats: config.repeats,
            epochs: config.epochs,
        })
        .map(|experiment| Scenario {
            ordinal: i as u16,
            experiment,
        })
    };
    let workers = usize::from(config.workers).min(count);
    let mut scenarios: Vec<_> = if workers == 1 {
        seeds
            .into_iter()
            .enumerate()
            .map(|(i, seed)| run_one(i, seed))
            .collect::<Result<_, _>>()?
    } else {
        thread::scope(|scope| {
            let mut handles = Vec::with_capacity(workers);
            let seeds = seeds.as_slice();
            for lane in 0..workers {
                let handle = thread::Builder::new()
                    .name(format!("multiverse-{lane}"))
                    .spawn_scoped(scope, move || {
                        (lane..count)
                            .step_by(workers)
                            .map(|i| run_one(i, seeds[i]))
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .map_err(|_| "could not start a native multiverse worker")?;
                handles.push(handle);
            }
            let mut ready = Vec::with_capacity(count);
            for handle in handles {
                ready.extend(
                    handle
                        .join()
                        .map_err(|_| "a multiverse worker panicked")??,
                );
            }
            Ok::<_, &'static str>(ready)
        })?
    };
    scenarios.sort_unstable_by_key(|item| item.ordinal);
    let mut totals = std::array::from_fn::<_, 2, _>(|_| DensityTotal::default());
    for scenario in &scenarios {
        for (total, density) in totals.iter_mut().zip(&scenario.experiment.densities) {
            total.combine(density);
        }
    }
    Ok(Report {
        schema: "noema.multiverse.v1",
        design: Design {
            initial_seed: config.initial_seed,
            scenarios: config.scenarios,
            repeats: config.repeats,
            epochs: config.epochs,
        },
        totals,
        scenarios,
        limitations: "Batches the scripted two-station movement assay, not a live ecology or model of evolving dialects. Totals are descriptive counts; repeated trials and listeners within each group are not independent. Identical scheduling-independent replay is verified within the same binary/environment, not across floating-point targets.",
    })
}

fn match_fm(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    let usage = "usage: noema-lab --match-fm RATE CLIP.pcm ONSET1 ONSET2 ONSET3 (sample indices)";
    let rate: u32 = args.next().ok_or(usage)?.to_str().ok_or(usage)?.parse()?;
    if !(8_000..=96_000).contains(&rate) {
        return Err("sample rate outside 8000–96000 Hz".into());
    }
    let path = args.next().ok_or(usage)?;
    let mut marks = [0; 3];
    for m in &mut marks {
        *m = args.next().ok_or(usage)?.to_str().ok_or(usage)?.parse()?;
    }
    if args.next().is_some() {
        return Err(usage.into());
    }
    let mut bytes = Vec::new();
    let limit = u64::from(rate) * 4;
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit || !bytes.len().is_multiple_of(2) {
        return Err("expected at most two seconds of mono s16le PCM".into());
    }
    let samples: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| f32::from(i16::from_le_bytes(*p)) / 32768.)
        .collect();
    let result = match noema_core::fm_assay::match_call(&samples, rate, marks) {
        Some(hit) => {
            serde_json::json!({"cue":hit.cue.label(),"root_hz":hit.root_hz,"weakest_note":hit.weakest_note})
        }
        None => serde_json::json!({"cue":null}),
    };
    println!("{result}");
    Ok(())
}

fn listen(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    let rate: u32 = args
        .next()
        .ok_or("usage: noema-lab --listen RATE CLIP.pcm")?
        .to_str()
        .ok_or("invalid sample rate")?
        .parse()?;
    if !(8_000..=96_000).contains(&rate) {
        return Err("sample rate outside 8000–96000 Hz".into());
    }
    let path = args.next().ok_or("supply a mono s16le PCM clip")?;
    if args.next().is_some() {
        return Err("supply one clip only".into());
    }
    let mut bytes = Vec::new();
    let limit = u64::from(rate) * 4;
    std::fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit || !bytes.len().is_multiple_of(2) {
        return Err(
            "clip must contain complete mono s16le samples and be no more than two seconds".into(),
        );
    }
    let samples: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| f32::from(i16::from_le_bytes(*p)) / 32768.)
        .collect();
    let output = match noema_core::wave_onset::decode_passage(&samples, rate) {
        Some(p) => {
            let ms = p
                .onset_samples
                .map(|sample| sample as f64 * 1000. / f64::from(rate));
            let gaps = [
                (ms[1] - ms[0]).round() as u16,
                (ms[2] - ms[1]).round() as u16,
            ];
            serde_json::json!({"cue":p.decoded.cue.label(),"frequencies_hz":p.decoded.frequencies_hz,
            "onset_ms":ms,"spectral_concentration":p.decoded.concentration,
            "cadence": noema_core::rhythm::classify(gaps).map(|c|c.label())})
        }
        None => serde_json::json!({"cue":null, "cadence":null}),
    };
    println!("{output}");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|arg| arg == "--match-fm").is_some() {
        return match_fm(args);
    }
    if args.next_if(|arg| arg == "--listen").is_some() {
        return listen(args);
    }
    if args.next_if(|arg| arg == "--bench-body").is_some() {
        let config = if let Some(path) = args.next() {
            let mut bytes = Vec::new();
            std::fs::File::open(path)?
                .take(MAX_CONFIG_BYTES + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_CONFIG_BYTES {
                return Err("configuration exceeds 4096 bytes".into());
            }
            serde_json::from_slice(&bytes)?
        } else {
            noema_core::body_bench::BodyBenchConfig::default()
        };
        if args.next().is_some() {
            return Err("usage: noema-lab --bench-body [configuration.json]".into());
        }
        let results = noema_core::body_bench::run(config)?;
        println!("{}", serde_json::to_string_pretty(&results)?);
        return Ok(());
    }
    let inspect_design = args.next_if(|arg| arg == "--inspect-design").is_some();
    if inspect_design || args.next_if(|arg| arg == "--inspect-study").is_some() {
        let archive_path = args.next().ok_or("supply one study archive path")?;
        if args.next().is_some() {
            return Err("supply one study archive path".into());
        }
        let loaded = study_archive::inspect(Path::new(&archive_path))?;
        eprintln!("Study SHA-256: {}", loaded.sha256);
        let mut out = std::io::stdout().lock();
        if inspect_design {
            out.write_all(&loaded.design)?;
            out.write_all(b"\n")?;
        } else {
            out.write_all(&loaded.report)?;
        }
        return Ok(());
    }
    let mut show_timing = false;
    let mut save = None;
    let mut path = None;
    while let Some(arg) = args.next() {
        if arg == "--timing" && !show_timing {
            show_timing = true;
        } else if arg == "--archive" && save.is_none() {
            save = Some(
                args.next()
                    .filter(|value| !value.to_string_lossy().starts_with('-'))
                    .ok_or("supply an unused output path for --archive")?,
            );
        } else if arg.to_string_lossy().starts_with('-') || path.replace(arg).is_some() {
            return Err("usage: noema-lab [configuration.json] [--timing] [--archive PATH]".into());
        }
    }
    let config = if let Some(path) = path {
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(MAX_CONFIG_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_CONFIG_BYTES {
            return Err("configuration exceeds 4096 bytes".into());
        }
        serde_json::from_slice(&bytes)?
    } else {
        Config::default()
    };

    let start = Instant::now();
    let report = run(config)?;
    let elapsed = start.elapsed();
    let mut bytes = serde_json::to_vec_pretty(&report)?;
    bytes.push(b'\n');
    if let Some(archive_path) = save {
        let design = serde_json::to_vec(&report.design)?;
        let hash = study_archive::write_archive(Path::new(&archive_path), &design, &bytes)?;
        eprintln!("Archived study SHA-256: {hash}");
    }
    std::io::stdout().lock().write_all(&bytes)?;
    if show_timing {
        eprintln!(
            "multiverse: {:.3} s ({} active workers)",
            elapsed.as_secs_f64(),
            usize::from(config.workers).min(usize::from(config.scenarios))
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduling_does_not_change_order_or_serialized_counters() {
        let config = Config {
            scenarios: 5,
            workers: 1,
            repeats: 1,
            epochs: 4,
            ..Config::default()
        };
        let control = run(config).unwrap();
        for workers in [2, 3, 8] {
            let parallel = run(Config { workers, ..config }).unwrap();
            assert_eq!(control, parallel);
            assert_eq!(
                serde_json::to_vec(&control).unwrap(),
                serde_json::to_vec(&parallel).unwrap()
            );
        }
        let mut seeds = SplitMix64::new(config.initial_seed);
        for (i, scenario) in control.scenarios.iter().enumerate() {
            assert_eq!(usize::from(scenario.ordinal), i);
            assert_eq!(scenario.experiment.config.seed, seeds.next_u64());
        }
        for (i, total) in control.totals.iter().enumerate() {
            assert_eq!(
                total.listener_epochs_per_arm,
                total.epochs_per_arm * total.listeners as u64
            );
            assert_eq!(
                total.signals_with_evidence.arrivals,
                control
                    .scenarios
                    .iter()
                    .map(|s| u64::from(s.experiment.densities[i].signals_with_evidence.arrivals))
                    .sum::<u64>()
            );
        }
    }

    #[test]
    fn rejects_unbounded_or_misspelled_experiments() {
        let config = Config::default();
        assert!(run(Config {
            scenarios: 0,
            ..config
        })
        .is_err());
        assert!(run(Config {
            workers: 9,
            ..config
        })
        .is_err());
        assert!(run(Config {
            repeats: 0,
            ..config
        })
        .is_err());
        assert!(run(Config {
            epochs: 17,
            ..config
        })
        .is_err());
        assert!(run(Config {
            scenarios: 128,
            repeats: 32,
            epochs: 16,
            ..config
        })
        .is_err());
        assert!(serde_json::from_str::<Config>(r#"{"workrs":2}"#).is_err());
    }
}
