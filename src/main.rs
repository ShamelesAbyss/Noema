mod aeterna;
mod aeterna_audio;
mod aetherium;
mod aftertones;
#[cfg(target_os = "android")]
mod android_panels;
mod audio;
#[cfg(any(target_os = "android", test))]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod biosphere;
#[cfg(target_os = "android")]
mod biosphere_audio;
mod chart;
mod chorus_study;
mod circuit_scope;
mod creature;
mod frontier_art;
mod frontier_expedition_journal;
mod frontier_life;
mod frontier_play;
mod frontier_preview;
mod frontier_resident_art;
mod frontier_sound;
mod grove_nursery;
mod individual;
#[cfg(target_os = "android")]
mod inspection_closeup;
mod lexicon;
mod live_frame_study;
mod marginalia;
mod memory_archive;
mod memory_room;
mod microfauna_view;
mod motion_study;
mod navigation;
mod persistence;
mod refrain;
mod region_sound;
mod render;
mod sound_scope;
mod terrain_acoustics;
mod thresholds;
mod trail;
mod visual;
mod voiceprint;
#[cfg(any(target_os = "android", test))]
mod watch_archive;
mod wayfinder;
mod web;
#[cfg(any(target_os = "android", test))]
mod wilds_listening;
mod witness;

use ::rand::Rng;
use audio::SoundEngine;
use creature::{interact_with_peers, Crawler, TOTAL_CATALOG_SPECIMENS};
use lexicon::LexiconEngine;
use macroquad::prelude::{
    clear_background, draw_circle, draw_line, draw_rectangle, draw_rectangle_lines, draw_text,
    get_char_pressed, get_frame_time, get_screen_data, mouse_position, mouse_wheel, next_frame,
    screen_height, screen_width, set_camera, set_default_camera, Camera2D, Color, Conf, KeyCode,
    MouseButton, Vec2,
};
#[cfg(not(target_os = "android"))]
use macroquad::prelude::{
    is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed,
};
use navigation::Navigation;
use noema_core::habitat::Habitat;
use noema_core::microfauna::Form;
use noema_core::{parse_seed_input, Genome, OrganismProfile, SeedSpec, FOUNDING_CATALOG_COUNT};
use persistence::{
    copy_to_clipboard, read_from_clipboard, unix_timestamp_now, PersistenceStore, SavedCollection,
};
use render::{
    draw_crawler_view, draw_gallery_overlay, draw_lineage_overlay, quality_preset_names_used,
};
use web::{open_url_in_browser, KnowledgeWeb};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ModalInput {
    None,
    WikiSearch,
    SeedEntry,
    RenameOrganism,
}

fn window_conf() -> Conf {
    Conf {
        window_title: format!(
            "NOEMA // Synthetic Natural History {}",
            env!("CARGO_PKG_VERSION")
        ),
        window_width: 1480,
        window_height: 940,
        high_dpi: true,
        sample_count: 4,
        platform: macroquad::miniquad::conf::Platform {
            swap_interval: std::env::args()
                .any(|a| {
                    matches!(
                        a.as_str(),
                        "--benchmark-visual"
                            | "--benchmark-aetherium"
                            | "--benchmark-aeterna"
                            | "--benchmark-aeterna-cache"
                            | "--benchmark-aeterna-geometry"
                    )
                })
                .then_some(0),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("--licenses") => {
            print!(
                "{}{}",
                include_str!("../third-party/eidolith/ATTRIBUTION.md"),
                include_str!("../third-party/eidolith/LICENSE"),
            );
            return;
        }
        Some(command @ ("--preview-frontier-v1" | "--explore-frontier-v1")) => {
            let seed = args
                .next()
                .and_then(|arg| arg.to_str()?.parse::<u64>().ok())
                .expect("Supply a decimal u64 seed");
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new expedition directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly a seed and a directory"
            );
            frontier_preview::write_preview(&dir, seed).expect("Write isolated world-plan preview");
            if command == "--explore-frontier-v1" {
                macroquad::Window::from_config(window_conf(), frontier_play::run(seed, None));
            }
            return;
        }
        Some("--network-frontier-v1") => {
            let seed = args
                .next()
                .and_then(|arg| arg.to_str()?.parse::<u64>().ok())
                .expect("Supply a decimal u64 seed");
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new expedition directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly a seed and a directory"
            );
            frontier_preview::travel::write_network_preview(&dir, seed)
                .expect("Write isolated network surveys");
            macroquad::Window::from_config(window_conf(), frontier_play::run_network(seed));
            return;
        }
        Some(
            command @ ("--create-frontier-journal-v1"
            | "--open-frontier-journal-v1"
            | "--verify-frontier-journal-v1"),
        ) => {
            use frontier_play::journal::{Phase, Session};
            let fixture = command == "--verify-frontier-journal-v1";
            let (seed, phase) = if fixture {
                let value = args.next();
                let phase = match value.as_deref().and_then(std::ffi::OsStr::to_str) {
                    Some("create") => Phase::Create,
                    Some("reopen") => Phase::Reopen,
                    _ => panic!("Supply create or reopen for Frontier journal verification"),
                };
                (41, phase)
            } else {
                let seed = args
                    .next()
                    .and_then(|arg| arg.to_str()?.parse::<u64>().ok())
                    .expect("Supply a decimal u64 seed");
                let phase = if command == "--create-frontier-journal-v1" {
                    Phase::Create
                } else {
                    Phase::Reopen
                };
                (seed, phase)
            };
            let dir = std::path::PathBuf::from(
                args.next()
                    .expect("Supply a dedicated Frontier journal directory"),
            );
            let evidence = fixture.then(|| {
                std::path::PathBuf::from(
                    args.next()
                        .expect("Supply a new isolated evidence directory"),
                )
            });
            assert!(
                args.next().is_none(),
                "Unexpected Frontier journal arguments"
            );
            if let Some(out) = evidence.as_ref() {
                use frontier_play::journal::{overlaps, require_separate_profile};
                let out = require_separate_profile(out)
                    .expect("Unsafe Frontier journal evidence directory");
                let dir = require_separate_profile(&dir)
                    .unwrap_or_else(|err| panic!("{}: {err}", phase.prefix()));
                assert!(
                    !overlaps(&dir, &out),
                    "Evidence and journal directories must be independent"
                );
                assert!(
                    !out.exists(),
                    "Frontier journal evidence directory already exists"
                );
            }
            let (journal, network) = Session::start(seed, &dir, phase, fixture)
                .unwrap_or_else(|err| panic!("{}: {err}", phase.prefix()));
            if let Some(out) = evidence.as_ref() {
                std::fs::create_dir(out).expect("Create isolated Frontier journal evidence");
            }
            macroquad::Window::from_config(
                window_conf(),
                frontier_play::journal::launch(seed, evidence, network, journal),
            );
            return;
        }
        Some("--verify-frontier-network-v1") => {
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new evidence directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly one evidence directory"
            );
            frontier_preview::travel::write_network_preview(&dir, 41)
                .expect("Create isolated Frontier bridge evidence");
            macroquad::Window::from_config(window_conf(), frontier_play::verify_network(41, dir));
            return;
        }
        Some("--verify-frontier-life-v1") => {
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new evidence directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly one evidence directory"
            );
            std::fs::create_dir(&dir).expect("Create isolated Frontier life evidence");
            macroquad::Window::from_config(window_conf(), frontier_play::verify_life(41, dir));
            return;
        }
        Some("--verify-frontier-v1") => {
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new evidence directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly one evidence directory"
            );
            frontier_preview::write_preview(&dir, 41).expect("Create isolated Frontier evidence");
            macroquad::Window::from_config(window_conf(), frontier_play::run(41, Some(dir)));
            return;
        }
        Some("--verify-waystone-chorus") => {
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new evidence directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly one evidence directory"
            );
            chorus_study::qualify(&dir)
                .expect("Capture the live waystone admission and its synthetic audio");
            return;
        }
        Some("--capture-aftertones") => {
            let path = std::path::PathBuf::from(args.next().expect("Supply a new WAV path"));
            assert!(args.next().is_none(), "Supply exactly one WAV path");
            audio::capture_aftertones(&path)
                .expect("Render three matched terrain encounter sounds");
            return;
        }
        Some("--verify-aftertones") => {
            let dir =
                std::path::PathBuf::from(args.next().expect("Supply a new evidence directory"));
            assert!(
                args.next().is_none(),
                "Supply exactly one evidence directory"
            );
            std::fs::create_dir(&dir).expect("Create isolated Aftertones evidence");
            let evidence = aftertones::route_trials(&dir).expect("Run matched Aftertones routes");
            std::fs::write(dir.join("aftertone-routes.json"), evidence.to_string())
                .expect("Write Aftertones routes");
            return;
        }
        _ => {}
    }
    macroquad::Window::from_config(window_conf(), run_desktop());
}

#[cfg(target_os = "android")]
mod android_controls;
#[cfg(any(target_os = "android", test))]
mod android_gestures;

async fn run_desktop() {
    run_application(None, None).await;
}

