//! Controlled tests of encounter rendering and physically choosing between two
//! otherwise identical sites. Never loads a personal collection or live cache.
use crate::{
    aetherium::{forest::Forest, Memory},
    audio::SoundEngine,
    creature::{to_mq, Crawler},
    individual::IndividualId,
    lexicon::LexiconEngine,
    persistence::{PersistenceStore, SavedCollection},
    visual::View,
    web::KnowledgeWeb,
};
use macroquad::prelude::*;
use noema_core::{
    aetherium::{shelter::MotionField, Region, World},
    microfauna::Form,
};
use std::path::Path;

pub(crate) fn route_trials(root: &Path) -> Result<serde_json::Value, String> {
    const STEP: f32 = 0.02;
    const FRAMES: u32 = 180;
    let base = Memory::default();
    let world = World::new(base.seed);
    let spawn = to_mq(world.landmark(Region::Expanse));
    let stones = [spawn - vec2(159., 0.), spawn + vec2(159., 0.)];
    let silent = SoundEngine::disconnected(0., true);
    let mut cases = Vec::new();
    for form in [Form::Ant, Form::Moth, Form::Centipede, Form::Spider] {
        for seed in [7, 19, 41, 71] {
            let mut founder = Crawler::from_microfauna(form, seed, spawn);
            founder.profile.age_seconds = 7.;
            founder.profile.personality.contemplation = 1.;
            founder.profile.personality.boldness = 0.05;
            founder.profile.personality.playfulness = 0.05;
            let id = founder.individual_id;
            let mut arms = Vec::new();
            for (preferred, place) in stones.into_iter().enumerate() {
                let mut memory = base.clone();
                let mut forest = Forest::study_pair(world, stones);
                // Prior visits are placed, not counted as autonomous arrivals.
                // All arms experience the same visits with only the signs swapped.
                for at in stones {
                    for _ in 0..34 {
                        forest.visit_with_field(
                            &[(id, at)],
                            STEP,
                            &mut memory,
                            |_, p| if p == place { 0.9 } else { -0.9 },
                            |_, _, _, _| {},
                        );
                    }
                }
                let target = preferred as u64 + 1;
                let other = 3 - target;
                let store = PersistenceStore::with_root(
                    root.join(format!("{}-{seed}-{preferred}", form.label())),
                );
                let mut collection = SavedCollection::default();
                collection.active_sanctuary.push(founder.to_active());
                store.save_collection(&collection)?;
                store.save_aetherium(&memory)?;
                let mut memory = store.load_aetherium()?;
                let restored = store
                    .load_collection()?
                    .active_sanctuary
                    .into_iter()
                    .next()
                    .ok_or("Missing study companion")?;
                let mut animal = Crawler::from_active(restored, spawn);
                if animal.individual_id != id
                    || memory.waymarks.visits(id, 1) != 1
                    || memory.waymarks.visits(id, 2) != 1
                    || memory.waymarks.imprint(id, target) != 1
                    || memory.waymarks.imprint(id, other) != -1
                {
                    return Err("Restored Aftertones identities or matched exposures differ".into());
                }
                animal.begin_study_route();
                let mut first_choice = None;
                let mut visit = None;
                let mut lex = LexiconEngine::new();
                let mut web = KnowledgeWeb::new(&mut lex);
                let mut forest = Forest::study_pair(world, stones);
                for frame in 1..=FRAMES {
                    let remembered = animal
                        .autonomy_due(STEP)
                        .then(|| {
                            memory
                                .waymarks
                                .nearby(id, animal.head_pos(), |site| forest.landmark(site))
                        })
                        .flatten();
                    animal.update(
                        STEP,
                        Vec2::splat(9000.),
                        Vec2::ZERO,
                        false,
                        &mut web,
                        &mut lex,
                        &silent,
                        spawn,
                        400.,
                        MotionField::open(noema_core::Vec2::ZERO),
                        false,
                        None,
                        &[],
                        remembered.map(|(_, p)| p),
                    );
                    if let Some((site, p)) = remembered {
                        if animal.committed_study_return(p) {
                            first_choice.get_or_insert(site);
                        }
                    }
                    memory.advance(STEP);
                    forest.visit(
                        &[(id, animal.head_pos())],
                        STEP,
                        &mut memory,
                        |_, stone, n| {
                            if n == 2 {
                                visit.get_or_insert((stone.id, frame));
                            }
                        },
                    );
                    if visit.is_some() {
                        break;
                    }
                }
                arms.push(serde_json::json!({
                    "preferred":target, "choice":first_choice, "arrival":visit.map(|x|x.0),
                    "arrival_step":visit.map(|x|x.1), "restored_identity":true, "visit_counts_before":[1,1]
                }));
            }
            cases.push(serde_json::json!({"form":form.label(),"seed":seed,"arms":arms}));
        }
    }
    Ok(
        serde_json::json!({"schema":"noema.aftertone-routes.v1","step_ms":20,"steps_per_arm":FRAMES,"cases":cases}),
    )
}

