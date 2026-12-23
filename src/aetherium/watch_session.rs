//! The Living Jar uses Aetherium's real terrain, creature rigs and sound.
use super::watch_ecology::{Event, EventKind, IntentKind, Site, WatchEcology};
use crate::{audio::SoundEngine, creature::Crawler};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{Region, World},
    microfauna::Form,
    phoneme::Cue,
    SplitMix64,
};
use std::path::{Path, PathBuf};

pub(crate) fn isolated_root(path: &Path, seed: u64) -> std::io::Result<PathBuf> {
    use std::fs::{self, OpenOptions};
    use std::io::{Error, ErrorKind, Write};
    const NAME: &str = ".living-jar";
    let marker = format!("noema.living-jar.sandbox.v1 {seed}\n");
    let marker = marker.as_bytes();
    let mark = path.join(NAME);
    match fs::create_dir(path) {
        Ok(()) => OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&mark)?
            .write_all(marker)?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            if !fs::symlink_metadata(path)?.file_type().is_dir()
                || !fs::symlink_metadata(&mark)
                    .is_ok_and(|m| m.file_type().is_file() && m.len() == marker.len() as u64)
                || fs::read(&mark)? != marker
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "Choose a new directory or an existing Living Jar",
                ));
            }
        }
        Err(e) => return Err(e),
    }
    let root = path.join("jar-data");
    match fs::create_dir(&root) {
        Ok(()) => (),
        Err(e)
            if e.kind() == ErrorKind::AlreadyExists
                && fs::symlink_metadata(&root)?.file_type().is_dir() => {}
        Err(e) => return Err(e),
    }
    Ok(root)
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
    [
        (p + vec2(-150., -95.), 0.82),
        (p + vec2(135., -100.), 1.),
        (p + vec2(-50., 135.), 0.72),
        (p + vec2(285., 220.), 0.94),
        (river, 0.75),
        (vec2(cathedral.x, cathedral.y), 0.90),
    ]
    .map(|(position, capacity)| Site { position, capacity })
}

pub(crate) fn perching_spot(world: World, index: usize) -> Vec2 {
    let angle = (index as f32 + 0.3) * std::f32::consts::TAU / 8.;
    home(world) + Vec2::from_angle(angle) * (58. + (index % 3) as f32 * 41.)
}

pub(crate) fn population(world: World) -> Vec<Crawler> {
    [
        Form::Ant,
        Form::Moth,
        Form::Beetle,
        Form::Dragonfly,
        Form::Spider,
        Form::Gnat,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, form)| {
        let start = perching_spot(world, i);
        Crawler::from_microfauna(
            form,
            SplitMix64::mix_u64(world.seed ^ ((i + 1) as u64)),
            start,
        )
    })
    .collect()
}

pub(crate) fn apply_intent(ecology: &WatchEcology, crawler: &mut Crawler, dt: f32) {
    use noema_core::behavior::Intent;
    if let Some(next) = ecology.intent(crawler.voice_id()) {
        let intent = match next.kind {
            IntentKind::Forage => Intent::Revisit,
            IntentKind::Gather => Intent::Socialize,
            IntentKind::Wander => Intent::Drift,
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
    match event.kind {
        EventKind::Fed => audio.play_genome_sound(
            crate::audio::NodeSoundKind::SpineChamber,
            &c.genome.sonic,
            Cue::Settle.index(),
            pan(event.at),
            0.22,
        ),
        EventKind::Chorus => {
            if let Some(peer) = event
                .peer
                .and_then(|id| crawlers.iter().find(|b| b.voice_id() == id))
            {
                audio.encounter(
                    (&c.genome, pan(c.head_pos())),
                    (&peer.genome, pan(peer.head_pos())),
                    0.24,
                );
            }
        }
    }
}

pub(crate) fn hud(sw: f32, sh: f32, residents: usize, latest: Option<&str>) {
    let w = (sw - 24.).clamp(1., 405.);
    let x = 12.;
    let y = if sh < 360. { 8. } else { 14. };
    let edge = Color::from_rgba(153, 205, 186, 225);
    draw_rectangle(x, y, w, 68., Color::from_rgba(11, 18, 28, 231));
    draw_rectangle_lines(x, y, w, 68., 1., edge);
    draw_text("L I V I N G   J A R", x + 11., y + 20., 17., edge);
    let population = format!("{residents} residents  /  Genesis Groves");
    draw_text(&population, x + 11., y + 37., 13., WHITE);
    let line = latest.unwrap_or("Watch the grove. Tap a creature to look closer.");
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
        use super::super::watch_ecology::ActorSample;
        for seed in [41, 771, 20261222] {
            let world = World::new(seed);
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
                ecology.tick(dt, &snap);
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
