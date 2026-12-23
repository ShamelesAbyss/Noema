//! The Living Jar uses Aetherium's real terrain, creature rigs and sound.
use super::watch_ecology::{ActorSample, Event, EventKind, IntentKind, Site, WatchEcology};
use crate::{audio::SoundEngine, creature::Crawler};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{Region, World},
    microfauna::Form,
    phoneme::Cue,
    SplitMix64,
};
use std::path::{Path, PathBuf};

const MARKER: &str = ".living-jar";

fn marker(seed: u64) -> String {
    format!("noema.living-jar.sandbox.v1 {seed}\n")
}

#[cfg(any(target_os = "android", test))]
pub(crate) fn initialize_root(path: &Path, seed: u64) -> std::io::Result<PathBuf> {
    initialize(path, seed)
}

fn initialize(path: &Path, seed: u64) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let root = path.join("jar-data");
    std::fs::create_dir(&root)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path.join(MARKER))?
        .write_all(marker(seed).as_bytes())?;
    Ok(root)
}

pub(crate) fn isolated_root(path: &Path, seed: u64) -> std::io::Result<PathBuf> {
    use std::fs;
    use std::io::{Error, ErrorKind};
    match fs::create_dir(path) {
        Ok(()) => initialize(path, seed),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let expected = marker(seed);
            let mark = path.join(MARKER);
            if !fs::symlink_metadata(path)?.file_type().is_dir()
                || !fs::symlink_metadata(&mark)
                    .is_ok_and(|m| m.file_type().is_file() && m.len() == expected.len() as u64)
                || fs::read(&mark)? != expected.as_bytes()
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "Choose a new directory or an existing Living Jar",
                ));
            }
            let root = path.join("jar-data");
            if !fs::symlink_metadata(&root)?.file_type().is_dir() {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "Invalid Living Jar storage",
                ));
            }
            Ok(root)
        }
        Err(e) => Err(e),
    }
}

pub(crate) fn home(world: World) -> Vec2 {
    let p = world.landmark(Region::Grove);
    vec2(p.x, p.y)
}

pub(crate) fn sites(world: World) -> [Site; 6] {
    let p = home(world);
    let bank_x = p.x + 370.;
    let river = vec2(
        bank_x,
        world.river(bank_x) + world.river_width(bank_x) + 85.,
    );
    let cathedral = world.landmark(Region::Cathedral);
    // Keep a legible grove-to-river route but let this world's seed place
    // the actual forage clearings and determine how much each can sustain.
    let mut patches = SplitMix64::new(world.seed ^ 0x0050_4154_4348_4553);
    let mut jitter = |extent: f32| {
        vec2(
            patches.range_f32(-extent, extent),
            patches.range_f32(-extent, extent),
        )
    };
    let grove_lobe = [jitter(38.), jitter(38.), jitter(34.), jitter(62.)];
    [
        (p + vec2(-150., -95.) + grove_lobe[0], 0.82),
        (p + vec2(135., -100.) + grove_lobe[1], 1.),
        (p + vec2(-50., 135.) + grove_lobe[2], 0.72),
        (p + vec2(285., 220.) + grove_lobe[3], 0.94),
        (river, 0.75),
        (vec2(cathedral.x, cathedral.y), 0.90),
    ]
    .map(|(position, capacity)| Site {
        position,
        capacity: capacity * patches.range_f32(0.78, 1.24),
    })
}

pub(crate) fn perching_spot(world: World, index: usize) -> Vec2 {
    let mut ring = SplitMix64::new(world.seed ^ 0x4c49_5649_4e47_5247);
    let angle =
        index as f32 * std::f32::consts::TAU / 8. + ring.range_f32(0., std::f32::consts::TAU);
    let shift = SplitMix64::mix_u64(world.seed ^ index as u64) % 20;
    home(world) + Vec2::from_angle(angle) * (58. + (index % 3) as f32 * 30. + shift as f32)
}

