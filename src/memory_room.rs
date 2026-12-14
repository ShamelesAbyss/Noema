//! The optional local archive is never opened by the renderer, CLI capture,
//! ordinary companion loading, browser extension, or network code.
use crate::memory_archive::{ArchiveListing, MemoryArchive, MemoryId, MemoryKind};
use crate::persistence::read_from_clipboard;
use macroquad::prelude::*;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy)]
enum Mode {
    Browse,
    Text,
    Import,
    Export(MemoryId),
    Remove(MemoryId),
    Read,
}

enum Request {
    Browse,
    Text(String, String),
    Import(String, PathBuf),
    Export(MemoryId, PathBuf),
    Remove(MemoryId),
    Read(MemoryId),
}

struct ResultView {
    listing: ArchiveListing,
    message: &'static str,
    text: Option<String>,
}

pub struct Room {
    listing: ArchiveListing,
    selected: usize,
    mode: Mode,
    label: String,
    input: String,
    label_focus: bool,
    status: String,
    work: Option<Receiver<Result<ResultView, String>>>,
}

impl Room {
    pub fn open() -> Self {
        let mut room = Self {
            listing: ArchiveListing::default(),
            selected: 0,
            mode: Mode::Browse,
            label: String::new(),
            input: String::new(),
            label_focus: true,
            status: String::new(),
            work: None,
        };
        room.start(Request::Browse);
        room
    }

    fn start(&mut self, request: Request) {
        let (tx, rx) = mpsc::sync_channel(1);
        self.work = Some(rx);
        self.status = "Working locally…".into();
        std::thread::spawn(move || {
            let _ = tx.send(run(request));
        });
    }

    fn poll(&mut self) {
        let Some(work) = &self.work else { return };
        match work.try_recv() {
            Ok(result) => {
                self.work = None;
                self.mode = Mode::Browse;
                match result {
                    Ok(result) => {
                        self.listing = result.listing;
                        self.selected = self
                            .selected
                            .min(self.listing.entries.len().saturating_sub(1));
                        self.status = result.message.into();
                        if let Some(text) = result.text {
                            self.input = text;
                            self.mode = Mode::Read;
                        }
                    }
                    Err(error) => self.status = error,
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.work = None;
                self.status = "Local archive worker stopped.".into();
            }
        }
    }

    fn select_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.input.clear();
        self.label.clear();
        self.label_focus = true;
        while get_char_pressed().is_some() {}
    }

    /// Returns true when back should close the entire room.
    pub fn frame(&mut self, viewport: Vec2) -> bool {
        self.poll();
        if self.work.is_none() {
            if is_key_pressed(KeyCode::Escape) {
                if matches!(self.mode, Mode::Browse) {
                    return true;
                }
                self.select_mode(Mode::Browse);
                return false;
            }
            match self.mode {
                Mode::Browse => self.browse(),
                Mode::Remove(id) => {
                    if is_key_pressed(KeyCode::Delete) {
                        self.start(Request::Remove(id));
                    }
                }
                Mode::Read => {}
                Mode::Text | Mode::Import | Mode::Export(_) => self.edit(),
            }
        }
        self.draw(viewport);
        false
    }

    fn browse(&mut self) {
        if is_key_pressed(KeyCode::Down) {
            self.selected = (self.selected + 1).min(self.listing.entries.len().saturating_sub(1));
        }
        if is_key_pressed(KeyCode::Up) {
            self.selected = self.selected.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::T) {
            self.select_mode(Mode::Text);
        } else if is_key_pressed(KeyCode::F) {
            self.select_mode(Mode::Import);
        } else if let Some(entry) = self.listing.entries.get(self.selected) {
            let (id, kind) = (entry.id, entry.kind);
            if is_key_pressed(KeyCode::E) {
                self.select_mode(Mode::Export(id));
            } else if is_key_pressed(KeyCode::Delete) {
                self.select_mode(Mode::Remove(id));
            } else if is_key_pressed(KeyCode::Enter) {
                if kind == MemoryKind::Text {
                    self.start(Request::Read(id));
                } else {
                    self.status =
                        "Use E to export the verified original. Media never opens automatically."
                            .into();
                }
            }
        }
    }