pub(crate) async fn capture_panel(path: &str) -> Result<(), String> {
    if Path::new(path).exists() {
        return Err("Use a new picture path".into());
    }
    let size = vec2(screen_width(), screen_height());
    let positions = [
        vec2(size.x * 0.28, size.y * 0.53),
        vec2(size.x * 0.72, size.y * 0.53),
    ];
    let mut memory = Memory::default();
    let mut forest = Forest::study_pair(World::new(memory.seed), positions);
    let present = [
        (IndividualId::fresh(), positions[0]),
        (IndividualId::fresh(), positions[1]),
    ];
    let mut events = 0;
    for _ in 0..34 {
        forest.visit_with_field(
            &present,
            0.02,
            &mut memory,
            |_, p| if p == positions[0] { 0.9 } else { -0.9 },
            |_, _, _, _| events += 1,
        );
    }
    if events != 2
        || memory.waymarks.imprint(present[0].0, 1) != 1
        || memory.waymarks.imprint(present[1].0, 2) != -1
    {
        return Err("Native panel has no matching encounter events".into());
    }
    let draw = || {
        clear_background(Color::from_rgba(11, 8, 22, 255));
        let left = size.x * 0.08;
        draw_text(
            "AETERNA / AFTERTONES",
            left,
            size.y * 0.13,
            38.,
            Color::from_rgba(218, 193, 255, 255),
        );
        draw_text(
            "The same landmark can leave a different trace.",
            left,
            size.y * 0.20,
            24.,
            LIGHTGRAY,
        );
        let view = View {
            min: Vec2::ZERO,
            max: size,
            scale: 1.,
        };
        forest.draw(view, 0., &memory);
        for (i, (title, label, color)) in [
            (
                "EASE",
                "Eight-sided echo / one recorded visit",
                Color::from_rgba(206, 177, 251, 255),
            ),
            (
                "STRAIN",
                "Triangular echo / one recorded visit",
                Color::from_rgba(255, 188, 129, 255),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let p = positions[i];
            draw_text(
                title,
                p.x - measure_text(title, None, 29, 1.).width * 0.5,
                size.y * 0.76,
                29.,
                color,
            );
            draw_text(
                label,
                p.x - measure_text(label, None, 18, 1.).width * 0.5,
                size.y * 0.81,
                18.,
                LIGHTGRAY,
            );
        }
        draw_text(
            "NATIVE RENDER / CONTROLLED SYNTHETIC ENCOUNTERS",
            left,
            size.y * 0.92,
            17.,
            GRAY,
        );
    };
    draw();
    next_frame().await;
    draw();
    let image = get_screen_data();
    let (w, h) = (usize::from(image.width), usize::from(image.height));
    // Count only the central band, not the textual legend or headings.
    // The central band remains invariant if readback is vertically flipped.
    let mut colored = [0; 2];
    for (i, [r, g, b, _]) in image.get_image_data().iter().copied().enumerate() {
        let (x, y) = (i % w, i / w);
        if !(h * 35 / 100..h * 65 / 100).contains(&y) {
            continue;
        }
        if x < w / 2 && b > 100 && b.saturating_sub(r) > 15 && r.saturating_sub(g) > 7 {
            colored[0] += 1;
        }
        if x >= w / 2 && r > 120 && r.saturating_sub(g) > 30 && g.saturating_sub(b) > 22 {
            colored[1] += 1;
        }
    }
    if colored.into_iter().any(|n| n < 24) {
        return Err(format!("Rendered encounter marks are missing: {colored:?}"));
    }
    image.export_png(path);
    Ok(())
}
