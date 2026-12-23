//! Touch entry to the existing NOEMA runtime, not a second simulation.
use macroquad::prelude::*;
use macroquad::window::screen_dpi_scale;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Jar,
    ResumeJar,
    HatchSeed,
    Library,
    Aetherium,
    Nursery,
    Seed,
    Explore,
    Threefold,
    New,
    Open,
    Digit(char),
    Erase,
    Done,
}

/// Geometry shared by painting, hit testing, and the hosted launch probe.
struct HubLayout {
    x: f32,
    top: f32,
    start: f32,
    panel: f32,
    scale: f32,
    gap: f32,
    height: f32,
    footer: f32,
    columns: usize,
}

impl HubLayout {
    fn new(w: f32, h: f32, editing: bool) -> Self {
        let w = w.max(1.);
        let h = h.max(1.);
        let scale = (w.min(h) / 400.).clamp(0.75, 1.8);
        let panel = (w - 24. * scale).clamp(1., 680.);
        let x = (w - panel) * 0.5;
        let compact = h < 710. * scale;
        let columns = if editing || (w >= 460. && h < 480. * scale) {
            3
        } else if compact || panel >= 500. {
            2
        } else {
            1
        };
        let count: usize = if editing { 12 } else { 11 };
        let rows = count.div_ceil(columns) as f32;
        let gap = (if compact { 5. } else { 7. }) * scale;
        let header = (if compact { 62. } else { 86. }) * scale;
        let footer_space = 29. * scale;
        let outer = 12. * scale;
        let available = (h - 2. * outer - header - footer_space - (rows - 1.) * gap).max(rows);
        let height = (available / rows).min(54. * scale);
        let content_height = header + rows * height + (rows - 1.) * gap + footer_space;
        let top = outer.max((h - content_height) * 0.38);
        let start = top + header;
        let footer = start + rows * height + (rows - 1.) * gap + 21. * scale;
        Self {
            x,
            top,
            start,
            panel,
            scale,
            gap,
            height,
            footer,
            columns,
        }
    }

    fn slot(&self, i: usize) -> Rect {
        let width =
            ((self.panel - (self.columns - 1) as f32 * self.gap) / self.columns as f32).max(1.);
        Rect::new(
            self.x + (i % self.columns) as f32 * (width + self.gap),
            self.start + (i / self.columns) as f32 * (self.height + self.gap),
            width,
            self.height,
        )
    }
}

fn button(bounds: Rect, label: &str, selected: bool) {
    let background = if selected {
        Color::from_rgba(69, 47, 110, 255)
    } else {
        Color::from_rgba(30, 24, 52, 255)
    };
    let border = Color::from_rgba(144, 123, 204, 255);
    draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, background);
    draw_rectangle_lines(bounds.x, bounds.y, bounds.w, bounds.h, 1.5, border);
    let mut font = (bounds.h * 0.43).clamp(13., 29.) as u16;
    let mut size = measure_text(label, None, font, 1.);
    while size.width + 8. > bounds.w && font > 9 {
        font -= 1;
        size = measure_text(label, None, font, 1.);
    }
    draw_text(
        label,
        bounds.x + (bounds.w - size.width).max(2.) * 0.5,
        bounds.y + bounds.h * 0.65,
        font as f32,
        WHITE,
    );
}