    fn edit(&mut self) {
        let has_label = matches!(self.mode, Mode::Text | Mode::Import);
        if has_label && is_key_pressed(KeyCode::Tab) {
            self.label_focus = !self.label_focus;
        }
        let field = if has_label && self.label_focus {
            &mut self.label
        } else {
            &mut self.input
        };
        let limit = if has_label && self.label_focus {
            150
        } else if matches!(self.mode, Mode::Text) {
            16_384
        } else {
            4096
        };
        let multiline = matches!(self.mode, Mode::Text) && !self.label_focus;
        if is_key_pressed(KeyCode::Backspace) {
            field.pop();
        }
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper)
            || is_key_down(KeyCode::RightSuper);
        if ctrl && is_key_pressed(KeyCode::V) {
            if let Ok(paste) = read_from_clipboard() {
                for ch in paste.chars() {
                    put(field, ch, limit, multiline);
                }
            }
        }
        while let Some(ch) = get_char_pressed() {
            if !ctrl {
                put(field, ch, limit, multiline);
            }
        }
        if multiline && is_key_pressed(KeyCode::Enter) && !ctrl {
            put(field, '\n', limit, true);
        }
        if is_key_pressed(KeyCode::Enter) && (ctrl || !matches!(self.mode, Mode::Text)) {
            if has_label && self.label_focus && !ctrl {
                self.label_focus = false;
                return;
            }
            let input = std::mem::take(&mut self.input);
            let label = std::mem::take(&mut self.label);
            let request = match self.mode {
                Mode::Text => Request::Text(label, input),
                Mode::Import => Request::Import(label, PathBuf::from(input.trim())),
                Mode::Export(id) => Request::Export(id, PathBuf::from(input.trim())),
                _ => return,
            };
            self.start(request);
        }
    }

    fn draw(&self, viewport: Vec2) {
        let scale = (viewport.x / 900.).min(viewport.y / 580.).max(0.32);
        let w = 820. * scale;
        let h = 536. * scale;
        let x = (viewport.x - w) * 0.5;
        let y = (viewport.y - h) * 0.5;
        let silver = Color::from_rgba(238, 229, 251, 255);
        let lilac = Color::from_rgba(201, 179, 230, 255);
        draw_rectangle(
            0.,
            0.,
            viewport.x,
            viewport.y,
            Color::new(0.025, 0.016, 0.04, 0.85),
        );
        draw_rectangle(x, y, w, h, Color::from_rgba(25, 17, 39, 255));
        draw_rectangle_lines(x, y, w, h, 1., lilac);
        let draw = |line: &str, a: f32, b: f32, size: f32, c: Color| {
            draw_text(line, x + a * scale, y + b * scale, size * scale, c);
        };
        draw("AETERNA  /  PRIVATE MEMORIES", 30., 38., 22., silver);
        draw(
            "This device only. Originals stay yours. Not an encrypted vault.",
            30.,
            67.,
            16.,
            lilac,
        );
        let hint = match self.mode {
            Mode::Browse => {
                let first = self.selected.saturating_sub(7);
                for (n, entry) in self.listing.entries.iter().enumerate().skip(first).take(9) {
                    let kb = entry.byte_len.div_ceil(1024);
                    let tag = if n == self.selected { ">" } else { " " };
                    let label = truncate(&entry.label, 57);
                    draw(
                        &format!("{tag}  {label}  /  {}  /  {kb} KiB", entry.kind.extension()),
                        35.,
                        118. + (n - first) as f32 * 31.,
                        18.,
                        if n == self.selected { silver } else { lilac },
                    );
                }
                if self.listing.entries.is_empty() && self.work.is_none() {
                    draw("No memories have been added.", 35., 125., 19., lilac);
                }
                if self.listing.skipped > 0 {
                    draw(
                        "Some unreadable records were left untouched.",
                        35.,
                        419.,
                        15.,
                        lilac,
                    );
                }
                "T  Write    F  Import    E  Export    Enter  Read note    Delete  Remove    Esc  Back"
            }
            Mode::Text | Mode::Import | Mode::Export(_) => {
                if !matches!(self.mode, Mode::Export(_)) {
                    draw(
                        if self.label_focus {
                            "> Label"
                        } else {
                            "  Label"
                        },
                        34.,
                        114.,
                        17.,
                        lilac,
                    );
                    draw(&truncate(&self.label, 65), 35., 144., 19., silver);
                }
                match self.mode {
                    Mode::Text => {
                        draw(
                            if self.label_focus {
                                "  Your writing"
                            } else {
                                "> Your writing"
                            },
                            34.,
                            192.,
                            17.,
                            lilac,
                        );
                        for (i, line) in wrapped(&self.input, 75, 8).iter().enumerate() {
                            draw(line, 35., 225. + i as f32 * 22., 18., silver);
                        }
                    }
                    _ => {
                        draw("Absolute local file path", 35., 196., 18., lilac);
                        draw(&tail(&self.input, 72), 35., 232., 18., silver);
                        if matches!(self.mode, Mode::Import) {
                            draw(
                                "PNG, JPEG, UTF-8 text, WAV, FLAC, OGG, MP3 or M4A.",
                                35.,
                                270.,
                                16.,
                                lilac,
                            );
                        } else {
                            draw(
                                "Enter a new export filename. Existing files are never replaced.",
                                35.,
                                270.,
                                16.,
                                lilac,
                            );
                        }
                    }
                }
                "Tab  Switch field    Ctrl+V  Paste    Ctrl+Enter  Save    Esc  Cancel"
            }
            Mode::Read => {
                for (i, line) in wrapped(&self.input, 75, 14).iter().enumerate() {
                    draw(line, 35., 112. + i as f32 * 23., 18., silver);
                }
                "Reading preview. Export the verified full note from the list.    Esc  Back"
            }
            Mode::Remove(_) => {
                draw("Remove this local archive copy?", 35., 133., 23., silver);
                draw(
                    "This does not remove the file you originally imported.",
                    35.,
                    169.,
                    18.,
                    lilac,
                );
                "Press Delete again to confirm.    Esc  Cancel"
            }
        };
        draw(&truncate(&self.status, 84), 30., 466., 16., lilac);
        draw(hint, 30., 505., 14., silver);
    }
}

