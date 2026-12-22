//! Touch entry to the existing NOEMA runtime, not a second simulation.
use macroquad::prelude::*;
use macroquad::window::screen_dpi_scale;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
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

fn button(bounds: Rect, label: &str, selected: bool) {
    let background = if selected {
        Color::from_rgba(69, 47, 110, 255)
    } else {
        Color::from_rgba(30, 24, 52, 255)
    };
    let border = Color::from_rgba(144, 123, 204, 255);
    draw_rectangle(bounds.x, bounds.y, bounds.w, bounds.h, background);
    draw_rectangle_lines(bounds.x, bounds.y, bounds.w, bounds.h, 1.5, border);
    let font = (bounds.h * 0.43).clamp(13., 32.) as u16;
    let size = measure_text(label, None, font, 1.);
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
    loop {
        clear_background(Color::from_rgba(12, 10, 26, 255));
        let (w, h) = (screen_width(), screen_height());
        let panel = (w - 28.).clamp(100., 680.);
        let x = (w - panel) * 0.5;
        let scale = (w.min(h) / 400.).clamp(0.8, 1.8);
        let top = (h - 476. * scale).max(0.) * 0.34 + 22. * scale;
        draw_text("N O E M A", x, top + 32. * scale, 39. * scale, WHITE);
        draw_text(
            "Synthetic natural history",
            x,
            top + 61. * scale,
            18. * scale,
            Color::from_rgba(174, 210, 213, 255),
        );
        let step = ((h - top - 115. * scale) / 8.).clamp(28., 48. * scale);
        let start = top + 82. * scale;
        let mut choices = Vec::with_capacity(12);
        if editing {
            for i in 0..12 {
                let horizontal = (panel - 8. * scale) / 3.;
                let r = Rect::new(
                    x + (i % 3) as f32 * (horizontal + 4. * scale),
                    start + (i / 3) as f32 * step,
                    horizontal,
                    step - 4. * scale,
                );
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
                x,
                start + 4.5 * step,
                19. * scale,
                WHITE,
            );
        } else {
            use Choice::*;
            for (i, (action, label)) in [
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
                let r = Rect::new(x, start + i as f32 * step, panel, step - 4. * scale);
                let label = if action == Seed {
                    format!("World seed: {digits}")
                } else {
                    label.into()
                };
                button(r, &label, held.is_some_and(|(_, held)| held == action));
                choices.push((action, r));
            }
            draw_text(&status, x, start + 7.5 * step, 15. * scale, WHITE);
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
        if announce_hub {
            let dpi = screen_dpi_scale().max(1.);
            crate::android_host::smoke_mark(&format!(
                "hub-rendered {:.0} {:.0}",
                w * 0.5 * dpi,
                (start + (step - 4. * scale) * 0.5) * dpi,
            ));
            announce_hub = false;
        }
        let Some(action) = action else { continue };
        match action {
            Choice::Aetherium => {
                crate::run_desktop().await;
                announce_hub = true;
            }
            Choice::Nursery => {
                match crate::grove_nursery::isolated_root(&files.join("grove-nursery")) {
                    Ok(root) => crate::run_application(Some(root)).await,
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
