//! Editor window state. Dialogs are requested from the caller as effects.
use std::cell::Cell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, EditorLine, EditorView, Icon, Key, Kind, LINE, Rect, TextBuffer, Ui};

use crate::document::Document;

const NEW: u64 = 1;
const OPEN: u64 = 2;
const SAVE: u64 = 3;
const SAVE_AS: u64 = 4;
const UNDO: u64 = 5;
const REDO: u64 = 6;
const FIND: u64 = 10;
const REPLACE: u64 = 11;
const FIND_NEXT: u64 = 12;
const REPLACE_ONE: u64 = 13;
const REPLACE_ALL: u64 = 14;
const EDITOR: u64 = 20;
const KEEP: u64 = 30;
const DISCARD: u64 = 31;
const CANCEL: u64 = 32;
/// Approximate advance of the 14 px fixed-width font.
const COLUMN: f32 = 7.7;
const SIZE_LIMIT: u64 = 5 << 20;

pub type Save = fn(&Path, &[u8]) -> io::Result<()>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    New,
    Open,
    Close,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    PickOpen,
    PickSave,
    Quit,
}

pub struct Notepad {
    pub doc: Document,
    path: Option<PathBuf>,
    modified: Option<SystemTime>,
    /// Set after warning that the file changed on disk.
    overwrite_ok: bool,
    top: usize,
    left: usize,
    /// Visible rows and columns, learned while building.
    size: Cell<(usize, usize)>,
    find: TextBuffer,
    replace: TextBuffer,
    pending: Option<Then>,
    after_save: Option<Then>,
    quitting: bool,
    save: Save,
    pub status: String,
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Notepad {
    pub fn new(save: Save) -> Self {
        Self {
            doc: Document::new(),
            path: None,
            modified: None,
            overwrite_ok: false,
            top: 0,
            left: 0,
            size: Cell::new((20, 80)),
            find: TextBuffer::default(),
            replace: TextBuffer::default(),
            pending: None,
            after_save: None,
            quitting: false,
            save,
            status: String::new(),
        }
    }

    pub fn open(&mut self, path: PathBuf) {
        let loaded = fs::metadata(&path)
            .map_err(|e| e.to_string())
            .and_then(|m| {
                if m.len() > SIZE_LIMIT {
                    Err("larger than 5 MB".into())
                } else {
                    fs::read(&path).map_err(|e| e.to_string())
                }
            })
            .and_then(|b| Document::load(&b).map_err(|e| e.to_string()));
        match loaded {
            Ok(doc) => {
                self.status = if doc.mixed_endings {
                    "Mixed line endings will be saved as CRLF".into()
                } else {
                    String::new()
                };
                self.doc = doc;
                self.modified = modified(&path);
                self.path = Some(path);
                (self.top, self.left) = (0, 0);
                self.overwrite_ok = false;
            }
            Err(e) => self.status = format!("Cannot open: {e}"),
        }
    }

    pub fn save_to(&mut self, path: PathBuf) -> Effect {
        match (self.save)(&path, &self.doc.bytes()) {
            Ok(()) => {
                self.modified = modified(&path);
                self.status = format!("Saved {}", path.display());
                self.path = Some(path);
                self.overwrite_ok = false;
                self.doc.mark_saved();
                match self.after_save.take() {
                    Some(then) => self.proceed(then),
                    None => Effect::None,
                }
            }
            Err(e) => {
                self.after_save = None;
                self.status = format!("Not saved: {e}");
                Effect::None
            }
        }
    }

    /// The user closed the save picker without choosing.
    pub fn save_cancelled(&mut self) {
        self.after_save = None;
    }

    fn save_current(&mut self) -> Effect {
        let Some(path) = self.path.clone() else {
            return Effect::PickSave;
        };
        if !self.overwrite_ok && path.exists() && modified(&path) != self.modified {
            self.overwrite_ok = true;
            self.after_save = None;
            self.status = "Changed on disk by another program. Save again to overwrite.".into();
            return Effect::None;
        }
        self.save_to(path)
    }

    fn proceed(&mut self, then: Then) -> Effect {
        match then {
            Then::New => {
                self.doc = Document::new();
                self.path = None;
                self.modified = None;
                (self.top, self.left) = (0, 0);
                self.status.clear();
                Effect::None
            }
            Then::Open => Effect::PickOpen,
            Then::Close => {
                self.quitting = true;
                Effect::Quit
            }
        }
    }

    fn guard(&mut self, then: Then) -> Effect {
        if self.doc.dirty() {
            self.pending = Some(then);
            Effect::None
        } else {
            self.proceed(then)
        }
    }

    /// Whether the window may close now; otherwise the question is shown.
    pub fn can_close(&mut self) -> bool {
        if self.quitting || !self.doc.dirty() {
            return true;
        }
        self.pending = Some(Then::Close);
        false
    }

    /// Scrolls so that the caret is visible.
    fn follow(&mut self) {
        let (line, column) = self.doc.position();
        let (rows, columns) = self.size.get();
        self.top = self
            .top
            .clamp(line.saturating_sub(rows.saturating_sub(1)), line);
        self.left = self
            .left
            .clamp(column.saturating_sub(columns.saturating_sub(1)), column);
    }

    pub fn scroll(&mut self, steps: i32) {
        let last = self.doc.text().matches('\n').count();
        self.top = self.top.saturating_add_signed(steps as isize).min(last);
    }

    /// Byte offset of the first visible character of a line, and of its end.
    fn visible(&self, start: usize) -> (usize, usize) {
        let end = self.doc.line_end(start);
        let line = &self.doc.text()[start..end];
        let columns = self.size.get().1;
        let at = |n: usize| line.char_indices().nth(n).map_or(line.len(), |(i, _)| i);
        (start + at(self.left), start + at(self.left + columns))
    }

    fn line_offset(&self, index: usize) -> Option<usize> {
        if index == 0 {
            return Some(0);
        }
        self.doc
            .text()
            .match_indices('\n')
            .nth(index - 1)
            .map(|(i, _)| i + 1)
    }

    fn view(&self) -> EditorView {
        let (rows, _) = self.size.get();
        let (a, b) = self.doc.range();
        let caret = self.doc.caret;
        let mut lines = Vec::new();
        let mut start = self.line_offset(self.top);
        while let Some(s) = start.filter(|_| lines.len() < rows) {
            let (from, to) = self.visible(s);
            let clamp = |x: usize| x.clamp(from, to) - from;
            let end = self.doc.line_end(s);
            lines.push(EditorLine {
                text: self.doc.text()[from..to].into(),
                caret: (caret >= from && caret <= to && caret >= s && caret <= end)
                    .then(|| caret - from),
                marked: (clamp(a), clamp(b)),
            });
            start = (end < self.doc.text().len()).then_some(end + 1);
        }
        EditorView {
            lines,
            selected: self.doc.selected().into(),
        }
    }

    fn key(&mut self, key: Key, shift: bool) {
        match key {
            Key::Left => self.doc.left_right(false, shift),
            Key::Right => self.doc.left_right(true, shift),
            Key::Up => self.doc.up_down(false, shift),
            Key::Down => self.doc.up_down(true, shift),
            Key::Home => self.doc.place(self.doc.line_start(self.doc.caret), shift),
            Key::End => self.doc.place(self.doc.line_end(self.doc.caret), shift),
            Key::Backspace => self.doc.delete(false),
            Key::Delete => self.doc.delete(true),
            Key::Enter => self.doc.insert("\n"),
            Key::SelectAll => self.doc.select_all(),
            // Space arrives as typed text.
            Key::Space | Key::Tab | Key::Escape => return,
        }
        self.follow();
    }

    pub fn shortcut(&mut self, letter: u8) -> Effect {
        match letter {
            b'N' => return self.guard(Then::New),
            b'O' => return self.guard(Then::Open),
            b'S' => return self.save_current(),
            b'Z' => self.doc.undo(),
            b'Y' => self.doc.redo(),
            b'F' => self.find_next(),
            _ => return Effect::None,
        }
        self.follow();
        Effect::None
    }

    fn find_next(&mut self) {
        if self.find.text().is_empty() {
            self.find = TextBuffer::new(self.doc.selected().lines().next().unwrap_or(""));
        }
        if !self.doc.find(self.find.text()) {
            self.status = "Not found".into();
        }
        self.follow();
    }

    pub fn handle(&mut self, action: Action) -> Effect {
        match action {
            Action::Edited(FIND, t) => self.find = t,
            Action::Edited(REPLACE, t) => self.replace = t,
            Action::Typed(EDITOR, s) => {
                self.doc.insert(&s);
                self.follow();
            }
            Action::Key(EDITOR, key, shift) => self.key(key, shift),
            Action::Point(EDITOR, row, byte, extend) => {
                if let Some(start) = self.line_offset(self.top + row) {
                    let (from, to) = self.visible(start);
                    self.doc.place((from + byte).min(to), extend);
                }
            }
            Action::Dismiss => self.pending = None,
            Action::Activated(id) => match id {
                NEW => return self.guard(Then::New),
                OPEN => return self.guard(Then::Open),
                SAVE => return self.save_current(),
                SAVE_AS => return Effect::PickSave,
                UNDO => return self.shortcut(b'Z'),
                REDO => return self.shortcut(b'Y'),
                FIND | FIND_NEXT => self.find_next(),
                REPLACE | REPLACE_ONE => {
                    self.doc.replace(self.find.text(), self.replace.text());
                    self.follow();
                }
                REPLACE_ALL => {
                    let n = self.doc.replace_all(self.find.text(), self.replace.text());
                    self.status = format!("{n} replaced");
                    self.follow();
                }
                KEEP => {
                    self.after_save = self.pending.take();
                    return self.save_current();
                }
                DISCARD => {
                    if let Some(then) = self.pending.take() {
                        return self.proceed(then);
                    }
                }
                CANCEL => self.pending = None,
                _ => {}
            },
            _ => {}
        }
        Effect::None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        // Typing should work as soon as the window opens.
        ui.focus.get_or_insert(EDITOR);
        let button = Kind::Button {
            primary: false,
            danger: false,
        };
        let tools = [
            (NEW, Icon::Plus, "New"),
            (OPEN, Icon::Open, "Open"),
            (SAVE, Icon::Download, "Save"),
            (SAVE_AS, Icon::Copy, "Save as"),
            (UNDO, Icon::Back, "Undo"),
            (REDO, Icon::Extract, "Redo"),
        ];
        let mut x = SPACE;
        for (id, icon, label) in tools {
            let w = 42.0 + label.len() as f32 * 6.6;
            ui.add(
                id,
                Kind::Tool { icon, text: true },
                label,
                Rect::new(x, SPACE, w, CONTROL),
            );
            x += w + 2.0;
        }
        let field = ((width - 5.0 * SPACE - 260.0) / 2.0).max(60.0);
        ui.add(
            FIND,
            Kind::Field(self.find.clone()),
            "Find",
            Rect::new(SPACE, 48.0, field, CONTROL),
        );
        let second = 2.0 * SPACE + field;
        ui.add(
            REPLACE,
            Kind::Field(self.replace.clone()),
            "Replace with",
            Rect::new(second, 48.0, field, CONTROL),
        );
        let x = second + field + SPACE;
        ui.add(
            FIND_NEXT,
            button.clone(),
            "Find next",
            Rect::new(x, 48.0, 84.0, CONTROL),
        );
        ui.add(
            REPLACE_ONE,
            button.clone(),
            "Replace",
            Rect::new(x + 88.0, 48.0, 76.0, CONTROL),
        );
        ui.add(
            REPLACE_ALL,
            button.clone(),
            "All",
            Rect::new(x + 168.0, 48.0, 48.0, CONTROL),
        );

        let area = Rect::new(
            SPACE,
            88.0,
            width - 2.0 * SPACE,
            (height - 120.0).max(LINE + 8.0),
        );
        let rows = ((area.h - 8.0) / LINE) as usize;
        let columns = ((area.w - 2.0 * SPACE) / COLUMN) as usize;
        self.size.set((rows.max(1), columns.max(1)));
        ui.add(
            EDITOR,
            Kind::Editor(Box::new(self.view())),
            "Document",
            area,
        );

        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or("Untitled".into(), |n| n.to_string_lossy().into_owned());
        let (line, column) = self.doc.position();
        let text = format!(
            "{}{name}   Ln {}, Col {}   {}   {}   {}",
            if self.doc.dirty() { "* " } else { "" },
            line + 1,
            column + 1,
            self.doc.encoding.name(),
            if self.doc.crlf { "CRLF" } else { "LF" },
            self.status,
        );
        ui.add(
            100,
            Kind::Label,
            &text,
            Rect::new(SPACE, height - 28.0, width - 2.0 * SPACE, 24.0),
        );

        if self.pending.is_some() {
            let r = Rect::new((width - 380.0) / 2.0, (height - 120.0) / 2.0, 380.0, 120.0);
            ui.add(101, Kind::Dialog, "Save your changes?", r).layer = 1;
            let y = r.y + 72.0;
            let save = Kind::Button {
                primary: true,
                danger: false,
            };
            ui.add(
                CANCEL,
                button.clone(),
                "Cancel",
                Rect::new(r.x + 16.0, y, 108.0, CONTROL),
            )
            .layer = 1;
            let discard = Kind::Button {
                primary: false,
                danger: true,
            };
            ui.add(
                DISCARD,
                discard,
                "Discard",
                Rect::new(r.x + 136.0, y, 108.0, CONTROL),
            )
            .layer = 1;
            ui.add(
                KEEP,
                save,
                "Save",
                Rect::new(r.x + 256.0, y, 108.0, CONTROL),
            )
            .layer = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE_FN: Save = |p, d| fs::write(p, d);

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aethryon-np-{}-{name}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d.join("a.txt")
    }

    #[test]
    fn unsaved_changes_block_closing_until_answered() {
        let mut n = Notepad::new(SAVE_FN);
        n.handle(Action::Typed(EDITOR, "x".into()));
        assert!(!n.can_close());
        assert_eq!(n.handle(Action::Activated(KEEP)), Effect::PickSave);
        let path = temp("close");
        assert_eq!(n.save_to(path.clone()), Effect::Quit);
        assert!(n.can_close());
        assert_eq!(fs::read(path).unwrap(), b"x");
    }

    #[test]
    fn discard_opens_the_picker_and_a_bad_file_keeps_the_text() {
        let mut n = Notepad::new(SAVE_FN);
        n.handle(Action::Typed(EDITOR, "keep".into()));
        assert_eq!(n.shortcut(b'O'), Effect::None);
        assert_eq!(n.handle(Action::Activated(DISCARD)), Effect::PickOpen);
        let path = temp("bin");
        fs::write(&path, [0u8, 1]).unwrap();
        n.open(path);
        assert_eq!(n.doc.text(), "keep");
        assert!(n.status.starts_with("Cannot open"));
    }

    #[test]
    fn view_follows_the_caret_and_clicks_map_back() {
        let mut n = Notepad::new(SAVE_FN);
        let mut ui = Ui::default();
        n.build(&mut ui, 760.0, 320.0);
        for i in 0..100 {
            n.handle(Action::Typed(EDITOR, format!("line {i}\n")));
        }
        let mut ui = Ui::default();
        n.build(&mut ui, 760.0, 320.0);
        let Some(Kind::Editor(view)) = ui.get(EDITOR).map(|w| &w.kind) else {
            panic!()
        };
        assert!(view.lines.len() <= 10 && view.lines.iter().any(|l| l.caret == Some(0)));
        n.handle(Action::Point(EDITOR, 0, 4, false));
        assert_eq!(n.doc.position(), (n.top, 4));
    }
}

#[cfg(test)]
mod design_preview {
    use super::*;

    #[test]
    #[ignore = "needs PREVIEW_DIR"]
    fn dump() {
        let Ok(out) = std::env::var("PREVIEW_DIR") else {
            return;
        };
        let mut ui = Ui::default();

        let mut n = Notepad::new(|_, _| Ok(()));
        n.build(&mut Ui::default(), 760.0, 440.0);
        n.handle(Action::Typed(EDITOR, "# Aethryon\n\nA lightweight Windows desktop written in Rust.\n\n- Files with tabs, zip and preview\n- System monitor\n- Calculator and Notepad\n".into()));
        n.build(&mut ui, 760.0, 440.0);
        ui.frame("Aethryon Notepad", 760.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 760.0, 480.0);
        std::fs::write(
            format!("{out}/notepad.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