fn run(request: Request) -> Result<ResultView, String> {
    let archive = MemoryArchive::default_private()?;
    let mut text = None;
    let message = match request {
        Request::Browse => "Only originals you choose are added.",
        Request::Text(label, note) => {
            archive.add_text(&label, &note)?;
            "Note saved on this device."
        }
        Request::Import(label, path) => {
            archive.import_file(&path, &label)?;
            "Original imported without changing the source."
        }
        Request::Export(id, path) => {
            archive.export(id, &path)?;
            "Verified original exported to the selected local path."
        }
        Request::Remove(id) => {
            archive.remove(id)?;
            "Local archive copy removed."
        }
        Request::Read(id) => {
            let (entry, bytes) = archive.read(id)?;
            if entry.kind != MemoryKind::Text {
                return Err("Export this media to view it locally.".into());
            }
            text = Some(String::from_utf8(bytes).map_err(|_| "Note is not UTF-8.")?);
            "Note opened without sending it anywhere."
        }
    };
    Ok(ResultView {
        listing: archive.list()?,
        message,
        text,
    })
}

fn put(field: &mut String, ch: char, limit: usize, multiline: bool) {
    if field.len() + ch.len_utf8() <= limit && (!ch.is_control() || (multiline && ch == '\n')) {
        field.push(ch);
    }
}

fn truncate(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

fn tail(text: &str, limit: usize) -> String {
    let index = text
        .char_indices()
        .rev()
        .nth(limit.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    if index > 0 {
        format!("…{}", &text[index..])
    } else {
        text.to_owned()
    }
}

fn wrapped(text: &str, width: usize, limit: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut count = 0;
    for ch in text.chars() {
        if ch == '\n' || count == width {
            if lines.len() == limit {
                lines.last_mut().unwrap().push('…');
                break;
            }
            lines.push(String::new());
            count = 0;
        }
        if ch != '\n' && !ch.is_control() {
            lines.last_mut().unwrap().push(ch);
            count += 1;
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_preview_truncates_without_splitting_and_bounds_display() {
        let text = "💜é\nrose";
        assert_eq!(truncate(text, 2), "💜é…");
        assert_eq!(tail(text, 4), "…rose");
        assert_eq!(wrapped(text, 3, 2), ["💜é", "ros…"]);
        let mut field = String::new();
        put(&mut field, '💜', 3, false);
        put(&mut field, '\t', 3, false);
        assert!(field.is_empty());
    }
}