pub(crate) fn population(world: World) -> Vec<Crawler> {
    let mut forms = Form::PRISM;
    let mut lineup = SplitMix64::new(world.seed ^ 0x464f_554e_4445_5253);
    // Shuffle without replacement to keep multiple silhouettes in a fresh jar.
    for i in (1..forms.len()).rev() {
        let j = lineup.range_u32(0, (i + 1) as u32) as usize;
        forms.swap(i, j);
    }
    forms
        .into_iter()
        .take(6)
        .enumerate()
        .map(|(i, form)| Crawler::from_microfauna(form, lineup.next_u64(), perching_spot(world, i)))
        .collect()
}

pub(crate) fn observe(
    ecology: &mut WatchEcology,
    dt: f32,
    actors: &[ActorSample],
    crawlers: &[Crawler],
) {
    ecology.tick_with_genetics(dt, actors, |id| {
        crawlers
            .iter()
            .find(|c| c.voice_id() == id)
            .map(|c| (&c.genome, c.profile.personality))
    });
}

pub(crate) fn apply_intent(ecology: &WatchEcology, crawler: &mut Crawler, dt: f32) {
    use noema_core::behavior::Intent;
    if let Some(next) = ecology.intent(crawler.voice_id()) {
        let intent = match next.kind {
            IntentKind::Forage => Intent::Revisit,
            IntentKind::Gather => Intent::Socialize,
            IntentKind::Wander => Intent::Drift,
            IntentKind::Rest => Intent::Rest,
        };
        crawler.ecology_waypoint(next.target, intent, dt);
    }
}

pub(crate) fn sound(
    event: &Event,
    crawlers: &[Crawler],
    audio: &SoundEngine,
    center: Vec2,
    half: f32,
    habitat: (World, &noema_core::aetherium::shelter::Shelters),
) {
    let Some(c) = crawlers.iter().find(|c| c.voice_id() == event.actor) else {
        return;
    };
    let pan = |at: Vec2| ((at.x - center.x) / half.max(1.)).clamp(-1., 1.);
    let distance = event.at.distance(center);
    // The existing world/audio clock still runs. Keep extra calls local to
    // the observer so distant exchanges do not sound like they are nearby.
    if distance > half * 1.25 {
        return;
    }
    let to_core = |p: Vec2| noema_core::Vec2::new(p.x, p.y);
    match event.kind {
        EventKind::Fed => audio.play_spatial_waystone(
            crate::audio::NodeSoundKind::SpineChamber,
            &c.genome.sonic,
            Cue::Settle.index(),
            pan(event.at),
            0.42,
            crate::terrain_acoustics::waystone_path(
                habitat.0,
                habitat.1,
                to_core(event.at),
                to_core(center),
            ),
        ),
        EventKind::Chorus => {
            if let Some(peer) = event
                .peer
                .and_then(|id| crawlers.iter().find(|b| b.voice_id() == id))
            {
                audio.encounter(
                    (&c.genome, pan(c.head_pos())),
                    (&peer.genome, pan(peer.head_pos())),
                    0.42,
                );
            }
        }
    }
}