async fn run_application(
    mobile_nursery_root: Option<std::path::PathBuf>,
    mobile_jar: Option<(std::path::PathBuf, u64)>,
) {
    let mut args = std::env::args().skip(1);
    let subcommand = args.next();
    if subcommand.as_deref() == Some("--benchmark-aeterna-geometry") {
        let path = std::path::PathBuf::from(
            args.next()
                .expect("Supply a new geometry evidence directory"),
        );
        aeterna::benchmark_nebula_mesh(&path)
            .await
            .expect("Write matched nebula geometry experiment");
        return;
    }
    if subcommand.as_deref() == Some("--benchmark-aeterna-cache") {
        let path =
            std::path::PathBuf::from(args.next().expect("Supply a new cache evidence directory"));
        aeterna::benchmark_still_cache(&path)
            .await
            .expect("Write matched still Garden experiment");
        return;
    }
    if subcommand.as_deref() == Some("--benchmark-aeterna") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new timing JSON path"));
        aeterna::benchmark(&path)
            .await
            .expect("Write bounded garden timing report");
        return;
    }
    if subcommand.as_deref() == Some("--capture-region-score") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&out).expect("Create isolated score test directory");
        audio::capture_region_score(&out.join("regional-control.wav"), false)
            .expect("Render the fixed companion without an underlay");
        audio::capture_region_score(&out.join("regional-companion.wav"), true)
            .expect("Render the same companion with regional accompaniment");
        return;
    }
    if subcommand.as_deref() == Some("--capture-listening-atlas") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new PNG path"));
        aetherium::capture_listening_atlas(&path).await;
        return;
    }
    if subcommand.as_deref() == Some("--capture-aeterna-weather-solo") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a new capture directory"));
        std::fs::create_dir(&out).expect("Create isolated weather capture directory");
        for (name, cue, solo) in [
            ("solo", 0, true),
            ("solo-control", 2, true),
            ("with-score", 0, false),
        ] {
            audio::capture_aeterna_weather_mix(
                &out.join(format!("{name}.wav")),
                cue,
                true,
                aeterna_audio::Weather::Rain,
                solo,
            )
            .expect("Render weather through the live mixer");
        }
        return;
    }
    if subcommand.as_deref() == Some("--capture-aeterna-listening") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a new capture directory"));
        std::fs::create_dir(&out).expect("Create isolated listening capture directory");
        let mut garden = aeterna::Garden::default();
        let viewport = Vec2::new(screen_width(), screen_height());
        let config = aeterna::GardenSettings {
            nature: true,
            weather: aeterna_audio::Weather::Rain,
            weather_only: true,
            playing: true,
            reduced_motion: true,
            ..Default::default()
        };
        for (name, frames, level, panel) in [
            ("still-a", 4, 0., false),
            ("still-b", 12, 0.8, false),
            ("listening-room", 4, 0.8, true),
        ] {
            for _ in 0..frames {
                garden.advance(0.05, config);
                garden.draw(viewport, config, level);
                if panel {
                    aeterna::listening_panel(viewport, config);
                }
                next_frame().await;
            }
            garden.draw(viewport, config, level);
            if panel {
                aeterna::listening_panel(viewport, config);
            }
            let path = out.join(format!("{name}.png"));
            let frame = get_screen_data();
            frame.export_png(path.to_str().expect("PNG path must be UTF-8"));
            if panel {
                aeterna::assert_listening_capture(viewport, &frame);
            }
        }
        return;
    }
    if subcommand.as_deref() == Some("--capture-aeterna-weather") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a new capture directory"));
        std::fs::create_dir(&out).expect("Create isolated weather capture directory");
        for weather in aeterna_audio::Weather::ALL {
            let path = out.join(format!("{}.wav", weather.name().to_ascii_lowercase()));
            audio::capture_aeterna_weather(&path, 2, true, weather)
                .expect("Render matched weather through the native audio engine");
            if weather != aeterna_audio::Weather::Garden {
                let mut view = aeterna::Garden::default();
                let config = aeterna::GardenSettings {
                    nature: true,
                    weather,
                    playing: true,
                    cue: 2,
                    ..Default::default()
                };
                for _ in 0..4 {
                    view.advance(0.05, config);
                    view.draw(Vec2::new(screen_width(), screen_height()), config, 0.);
                    next_frame().await;
                }
                view.draw(Vec2::new(screen_width(), screen_height()), config, 0.);
                let png = path.with_extension("png");
                get_screen_data().export_png(png.to_str().expect("PNG path must be UTF-8"));
            }
        }
        audio::capture_aeterna(&out.join("dry.wav"), 2, false)
            .expect("Render the same cue without a texture");
        return;
    }
    if subcommand.as_deref() == Some("--capture-aeterna") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a new directory"));
        std::fs::create_dir(&out).expect("Create a new isolated output directory");
        let garden = aeterna::Garden::default();
        for _ in 0..4 {
            garden.draw(
                Vec2::new(screen_width(), screen_height()),
                Default::default(),
                0.,
            );
            next_frame().await;
        }
        garden.draw(
            Vec2::new(screen_width(), screen_height()),
            Default::default(),
            0.,
        );
        let path = out.join("aeterna-garden.png");
        get_screen_data().export_png(path.to_str().expect("Capture path must be UTF-8"));
        audio::capture_aeterna(&out.join("aeterna-moonlit-piano.wav"), 0, false)
            .expect("Render original moonlit piano");
        audio::capture_aeterna(&out.join("aeterna-quiet-garden.wav"), 2, true)
            .expect("Render original garden ambience");
        return;
    }
    if subcommand.as_deref() == Some("--benchmark-aetherium") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new JSON output path"));
        aetherium::benchmark(&path)
            .await
            .expect("Write AETHERIUM benchmark");
        return;
    }
    if subcommand.as_deref() == Some("--capture-aetherium") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        aetherium::capture(&path).await;
        return;
    }
    if subcommand.as_deref() == Some("--audit-voiceprint") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new JSON output path"));
        voiceprint::capture(&path).expect("Write acoustic study without overwriting");
        return;
    }
    if subcommand.as_deref() == Some("--capture-cantus") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        creature::capture_cantus(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-counterpoint") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        marginalia::capture_counterpoint(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-marginalia") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        marginalia::capture(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-witness") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        creature::capture_witness(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-breathing-room") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        creature::capture_breathing_room(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-harbor") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a new output directory"));
        std::fs::create_dir(&path).expect("Create an isolated output directory");
        creature::capture_harbor(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-refrain") {
        let path =
            std::path::PathBuf::from(args.next().expect("Supply an isolated output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_refrain(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-accord") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_accord(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-local-turns") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_turn_floor(&path);
        return;
    }
    if subcommand.as_deref() == Some("--audit-voice-pressure") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a JSON output path"));
        audio::capture_voice_pressure(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-aural-field") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_aural_field(&path);
        return;
    }
    if subcommand.as_deref() == Some("--audit-motor-pulse") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a JSON output path"));
        motion_study::pulse_audit(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-wayfinder") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_wayfinder(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-rhythm") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_rhythm(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-experience") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_palimpsest(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-symphony") {
        let path = std::path::PathBuf::from(args.next().expect("Supply an output directory"));
        std::fs::create_dir_all(&path).expect("Create output directory");
        creature::capture_symphony(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-tone-exchange") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a WAV path"));
        let marks = creature::capture_tone_exchange(&path);
        if let Some(mark_path) = args.next() {
            std::fs::write(mark_path, serde_json::to_vec_pretty(&marks).unwrap())
                .expect("Write native timing marks");
        }
        return;
    }
    if subcommand.as_deref() == Some("--capture-minds") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a Tiny Brain PNG path"));
        creature::capture_minds(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-motion") {
        let path =
            std::path::PathBuf::from(args.next().expect("Supply a motion capture directory"));
        let frames = args
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(96)
            .clamp(1, 150);
        motion_study::capture(&path, frames).await;
        return;
    }
    if subcommand.as_deref() == Some("--verify-waymarks") {
        let out = std::path::PathBuf::from(args.next().expect("Supply a fresh evidence directory"));
        std::fs::create_dir(&out).expect("Create isolated Waymarks evidence directory");
        let result = creature::waymark_trials(&out).expect("Run matched native waymark trials");
        std::fs::write(out.join("waymark-trials.json"), result.to_string())
            .expect("Write waymark evidence");
        return;
    }
    if subcommand.as_deref() == Some("--capture-chorus-panel") {
        let path = args.next().expect("Supply a new Waystone Chorus PNG path");
        chorus_study::capture_panel(&path).await;
        return;
    }
    if subcommand.as_deref() == Some("--capture-aftertones-panel") {
        let path = args.next().expect("Supply an Aftertones PNG path");
        aftertones::capture_panel(&path)
            .await
            .expect("Capture native encounter rings");
        return;
    }
    if subcommand.as_deref() == Some("--capture-thresholds") {
        let path = args.next().expect("Supply a path for the Thresholds PNG");
        let directory = thresholds::Directory::default();
        let extent = Vec2::new(screen_width(), screen_height());
        directory.draw(extent, thresholds::Place::World);
        next_frame().await;
        directory.draw(extent, thresholds::Place::World);
        get_screen_data().export_png(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-visual") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a visual PNG path"));
        visual::capture_scene(&path);
        return;
    }
    if subcommand.as_deref() == Some("--benchmark-visual") {
        let path =
            std::path::PathBuf::from(args.next().expect("Supply a visual benchmark JSON path"));
        visual::benchmark(&path).await;
        return;
    }
    if subcommand.as_deref() == Some("--capture-circuit-scope") {
        let path = std::path::PathBuf::from(args.next().expect("Supply a scope capture directory"));
        std::fs::create_dir_all(&path).expect("Set up circuit scope capture");
        circuit_scope::capture(&path);
        return;
    }
    if subcommand.as_deref() == Some("--capture-wireframe") {
        if let Some(path) = args.next() {
            microfauna_view::capture_prism(std::path::Path::new(&path)).await;
        } else {
            eprintln!("Usage: noema --capture-wireframe <output-directory>");
        }
        return;
    }
    if subcommand.as_deref() == Some("--capture-microfauna") {
        if let Some(path) = args.next() {
            microfauna_view::capture_families(&path);
        } else {
            eprintln!("Usage: noema --capture-microfauna <output.png>");
        }
        return;
    }
    let first_launch_probe = (subcommand.as_deref() == Some("--verify-first-launch")).then(|| {
        let out = std::path::PathBuf::from(
            args.next()
                .expect("Supply a new first-launch evidence directory"),
        );
        std::fs::create_dir(&out).expect("Create an isolated first-launch evidence directory");
        out
    });
    let background_batch_study = subcommand.as_deref() == Some("--study-background-checkpoint");
    let study_case = (background_batch_study
        || subcommand.as_deref() == Some("--study-live-frames"))
    .then(|| {
        let out = std::path::PathBuf::from(
            args.next()
                .expect("Supply a new live frame study directory"),
        );
        let population = match args.next().as_deref() {
            None | Some("2") => 2,
            Some("8") => live_frame_study::MAX_FIXTURE_POPULATION,
            _ => panic!("Use a live-frame study population of 2 or 8"),
        };
        std::fs::create_dir(&out).expect("Create isolated live frame evidence directory");
        (out, population)
    });
    let nursery_root = if subcommand.as_deref() == Some("--symbiogenesis-nursery") {
        let path = std::path::PathBuf::from(
            args.next()
                .expect("Supply a dedicated directory for the isolated grove nursery"),
        );
        assert!(
            args.next().is_none(),
            "Supply exactly one nursery directory"
        );
        Some(grove_nursery::isolated_root(&path).expect("Open isolated grove nursery data"))
    } else {
        None
    };
    let jar = if subcommand.as_deref() == Some("--living-jar") {
        let seed = args
            .next()
            .expect("Supply --living-jar SEED DIRECTORY")
            .parse::<u64>()
            .expect("World seed must be an unsigned integer");
        let folder = args.next().expect("Supply --living-jar SEED DIRECTORY");
        assert!(
            args.next().is_none(),
            "Supply exactly one Living Jar directory"
        );
        let root = aetherium::watch_session::isolated_root(std::path::Path::new(&folder), seed)
            .expect("Open isolated Living Jar");
        Some((root, seed))
    } else {
        mobile_jar
    };
    #[cfg(target_os = "android")]
    let biosphere_root = jar.as_ref().map(|(root, _)| root.clone());
    let jar_seed = jar.as_ref().map(|(_, seed)| *seed);
    let living_jar = jar_seed.is_some();
    let capture_demo_dir = parse_capture_demo_arg();
    if let Some(dir) = &capture_demo_dir {
        std::fs::create_dir_all(dir).expect("Set up native capture");
        std::fs::write(
            std::path::Path::new(dir).join("build-version.txt"),
            env!("CARGO_PKG_VERSION"),
        )
        .expect("Record packaged executable version");
    }
    let nursery_root = nursery_root.or(mobile_nursery_root);
    let nursery_enabled = nursery_root.is_some() || (living_jar && !cfg!(target_os = "android"));
    let store = capture_demo_dir
        .as_ref()
        .map_or_else(PersistenceStore::new, |dir| {
            PersistenceStore::with_root(std::path::Path::new(dir).join("isolated-noema-data"))
        });
    let store = first_launch_probe.as_ref().map_or(store, |dir| {
        PersistenceStore::with_root(dir.join("isolated-noema-data"))
    });
    let store = study_case.as_ref().map_or(store, |(dir, _)| {
        PersistenceStore::with_root(dir.join("isolated-noema-data"))
    });
    let store = nursery_root.map_or(store, PersistenceStore::with_root);
    let store = jar.map_or(store, |(root, _)| PersistenceStore::with_root(root));
    let study_population = study_case.as_ref().map(|(_, population)| *population);
    let mut live_study =
        study_case.map(|(dir, _)| live_frame_study::Study::new(dir, background_batch_study));
    let mut checkpoint_worker = persistence::CheckpointWorker::default();
    let mut settings = store.load_settings();
    let (mut collection, mut storage_warning) = match store.load_collection() {
        Ok(collection) => (collection, None),
        Err(error) => {
            eprintln!("NOEMA collection: {error}");
            (SavedCollection::default(), Some(error))
        }
    };
    let _ = quality_preset_names_used();

    let (mut trail, mut trail_warning) = match store.load_trail() {
        Ok(trail) => (trail, None),
        Err(error) => {
            eprintln!("NOEMA Wikipedia trail: {error}");
            (trail::Trail::default(), Some(error))
        }
    };
    let mut trail_cursor = 0;
    let mut chart_focus = 0;
    let mut show_chart = false;
    let demo_chart = capture_demo_dir.as_ref().map(|_| trail::Trail::demo());
    let mut chart_edges = demo_chart.as_ref().unwrap_or(&trail).connections();
    let mut lexicon = LexiconEngine::new();
    let mut web = if living_jar {
        KnowledgeWeb::isolated(&mut lexicon)
    } else {
        KnowledgeWeb::new(&mut lexicon)
    };
    if living_jar && collection.active_sanctuary.is_empty() {
        settings.max_organisms = 8;
        settings.garden.region_music = true;
    }
    let mut audio = SoundEngine::new(settings.master_volume, settings.muted);
    #[cfg(target_os = "android")]
    let silent_ecology_audio = SoundEngine::disconnected(0., true);
    #[cfg(target_os = "android")]
    let mut wilds_listening = wilds_listening::Listening::default();

    let mut crawlers: Vec<Crawler> = if capture_demo_dir.is_none()
        && !collection.active_sanctuary.is_empty()
    {
        collection
            .active_sanctuary
            .iter()
            .take(8)
            .enumerate()
            .map(|(i, active)| {
                let offset = Vec2::new(-120.0 + i as f32 * 140.0, -110.0 + (i % 2) as f32 * 70.0);
                let start = jar_seed.map_or(offset, |seed| {
                    aetherium::watch_session::perching_spot(
                        noema_core::aetherium::World::living(seed),
                        i,
                    )
                });
                Crawler::from_active(active.clone(), start)
            })
            .collect()
    } else if cfg!(target_os = "android") && living_jar {
        // Native Biosphere creates its own balanced, distributed founders.
        // The branch above still preserves explicitly carried specimens.
        Vec::new()
    } else if let Some(seed) = jar_seed {
        aetherium::watch_session::population(noema_core::aetherium::World::living(seed))
    } else if capture_demo_dir.is_some() {
        vec![
            Crawler::from_catalog_id(7, Vec2::new(-120.0, -130.0)),
            Crawler::from_seed(0x7E9C_4A1F_82B6_D305, Vec2::new(110.0, -70.0)),
        ]
    } else {
        vec![
            Crawler::from_microfauna(Form::Ant, 0x3D18_C409_E5A2_6F11, Vec2::new(-120.0, -130.0)),
            Crawler::from_microfauna(Form::Moth, 0x7E9C_4A1F_82B6_D305, Vec2::new(110.0, -70.0)),
        ]
    };

    if study_population == Some(live_frame_study::MAX_FIXTURE_POPULATION) {
        // Keep the same starter pair and exercise every other body plan.
        for (i, form) in Form::PRISM
            .into_iter()
            .filter(|form| !matches!(form, Form::Ant | Form::Moth))
            .enumerate()
        {
            let position = Vec2::new(-300. + (i % 3) as f32 * 300., 30. + (i / 3) as f32 * 145.);
            crawlers.push(Crawler::from_microfauna(
                form,
                0xA37E_4A00 + i as u64,
                position,
            ));
        }
        assert_eq!(crawlers.len(), live_frame_study::MAX_FIXTURE_POPULATION);
    }

    let mut focal_idx: usize = 0;
    let mut founding_cursor: usize = 7;
    let mut microfauna_next = 0;
    let mut microfauna_last = Form::Ant;
    let mut breeding_parent: Option<Genome> = None;

    let mut navigation = Navigation::default();
    let mut atmosphere = visual::Atmosphere::new();
    let mut frame_meter = visual::FrameMeter::default();
    let mut scope: Option<circuit_scope::Scope> = None;
    let mut garden: Option<aeterna::Garden> = None;
    let mut garden_listening = false;
    let mut memory_room: Option<memory_room::Room> = None;
    let mut garden_transition = aeterna::Dissolve::new();
    let mut return_transition: Option<aeterna::Dissolve> = None;
    let mut last_mouse_screen = Vec2::from(mouse_position());

    let mut habitat = if capture_demo_dir.is_some() {
        Habitat::VesperGyre
    } else {
        Habitat::default()
    };
    let mut habitat_time = 0.0_f32;
    let mut pelagic_view = false;
    // The normal desktop launch belongs to the inhabited world, not the
    // historical Wikipedia exhibition. Its dedicated evidence capture is unchanged.
    let mut world_mode = capture_demo_dir.is_none();
    navigation.open_world = world_mode;
    let mut region_sound = region_sound::RegionSound::default();
    let mut show_world_map = false;
    let (mut world_memory, mut world_warning) = match store.load_aetherium() {
        Ok(state) => (state, None),
        Err(error) => match store.load_aetherium_backup() {
            Ok(Some(recovered)) => (
                recovered,
                Some(format!("Previous checkpoint opened read-only. {error}")),
            ),
            Ok(None) => (aetherium::Memory::default(), Some(error)),
            Err(backup) => (
                aetherium::Memory::default(),
                Some(format!("{error}; backup unavailable: {backup}")),
            ),
        },
    };
    if let Some(seed) = jar_seed {
        world_memory.seed = seed;
    }
    let aetherium = if living_jar {
        noema_core::aetherium::World::living(world_memory.seed)
    } else {
        noema_core::aetherium::World::new(world_memory.seed)
    };
    let mut watch = living_jar.then(|| {
        use aetherium::watch_ecology::WatchEcology;
        navigation.center_observation(aetherium::watch_session::home(aetherium));
        WatchEcology::new(&aetherium::watch_session::sites(aetherium))
    });
    let mut watch_display = aetherium::watch_display::WatchDisplay::default();
    #[cfg(target_os = "android")]
    let mut biosphere = if let (Some(root), Some(ecology)) = (biosphere_root, watch.as_mut()) {
        match biosphere::runtime::Runtime::open(root, aetherium, ecology, &mut crawlers) {
            Ok(mut state) => {
                if crawlers.is_empty() {
                    state.extinct_history(true).await;
                    return;
                }
                world_memory.clock = state.world_clock;
                if let Some((seconds, ticks)) = state.offline_offer() {
                    if biosphere::runtime::offline_choice(seconds, ticks).await
                        && state
                            .apply_offline(ecology, &crawlers, world_memory.clock, ticks)
                            .is_err()
                    {
                        biosphere::runtime::passage(
                            "Offline preview was not saved",
                            "The previous world checkpoint is preserved.",
                        )
                        .await;
                    }
                }
                Some(state)
            }
            Err(_) => {
                biosphere::runtime::passage(
                    "This ecosystem could not open",
                    "The saved world was not changed.",
                )
                .await;
                return;
            }
        }
    } else {
        None
    };
    #[cfg(target_os = "android")]
    let mut biosphere_paused = false;
    #[cfg(target_os = "android")]
    let mut biosphere_speed = 1.;
    #[cfg(target_os = "android")]
    let mut biosphere_journal = false;
    #[cfg(target_os = "android")]
    let biome_atlas = biosphere
        .as_ref()
        .map(|state| android_panels::BiomeAtlas::new(|at| state.engine_sample(at)));
    #[cfg(target_os = "android")]
    let mut shown_tactic_revision = None;
    #[cfg(target_os = "android")]
    let mut biosphere_mixer = biosphere_audio::Mixer::default();
    #[cfg(target_os = "android")]
    let mut wilds_bed = biosphere_audio::WildsBed::default();
    let shelters = noema_core::aetherium::shelter::Shelters::new(aetherium);
    let mut terrain = world_mode.then(aetherium::Terrain::new);
    let atlas = aetherium::Atlas::new(aetherium);
    let mut atlas_recorder = aetherium::history::Recorder::default();
    let mut cathedral_trace: Option<(noema_core::aetherium::echo::Strike, f32)> = None;
    let mut forest = aetherium::forest::Forest::from_trail(aetherium, &trail);
    let mut nursery = grove_nursery::GroveNursery::default();
    let mut stone_route: Option<(u64, Vec2, f32)> = None;
    let mut stone_press = false;

    let mut demo_frame: u32 = 0;
    let mut demo_elapsed: f32 = 0.0;
    let mut demo_wheel_seen = false;

    let mut modal = ModalInput::None;
    let mut modal_buffer = String::new();
    let mut show_inspector = false;
    #[cfg(target_os = "android")]
    let mut specimen_view = inspection_closeup::Session::default();
    #[cfg(target_os = "android")]
    let mut specimen_layer = inspection_closeup::Layer::Anatomy;
    let mut turn_floor = noema_core::turn_floor::TurnFloor::default();
    let mut chorus = aetherium::chorus::Chorus::default();
    let mut show_sound_scope = false;
    let mut show_gallery = false;
    let mut show_lineage = false;
    let mut show_settings = false;
    let mut thresholds = None::<thresholds::Directory>;
    let mut toast_message = String::from(if living_jar {
        "Living Jar | This grove keeps moving while you watch."
    } else if nursery_enabled {
        "Grove nursery enabled | Guide two mature companions beneath a Genesis Grove canopy."
    } else {
        "Welcome to Aetherium | F10 opens Thresholds"
    });
    let mut first_launch_frames = 0;
    let mut first_launch_previous_clock = None;
    let mut first_launch_last_dispatch = false;
    let mut pending_sound_test = None;
    let mut toast_timer: f32 = 4.5;
    let mut autosave_timer: f32 = 0.0;
    macroquad::input::prevent_quit();

    #[cfg(target_os = "android")]
    let mut mobile_palette = android_controls::Palette::new();
    #[cfg(target_os = "android")]
    let mut android_first_frame = true;
    #[cfg(target_os = "android")]
    let smoke_journal_enabled =
        biosphere.is_some() && crate::android_host::smoke_world_seed().is_some();
    #[cfg(target_os = "android")]
    let mut smoke_journal = smoke_journal_enabled;
    #[cfg(target_os = "android")]
    let mut previous_journal_viewport = None;
    #[cfg(target_os = "android")]
    let mut smoke_audio =
        smoke_journal_enabled.then(|| (std::time::Instant::now(), None::<u32>, 0.0_f32, 0.0_f32));
    #[cfg(target_os = "android")]
    let mut android_document = None::<u64>;
    #[cfg(target_os = "android")]
    let mut ecology_document = None::<u64>;

    loop {
        if !world_mode || garden.is_some() || memory_room.is_some() {
            nursery.pause();
        }
        #[cfg(target_os = "android")]
        let touch_frame = {
            use android_controls::Mode;
            let mode = if modal != ModalInput::None {
                Mode::Text
            } else if show_chart {
                Mode::Chart
            } else if biosphere_journal {
                Mode::Journal
            } else if memory_room.is_some() || scope.is_some() || thresholds.is_some() {
                Mode::BackOnly
            } else if garden.is_some() {
                Mode::Garden
            } else if show_settings {
                Mode::Settings
            } else if show_world_map {
                Mode::Atlas
            } else if show_gallery {
                Mode::Gallery
            } else if show_lineage {
                Mode::Lineage
            } else if show_inspector {
                Mode::Inspector
            } else if biosphere.is_some() && world_mode {
                Mode::Wilds
            } else {
                Mode::World
            };
            mobile_palette.begin(mode)
        };
        #[cfg(target_os = "android")]
        let managed_population = biosphere.is_some();
        #[cfg(target_os = "android")]
        let is_key_pressed = |code| {
            // Preserve one population authority. Sandbox spawning/import,
            // mutation and manual breeding still work outside Biosphere.
            !(managed_population
                && matches!(
                    code,
                    KeyCode::R
                        | KeyCode::X
                        | KeyCode::J
                        | KeyCode::I
                        | KeyCode::G
                        | KeyCode::Equal
                        | KeyCode::Minus
                        | KeyCode::U
                        | KeyCode::A
                        | KeyCode::D
                        | KeyCode::Left
                        | KeyCode::Right
                        | KeyCode::L
                        | KeyCode::F4
                        | KeyCode::F8
                        | KeyCode::F9
                        | KeyCode::F10
                        | KeyCode::F12
                        | KeyCode::Tab
                        | KeyCode::O
                ))
                && touch_frame.pressed(code)
        };
        #[cfg(target_os = "android")]
        let is_key_down = |code| touch_frame.down(code);
        #[cfg(target_os = "android")]
        let is_mouse_button_pressed = |button| {
            !touch_frame.captures_pointer && macroquad::input::is_mouse_button_pressed(button)
        };
        #[cfg(target_os = "android")]
        let is_mouse_button_down = |button| {
            !touch_frame.captures_pointer && macroquad::input::is_mouse_button_down(button)
        };
        #[cfg(target_os = "android")]
        if touch_frame.biosphere == Some(android_controls::BiosphereAction::Layer) {
            specimen_layer = specimen_layer.next();
        }
        let closing = macroquad::input::is_quit_requested();
        if closing {
            store.drain_autosave();
        }
        if let Some(receipt) = store.poll_autosave() {
            if let Some(error) = receipt.world_error {
                if world_warning.is_none() {
                    eprintln!("NOEMA world storage: {error}");
                    toast_message = error.clone();
                    toast_timer = 4.;
                }
                world_warning = Some(error);
            }
            record_persist_result(receipt.storage_result, &mut storage_warning);
        }
        #[cfg(target_os = "android")]
        if let Some(state) = biosphere.as_ref() {
            use android_controls::BiosphereAction;
            if let Some(reply) = ecology_document.and_then(android_documents::take) {
                ecology_document = None;
                toast_message = match reply {
                    android_documents::Reply::Exported => "Ecology report saved.".into(),
                    android_documents::Reply::Cancelled => "Ecology export cancelled.".into(),
                    _ => "Could not save the ecology report to the chosen location.".into(),
                };
                toast_timer = 4.;
            }
            match touch_frame.biosphere {
                Some(BiosphereAction::Pause) => biosphere_paused = !biosphere_paused,
                Some(BiosphereAction::Speed) => {
                    biosphere_speed = if biosphere_speed > 1. { 1. } else { 4. };
                }
                Some(BiosphereAction::Journal) => biosphere_journal = !biosphere_journal,
                Some(BiosphereAction::NextResident | BiosphereAction::PreviousResident) => {
                    if !crawlers.is_empty() {
                        let n = crawlers.len();
                        let step = if touch_frame.biosphere == Some(BiosphereAction::NextResident) {
                            1
                        } else {
                            n - 1
                        };
                        focal_idx = (focal_idx + step) % n;
                        navigation.following = true;
                        toast_message = format!("Focused {}", crawlers[focal_idx].display_name());
                        toast_timer = 2.;
                    }
                }
                Some(BiosphereAction::ExportObservation) => {
                    if ecology_document.is_none() {
                        match state
                            .observation_report()
                            .and_then(|report| android_documents::export_observation(&report))
                        {
                            Ok(request) => ecology_document = Some(request),
                            Err(reason) => {
                                toast_message = reason;
                                toast_timer = 4.;
                            }
                        }
                    }
                }
                Some(BiosphereAction::Layer) | None => (),
            }
            if biosphere_journal && is_key_pressed(KeyCode::Escape) {
                biosphere_journal = false;
            }
        }
        #[cfg(target_os = "android")]
        if let (Some(state), Some(ecology)) = (biosphere.as_mut(), watch.as_ref()) {
            if (closing || touch_frame.return_to_hub)
                && state
                    .checkpoint(ecology, &crawlers, world_memory.clock, true)
                    .is_err()
            {
                if !closing {
                    biosphere::runtime::passage(
                        "Could not checkpoint this world",
                        "No older world was overwritten.",
                    )
                    .await;
                    continue;
                }
            }
        }
        #[cfg(target_os = "android")]
        if touch_frame.return_to_hub {
            // Commit the current local session before releasing the native world.
            // A storage error keeps the session open for retry and inspection.
            store.drain_autosave();
            let save = store
                .save_collection(&collection_with_active(&collection, &crawlers))
                .and_then(|()| store.save_settings(&settings))
                .and_then(|()| {
                    if world_mode {
                        store.save_aetherium(&world_memory)
                    } else {
                        Ok(())
                    }
                });
            match save {
                Ok(()) => {
                    if let Some(request) = android_document.take() {
                        android_documents::abandon(request);
                    }
                    if let Some(request) = ecology_document.take() {
                        android_documents::abandon(request);
                    }
                    return;
                }
                Err(error) => {
                    toast_message = format!("Could not return to hub: {error}");
                    toast_timer = 6.;
                }
            }
        }
        if closing {
            if let Some(out_dir) = &first_launch_probe {
                assert_eq!(first_launch_frames, 30);
                assert!(world_warning.is_none() && storage_warning.is_none());
                std::fs::write(
                    out_dir.join("normal-close.json"),
                    b"{\"normal_close\":true}\n",
                )
                .expect("Record native close handler");
            }
            return;
        }
        if first_launch_probe.is_some() && first_launch_frames == 30 {
            // The capture and its final autosave are already sealed. Let the
            // window backend deliver the native close without advancing the
            // fixture or letting another autosave alter the expected files.
            next_frame().await;
            continue;
        }
        let frame_time = get_frame_time();
        if let Some(study) = &mut live_study {
            assert!(
                macroquad::input::get_last_key_pressed().is_none()
                    && !is_mouse_button_down(MouseButton::Left)
                    && !is_mouse_button_down(MouseButton::Right)
                    && !is_mouse_button_down(MouseButton::Middle),
                "Synthetic checkpoint study does not accept operator input"
            );
            if let Some(completion) = checkpoint_worker.poll().expect("Synthetic checkpoint") {
                study.complete(completion);
            }
        }
        let mut profile_frame = live_study
            .as_mut()
            .and_then(|study| study.begin(frame_time));
        if let (Some(study), None) = (&mut live_study, &profile_frame) {
            if let Some(completion) = checkpoint_worker
                .flush()
                .expect("Last synthetic checkpoint")
            {
                study.complete(completion);
            }
            study
                .finish(screen_width(), screen_height(), crawlers.len())
                .expect("Write isolated live-frame timing");
            return;
        }
        let mut capture_requested = false;
        let started_in_world = world_mode;
        audio.poll_output();
        if modal == ModalInput::None && memory_room.is_none() && is_key_pressed(KeyCode::M) {
            if is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl) {
                if !audio.output_available() {
                    audio.retry_output();
                }
                pending_sound_test =
                    Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
                show_settings = garden.is_none();
                garden_listening = garden.is_some();
            } else {
                audio.muted = !audio.muted;
                settings.muted = audio.muted;
                if let Err(error) = store.save_settings(&settings) {
                    storage_warning = Some(error);
                }
            }
        }
        if let Some(deadline) = pending_sound_test {
            if audio.test_output() || std::time::Instant::now() >= deadline {
                pending_sound_test = None;
            }
        }
        frame_meter.observe(frame_time);
        let dt = frame_time.min(0.04);
        if let Some((_, age)) = &mut cathedral_trace {
            *age += frame_time.clamp(0., 0.25);
            if *age >= aetherium::echo::DURATION {
                cathedral_trace = None;
            }
        }
        let sw = screen_width();
        let sh = screen_height();
        let aspect = sw / sh.max(1.0);
        toast_timer = (toast_timer - dt).max(0.0);

        if is_key_pressed(KeyCode::F1) && modal == ModalInput::None {
            frame_meter.enabled = !frame_meter.enabled;
        }
        if focal_idx >= crawlers.len() {
            focal_idx = 0;
        }

        if let Some(view) = &mut garden {
            if let Some(room) = &mut memory_room {
                view.draw(Vec2::new(sw, sh), settings.garden, audio.aeterna_level());
                #[cfg(target_os = "android")]
                let close_memory_room =
                    touch_frame.captures_pointer && is_key_pressed(KeyCode::Escape);
                #[cfg(not(target_os = "android"))]
                let close_memory_room = false;
                if close_memory_room || room.frame(Vec2::new(sw, sh)) {
                    memory_room = None;
                }
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
            if !garden_listening && is_key_pressed(KeyCode::I) {
                memory_room = Some(memory_room::Room::open());
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
            let viewport = Vec2::new(sw, sh);
            if is_key_pressed(KeyCode::F2) || (garden_listening && is_key_pressed(KeyCode::Escape))
            {
                garden_listening = !garden_listening;
            } else if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Z) {
                garden_transition.request_return();
            }
            if garden_transition.tick(dt, settings.garden.reduced_motion) {
                garden = None;
                garden_listening = false;
                audio.update_aeterna(false, Default::default());
                if !settings.garden.reduced_motion {
                    return_transition = Some(aeterna::Dissolve::new());
                }
                last_mouse_screen = Vec2::from(mouse_position());
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
            let previous = settings.garden;
            use aeterna::ListeningAction as Listen;
            let shifted = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            for (key, action) in [
                (KeyCode::R, Listen::Motion),
                (
                    KeyCode::Space,
                    if shifted {
                        Listen::Solo
                    } else {
                        Listen::Playback
                    },
                ),
                (KeyCode::C, Listen::Piece),
                (
                    KeyCode::N,
                    if shifted {
                        Listen::Weather
                    } else {
                        Listen::Nature
                    },
                ),
                (KeyCode::Minus, Listen::Softer),
                (KeyCode::Equal, Listen::Louder),
            ] {
                if is_key_pressed(key) {
                    action.apply(&mut settings.garden);
                }
            }
            if let Some(action) = garden_listening.then(Listen::pressed).flatten() {
                action.apply(&mut settings.garden);
            }
            if is_key_pressed(KeyCode::LeftBracket) {
                settings.garden.tune(-0.1);
            }
            if is_key_pressed(KeyCode::RightBracket) {
                settings.garden.tune(0.1);
            }
            if previous != settings.garden {
                if let Err(error) = store.save_settings(&settings) {
                    toast_message = error;
                    toast_timer = 4.;
                }
            }
            let config = settings.garden;
            audio.update_aeterna(true, config);
            audio.update_drone(
                &crawlers[focal_idx].genome.sonic,
                crawlers[focal_idx].mood_curiosity(),
                crawlers[focal_idx].mood_vitality(),
            );
            view.advance(dt, config);
            view.draw(viewport, config, audio.aeterna_level());
            if garden_listening {
                aeterna::listening_panel(viewport, config);
                #[cfg(not(target_os = "android"))]
                draw_audio_controls(&audio, viewport);
            } else {
                aeterna::listening_hint(viewport);
            }
            aeterna::veil(viewport, garden_transition.veil());
            #[cfg(target_os = "android")]
            mobile_palette.draw();
            next_frame().await;
            continue;
        }
        use thresholds::Place;
        let world_shortcut = is_key_pressed(KeyCode::F10);
        let shifted = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        let can_travel = capture_demo_dir.is_none()
            && modal == ModalInput::None
            && scope.is_none()
            && !show_chart
            && !show_settings
            && !show_gallery
            && !show_lineage
            && !show_inspector;
        let current_place = if world_mode {
            Place::World
        } else if pelagic_view {
            Place::Pelagic
        } else {
            Place::Archive
        };
        let mut destination = None;
        if let Some(directory) = &mut thresholds {
            let scale = settings.ui_scale;
            let viewport = Vec2::new(sw, sh) / scale;
            if is_key_pressed(KeyCode::Escape) || world_shortcut {
                thresholds = None;
                last_mouse_screen = Vec2::from(mouse_position());
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
            #[cfg(target_os = "android")]
            let allow_directory_input = !touch_frame.captures_pointer;
            #[cfg(not(target_os = "android"))]
            let allow_directory_input = true;
            if allow_directory_input {
                destination = directory.input(viewport, scale);
            }
            #[cfg(target_os = "android")]
            if let Some(tap) = touch_frame.world_tap {
                destination = thresholds::Directory::tapped(viewport, tap / scale);
            }
            if destination.is_none() {
                directory.draw(viewport, current_place);
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
            thresholds = None;
        } else if can_travel && world_shortcut {
            if shifted {
                destination = Some(Place::World);
            } else {
                let directory = thresholds::Directory::default();
                directory.draw(Vec2::new(sw, sh) / settings.ui_scale, current_place);
                thresholds = Some(directory);
                #[cfg(target_os = "android")]
                mobile_palette.draw();
                next_frame().await;
                continue;
            }
        }
        if let Some(place) = destination.filter(|p| *p != current_place && *p != Place::Garden) {
            show_world_map = false;
            forest.selected = None;
            stone_route = None;
            if place == Place::World {
                world_mode = true;
                pelagic_view = false;
                terrain.get_or_insert_with(aetherium::Terrain::new);
                navigation.return_to_world(crawlers[focal_idx].head_pos());
                toast_message = world_warning.as_ref().map_or_else(
                    || "Aetherium | End opens the world atlas".into(),
                    |problem| format!("Aetherium in-memory only: {problem}"),
                );
            } else {
                open_knowledge_habitat(
                    &mut world_mode,
                    &mut pelagic_view,
                    &mut show_world_map,
                    &mut navigation,
                );
                pelagic_view = place == Place::Pelagic;
                toast_message = if pelagic_view {
                    "Pelagic Waters | F10 opens Thresholds".into()
                } else {
                    "Knowledge Archive | Tab searches Wikipedia • F10 opens Thresholds".into()
                };
                if started_in_world {
                    if let Err(error) = store.save_aetherium(&world_memory) {
                        world_warning = Some(error);
                    }
                }
            }
            atlas_recorder = aetherium::history::Recorder::default();
            cathedral_trace = None;
            for c in &mut crawlers {
                c.release_all_tethers(&mut web);
            }
            toast_timer = 4.;
        }
        if destination.is_some_and(|p| p != Place::Garden) {
            // The click or Enter belongs to the directory, not the chosen habitat.
            last_mouse_screen = Vec2::from(mouse_position());
            #[cfg(target_os = "android")]
            mobile_palette.draw();
            next_frame().await;
            continue;
        }
        if !cfg!(target_os = "android")
            && capture_demo_dir.is_none()
            && modal == ModalInput::None
            && scope.is_none()
            && !show_chart
            && !show_settings
            && (is_key_pressed(KeyCode::Z) || destination == Some(Place::Garden))
        {
            let view = aeterna::Garden::default();
            garden_transition = aeterna::Dissolve::new();
            garden_transition.tick(dt, settings.garden.reduced_motion);
            let viewport = Vec2::new(sw, sh);
            view.draw(viewport, settings.garden, 0.);
            aeterna::veil(viewport, garden_transition.veil());
            garden = Some(view);
            #[cfg(target_os = "android")]
            mobile_palette.draw();
            next_frame().await;
            continue;
        }

        autosave_timer += dt;
        habitat_time += dt;

        // The microscope is an isolated inspection view: never move the
        // Sanctuary camera or dispatch normal controls while examining a pose.
        let exit_scope = is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::K);
        let viewport = Vec2::new(sw, sh);
        if let Some(view) = &mut scope {
            if exit_scope {
                view.draw(&crawlers[focal_idx], &web, &settings, viewport);
                scope = None;
                last_mouse_screen = Vec2::from(mouse_position());
            } else {
                #[cfg(target_os = "android")]
                let allow_scope_input = !touch_frame.captures_pointer;
                #[cfg(not(target_os = "android"))]
                let allow_scope_input = true;
                if allow_scope_input {
                    view.input(&mut crawlers[focal_idx], viewport, dt, &audio, &store);
                }
                view.draw(&crawlers[focal_idx], &web, &settings, viewport);
            }
            frame_meter.draw(viewport.x);
            #[cfg(target_os = "android")]
            mobile_palette.draw();
            next_frame().await;
            continue;
        }
        if capture_demo_dir.is_none()
            && modal == ModalInput::None
            && !show_chart
            && !show_settings
            && is_key_pressed(KeyCode::K)
            && !crawlers[focal_idx].rig.nodes.is_empty()
        {
            let view = circuit_scope::Scope::new(
                &crawlers[focal_idx],
                viewport,
                Vec2::from(mouse_position()),
            );
            view.draw(&crawlers[focal_idx], &web, &settings, viewport);
            scope = Some(view);
            #[cfg(target_os = "android")]
            mobile_palette.draw();
            next_frame().await;
            continue;
        }

        if web.poll_bridge(&mut lexicon, &mut trail) {
            trail_cursor = 0;
            chart_focus = 0;
            chart_edges = trail.connections();
            forest = aetherium::forest::Forest::from_trail(aetherium, &trail);
            chorus = aetherium::chorus::Chorus::default();
            stone_route = None;
            trail_warning = store.save_trail(&trail).err();
            let now = unix_timestamp_now();
            for c in &mut crawlers {
                c.release_all_tethers(&mut web);
                if !world_mode && !pelagic_view {
                    c.profile.record_habitat(&web.current_title, now);
                }
            }
            if !world_mode && !pelagic_view {
                navigation.chapter();
            }
        }

        if modal != ModalInput::None {
            while let Some(ch) = get_char_pressed() {
                if !ch.is_control() && modal_buffer.len() < 48 {
                    modal_buffer.push(ch);
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                modal_buffer.pop();
            }
            if (modal == ModalInput::SeedEntry || cfg!(target_os = "android"))
                && (is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl))
                && is_key_pressed(KeyCode::V)
            {
                if let Ok(clip) = read_from_clipboard() {
                    let chars = clip.chars();
                    #[cfg(target_os = "android")]
                    let chars = chars.filter(|c| !c.is_control());
                    modal_buffer = chars.take(48).collect();
                }
            }
            if is_key_pressed(KeyCode::Enter) {
                match modal {
                    ModalInput::WikiSearch => {
                        if !modal_buffer.trim().is_empty() {
                            open_knowledge_habitat(
                                &mut world_mode,
                                &mut pelagic_view,
                                &mut show_world_map,
                                &mut navigation,
                            );
                            web.bridge.request_topic(&modal_buffer);
                        }
                    }
                    ModalInput::SeedEntry => match parse_seed_input(&modal_buffer) {
                        Ok(SeedSpec::HexSeed(seed)) => {
                            crawlers[focal_idx].release_all_tethers(&mut web);
                            let pos = crawlers[focal_idx].head_pos();
                            let saved = crawlers
                                .iter()
                                .find(|c| c.genome.seed == seed)
                                .map(Crawler::to_bundle)
                                .or_else(|| {
                                    collection
                                        .specimens
                                        .iter()
                                        .find(|b| b.genome.seed == seed)
                                        .cloned()
                                });
                            crawlers[focal_idx] = if let Some(bundle) = saved {
                                Crawler::from_bundle(bundle, pos)
                            } else {
                                Crawler::from_seed(seed, pos)
                            };
                            toast_message =
                                format!("Regenerated {}", crawlers[focal_idx].hex_seed());
                            toast_timer = 4.0;
                        }
                        Ok(SeedSpec::Microfauna(form, seed)) => {
                            crawlers[focal_idx].release_all_tethers(&mut web);
                            let pos = crawlers[focal_idx].head_pos();
                            crawlers[focal_idx] = Crawler::from_microfauna(form, seed, pos);
                            toast_message =
                                format!("Regenerated {}", crawlers[focal_idx].copy_seed());
                            toast_timer = 4.0;
                        }
                        Ok(SeedSpec::FoundingId(id)) => {
                            crawlers[focal_idx].release_all_tethers(&mut web);
                            let pos = crawlers[focal_idx].head_pos();
                            founding_cursor = id as usize;
                            crawlers[focal_idx] = Crawler::from_catalog_id(founding_cursor, pos);
                            toast_message = format!("Summoned Founding #{id:04}");
                            toast_timer = 4.0;
                        }
                        Err(err) => {
                            toast_message = err;
                            toast_timer = 4.0;
                        }
                    },
                    ModalInput::RenameOrganism => {
                        let trimmed = modal_buffer.trim().to_string();
                        if !trimmed.is_empty() {
                            crawlers[focal_idx].profile.custom_name = Some(trimmed.clone());
                            PersistenceStore::upsert_specimen(
                                &mut collection,
                                crawlers[focal_idx].to_bundle(),
                            );
                            persist_now(
                                &store,
                                &crawlers,
                                &collection,
                                &settings,
                                &mut storage_warning,
                            );
                            toast_message = format!("Named companion '{trimmed}'");
                            toast_timer = 3.5;
                        }
                    }
                    ModalInput::None => {}
                }
                modal_buffer.clear();
                modal = ModalInput::None;
            }
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Tab) {
                modal_buffer.clear();
                modal = ModalInput::None;
            }
        } else if show_chart {
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::F12) {
                show_chart = false;
            } else if !trail.entries().is_empty() {
                let count = trail.entries().len();
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::Up) {
                    chart_focus = (chart_focus + count - 1) % count;
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::Down) {
                    chart_focus = (chart_focus + 1) % count;
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    let scale = settings.ui_scale;
                    if let Some(index) = chart::hit(
                        &trail,
                        Vec2::from(mouse_position()) / scale,
                        sw / scale,
                        sh / scale,
                    ) {
                        chart_focus = index;
                    }
                }
                if is_key_pressed(KeyCode::Enter) {
                    for crawler in &mut crawlers {
                        crawler.release_all_tethers(&mut web);
                    }
                    if let Some(page) = trail.entries().get(chart_focus).cloned() {
                        open_knowledge_habitat(
                            &mut world_mode,
                            &mut pelagic_view,
                            &mut show_world_map,
                            &mut navigation,
                        );
                        web.open_cached(page, &mut lexicon);
                        show_chart = false;
                    }
                }
            }
        } else {
            // Normal interactive shortcuts
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            let jump = if shift { 17 } else { 1 };

            if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                crawlers[focal_idx].release_all_tethers(&mut web);
                founding_cursor = ((founding_cursor - 1 + jump) % TOTAL_CATALOG_SPECIMENS) + 1;
                let pos = crawlers[focal_idx].head_pos();
                crawlers[focal_idx] = Crawler::from_catalog_id(founding_cursor, pos);
                toast_message = format!(
                    "Founding #{:04} | {}",
                    founding_cursor,
                    crawlers[focal_idx].hex_seed()
                );
                toast_timer = 3.2;
            }
            if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                crawlers[focal_idx].release_all_tethers(&mut web);
                founding_cursor = ((founding_cursor + TOTAL_CATALOG_SPECIMENS
                    - 1
                    - (jump % TOTAL_CATALOG_SPECIMENS))
                    % TOTAL_CATALOG_SPECIMENS)
                    + 1;
                let pos = crawlers[focal_idx].head_pos();
                crawlers[focal_idx] = Crawler::from_catalog_id(founding_cursor, pos);
                toast_message = format!(
                    "Founding #{:04} | {}",
                    founding_cursor,
                    crawlers[focal_idx].hex_seed()
                );
                toast_timer = 3.2;
            }

            if is_key_pressed(KeyCode::J) {
                if crawlers.len() < settings.max_organisms {
                    let form = if shift {
                        microfauna_last
                    } else {
                        let next = Form::PRISM[microfauna_next];
                        microfauna_next = (microfauna_next + 1) % Form::PRISM.len();
                        next
                    };
                    microfauna_last = form;
                    let seed: u64 = ::rand::thread_rng().gen();
                    let genome = form.generate(seed);
                    let profile = OrganismProfile::new_for_genome(&genome, unix_timestamp_now());
                    let pos = crawlers[focal_idx].head_pos() + Vec2::new(130.0, 70.0);
                    crawlers.push(Crawler::from_genome_and_profile(
                        (seed as usize).max(1),
                        genome,
                        profile,
                        pos,
                    ));
                    focal_idx = crawlers.len() - 1;
                    toast_message = format!(
                        "{} joined the Sanctuary | F to follow; F5 saves this DNA",
                        form.label()
                    );
                } else {
                    toast_message =
                        "Sanctuary is full. Raise the population limit in F2 or free a slot."
                            .into();
                }
                toast_timer = 4.6;
            }

            if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Space) {
                let mut rng = ::rand::thread_rng();
                let seed: u64 = rng.gen();
                if shift && crawlers.len() < settings.max_organisms {
                    let pos = crawlers[focal_idx].head_pos() + Vec2::new(110.0, 50.0);
                    crawlers.push(Crawler::emerge(seed, pos));
                    focal_idx = crawlers.len() - 1;
                } else {
                    crawlers[focal_idx].release_all_tethers(&mut web);
                    let pos = crawlers[focal_idx].head_pos();
                    crawlers[focal_idx] = Crawler::emerge(seed, pos);
                }
                toast_message = format!(
                    "Emerged {} ({})",
                    crawlers[focal_idx].display_name(),
                    crawlers[focal_idx].copy_seed()
                );
                toast_timer = 3.8;
            }

            let preset_keys = [
                (KeyCode::Key1, 2),
                (KeyCode::Key2, 7),
                (KeyCode::Key3, 15),
                (KeyCode::Key4, 4),
                (KeyCode::Key5, 5),
                (KeyCode::Key6, 6),
            ];
            for &(k, target_id) in &preset_keys {
                if is_key_pressed(k) {
                    crawlers[focal_idx].release_all_tethers(&mut web);
                    founding_cursor = target_id.min(FOUNDING_CATALOG_COUNT as usize);
                    let pos = crawlers[focal_idx].head_pos();
                    crawlers[focal_idx] = Crawler::from_catalog_id(founding_cursor, pos);
                }
            }

            for (idx, k) in [(0, KeyCode::Key7), (1, KeyCode::Key8), (2, KeyCode::Key9)] {
                if is_key_pressed(k) {
                    if let Some(bundle) = collection.specimens.get(idx).cloned() {
                        crawlers[focal_idx].release_all_tethers(&mut web);
                        let pos = crawlers[focal_idx].head_pos();
                        crawlers[focal_idx] = Crawler::from_bundle(bundle, pos);
                        toast_message = format!(
                            "Summoned saved companion {}",
                            crawlers[focal_idx].display_name()
                        );
                        toast_timer = 3.5;
                    }
                }
            }

            if is_key_pressed(KeyCode::C) {
                let hex = crawlers[focal_idx].copy_seed();
                match copy_to_clipboard(&hex) {
                    Ok(()) => toast_message = format!("Copied seed {hex} to clipboard"),
                    Err(e) => toast_message = format!("Seed: {hex} ({e})"),
                }
                toast_timer = 3.5;
            }

            if is_key_pressed(KeyCode::G) {
                modal = ModalInput::SeedEntry;
                modal_buffer.clear();
                while get_char_pressed().is_some() {}
            }

            if is_key_pressed(KeyCode::N)
                && !(world_mode
                    && (is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt)))
            {
                modal = ModalInput::RenameOrganism;
                modal_buffer = crawlers[focal_idx]
                    .profile
                    .custom_name
                    .clone()
                    .unwrap_or_default();
                while get_char_pressed().is_some() {}
            }

            if is_key_pressed(KeyCode::U) {
                if crawlers.len() >= settings.max_organisms {
                    toast_message = "Sanctuary full: raise the organism limit in F2 or remove a companion before mutation.".to_string();
                } else {
                    let child_seed: u64 = ::rand::thread_rng().gen();
                    let mutated = crawlers[focal_idx].genome.mutate(0.45, child_seed);
                    let profile = OrganismProfile::new_for_genome(&mutated, unix_timestamp_now());
                    let pos = crawlers[focal_idx].head_pos() + Vec2::new(85.0, -45.0);
                    crawlers.push(Crawler::from_genome_and_profile(
                        (child_seed as usize).max(1),
                        mutated,
                        profile,
                        pos,
                    ));
                    focal_idx = crawlers.len() - 1;
                    toast_message = format!(
                        "Mutated descendant {} ({})",
                        crawlers[focal_idx].display_name(),
                        crawlers[focal_idx].hex_seed()
                    );
                    persist_now(
                        &store,
                        &crawlers,
                        &collection,
                        &settings,
                        &mut storage_warning,
                    );
                }
                toast_timer = 4.0;
            }

            if is_key_pressed(KeyCode::F3) {
                toast_message = match store.snapshot(
                    &settings,
                    &collection_with_active(&collection, &crawlers),
                    &trail,
                ) {
                    Ok(path) => format!("Sanctuary copied: {}", path.display()),
                    Err(error) => error,
                };
                toast_timer = 8.0;
            }

            if is_key_pressed(KeyCode::F4) {
                breeding_parent = Some(crawlers[focal_idx].genome.clone());
                toast_message = format!(
                    "Parent DNA {} selected | Click mate, then X.",
                    crawlers[focal_idx].hex_seed()
                );
                toast_timer = 7.0;
            }
            if is_key_pressed(KeyCode::X) {
                let linked_cadence =
                    is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
                let same_line = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
                let parent = &crawlers[focal_idx].genome;
                let mate = if same_line {
                    Some(parent)
                } else {
                    breeding_parent.as_ref()
                };
                if crawlers.len() >= settings.max_organisms {
                    toast_message = "Sanctuary full: raise the organism limit in F2 or remove a companion before breeding.".to_string();
                } else if let Some(mate) = mate {
                    let child_seed: u64 = ::rand::thread_rng().gen();
                    let pos = crawlers[focal_idx].head_pos() + Vec2::new(85.0, -45.0);
                    if let Some(child) =
                        Crawler::descendant(parent, mate, child_seed, linked_cadence, pos)
                    {
                        let parent_ids = format!("{} + {}", parent.hex_seed(), mate.hex_seed());
                        crawlers.push(child);
                        focal_idx = crawlers.len() - 1;
                        toast_message = format!(
                            "{} descendant {} from {}",
                            if linked_cadence {
                                "Cadence-linked"
                            } else if same_line {
                                "Same-line"
                            } else {
                                "Crossbred"
                            },
                            crawlers[focal_idx].hex_seed(),
                            parent_ids
                        );
                        persist_now(
                            &store,
                            &crawlers,
                            &collection,
                            &settings,
                            &mut storage_warning,
                        );
                    } else {
                        toast_message =
                            "Cadence linking needs matching anatomy. Press X for a standard cross."
                                .to_string();
                    }
                } else {
                    toast_message =
                        "F4 selects parent DNA; click mate then X. Ctrl+X links cadence; Shift+X uses one parent."
                            .to_string();
                }
                toast_timer = 7.0;
            }

            if is_key_pressed(KeyCode::B) {
                crawlers[focal_idx].profile.favorite = !crawlers[focal_idx].profile.favorite;
                let bundle = crawlers[focal_idx].to_bundle();
                PersistenceStore::upsert_specimen(&mut collection, bundle);
                persist_now(
                    &store,
                    &crawlers,
                    &collection,
                    &settings,
                    &mut storage_warning,
                );
                toast_message = if crawlers[focal_idx].profile.favorite {
                    format!(
                        "Saved {} to personal collection",
                        crawlers[focal_idx].display_name()
                    )
                } else {
                    format!(
                        "Updated {} in collection",
                        crawlers[focal_idx].display_name()
                    )
                };
                toast_timer = 3.5;
            }

            if shift && is_key_pressed(KeyCode::F5) {
                let archive = crawlers[focal_idx].experience_archive();
                toast_message = store.export_experience(&archive).map_or_else(
                    |e| e,
                    |path| format!("Saved read-only experience: {}", path.display()),
                );
                toast_timer = 4.5;
            }
            if is_key_pressed(KeyCode::E) || (!shift && is_key_pressed(KeyCode::F5)) {
                let bundle = crawlers[focal_idx].to_bundle();
                match store.export_bundle(&bundle) {
                    Ok(path) => {
                        #[cfg(target_os = "android")]
                        let document = (is_key_pressed(KeyCode::E) && android_document.is_none())
                            .then(|| android_documents::export(&bundle));
                        PersistenceStore::upsert_specimen(&mut collection, bundle);
                        persist_now(
                            &store,
                            &crawlers,
                            &collection,
                            &settings,
                            &mut storage_warning,
                        );
                        toast_message = format!("Saved DNA {}", path.display());
                        #[cfg(target_os = "android")]
                        if let Some(document) = document {
                            match document {
                                Ok(request) => {
                                    android_document = Some(request);
                                    toast_message =
                                        "DNA saved locally. Choose a destination for a copy."
                                            .into();
                                }
                                Err(error) => toast_message = format!("DNA saved locally. {error}"),
                            }
                        }
                    }
                    Err(e) => toast_message = e,
                }
                toast_timer = 4.5;
            }

            if shift && is_key_pressed(KeyCode::I) {
                toast_message = store.review_experience(&crawlers[focal_idx].genome).map_or_else(|e| e, |archive| {
                    let heard = archive.observations().iter().filter(|event| matches!(event, noema_core::experience::Event::Heard{..})).count();
                    format!("Palimpsest | {heard} calls / {} observations | Shift+Enter to audition", archive.observations().len())
                });
                toast_timer = 4.5;
            }
            if shift && is_key_pressed(KeyCode::Enter) {
                let c = &crawlers[focal_idx];
                toast_message = match store.review_experience(&c.genome) {
                    Ok(a) => match a.latest_phrase() {
                        Some(phrase) => {
                            audio.tone_exchange((&c.genome.sonic, 0., phrase), None);
                            "Playing an archived motif through the active creature’s voice; no live signal sent.".into()
                        }
                        None => "This experience archive has no call to audition.".into(),
                    },
                    Err(e) => e,
                };
                toast_timer = 4.5;
            }
            #[cfg(not(target_os = "android"))]
            let import =
                (!shift && is_key_pressed(KeyCode::I)).then(|| store.import_latest_export());
            #[cfg(target_os = "android")]
            let import = {
                let mut import = None;
                if let Some(request) = android_document {
                    if let Some(reply) = android_documents::take(request) {
                        android_document = None;
                        use android_documents::Reply;
                        match reply {
                            Reply::Imported(bundle) => import = Some(bundle),
                            Reply::Cancelled => toast_message = "Document picker cancelled.".into(),
                            Reply::Exported => toast_message = "DNA copy exported.".into(),
                            Reply::ExportFailed => {
                                toast_message =
                                    "Could not write the chosen copy. Local DNA was kept.".into()
                            }
                        }
                        toast_timer = 4.0;
                    }
                }
                if !shift && is_key_pressed(KeyCode::I) && android_document.is_none() {
                    match android_documents::import() {
                        Ok(id) => android_document = Some(id),
                        Err(error) => {
                            toast_message = error;
                            toast_timer = 4.0;
                        }
                    }
                }
                import
            };
            if let Some(import) = import {
                match import {
                    Ok(bundle) => {
                        let pos = crawlers[focal_idx].head_pos() + Vec2::new(70.0, 40.0);
                        if let Some((index, active)) = crawlers
                            .iter()
                            .enumerate()
                            .find(|(_, c)| c.genome.seed == bundle.genome.seed)
                        {
                            if active.genome == bundle.genome {
                                focal_idx = index;
                                toast_message = "Companion is already in Sanctuary. Its current profile was kept.".into();
                            } else {
                                toast_message = "Imported DNA conflicts with an active companion. Neither copy was touched.".into();
                            }
                        } else if crawlers.len() >= settings.max_organisms {
                            toast_message = "Sanctuary is full. No companion was replaced and the export remains intact.".into();
                        } else if let Err(error) = PersistenceStore::insert_imported_specimen(
                            &mut collection,
                            bundle.clone(),
                        ) {
                            toast_message = error;
                        } else {
                            crawlers.push(Crawler::from_bundle(bundle, pos));
                            focal_idx = crawlers.len() - 1;
                            persist_now(
                                &store,
                                &crawlers,
                                &collection,
                                &settings,
                                &mut storage_warning,
                            );
                            toast_message =
                                format!("Imported {}", crawlers[focal_idx].display_name());
                        }
                    }
                    Err(e) => toast_message = e,
                }
                toast_timer = 4.0;
            }

            if is_key_pressed(KeyCode::Equal) {
                if show_settings {
                    settings.max_organisms = (settings.max_organisms + 1).min(8);
                    let _ = store.save_settings(&settings);
                } else if crawlers.len() < settings.max_organisms {
                    let mut rng = ::rand::thread_rng();
                    let pos = crawlers[focal_idx].head_pos() + Vec2::new(120.0, -40.0);
                    crawlers.push(Crawler::emerge(rng.gen(), pos));
                    focal_idx = crawlers.len() - 1;
                    toast_message = format!("Sanctuary population: {}", crawlers.len());
                    toast_timer = 3.0;
                }
            }

            if is_key_pressed(KeyCode::Minus) {
                if show_settings {
                    settings.max_organisms = settings.max_organisms.saturating_sub(1).max(1);
                    let _ = store.save_settings(&settings);
                } else if crawlers.len() > 1 {
                    let mut removed = crawlers.pop().unwrap();
                    removed.release_all_tethers(&mut web);
                    if focal_idx >= crawlers.len() {
                        focal_idx = crawlers.len() - 1;
                    }
                    toast_message = format!("Sanctuary population: {}", crawlers.len());
                    toast_timer = 3.0;
                }
            }

            if is_key_pressed(KeyCode::V) {
                if shift {
                    show_sound_scope = !show_sound_scope;
                    toast_message = if show_sound_scope {
                        "Sound Scope · encounter turn reservations".into()
                    } else {
                        "Sound Scope closed".into()
                    };
                    toast_timer = 3.0;
                } else {
                    show_inspector = !show_inspector;
                }
            }
            if is_key_pressed(KeyCode::L) {
                show_gallery = !show_gallery;
            }
            if is_key_pressed(KeyCode::H) {
                settings.minimal_hud = !settings.minimal_hud;
                let _ = store.save_settings(&settings);
            }
            if is_key_pressed(KeyCode::F2) {
                show_settings = !show_settings;
            }
            if is_key_pressed(KeyCode::F6) || is_key_pressed(KeyCode::F7) {
                let delta = if is_key_pressed(KeyCode::F7) {
                    0.1
                } else {
                    -0.1
                };
                settings.ui_scale = (settings.ui_scale + delta).clamp(0.8, 1.8);
                let _ = store.save_settings(&settings);
                toast_message = format!(
                    "UI scale {:.0}% | F6 smaller / F7 larger",
                    settings.ui_scale * 100.0
                );
                toast_timer = 3.0;
            }
            if shift && is_key_pressed(KeyCode::F12) {
                capture_requested = true;
            }
            if is_key_pressed(KeyCode::Q) && show_settings {
                settings.quality = settings.quality.next();
                let _ = store.save_settings(&settings);
            }
            if is_key_pressed(KeyCode::LeftBracket) {
                settings.master_volume = (settings.master_volume - 0.08).clamp(0.0, 1.0);
                audio.master_volume = settings.master_volume;
                let _ = store.save_settings(&settings);
                toast_message = format!("Volume: {:.0}%", settings.master_volume * 100.0);
                toast_timer = 2.0;
            }
            if is_key_pressed(KeyCode::RightBracket) {
                settings.master_volume = (settings.master_volume + 0.08).clamp(0.0, 1.0);
                audio.master_volume = settings.master_volume;
                let _ = store.save_settings(&settings);
                toast_message = format!("Volume: {:.0}%", settings.master_volume * 100.0);
                toast_timer = 2.0;
            }

            if is_key_pressed(KeyCode::F8) {
                habitat = habitat.next();
                toast_message = format!("Habitat: {}", habitat.label());
                toast_timer = 4.0;
            }
            if is_key_pressed(KeyCode::P) {
                open_knowledge_habitat(
                    &mut world_mode,
                    &mut pelagic_view,
                    &mut show_world_map,
                    &mut navigation,
                );
                for c in &mut crawlers {
                    c.release_all_tethers(&mut web);
                }
                web.cycle_preset_article(&mut lexicon);
            }
            if !shift && is_key_pressed(KeyCode::F12) {
                chart_focus = trail
                    .entries()
                    .iter()
                    .position(|page| page.title == web.current_title)
                    .unwrap_or(0);
                show_chart = true;
            }
            if is_key_pressed(KeyCode::F11) {
                show_lineage = !show_lineage;
            }
            if world_mode && is_key_pressed(KeyCode::Y) {
                world_memory.field_disabled = !world_memory.field_disabled;
                if let Err(error) = store.save_aetherium(&world_memory) {
                    world_warning = Some(error.clone());
                    toast_message = error;
                    toast_timer = 4.;
                }
            }
            if world_mode && is_key_pressed(KeyCode::End) {
                show_world_map = !show_world_map;
            }
            if world_mode && !show_world_map && is_key_pressed(KeyCode::PageDown) {
                if let Some(site) = forest.next() {
                    navigation.focus_region(site);
                    stone_route = None;
                }
            }
            if world_mode && !show_world_map && is_key_pressed(KeyCode::Escape) {
                forest.selected = None;
                stone_route = None;
            }
            if world_mode && !show_world_map && !shift && is_key_pressed(KeyCode::Enter) {
                if let Some(stone) = forest.chosen() {
                    if let Some(page) = forest
                        .cached_entry(&trail)
                        .filter(|_| world_memory.has_site(stone.id))
                        .cloned()
                    {
                        open_knowledge_habitat(
                            &mut world_mode,
                            &mut pelagic_view,
                            &mut show_world_map,
                            &mut navigation,
                        );
                        stone_route = None;
                        web.open_cached(page, &mut lexicon);
                        toast_message =
                            "Opened the waystone's cached Wikipedia extract; no network used."
                                .into();
                        toast_timer = 4.;
                    } else {
                        stone_route = Some((crawlers[focal_idx].voice_id(), stone.position, 24.));
                    }
                }
            }
            if is_key_pressed(KeyCode::F9) {
                if let Some(page) = trail.entries().get(trail_cursor).cloned() {
                    trail_cursor = (trail_cursor + 1) % trail.entries().len();
                    for c in &mut crawlers {
                        c.release_all_tethers(&mut web);
                    }
                    let origin = page.arrived_from.as_deref().unwrap_or("first discovery");
                    toast_message = format!("Offline trail: {} | from {origin}", page.title);
                    open_knowledge_habitat(
                        &mut world_mode,
                        &mut pelagic_view,
                        &mut show_world_map,
                        &mut navigation,
                    );
                    web.open_cached(page, &mut lexicon);
                } else {
                    toast_message =
                        "No offline discoveries yet. Try a Wikipedia search with Tab.".into();
                }
                toast_timer = 5.0;
            }
            if is_key_pressed(KeyCode::O) && web.has_article {
                open_url_in_browser(&web.current_title);
            }
            if is_key_pressed(KeyCode::Tab) {
                modal = ModalInput::WikiSearch;
                modal_buffer.clear();
                while get_char_pressed().is_some() {}
            }

            let direction = (is_key_down(KeyCode::S) || is_key_down(KeyCode::Down)) as u8 as f32
                - (is_key_down(KeyCode::W) || is_key_down(KeyCode::Up)) as u8 as f32;
            navigation.keyboard(direction, dt);
            if is_key_pressed(KeyCode::F) {
                navigation.following = !navigation.following;
                toast_message = if navigation.following {
                    "Following focused companion; scroll or drag to regain control.".into()
                } else {
                    "Free camera".into()
                };
                toast_timer = 4.0;
            }
            if is_key_pressed(KeyCode::Home) {
                navigation.home();
            }
        }

        if started_in_world && !world_mode {
            if let Err(error) = store.save_aetherium(&world_memory) {
                world_warning = Some(error);
            }
        }
        let text_habitat = !pelagic_view && !world_mode;
        if world_mode {
            #[cfg(target_os = "android")]
            let dt = if biosphere.is_some() && biosphere_paused {
                0.
            } else {
                dt * biosphere_speed
            };
            world_memory.advance(dt);
        }
        let mouse_screen = Vec2::from(mouse_position());
        #[cfg(target_os = "android")]
        let journal_was_open = biosphere_journal;
        #[cfg(not(target_os = "android"))]
        let journal_was_open = false;
        #[cfg(target_os = "android")]
        if journal_was_open {
            if let Some(at) = touch_frame.world_tap.and_then(|tap| {
                biosphere
                    .as_ref()
                    .zip(biome_atlas.as_ref())
                    .and_then(|(state, atlas)| {
                        let scale = settings.ui_scale;
                        android_panels::journal_target(
                            state,
                            Vec2::new(sw, sh) / scale,
                            tap / scale,
                            atlas,
                            |at| state.engine_sample(at).biome,
                        )
                    })
            }) {
                navigation.center_observation(at);
                biosphere_journal = false;
            }
        }
        let map_was_open = show_world_map;
        if show_world_map
            && modal == ModalInput::None
            && !show_settings
            && is_mouse_button_pressed(MouseButton::Left)
        {
            if let Some(p) = aetherium::map_target(
                mouse_screen / settings.ui_scale,
                Vec2::new(sw, sh) / settings.ui_scale,
            ) {
                navigation.focus_region(p);
                show_world_map = false;
            }
        }
        let raw_wheel = Vec2::from(mouse_wheel());
        let camera_before_input = navigation.position;
        if !show_chart && !show_world_map && modal == ModalInput::None && !show_settings {
            let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
            navigation.wheel(raw_wheel, ctrl, mouse_screen, Vec2::new(sw, sh));
            #[cfg(target_os = "android")]
            if let Some(gesture) = touch_frame.gesture.filter(|_| !show_inspector) {
                navigation.touch_camera(
                    gesture.pan,
                    gesture.zoom,
                    gesture.midpoint,
                    Vec2::new(sw, sh),
                );
            }

            if is_mouse_button_down(MouseButton::Right) || is_mouse_button_down(MouseButton::Middle)
            {
                navigation.drag(mouse_screen - last_mouse_screen, sw);
            }
        }
        navigation.update(dt, web.scroll_limit_y, crawlers[focal_idx].head_pos());
        #[cfg(target_os = "android")]
        if !show_inspector
            && touch_frame
                .gesture
                .is_some_and(|g| g.pan != Vec2::ZERO && g.zoom == 1.)
            && navigation.position.distance(camera_before_input) > 0.5
        {
            crate::android_host::smoke_mark(&format!(
                "touch-camera-drag delta={:.3}",
                navigation.position.distance(camera_before_input)
            ));
        }

        let (cam_target, cam_zoom) = if capture_demo_dir.is_some() && demo_frame == 6 {
            (crawlers[focal_idx].centroid(), 0.00245)
        } else {
            (navigation.position, navigation.zoom)
        };
        if world_mode
            && !map_was_open
            && !show_chart
            && !show_settings
            && !show_gallery
            && !show_inspector
            && !show_lineage
            && modal == ModalInput::None
            && is_key_pressed(KeyCode::T)
            && cathedral_trace.is_none()
        {
            let wet = !(is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift));
            if let Some(strike) = aetherium::echo::plan(aetherium, cam_target, wet) {
                let count = strike.taps.iter().flatten().count();
                let queued = audio.cathedral(&crawlers[focal_idx].genome.sonic, strike);
                cathedral_trace = Some((strike, 0.));
                toast_message = format!(
                    "Vesper Echo | {} | {}",
                    if wet {
                        format!("{count} reflection taps")
                    } else {
                        "dry control".into()
                    },
                    if queued {
                        "audio queued"
                    } else {
                        "visual trace only"
                    }
                );
            } else {
                toast_message =
                    "Open the atlas and enter Resonance Cathedral to strike its chime.".into();
            }
            toast_timer = 3.5;
        }
        if let Some(out_dir) = &capture_demo_dir {
            if !demo_wheel_seen && raw_wheel.y != 0.0 {
                demo_wheel_seen = true;
                std::fs::create_dir_all(out_dir).expect("Set up navigation capture");
                let result = serde_json::json!({
                    "raw": raw_wheel.y,
                    "before_y": camera_before_input.y,
                    "after_y": cam_target.y,
                    "bottom": web.scroll_limit_y,
                });
                std::fs::write(
                    std::path::Path::new(out_dir).join("navigation-event.json"),
                    result.to_string(),
                )
                .expect("Write navigation event");
            }
        }

        let camera = Camera2D {
            target: cam_target,
            zoom: Vec2::new(cam_zoom, cam_zoom * aspect),
            ..Default::default()
        };

        let mouse_world = camera.screen_to_world(mouse_screen);
        // A moving camera is not mouse locomotion and must not brush the creature.
        let mouse_vel = (mouse_world - camera.screen_to_world(last_mouse_screen)) / dt.max(0.001);
        last_mouse_screen = mouse_screen;

        let camera_half_w = 1.0 / cam_zoom;
        if !is_mouse_button_down(MouseButton::Left) {
            stone_press = false;
        }

        #[cfg(target_os = "android")]
        let world_tap = touch_frame.world_tap;
        #[cfg(target_os = "android")]
        let allow_manual_guidance = !managed_population;
        #[cfg(not(target_os = "android"))]
        let allow_manual_guidance = true;
        #[cfg(not(target_os = "android"))]
        let world_tap = None::<Vec2>;
        #[cfg(target_os = "android")]
        let click_screen = world_tap.unwrap_or(mouse_screen);
        #[cfg(not(target_os = "android"))]
        let click_screen = mouse_screen;
        if (world_tap.is_some() || is_mouse_button_pressed(MouseButton::Left))
            && modal == ModalInput::None
            && !show_chart
            && !map_was_open
            && !journal_was_open
            && !show_settings
            && (world_tap.is_none() || (!show_inspector && !show_gallery && !show_lineage))
            && (!living_jar || click_screen.y > 90. * settings.ui_scale)
            && (settings.minimal_hud || !text_habitat || click_screen.y > 106.0 * settings.ui_scale)
        {
            let ctrl_held = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
            let mouse_world = camera.screen_to_world(click_screen);
            let clicked_crawler = if world_tap.is_some() {
                let radius = (sw.min(sh) * 0.045).clamp(14., 32.);
                crawlers
                    .iter()
                    .enumerate()
                    .filter_map(|(i, c)| {
                        let d = camera
                            .world_to_screen(c.head_pos())
                            .distance(click_screen)
                            .min(camera.world_to_screen(c.centroid()).distance(click_screen));
                        (d <= radius).then_some((i, d))
                    })
                    .min_by(|(_, a), (_, b)| a.total_cmp(b))
                    .map(|(i, _)| i)
            } else {
                crawlers.iter().position(|c| {
                    c.head_pos().distance(mouse_world) < 58.0
                        || c.centroid().distance(mouse_world) < 58.0
                })
            };

            stone_route = None;
            if let Some(idx) = clicked_crawler {
                focal_idx = idx;
                if world_tap.is_some() {
                    show_inspector = true;
                }
                toast_message = format!(
                    "Focused {} ({})",
                    crawlers[focal_idx].display_name(),
                    crawlers[focal_idx].hex_seed()
                );
                toast_timer = 2.5;
            } else if let Some(site) = world_mode
                .then(|| forest.select_near(mouse_world, aetherium::forest::VISIT_RADIUS))
                .flatten()
            {
                stone_route = Some((crawlers[focal_idx].voice_id(), site, 24.));
                stone_press = true;
            } else if allow_manual_guidance
                && (!text_habitat || !web.check_hyperlink_click(mouse_world, ctrl_held))
            {
                crawlers[focal_idx].guide_to(mouse_world);
            }
        }

        web.update_words(dt, mouse_world, mouse_vel);

        // Snapshot positions first so peer choice does not depend on update order.
        let mut positions = [(0, Vec2::ZERO); 8];
        for (slot, crawler) in positions.iter_mut().zip(&crawlers) {
            *slot = (crawler.voice_id(), crawler.head_pos());
        }
        let positions = &positions[..crawlers.len().min(positions.len())];
        #[cfg(target_os = "android")]
        let listening = if biosphere.is_some() && world_mode {
            let mut emitters = [(0, Vec2::ZERO); 8];
            for (slot, c) in emitters.iter_mut().zip(&crawlers) {
                *slot = (c.genome.seed, c.head_pos());
            }
            let inspect = show_inspector
                .then(|| {
                    crawlers
                        .get(focal_idx)
                        .map(|c| (c.genome.seed, c.head_pos()))
                })
                .flatten();
            wilds_listening = wilds_listening::Listening::resolve(
                wilds_listening,
                inspect,
                cam_target,
                camera_half_w,
                &emitters[..crawlers.len().min(emitters.len())],
            );
            audio.set_wilds_scene(wilds_listening.scene());
            Some(wilds_listening)
        } else {
            wilds_listening = wilds_listening::Listening::default();
            audio.set_wilds_scene((0, 0));
            None
        };
        #[cfg(target_os = "android")]
        let scene_allows = |id, at| listening.is_none_or(|scope| scope.admits(id, at));
        #[cfg(target_os = "android")]
        let crowd_audio = if listening.is_some() {
            &silent_ecology_audio
        } else {
            &audio
        };
        #[cfg(not(target_os = "android"))]
        let crowd_audio = &audio;

        if let Some(ecology) = watch.as_mut().filter(|_| world_mode) {
            use aetherium::watch_ecology::ActorSample;
            let mut actors = [ActorSample {
                id: 0,
                position: Vec2::ZERO,
            }; 8];
            for (slot, &(id, position)) in actors.iter_mut().zip(positions) {
                *slot = ActorSample { id, position };
            }
            #[cfg(target_os = "android")]
            if let Some(state) = biosphere.as_ref() {
                state.prepare(ecology);
            }
            #[cfg(target_os = "android")]
            let ecology_dt = if biosphere.is_some() && biosphere_paused {
                0.
            } else {
                dt * biosphere_speed
            };
            #[cfg(not(target_os = "android"))]
            let ecology_dt = dt;
            aetherium::watch_session::observe(
                ecology,
                ecology_dt,
                &actors[..positions.len()],
                &crawlers,
            );
            watch_display.observe(
                dt,
                ecology.events(),
                |id| positions.iter().find(|x| x.0 == id).map(|x| x.1),
                |id| {
                    crawlers
                        .iter()
                        .find(|c| c.voice_id() == id)
                        .map(Crawler::display_name)
                },
            );
            for event in ecology.events() {
                #[cfg(target_os = "android")]
                if biosphere.is_some() {
                    if event.kind == aetherium::watch_ecology::EventKind::Chorus {
                        let caller = crawlers.iter().find(|c| c.voice_id() == event.actor);
                        let peer = event
                            .peer
                            .and_then(|id| crawlers.iter().find(|c| c.voice_id() == id));
                        if let (Some(caller), Some(peer)) = (caller, peer) {
                            if !listening.is_none_or(|scope| {
                                scope.admits_pair(
                                    (caller.genome.seed, caller.head_pos()),
                                    (peer.genome.seed, peer.head_pos()),
                                )
                            }) {
                                continue;
                            }
                            biosphere_mixer.play_chorus(
                                &audio,
                                (aetherium, &shelters),
                                cam_target,
                                Vec2::new(camera_half_w, camera_half_w * sh / sw.max(1.)),
                                [
                                    (&caller.genome, caller.head_pos()),
                                    (&peer.genome, peer.head_pos()),
                                ],
                            );
                        }
                    }
                    continue; // Live forage/hunt/hatch cues use the shared resource event queue.
                }
                aetherium::watch_session::sound(
                    event,
                    &crawlers,
                    &audio,
                    cam_target,
                    camera_half_w,
                    (aetherium, &shelters),
                );
            }
        }

        #[cfg(target_os = "android")]
        if let (Some(state), Some(ecology)) =
            (biosphere.as_mut(), watch.as_ref().filter(|_| world_mode))
        {
            if !biosphere_paused {
                let followed = crawlers.get(focal_idx).map(|c| c.genome.seed);
                state.advance(dt * biosphere_speed, &mut crawlers, aetherium, &shelters);
                let default_view = Vec2::new(camera_half_w, camera_half_w * sh / sw.max(1.));
                let (listener_at, listener_view) =
                    listening.map_or((cam_target, default_view), |m| m.listener(default_view));
                biosphere_mixer.play_frame(
                    &audio,
                    (aetherium, &shelters),
                    listener_at,
                    listener_view,
                    dt,
                    state.drain_pulses().filter(|p| scene_allows(p.actor, p.at)),
                );
                let inspected = followed.filter(|_| show_inspector);
                state.visible(&mut crawlers, cam_target, inspected);
                if let Some(ix) =
                    followed.and_then(|id| crawlers.iter().position(|c| c.genome.seed == id))
                {
                    focal_idx = ix;
                } else if inspected.is_some() {
                    // Never silently swap the Inspector to a different animal.
                    show_inspector = false;
                    toast_message = "The inspected specimen is no longer available.".into();
                    toast_timer = 4.;
                }
                if crawlers.is_empty() {
                    let archived = state
                        .checkpoint(ecology, &crawlers, world_memory.clock, true)
                        .is_ok();
                    state.extinct_history(archived).await;
                    return;
                }
                focal_idx = focal_idx.min(crawlers.len() - 1);
                if let Err(message) =
                    state.checkpoint(ecology, &crawlers, world_memory.clock, false)
                {
                    toast_message = format!("Biosphere checkpoint: {message}");
                    toast_timer = 4.;
                }
            }
        }

        let mut survey_claims = [None; 8];
        if text_habitat {
            for (slot, crawler) in survey_claims.iter_mut().zip(&crawlers) {
                *slot = crawler.survey_claim(&web);
            }
        }
        if let Some((owner, site, left)) = stone_route.as_mut() {
            *left -= dt;
            if let Some(c) = crawlers.iter_mut().find(|c| c.voice_id() == *owner) {
                if *left > 0. && c.head_pos().distance_squared(*site) > 24_f32.powi(2) {
                    c.guide_to(*site);
                } else {
                    stone_route = None;
                }
            } else {
                stone_route = None;
            }
        }
        if world_mode && !world_memory.field_disabled {
            let mut listeners = [(crawlers[0].individual_id, Vec2::ZERO); 8];
            let count = crawlers.len().min(listeners.len());
            for (slot, c) in listeners.iter_mut().zip(&crawlers) {
                *slot = (c.individual_id, c.head_pos());
            }
            let received = chorus.advance(dt, &world_memory.waymarks, &listeners[..count]);
            if received != 0 {
                toast_message = format!(
                    "Waystone call corroborated by {received} nearby {}.",
                    if received == 1 {
                        "companion"
                    } else {
                        "companions"
                    }
                );
                toast_timer = 3.;
            }
        } else {
            chorus = aetherium::chorus::Chorus::default();
        }
        #[cfg(target_os = "android")]
        let refresh_instinct = {
            let revision = biosphere.as_ref().map(|state| state.tactic_revision());
            let changed = shown_tactic_revision != revision;
            shown_tactic_revision = revision;
            changed
        };
        for (i, crawler) in crawlers.iter_mut().enumerate() {
            if capture_demo_dir.is_some() && show_lineage {
                crawler.guide_to(Vec2::new(
                    -340.0 + (i % 2) as f32 * 600.0,
                    -170.0 + (i / 2) as f32 * 330.0,
                ));
            }

            let habitat_sample = crawler.head_pos();
            let drift = habitat.flow(
                noema_core::Vec2::new(habitat_sample.x, habitat_sample.y),
                habitat_time,
            );
            crawler.voice_evidence(
                dt.min(0.033),
                positions,
                text_habitat.then_some(web.revision),
            );
            let peer = crawler.preferred_peer(positions);
            let mut sample = if world_mode {
                aetherium::environment(
                    aetherium,
                    &shelters,
                    habitat_sample,
                    world_memory.clock,
                    !world_memory.field_disabled,
                )
            } else {
                noema_core::aetherium::shelter::MotionField::open(drift)
            };
            if world_mode {
                // Keep the existing soft map edge even with local fields disabled.
                let back = (-habitat_sample).normalize_or_zero()
                    * ((habitat_sample.abs().max_element() - 3300.0) * 0.26).clamp(0., 78.);
                sample.flow += creature::to_core(back);
            }
            let remembered_site = (world_mode && crawler.autonomy_due(dt))
                .then(|| {
                    world_memory
                        .waymarks
                        .nearby_with_hint(
                            crawler.individual_id,
                            habitat_sample,
                            |id| forest.landmark(id),
                            chorus.hint(crawler.individual_id),
                        )
                        .map(|(_, p)| p)
                        .or_else(|| {
                            if !nursery_enabled || world_memory.field_disabled {
                                return None;
                            }
                            noema_core::nursery::home::Imprint::read(&crawler.profile)?
                                .cue(
                                    aetherium,
                                    &shelters,
                                    creature::to_core(habitat_sample),
                                    world_memory.clock,
                                    crawler.profile.age_seconds,
                                )
                                .map(|p| Vec2::new(p.x, p.y))
                        })
                })
                .flatten();
            if let Some(ecology) = watch.as_ref().filter(|_| world_mode) {
                #[cfg(target_os = "android")]
                {
                    let tactic = biosphere
                        .as_ref()
                        .and_then(|state| state.tactic(crawler.genome.seed));
                    crawler.set_biosphere_pace(tactic.map(|plan| plan.speed));
                    if refresh_instinct {
                        if let Some(plan) = tactic {
                            crawler.express_biosphere_instinct(plan.readout);
                        }
                    }
                    let survival_goal = tactic.and_then(|plan| plan.goal).or_else(|| {
                        biosphere
                            .as_ref()
                            .and_then(|state| state.courtship_goal(crawler.genome.seed))
                    });
                    crawler.biosphere_waypoint(survival_goal);
                    if survival_goal.is_none() {
                        if let Some(target) =
                            biosphere.as_ref().and_then(|state| state.target(crawler))
                        {
                            crawler.ecology_waypoint(
                                target,
                                noema_core::behavior::Intent::Revisit,
                                dt,
                            );
                        } else {
                            aetherium::watch_session::apply_intent(ecology, crawler, dt);
                        }
                    }
                }
                #[cfg(not(target_os = "android"))]
                aetherium::watch_session::apply_intent(ecology, crawler, dt);
            }
            let pointer_focal = i == focal_idx && !map_was_open && !stone_press;
            #[cfg(target_os = "android")]
            let pointer_focal = pointer_focal && !touch_frame.captures_pointer;
            #[cfg(target_os = "android")]
            let creature_audio = if scene_allows(crawler.genome.seed, crawler.head_pos()) {
                &audio
            } else {
                &silent_ecology_audio
            };
            #[cfg(not(target_os = "android"))]
            let creature_audio = &audio;
            crawler.update(
                dt,
                mouse_world,
                mouse_vel,
                pointer_focal,
                &mut web,
                &mut lexicon,
                creature_audio,
                cam_target,
                camera_half_w,
                sample,
                text_habitat,
                peer,
                &survey_claims,
                remembered_site,
            );
        }
        if world_mode {
            let mut tracked = [(0, Vec2::ZERO); 8];
            for (slot, specimen) in tracked.iter_mut().zip(&crawlers) {
                *slot = (specimen.voice_id(), specimen.head_pos());
            }
            atlas_recorder.observe(&mut world_memory, aetherium, &tracked, dt);
            let mut last_survey = None;
            forest.observe(
                &tracked[..crawlers.len().min(tracked.len())],
                dt,
                &mut world_memory,
                |id, site| {
                    if let Some(c) = crawlers.iter().find(|c| c.voice_id() == id) {
                        let pan = ((site.position.x - cam_target.x) / camera_half_w.max(1.))
                            .clamp(-1., 1.);
                        let path = terrain_acoustics::waystone_path(
                            aetherium,
                            &shelters,
                            creature::to_core(site.position),
                            creature::to_core(cam_target),
                        );
                        #[cfg(target_os = "android")]
                        let local_audio = if scene_allows(c.genome.seed, site.position) {
                            &audio
                        } else {
                            &silent_ecology_audio
                        };
                        #[cfg(not(target_os = "android"))]
                        let local_audio = &audio;
                        local_audio.play_spatial_waystone(
                            audio::NodeSoundKind::SpineChamber,
                            &c.genome.sonic,
                            (site.id % 7) as usize,
                            pan,
                            0.34,
                            path,
                        );
                        last_survey = Some((c.display_name(), site.title.clone()));
                    }
                },
            );
            if let Some((companion, title)) = last_survey {
                toast_message = format!("{companion} sounded the {title} waystone.");
                toast_timer = 3.;
            }
            let mut visitors = [(crawlers[0].individual_id, Vec2::ZERO); 8];
            let count = crawlers.len().min(visitors.len());
            for (slot, c) in visitors.iter_mut().zip(&crawlers) {
                *slot = (c.individual_id, c.head_pos());
            }
            let mut response = None;
            let mut invitation = None;
            let world_clock = world_memory.clock;
            let fields_enabled = !world_memory.field_disabled;
            forest.visit_with_field(
                &visitors[..count],
                dt,
                &mut world_memory,
                |id, head| {
                    let Some(c) = crawlers.iter().find(|c| c.individual_id == id) else {
                        return 0.;
                    };
                    let field = aetherium::environment(
                        aetherium,
                        &shelters,
                        head,
                        world_clock,
                        fields_enabled,
                    );
                    let personality = &c.profile.personality;
                    aetherium::waymarks::Encounter::sensation(
                        field.shade,
                        field.flow.length(),
                        personality.contemplation,
                        personality.boldness,
                    )
                },
                |id, site, visits, experience| {
                    if response.is_some() || (site.cached() && visits == 1) {
                        return;
                    }
                    if let Some(c) = crawlers.iter().find(|c| c.individual_id == id) {
                        let pan = ((site.position.x - cam_target.x) / camera_half_w.max(1.))
                            .clamp(-1., 1.);
                        invitation = chorus.invite_on_return(
                            c,
                            (site, visits, experience),
                            &visitors[..count],
                            &mut turn_floor,
                            (crowd_audio, pan),
                        );
                        if invitation.is_none() {
                            #[cfg(target_os = "android")]
                            let local_audio = if scene_allows(c.genome.seed, site.position) {
                                &audio
                            } else {
                                &silent_ecology_audio
                            };
                            #[cfg(not(target_os = "android"))]
                            let local_audio = &audio;
                            local_audio.play_waymark(
                                experience,
                                &c.genome.sonic,
                                (site.id % 7) as usize,
                                pan,
                                visits > 1,
                                terrain_acoustics::waystone_path(
                                    aetherium,
                                    &shelters,
                                    creature::to_core(site.position),
                                    creature::to_core(cam_target),
                                ),
                            );
                        }
                        response = Some(format!(
                            "{} {} {}{}.",
                            c.display_name(),
                            if visits == 1 {
                                "discovered"
                            } else {
                                "returned to"
                            },
                            site.title,
                            match experience {
                                aetherium::waymarks::Encounter::Ease => " · ease",
                                aetherium::waymarks::Encounter::Neutral => "",
                                aetherium::waymarks::Encounter::Strain => " · strain",
                            }
                        ));
                    }
                },
            );
            if let Some(call) = invitation {
                if let Some(c) = crawlers.iter_mut().find(|c| c.individual_id == call.sender) {
                    c.pulse_phrase(noema_core::phoneme::Cue::Invite, call.phrase, 0.);
                }
            }
            if let Some(message) = response {
                toast_message = message;
                toast_timer = 3.;
            }
        }
        let accord = creature::advance_accord(&mut crawlers, dt);
        turn_floor.advance(dt.min(0.033));
        interact_with_peers(
            &mut crawlers,
            &mut turn_floor,
            crowd_audio,
            cam_target,
            camera_half_w,
        );

        if nursery_enabled
            && world_mode
            && !world_memory.field_disabled
            && storage_warning.is_none()
            && world_warning.is_none()
        {
            if let Some(child) = nursery.observe(
                dt,
                &crawlers,
                aetherium,
                &shelters,
                settings.max_organisms,
                &collection,
            ) {
                toast_message = format!("{} emerged in the Genesis Groves.", child.display_name());
                grove_nursery::retain_family(&mut collection, &crawlers, &child);
                crawlers.push(child);
                toast_timer = 4.;
                persist_now(
                    &store,
                    &crawlers,
                    &collection,
                    &settings,
                    &mut storage_warning,
                );
            }
        } else {
            nursery.pause();
        }

        if world_mode && capture_demo_dir.is_none() {
            let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
            if alt && modal == ModalInput::None && !show_settings && is_key_pressed(KeyCode::N) {
                settings.garden.region_music = !settings.garden.region_music;
                toast_message = if settings.garden.region_music {
                    "Companion-led regional sound enabled".into()
                } else {
                    "Companion-led regional sound disabled".into()
                };
                toast_timer = 3.;
                if let Err(error) = store.save_settings(&settings) {
                    storage_warning = Some(error);
                }
            }
            if show_world_map && modal == ModalInput::None && !show_settings {
                let down = is_key_pressed(KeyCode::Comma);
                let up = is_key_pressed(KeyCode::Period);
                let nature = is_key_pressed(KeyCode::Slash);
                if down != up {
                    let delta = if up { 0.10 } else { -0.10 };
                    settings.garden.region_volume =
                        (settings.garden.region_volume() + delta).clamp(0., 1.);
                }
                if nature {
                    settings.garden.region_music_nature = !settings.garden.region_music_nature;
                }
                if down != up || nature {
                    if let Err(error) = store.save_settings(&settings) {
                        storage_warning = Some(error);
                    }
                }
            }
            let body = &crawlers[focal_idx];
            let head = body.head_pos();
            let palette = if settings.garden.region_music {
                region_sound
                    .update_from_habitat(
                        aetherium,
                        &shelters,
                        noema_core::Vec2::new(head.x, head.y),
                        body.voice_id(),
                        world_memory.clock,
                        dt,
                    )
                    .map(|palette| palette.with_preferences(settings.garden))
            } else {
                region_sound = region_sound::RegionSound::default();
                None
            };
            #[cfg(target_os = "android")]
            let palette = if let Some(state) = biosphere.as_ref() {
                if settings.garden.region_music && !listening.is_some_and(|scope| scope.close()) {
                    wilds_bed
                        .update(
                            state.engine_sample(cam_target).biome,
                            (aetherium, &shelters),
                            cam_target,
                            world_memory.clock,
                            dt,
                        )
                        .map(|palette| palette.with_preferences(settings.garden))
                } else {
                    None
                }
            } else {
                palette
            };
            audio.update_region_score(palette);
            // In the synthetic hosted route, observe the real device callback
            // and the procedural bed meter without recording or playing a test
            // tone. No probe is active during normal use.
            #[cfg(target_os = "android")]
            if let Some((started, baseline, peak, bed_peak)) = &mut smoke_audio {
                let (callbacks, output) = audio.output_probe();
                if palette.is_some() {
                    let first = *baseline.get_or_insert(callbacks);
                    if callbacks.wrapping_sub(first) > 0 {
                        *peak = peak.max(output);
                        *bed_peak = bed_peak.max(audio.aeterna_level());
                    }
                }
                let count = baseline.map_or(0, |first| callbacks.wrapping_sub(first));
                if (count >= 2 && *peak >= 0.000_1 && *bed_peak >= 0.000_1)
                    || started.elapsed() >= std::time::Duration::from_secs(8)
                {
                    crate::android_host::smoke_audio_mark(&format!(
                        "bed_active={} output_available={} callbacks={} output_peak={:.7} bed_peak={:.7}",
                        palette.is_some(),
                        audio.output_available(),
                        count,
                        peak,
                        bed_peak,
                    ));
                    smoke_audio = None;
                }
            }
        } else {
            region_sound = region_sound::RegionSound::default();
            audio.update_region_score(None);
        }
        audio.update_drone(
            &crawlers[focal_idx].genome.sonic,
            crawlers[focal_idx].mood_curiosity(),
            crawlers[focal_idx].mood_vitality(),
        );

        if let Some(frame) = &mut profile_frame {
            frame.mark_before_save();
        }
        // Exercise the real autosave dispatch path without a 12-second CI wait.
        if first_launch_probe.is_some() {
            if first_launch_frames == 12 {
                autosave_timer = 12.;
            } else if first_launch_frames == 29 {
                store.drain_autosave();
                if let Some(receipt) = store.poll_autosave() {
                    assert!(receipt.world_error.is_none() && receipt.storage_result.is_ok());
                }
                let previous = store
                    .load_aetherium()
                    .expect("Read first durable checkpoint");
                assert!(previous.clock > 0. && previous.clock < world_memory.clock);
                first_launch_previous_clock = Some(previous.clock);
                autosave_timer = 12.;
            }
        }
        let checkpoint = profile_frame
            .as_ref()
            .map_or(autosave_timer >= 12.0, live_frame_study::Frame::checkpoint);
        if checkpoint {
            if let Some(frame) = &mut profile_frame {
                assert!(world_mode, "Synthetic study left Aetherium");
                let started = std::time::Instant::now();
                let updated = collection_with_active(&collection, &crawlers);
                let ready = std::time::Instant::now();
                let index = frame.index();
                let force = frame.force_identical_settings();
                if background_batch_study {
                    let scheduled = checkpoint_worker
                        .schedule(
                            &store,
                            index,
                            world_memory.clone(),
                            updated,
                            settings.clone(),
                            force,
                        )
                        .expect("Start synthetic checkpoint");
                    assert!(scheduled, "Previous synthetic checkpoint did not finish");
                } else {
                    let completion = store
                        .measured_checkpoint(index, &world_memory, &updated, &settings, force)
                        .expect("Write synthetic checkpoint");
                    live_study
                        .as_mut()
                        .expect("Active study")
                        .complete(completion);
                }
                frame.record_dispatch(
                    (ready - started).as_secs_f64() * 1000.,
                    ready.elapsed().as_secs_f64() * 1000.,
                );
            } else {
                match store.try_autosave(
                    world_mode.then_some(&world_memory),
                    || collection_with_active(&collection, &crawlers),
                    &settings,
                ) {
                    Ok(true) => {
                        autosave_timer = 0.;
                        first_launch_last_dispatch =
                            first_launch_probe.is_some() && first_launch_frames == 29;
                    }
                    Ok(false) => {} // Retry with a fresh snapshot after completion.
                    Err(error) => {
                        autosave_timer = 0.; // Avoid repeatedly reporting a spawn failure.
                        record_persist_result(Err(error), &mut storage_warning);
                    }
                }
            }
        }

        // =====================================================================
        // RENDER WORLD SPACE
        // =====================================================================
        if let Some(frame) = &mut profile_frame {
            if checkpoint {
                assert!(
                    storage_warning.is_none() && world_warning.is_none(),
                    "Synthetic study checkpoint failed"
                );
            }
            frame.mark_before_render();
        }
        clear_background(Color::new(0.020, 0.018, 0.030, 1.0));
        if !world_mode && (pelagic_view || settings.quality == persistence::QualityPreset::Ultra) {
            atmosphere.draw(
                habitat,
                habitat_time,
                pelagic_view,
                settings.quality,
                Vec2::new(sw, sh),
            );
        }
        set_camera(&camera);
        let view = visual::View::camera(&camera, sw, sh);
        if world_mode {
            if let Some(t) = &terrain {
                let detailed = settings.quality != persistence::QualityPreset::Low;
                #[cfg(target_os = "android")]
                if let Some(state) = biosphere.as_ref() {
                    t.prepare_wilds_palette(aetherium.seed, || state.palette_atlas());
                }
                if living_jar {
                    t.draw_living(aetherium, &shelters, view, world_memory.clock, detailed);
                } else {
                    t.draw(aetherium, &shelters, view, world_memory.clock, detailed);
                }
            }
        } else {
            draw_current(habitat, habitat_time, Some(view));
        }
        if world_mode {
            forest.draw(view, world_memory.clock, &world_memory);
            if let Some(ecology) = &watch {
                #[cfg(target_os = "android")]
                if let Some(state) = &biosphere {
                    biosphere::forage_view::draw(
                        view,
                        aetherium,
                        ecology.sites(),
                        |at| state.climate(at),
                        |at| state.engine_sample(at),
                    );
                    watch_display.draw_world(view, &[], world_memory.clock);
                } else {
                    watch_display.draw_world(view, ecology.sites(), world_memory.clock);
                }
                #[cfg(not(target_os = "android"))]
                watch_display.draw_world(view, ecology.sites(), world_memory.clock);
            }
            if nursery_enabled {
                nursery.draw();
            }
            if let Some((strike, age)) = cathedral_trace {
                aetherium::echo::draw(strike, age);
            }
        }
        if show_sound_scope {
            sound_scope::draw_world(&turn_floor, view);
            sound_scope::draw_accord(&accord, view);
        }
        if text_habitat {
            web.draw(&lexicon, crawlers[focal_idx].primary_rgb(), Some(view));
        }

        if let Some(frame) = &mut profile_frame {
            frame.mark_before_creatures();
        }
        for (i, crawler) in crawlers.iter().enumerate() {
            draw_crawler_view(
                crawler,
                &web,
                &settings,
                i == focal_idx && crawlers.len() > 1,
                Some(view),
            );
        }

        if let Some(frame) = &mut profile_frame {
            frame.mark_after_creatures();
        }

        // =====================================================================
        // RENDER HUD
        // =====================================================================
        set_default_camera();
        let ui_scale = settings.ui_scale;
        let sw = sw / ui_scale;
        let sh = sh / ui_scale;
        set_camera(&Camera2D {
            target: Vec2::new(sw * 0.5, sh * 0.5),
            zoom: Vec2::new(2.0 / sw, 2.0 / sh),
            ..Default::default()
        });
        let focal = &crawlers[focal_idx];
        let (pr, pg, pb) = focal.primary_rgb();
        let (ar, ag, ab) = focal.accent_rgb();
        if show_sound_scope
            && !show_gallery
            && !show_chart
            && !show_lineage
            && !show_settings
            && !show_inspector
            && modal == ModalInput::None
        {
            sound_scope::draw_legend(&turn_floor, Vec2::new(16., (sh - 155.).max(24.)), sw);
        }

        if world_mode
            && living_jar
            && !settings.minimal_hud
            && !show_world_map
            && !show_chart
            && !show_settings
            && !show_inspector
            && !show_gallery
            && !show_lineage
            && modal == ModalInput::None
        {
            #[cfg(target_os = "android")]
            let draw_legacy_hud = biosphere.is_none();
            #[cfg(not(target_os = "android"))]
            let draw_legacy_hud = true;
            if draw_legacy_hud {
                aetherium::watch_session::hud(
                    sw,
                    sh,
                    crawlers.len(),
                    aetherium::region(aetherium, cam_target),
                    watch_display.latest(),
                );
            }
            #[cfg(target_os = "android")]
            if let Some(state) = biosphere.as_ref() {
                android_panels::habitat(
                    state,
                    Vec2::new(sw, sh),
                    cam_target,
                    biosphere_paused,
                    biosphere_speed,
                    state.engine_sample(cam_target).biome,
                    watch_display.latest(),
                );
                if !biosphere_journal {
                    android_panels::field_behavior(
                        state,
                        &crawlers,
                        Vec2::new(sw, sh),
                        &camera,
                        settings.ui_scale,
                    );
                }
            }
        }
        if world_mode && !living_jar && !settings.minimal_hud {
            aetherium::hud(aetherium, cam_target, world_memory.clock, sw);
            aetherium::field_panel(
                aetherium::environment(
                    aetherium,
                    &shelters,
                    focal.head_pos(),
                    world_memory.clock,
                    !world_memory.field_disabled,
                ),
                !world_memory.field_disabled,
                sw,
            );
            if !show_world_map
                && !show_chart
                && !show_settings
                && !show_inspector
                && !show_gallery
                && !show_lineage
                && modal == ModalInput::None
            {
                forest.card(Vec2::new(sw, sh), &world_memory, Some(focal.individual_id));
            }
        }
        if !cfg!(target_os = "android")
            && world_mode
            && !living_jar
            && !settings.minimal_hud
            && !show_world_map
            && !show_settings
            && !show_chart
            && !show_gallery
            && !show_lineage
            && !show_inspector
            && modal == ModalInput::None
            && sw > 350.0
            && sh > 265.0
        {
            let width = (sw - 30.0).min(650.0);
            let y = sh - 59.0;
            draw_rectangle(15.0, y, width, 45.0, Color::new(0.013, 0.018, 0.049, 0.91));
            let size = (width / 40.0).clamp(8.0, 15.0);
            let status_color = Color::new(0.87, 0.86, 1.0, 1.0);
            draw_text(
                "R New creature  /  F Follow  /  Z Moonlit Garden  /  End Atlas",
                25.0,
                y + 17.0,
                size,
                status_color,
            );
            draw_text(
                "F10 Places  /  F2 Audio & settings  /  Alt+N World music",
                25.0,
                y + 35.0,
                size,
                status_color,
            );
        }
        if world_mode && show_world_map {
            aetherium::map(
                &atlas,
                &world_memory,
                cam_target,
                crawlers.iter().map(Crawler::head_pos),
                Vec2::new(sw * 0.5, sh * 0.5),
                aetherium::chart_size(Vec2::new(sw, sh)),
            );
            aetherium::listening_panel(
                Vec2::new(sw, sh),
                &region_sound.listening(),
                settings.garden,
                audio.output_available(),
                audio.muted || audio.master_volume <= 0.001,
            );
        }
        if !settings.minimal_hud && text_habitat {
            // Prominent bottom-left Hex Genetic Seed Badge
            let badge_x = 20.0;
            let badge_y = sh - 66.0;
            let badge_w = 435.0;
            draw_rectangle(
                badge_x,
                badge_y,
                badge_w,
                46.0,
                Color::new(0.028, 0.024, 0.048, 0.92),
            );
            draw_rectangle_lines(
                badge_x,
                badge_y,
                badge_w,
                46.0,
                1.3,
                Color::new(pr, pg, pb, 0.80),
            );
            draw_text(
                focal.hex_seed(),
                badge_x + 12.0,
                badge_y + 22.0,
                17.5,
                Color::new(pr, pg, pb, 1.0),
            );
            draw_text(
                format!(
                    "{} | {}",
                    focal.display_name(),
                    focal.genome.topology.label()
                ),
                badge_x + 12.0,
                badge_y + 39.0,
                13.0,
                Color::new(0.86, 0.90, 0.98, 0.94),
            );
            draw_text(
                &focal.genome.glyph_tag,
                badge_x + 210.0,
                badge_y + 21.0,
                14.0,
                Color::new(0.88, 0.90, 0.96, 0.90),
            );
            draw_circle(
                badge_x + badge_w - 20.0,
                badge_y + 23.0,
                6.5,
                Color::new(ar, ag, ab, 0.98),
            );

            // Top thin sanctuary bar
            draw_rectangle(0.0, 0.0, sw, 106.0, Color::new(0.018, 0.019, 0.042, 0.94));
            draw_rectangle(0.0, 104.0, sw, 2.0, Color::new(ar, ag, ab, 0.53));
            draw_rectangle(0.0, 0.0, 3.0, 104.0, Color::new(pr, pg, pb, 0.82));
            draw_text(
                format!(
                    "NOEMA ({}/{}) | {} | {:.0} Hz {} | Wiki: [{}] | {}",
                    focal_idx + 1,
                    crawlers.len(),
                    focal.profile.personality.dominant_trait_label(),
                    focal.genome.sonic.root_freq,
                    focal.genome.sonic.timbre.label(),
                    web.current_title,
                    web.source_label
                ),
                16.0,
                21.0,
                14.5,
                Color::new(
                    (pr * 0.35 + 0.65).min(1.0),
                    (pg * 0.35 + 0.65).min(1.0),
                    (pb * 0.35 + 0.65).min(1.0),
                    0.98,
                ),
            );
            for (row, text) in [
                "[R/Space] New | [C] Copy Seed | [G] Enter Seed | [U] Mutate | [B] Favorite | [F5] Save DNA",
                "[Click companion] Focus | [F4] Select parent DNA | [X] Crossbreed | [Shift+X] Same-line | [Ctrl+X] Link cadence",
                "[N] Name | [V] Inspect | [Shift+V] Sound Scope | [K] Circuit Scope | [L] Gallery | [H] Pure Mode | [F2] Settings | [F8] Habitats | [F9] Offline trail | [F10] Pelagic | [F12] Chart",
            ].iter().enumerate() {
                draw_text(text, 16.0, 42.0 + row as f32 * 18.0, 14.0, Color::new(0.76, 0.81, 0.95, 0.94));
            }
            let mate_status = breeding_parent
                .as_ref()
                .map(|g| {
                    format!(
                        "Parent DNA: {} | UI: {:.0}%",
                        g.hex_seed(),
                        settings.ui_scale * 100.0
                    )
                })
                .unwrap_or_else(|| {
                    format!(
                        "Parent DNA: select with F4 | UI: {:.0}%",
                        settings.ui_scale * 100.0
                    )
                });
            draw_text(&mate_status, 16.0, 96.0, 13.5, Color::new(ar, ag, ab, 0.95));

            let bottom_status = if let Some(error) = &storage_warning {
                error
            } else if let Some(error) = &trail_warning {
                error
            } else if toast_timer > 0.0 {
                &toast_message
            } else {
                &web.bridge.last_status
            };
            draw_text(
                bottom_status,
                badge_x + badge_w + 18.0,
                sh - 37.0,
                13.8,
                Color::new(0.72, 0.78, 0.92, 0.90),
            );
        }

        #[cfg(target_os = "android")]
        if !show_inspector {
            specimen_view.close();
        }
        if show_inspector {
            #[cfg(target_os = "android")]
            {
                specimen_view.focus(focal);
                if let Some(gesture) = touch_frame.gesture {
                    specimen_view.gesture(
                        gesture.zoom,
                        gesture.pan / settings.ui_scale,
                        Vec2::new(sw, sh),
                    );
                }
                android_panels::inspect(
                    focal,
                    Vec2::new(sw, sh),
                    macroquad::time::get_time() as f32,
                    &specimen_view,
                    specimen_layer,
                    android_panels::InspectEcology {
                        runtime: biosphere.as_ref(),
                        diet: biosphere
                            .as_ref()
                            .and_then(|state| state.diet_readout(focal.genome.seed)),
                    },
                );
            }
            #[cfg(not(target_os = "android"))]
            crate::render::draw_inspection_overlay(focal, sw, sh);
        }
        if show_gallery {
            draw_gallery_overlay(&collection, &crawlers, focal_idx, sw, sh);
        }
        if show_lineage {
            draw_lineage_overlay(focal, &collection, &crawlers, sw, sh);
        }
        if show_settings {
            #[cfg(target_os = "android")]
            android_panels::settings(&audio, &settings, Vec2::new(sw, sh));
            #[cfg(not(target_os = "android"))]
            {
                crate::render::draw_settings_overlay(&settings, (pr, pg, pb), sw, sh);
                draw_audio_controls(&audio, Vec2::new(sw, sh));
            }
        }

        #[cfg(target_os = "android")]
        let mut journal_atlas_drawn = None;
        #[cfg(target_os = "android")]
        if biosphere_journal {
            if let Some((state, atlas)) = biosphere.as_ref().zip(biome_atlas.as_ref()) {
                journal_atlas_drawn = Some(android_panels::journal(
                    state,
                    Vec2::new(sw, sh),
                    atlas,
                    |at| state.engine_sample(at).biome,
                ));
            }
        }
        if show_chart {
            chart::draw(
                demo_chart.as_ref().unwrap_or(&trail),
                &chart_edges,
                chart_focus,
                sw,
                sh,
                demo_chart.is_some(),
            );
        }

        if modal != ModalInput::None {
            let prompt = match modal {
                ModalInput::WikiSearch => "SEARCH WIKIPEDIA TOPIC (ENTER):",
                ModalInput::SeedEntry => "ENTER HEX SEED, #1..#1111 OR micro:form:hex (CTRL+V):",
                ModalInput::RenameOrganism => "NAME THIS ORGANISM (ENTER):",
                ModalInput::None => "",
            };
            let mw = 560.0;
            let mh = 112.0;
            let mx = (sw - mw) * 0.5;
            let my = (sh - mh) * 0.5;
            draw_rectangle(mx, my, mw, mh, Color::new(0.04, 0.03, 0.08, 0.96));
            draw_rectangle_lines(mx, my, mw, mh, 1.6, Color::new(pr, pg, pb, 0.92));
            draw_text(
                prompt,
                mx + 20.0,
                my + 34.0,
                15.0,
                Color::new(0.92, 0.94, 1.0, 0.95),
            );
            draw_rectangle(
                mx + 20.0,
                my + 50.0,
                mw - 40.0,
                36.0,
                Color::new(0.015, 0.01, 0.03, 1.0),
            );
            draw_rectangle_lines(
                mx + 20.0,
                my + 50.0,
                mw - 40.0,
                36.0,
                1.2,
                Color::new(pr, pg, pb, 0.75),
            );
            draw_text(
                format!("{modal_buffer}_"),
                mx + 30.0,
                my + 74.0,
                18.0,
                Color::new(pr, pg, pb, 1.0),
            );
        }

        set_default_camera();

        frame_meter.draw(screen_width());
        if let Some(transition) = &mut return_transition {
            transition.tick(dt, settings.garden.reduced_motion);
            aeterna::veil(Vec2::new(sw, sh), transition.veil());
            if transition.veil() <= 0.002 {
                return_transition = None;
            }
        }

        if let (Some(study), Some(mut frame)) = (&mut live_study, profile_frame) {
            // Bounded synthetic fixture positions, not personal save data.
            for (slot, crawler) in frame.heads().iter_mut().zip(&crawlers) {
                let head = crawler.head_pos();
                *slot = [head.x, head.y];
            }
            study.submit(frame);
        }

        if let Some(out_dir) = &first_launch_probe {
            first_launch_frames += 1;
            if first_launch_frames == 30 {
                assert!(world_mode && !text_habitat && !web.has_article);
                let terrain_shader_loaded = terrain
                    .as_ref()
                    .is_some_and(aetherium::Terrain::shader_ready);
                assert!(
                    terrain_shader_loaded,
                    "Native first launch used the terrain fallback"
                );

                let forms: Vec<_> = crawlers
                    .iter()
                    .filter_map(|c| Form::identify(&c.genome).map(Form::label))
                    .collect();
                assert_eq!(forms, ["Ant", "Moth"]);
                assert!(
                    first_launch_last_dispatch,
                    "Close smoke must schedule a new checkpoint"
                );
                let previous_clock = first_launch_previous_clock.expect("First checkpoint clock");
                let screen = get_screen_data();
                let png = out_dir.join("first-launch.png");
                screen.export_png(png.to_str().expect("PNG path must be UTF-8"));
                let proof = serde_json::json!({
                    "schema": "noema.first-launch.v1",
                    "version": env!("CARGO_PKG_VERSION"),
                    "scene": "aetherium",
                    "wikipedia_article": web.has_article,
                    "terrain_shader_loaded": terrain_shader_loaded,
                    "frames": first_launch_frames,
                    "population": crawlers.len(),
                    "forms": forms,
                    "regional_music_enabled": settings.garden.region_music,
                    "background_autosave_dispatched": true,
                    "closing_world_clock": world_memory.clock,
                    "previous_world_clock": previous_clock,
                    "native_callbacks": audio.output_probe().0,
                    "callback_peak": audio.output_probe().1,
                });
                std::fs::write(out_dir.join("first-launch.json"), proof.to_string())
                    .expect("Record actual first-launch scene");
                // The native backend dispatches the real quit event. Its callback
                // cancels immediate exit so the normal close branch above can drain.
                macroquad::miniquad::window::request_quit();
                // Miniquad's X11 backend consumes the programmatic quit flag
                // while processing an X event. A headless Xvfb desktop can be
                // completely idle. Resize this test window after its capture
                // to enqueue ConfigureNotify and wake the real quit handler.
                #[cfg(target_os = "linux")]
                macroquad::miniquad::window::set_window_size(
                    (sw as u32).saturating_sub(1).max(1),
                    sh as u32,
                );
            }
        }
        if let Some(out_dir) = &capture_demo_dir {
            demo_elapsed += dt;
            match demo_frame {
                0 if demo_elapsed >= 4.0 => {
                    demo_frame = 1;
                    let _ = std::fs::create_dir_all(out_dir);
                    get_screen_data().export_png(&format!("{out_dir}/anima-sanctuary.png"));
                    show_inspector = true;
                }
                1 if demo_elapsed >= 6.0 => {
                    demo_frame = 2;
                    get_screen_data().export_png(&format!("{out_dir}/anima-inspector.png"));
                    show_inspector = false;
                    show_gallery = true;
                }
                2 if demo_elapsed >= 8.0 => {
                    demo_frame = 3;
                    get_screen_data().export_png(&format!("{out_dir}/anima-gallery.png"));
                    show_gallery = false;
                    pelagic_view = true;
                    let parents = (&crawlers[0].genome, &crawlers[1].genome);
                    let child = Genome::crossbreed(parents.0, parents.1, 0x3D18_C409_E5A2_6F11);
                    let profile = OrganismProfile::new_for_genome(&child, unix_timestamp_now());
                    crawlers.push(Crawler::from_seed(
                        0x9A3F_22B1_774C_10E9,
                        Vec2::new(-220.0, 20.0),
                    ));
                    crawlers.push(Crawler::from_genome_and_profile(
                        child.seed as usize,
                        child,
                        profile,
                        Vec2::new(90.0, 60.0),
                    ));
                    focal_idx = crawlers.len().saturating_sub(1);
                }
                3 if demo_elapsed >= 11.0 => {
                    get_screen_data().export_png(&format!("{out_dir}/anima-emergence.png"));
                    demo_frame = 4;
                    show_lineage = true;
                }
                4 if demo_elapsed >= 12.5 => {
                    get_screen_data().export_png(&format!("{out_dir}/anima-lineage.png"));
                    demo_frame = 5;
                    show_lineage = false;
                    show_chart = true;
                }
                5 if demo_elapsed >= 14.0 => {
                    get_screen_data().export_png(&format!("{out_dir}/anima-constellation.png"));
                    demo_frame = 6;
                    show_chart = false;
                }
                6 if demo_elapsed >= 15.8 => {
                    get_screen_data().export_png(&format!("{out_dir}/anima-anatomy.png"));
                    microfauna_view::capture_families(&format!("{out_dir}/anima-microfauna.png"));
                    audio::capture_duets(
                        &std::path::Path::new(out_dir).join("anima-encounter-duets.wav"),
                        [
                            &crawlers[0].genome,
                            &crawlers[1].genome,
                            &crawlers[focal_idx].genome,
                        ],
                    )
                    .expect("Encounter audio capture failed");
                    let bundle = crawlers[focal_idx].to_bundle();
                    if let Err(error) = store.export_bundle(&bundle) {
                        panic!("Capture DNA export failed: {error}");
                    }
                    persist_now(
                        &store,
                        &crawlers,
                        &collection,
                        &settings,
                        &mut storage_warning,
                    );
                    store
                        .snapshot(
                            &settings,
                            &collection_with_active(&collection, &crawlers),
                            &trail,
                        )
                        .expect("Capture Sanctuary snapshot failed");
                    motion_study::pulse_audit(
                        &std::path::Path::new(out_dir).join("symphony-motor-pulse.json"),
                    );
                    creature::capture_aural_field(std::path::Path::new(out_dir));
                    creature::capture_wayfinder(std::path::Path::new(out_dir));
                    creature::capture_rhythm(std::path::Path::new(out_dir));
                    creature::capture_palimpsest(std::path::Path::new(out_dir));
                    creature::capture_symphony(std::path::Path::new(out_dir));
                    creature::capture_turn_floor(std::path::Path::new(out_dir));
                    creature::capture_accord(std::path::Path::new(out_dir));
                    creature::capture_refrain(std::path::Path::new(out_dir));
                    creature::capture_harbor(std::path::Path::new(out_dir));
                    creature::capture_breathing_room(std::path::Path::new(out_dir));
                    creature::capture_witness(std::path::Path::new(out_dir));
                    marginalia::capture(std::path::Path::new(out_dir));
                    marginalia::capture_counterpoint(std::path::Path::new(out_dir));
                    creature::capture_cantus(std::path::Path::new(out_dir));
                    voiceprint::capture(
                        &std::path::Path::new(out_dir).join("symphony-voiceprint.json"),
                    )
                    .expect("Write native voiceprint study");
                    audio::capture_voice_pressure(
                        &std::path::Path::new(out_dir).join("symphony-countervoice.json"),
                    );
                    let tone_marks = creature::capture_tone_exchange(
                        &std::path::Path::new(out_dir).join("anima-tone-exchange.wav"),
                    );
                    std::fs::write(
                        std::path::Path::new(out_dir).join("symphony-fm-marks.json"),
                        serde_json::to_vec_pretty(&tone_marks).unwrap(),
                    )
                    .expect("Write independent native timing marks");
                    creature::capture_minds(
                        &std::path::Path::new(out_dir).join("anima-tiny-brain.png"),
                    );
                    motion_study::audit(
                        &std::path::Path::new(out_dir).join("anima-motion-audit.json"),
                    );
                    visual::capture_scene(
                        &std::path::Path::new(out_dir).join("anima-vesper-light.png"),
                    );
                    circuit_scope::capture(std::path::Path::new(out_dir));
                    microfauna_view::capture_prism(
                        &std::path::Path::new(out_dir).join("open-circuits"),
                    )
                    .await;
                    break;
                }
                _ => {}
            }
        }

        // The back buffer does not contain a rendered frame during input.
        if capture_requested {
            let dir = store.screenshots_dir();
            if std::fs::create_dir_all(&dir).is_ok() {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let path = dir.join(format!("noema-{now}.png"));
                get_screen_data().export_png(&path.to_string_lossy());
                toast_message = format!("Saved screenshot {}", path.display());
                toast_timer = 4.0;
            }
        }
        #[cfg(target_os = "android")]
        mobile_palette.draw();
        #[cfg(target_os = "android")]
        let rendered_journal_viewport = if smoke_journal_enabled {
            journal_atlas_drawn.map(|has_atlas| {
                let dpi = macroquad::window::screen_dpi_scale().max(1.);
                (
                    (screen_width() * dpi).round() as u32,
                    (screen_height() * dpi).round() as u32,
                    has_atlas,
                )
            })
        } else {
            None
        };
        next_frame().await;
        #[cfg(target_os = "android")]
        if let Some((width, height, atlas)) = rendered_journal_viewport {
            if previous_journal_viewport != rendered_journal_viewport {
                crate::android_host::smoke_journal_viewport(width, height, atlas);
                previous_journal_viewport = rendered_journal_viewport;
            }
        }
        #[cfg(target_os = "android")]
        if std::mem::take(&mut android_first_frame) {
            let dpi = macroquad::window::screen_dpi_scale().max(1.);
            crate::android_host::smoke_mark(&format!(
                "aetherium-rendered {:.0} {:.0} {:.0}",
                screen_width() * 0.5 * dpi,
                screen_height() * 0.5 * dpi,
                screen_width() * 0.18 * dpi,
            ));
            if smoke_journal {
                if let Some((controls, journal)) =
                    android_controls::Palette::smoke_journal_controls()
                {
                    crate::android_host::smoke_journal_mark(&format!(
                        "open {:.0} {:.0} {:.0} {:.0}",
                        controls.x * dpi,
                        controls.y * dpi,
                        journal.x * dpi,
                        journal.y * dpi,
                    ));
                } else {
                    crate::android_host::smoke_journal_mark("controls layout too short");
                }
            }
        }
        #[cfg(target_os = "android")]
        if smoke_journal {
            if let Some(has_atlas) = journal_atlas_drawn {
                crate::android_host::smoke_journal_mark(if has_atlas {
                    "rendered atlas"
                } else {
                    "rendered census"
                });
                smoke_journal = false;
            }
        }
    }
}