pub(crate) async fn run(files: PathBuf) {
    let journal_root = files.join("expeditions");
    let mut digits = String::from("41");
    let mut editing = false;
    let mut status = String::new();
    let mut held = None;
    let mut announce_hub = true;
    let mut library = crate::android_world_library::Library::default();
    let mut library_worlds: Option<Vec<crate::android_world_library::Entry>> = None;
    let mut last_viewport = None;
    loop {
        crate::android_gestures::discard_android_touch_events();
        if let Some(worlds) = library_worlds.as_ref() {
            use crate::android_world_library::Action;
            let action = library.frame(worlds);
            next_frame().await;
            match action {
                None => continue,
                Some(Action::Back) => (),
                Some(Action::New) | Some(Action::Open(_)) => {
                    let result = if let Some(Action::Open(seed)) = action {
                        crate::watch_archive::open(&files, seed)
                    } else {
                        crate::watch_archive::hatch(&files)
                    };
                    match result {
                        Ok(jar) => crate::run_application(None, Some(jar)).await,
                        Err(_) => status = "Could not open the local ecosystem.".into(),
                    }
                }
            }
            library_worlds = None;
            announce_hub = true;
            continue;
        }
        clear_background(Color::from_rgba(12, 10, 26, 255));
        let (w, h) = (screen_width(), screen_height());
        if last_viewport != Some((w, h)) {
            held = None;
            announce_hub = true;
            last_viewport = Some((w, h));
        }
        let layout = HubLayout::new(w, h, editing);
        let scale = layout.scale;
        draw_text(
            "N O E M A",
            layout.x,
            layout.top + 28. * scale,
            36. * scale,
            WHITE,
        );
        draw_text(
            "Synthetic natural history",
            layout.x,
            layout.top + 49. * scale,
            17. * scale,
            Color::from_rgba(174, 210, 213, 255),
        );
        let mut choices = Vec::with_capacity(12);
        if editing {
            for i in 0..12 {
                let r = layout.slot(i);
                let action = match i {
                    0..=8 => Choice::Digit(char::from(b'1' + i as u8)),
                    9 => Choice::Erase,
                    10 => Choice::Digit('0'),
                    _ => Choice::Done,
                };
                let label = match action {
                    Choice::Digit(c) => c.to_string(),
                    Choice::Erase => "Erase".into(),
                    _ => "Done".into(),
                };
                button(r, &label, held.is_some_and(|(_, held)| held == action));
                choices.push((action, r));
            }
            draw_text(
                &format!("World seed: {digits}"),
                layout.x,
                layout.footer,
                19. * scale,
                WHITE,
            );
        } else {
            use Choice::*;
            for (i, (action, label)) in [
                (Jar, "Hatch New Ecosystem"),
                (ResumeJar, "Resume Last Ecosystem"),
                (Library, "World Library"),
                (HatchSeed, "Hatch from chosen seed"),
                (Aetherium, "Enter Aetherium"),
                (Nursery, "Grove nursery"),
                (Seed, "World seed"),
                (Explore, "Explore Frontier"),
                (Threefold, "Threefold Frontier"),
                (New, "Create Wayledger"),
                (Open, "Open Wayledger"),
            ]
            .into_iter()
            .enumerate()
            {
                let r = layout.slot(i);
                let label = if action == Seed {
                    format!("World seed: {digits}")
                } else {
                    label.into()
                };
                button(r, &label, held.is_some_and(|(_, held)| held == action));
                choices.push((action, r));
            }
            draw_text(&status, layout.x, layout.footer, 15. * scale, WHITE);
        }
        let dpi = screen_dpi_scale().max(1.);
        let mut action = None;
        for touch in touches() {
            let point = touch.position / dpi;
            match touch.phase {
                TouchPhase::Started if held.is_none() => {
                    held = choices
                        .iter()
                        .find(|(_, r)| r.contains(point))
                        .map(|(which, _)| (touch.id, *which));
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    if let Some((id, selected)) = held {
                        if id == touch.id {
                            held = None;
                            if touch.phase == TouchPhase::Ended
                                && choices
                                    .iter()
                                    .any(|(c, r)| *c == selected && r.contains(point))
                            {
                                action = Some(selected);
                            }
                        }
                    }
                }
                _ => (),
            }
        }
        // Present this frame before handing its released touch to a new mode.
        next_frame().await;
        if announce_hub && !editing {
            let aetherium = layout.slot(0);
            crate::android_host::smoke_mark(&format!(
                "hub-rendered {:.0} {:.0}",
                (aetherium.x + aetherium.w * 0.5) * dpi,
                (aetherium.y + aetherium.h * 0.5) * dpi,
            ));
            announce_hub = false;
        }
        let Some(action) = action else { continue };
        match action {
            Choice::Jar | Choice::ResumeJar | Choice::HatchSeed => {
                let result = match action {
                    Choice::Jar => crate::watch_archive::hatch(&files),
                    Choice::HatchSeed => digits
                        .parse()
                        .map_err(std::io::Error::other)
                        .and_then(|seed| crate::watch_archive::hatch_at(&files, seed)),
                    _ => crate::watch_archive::resume(&files),
                };
                match result {
                    Ok(jar) => {
                        status.clear();
                        crate::run_application(None, Some(jar)).await;
                    }
                    Err(_) if action == Choice::Jar => {
                        status = "Could not hatch a new ecosystem.".into();
                    }
                    Err(_) => status = "No saved ecosystem yet. Hatch one first.".into(),
                }
                announce_hub = true;
            }
            Choice::Library => {
                library = crate::android_world_library::Library::default();
                library_worlds = Some(
                    crate::watch_archive::catalog(&files)
                        .into_iter()
                        .map(|(seed, name)| crate::android_world_library::Entry { seed, name })
                        .collect::<Vec<_>>(),
                );
            }
            Choice::Aetherium => {
                crate::run_desktop().await;
                announce_hub = true;
            }
            Choice::Nursery => {
                match crate::grove_nursery::isolated_root(&files.join("grove-nursery")) {
                    Ok(root) => crate::run_application(Some(root), None).await,
                    Err(_) => status = "Could not open separate nursery storage.".into(),
                }
            }
            Choice::Seed => editing = true,
            Choice::Digit(c) if digits.len() < 20 => digits.push(c),
            Choice::Digit(_) => (),
            Choice::Erase => {
                digits.pop();
            }
            Choice::Done => {
                if digits.parse::<u64>().is_ok() {
                    editing = false;
                    status.clear();
                }
            }
            Choice::Explore | Choice::Threefold | Choice::New | Choice::Open => {
                let Ok(seed) = digits.parse::<u64>() else {
                    status = "Choose a seed between 0 and 2^64 - 1.".into();
                    continue;
                };
                status.clear();
                match action {
                    Choice::Explore => crate::frontier_play::run(seed, None).await,
                    Choice::Threefold => crate::frontier_play::run_network(seed).await,
                    Choice::New | Choice::Open => {
                        if std::fs::create_dir_all(&journal_root).is_err() {
                            status = "Cannot prepare private expedition storage.".into();
                            continue;
                        }
                        use crate::frontier_play::journal::{launch, Phase, Session};
                        let phase = if action == Choice::New {
                            Phase::Create
                        } else {
                            Phase::Reopen
                        };
                        let journal_dir = journal_root.join(format!("seed-{seed}"));
                        match Session::start(seed, &journal_dir, phase, false) {
                            Ok((journal, network)) => launch(seed, None, network, journal).await,
                            Err(_) if action == Choice::New => {
                                status = "Could not create journal. Try Open Wayledger.".into();
                            }
                            Err(_) => status = "No readable journal for this seed.".into(),
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_and_key_remain_reachable() {
        for (width, height) in [
            (320., 640.),
            (320., 380.),
            (390., 844.),
            (580., 250.),
            (640., 320.),
            (700., 880.),
            (900., 704.),
        ] {
            for (editing, count) in [(false, 11), (true, 12)] {
                let layout = HubLayout::new(width, height, editing);
                let buttons: Vec<_> = (0..count).map(|i| layout.slot(i)).collect();
                assert!(
                    layout.footer < height,
                    "{width}x{height}: footer out of bounds"
                );
                for (i, rect) in buttons.iter().enumerate() {
                    assert!(rect.x >= 0. && rect.x + rect.w <= width + 0.001);
                    assert!(rect.y >= 0. && rect.y + rect.h < layout.footer);
                    assert!(rect.h >= 36., "{width}x{height}: tiny action");
                    let tap = vec2(rect.x + rect.w / 2., rect.y + rect.h / 2.);
                    assert_eq!(buttons.iter().position(|r| r.contains(tap)), Some(i));
                    assert!(buttons[..i].iter().all(|r| !r.overlaps(rect)));
                }
            }
        }
    }
}