pub(crate) fn hud(sw: f32, sh: f32, residents: usize, region: Region, latest: Option<&str>) {
    let w = (sw - 24.).clamp(1., 405.);
    let x = 12.;
    let y = if sh < 360. { 8. } else { 14. };
    let edge = Color::from_rgba(153, 205, 186, 225);
    draw_rectangle(x, y, w, 68., Color::from_rgba(11, 18, 28, 231));
    draw_rectangle_lines(x, y, w, 68., 1., edge);
    draw_text("L I V I N G   W O R L D", x + 11., y + 20., 17., edge);
    let population = format!("{residents} residents  /  {}", region.name());
    draw_text(&population, x + 11., y + 37., 13., WHITE);
    let cue = match region {
        Region::Forest => "Dense canopy carries softer calls.",
        Region::River => "The current carries creatures downstream.",
        Region::Grove => "Glowbeds feed the grove and grow back.",
        Region::Expanse => "Open ground offers little shelter.",
        Region::Cathedral => "The stone basin is built for echoes.",
    };
    let line = latest.unwrap_or(cue);
    let mut end = line.len();
    while end > 0 && measure_text(&line[..end], None, 13, 1.).width > w - 22. {
        end = line[..end].char_indices().next_back().map_or(0, |(i, _)| i);
    }
    draw_text(&line[..end], x + 11., y + 55., 13., edge);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lexicon::LexiconEngine, web::KnowledgeWeb};
    use noema_core::aetherium::shelter::Shelters;

    #[test]
    fn living_jar_real_creatures_feed_and_respond_without_input() {
        for seed in [41, 771, 20261222] {
            let world = World::living(seed);
            let shelters = Shelters::new(world);
            let center = home(world);
            let mut residents = population(world);
            let initial = residents.iter().map(Crawler::head_pos).collect::<Vec<_>>();
            let mut ecology = WatchEcology::new(&sites(world));
            let mut lexicon = LexiconEngine::new();
            let mut web = KnowledgeWeb::isolated(&mut lexicon);
            let audio = SoundEngine::disconnected(0., true);
            let mut events = [0; 2];
            for n in 0..900 {
                let dt = 1. / 60.;
                let time = n as f32 * dt;
                let snap = residents
                    .iter()
                    .map(|c| ActorSample {
                        id: c.voice_id(),
                        position: c.head_pos(),
                    })
                    .collect::<Vec<_>>();
                observe(&mut ecology, dt, &snap, &residents);
                for event in ecology.events() {
                    let ix = match event.kind {
                        EventKind::Fed => 0,
                        EventKind::Chorus => 1,
                    };
                    events[ix] += 1;
                }
                for c in &mut residents {
                    apply_intent(&ecology, c, dt);
                    let field =
                        super::super::environment(world, &shelters, c.head_pos(), time, true);
                    c.update(
                        dt,
                        Vec2::ZERO,
                        Vec2::ZERO,
                        false,
                        &mut web,
                        &mut lexicon,
                        &audio,
                        center,
                        550.,
                        field,
                        false,
                        None,
                        &[],
                        None,
                    );
                }
            }
            assert!(events[0] >= 2 && events[1] >= 2, "seed {seed}: {events:?}");
            assert!(residents
                .iter()
                .zip(initial)
                .all(|(c, start)| c.head_pos().distance(start) > 10.));
            println!("seed {seed}: feed={} chorus={}", events[0], events[1]);
        }
    }

    #[test]
    fn jar_seed_replays_phenotypes_and_drives_distinct_jar_composition() {
        let make = |seed| {
            let world = World::living(seed);
            let genes = population(world)
                .into_iter()
                .map(|c| c.genome)
                .collect::<Vec<_>>();
            let patches = sites(world).map(|site| (site.position, site.capacity));
            (genes, patches)
        };
        let (a, tiles_a) = make(41);
        let (same, same_tiles) = make(41);
        let (b, tiles_b) = make(771);
        assert_eq!(a, same);
        assert_eq!(tiles_a, same_tiles);
        assert_ne!(tiles_a, tiles_b);
        assert!(a.iter().zip(&b).all(|(a, b)| a.seed != b.seed));
        assert!(a.iter().zip(&b).any(|(a, b)| a.morph != b.morph));
        let forms = a.iter().filter_map(Form::identify).collect::<Vec<_>>();
        assert_eq!(forms.len(), 6);
        assert!(forms
            .iter()
            .enumerate()
            .all(|(i, form)| !forms[..i].contains(form)));
        assert!(forms.iter().any(|f| f.airborne()));
        assert!(forms.iter().any(|f| !f.airborne()));
    }

    #[test]
    fn living_jar_cannot_open_a_normal_profile_or_rebind_seed() {
        let dir = std::env::temp_dir().join(format!("noema-watch-fixture-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("new fixture scratch");
        let normal = dir.join("normal");
        std::fs::create_dir(&normal).unwrap();
        let canary = normal.join("profile.json");
        std::fs::write(&canary, "original").unwrap();
        assert!(isolated_root(&normal, 41).is_err());
        let jar = dir.join("new-jar");
        let root = isolated_root(&jar, 41).unwrap();
        assert_eq!(isolated_root(&jar, 41).unwrap(), root);
        assert!(isolated_root(&jar, 771).is_err());
        assert_eq!(std::fs::read_to_string(canary).unwrap(), "original");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