fn draw_current(habitat: Habitat, time: f32, view: Option<visual::View>) {
    let pigment = match habitat {
        Habitat::Glass => return,
        Habitat::VesperGyre => Color::new(0.55, 0.35, 1.0, 0.19),
        Habitat::LanternTide => Color::new(0.37, 0.85, 0.86, 0.18),
    };
    for row in 0..10 {
        for col in 0..15 {
            let mut point = noema_core::Vec2::new(
                -735.0 + col as f32 * 105.0 + (row % 2) as f32 * 44.0,
                -520.0 + row as f32 * 92.0,
            );
            if view.is_some_and(|v| !v.around(Vec2::new(point.x, point.y), 55.0)) {
                continue;
            }
            for _ in 0..3 {
                let next = point + habitat.flow(point, time) * 0.39;
                draw_line(point.x, point.y, next.x, next.y, 1.2, pigment);
                point = next;
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
fn draw_audio_controls(audio: &SoundEngine, viewport: Vec2) {
    let width = (viewport.x - 20.0).clamp(1.0, 700.0);
    let x = (viewport.x - width) * 0.5;
    let y = (viewport.y - 51.0).max(0.0);
    let tint = Color::new(0.92, 0.89, 1.0, 1.0);
    draw_rectangle(x, y, width, 45.0, Color::new(0.035, 0.025, 0.07, 0.97));
    let status: String = audio.output_status().chars().take(105).collect();
    let fit = |label: &str| (width * 1.55 / label.chars().count().max(1) as f32).clamp(1.0, 16.0);
    draw_text(&status, x + 7.0, y + 17.0, fit(&status), tint);
    let help = "M Mute / Unmute  |  Ctrl+M Test sound or reconnect output";
    draw_text(help, x + 7.0, y + 35.0, fit(help), tint);
}

fn open_knowledge_habitat(
    world: &mut bool,
    pelagic: &mut bool,
    map: &mut bool,
    navigation: &mut Navigation,
) {
    *world = false;
    *pelagic = false;
    *map = false;
    navigation.leave_world();
    navigation.chapter();
}

#[cfg(test)]
#[test]
fn knowledge_navigation_leaves_world_and_clears_its_atlas() {
    let mut world = true;
    let mut pelagic = true;
    let mut map = true;
    let mut navigation = Navigation::default();
    navigation.open_world = true;
    open_knowledge_habitat(&mut world, &mut pelagic, &mut map, &mut navigation);
    assert!(!world && !pelagic && !map && !navigation.open_world);
}

fn parse_capture_demo_arg() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--capture-demo" {
            return args.next();
        }
    }
    None
}

fn collection_with_active(collection: &SavedCollection, crawlers: &[Crawler]) -> SavedCollection {
    let mut updated = collection.clone();
    updated.active_sanctuary = crawlers.iter().map(Crawler::to_active).collect();
    updated
        .active_sanctuary
        .extend(collection.active_sanctuary.iter().skip(8).cloned());
    updated
}

fn persist_now(
    store: &PersistenceStore,
    crawlers: &[Crawler],
    collection: &SavedCollection,
    settings: &persistence::AppSettings,
    warning: &mut Option<String>,
) {
    let updated = collection_with_active(collection, crawlers);
    let result = store
        .save_collection(&updated)
        .and_then(|()| store.save_settings(settings));
    record_persist_result(result, warning);
}

fn record_persist_result(result: Result<(), String>, warning: &mut Option<String>) {
    if let Err(error) = result {
        if warning.as_ref() != Some(&error) {
            eprintln!("NOEMA storage: {error}");
        }
        *warning = Some(error);
    } else {
        *warning = None;
    }
}
