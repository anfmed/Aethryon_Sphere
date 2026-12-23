//! File manager state and layout. OS actions are returned to the caller.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Kind, List, Rect, TextBuffer, Ui};

use crate::ops::{self, Entry};

const UP: u64 = 1;
const OPEN: u64 = 2;
const NEW: u64 = 3;
const RENAME: u64 = 4;
const COPY: u64 = 5;
const PASTE: u64 = 6;
const DELETE: u64 = 7;
const SEARCH: u64 = 8;
const SIZES: u64 = 9;
const DUPES: u64 = 10;
const FIELD: u64 = 11;
const CONFIRM: u64 = 20;
const CANCEL: u64 = 21;
const ROW: u64 = 1000;
const LIMIT: usize = 200_000;

/// Work the platform layer has to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Open(PathBuf),
    Recycle(PathBuf),
}

pub struct Files {
    pub dir: PathBuf,
    entries: Vec<Entry>,
    list: List,
    field: TextBuffer,
    clipboard: Option<PathBuf>,
    confirm: Option<PathBuf>,
    job: Option<Receiver<Vec<Entry>>>,
    /// True while the list shows results rather than the folder.
    results: bool,
    pub status: String,
}

impl Files {
    pub fn new(dir: PathBuf) -> Self {
        let mut f = Self {
            dir,
            entries: Vec::new(),
            list: List::default(),
            field: TextBuffer::default(),
            clipboard: None,
            confirm: None,
            job: None,
            results: false,
            status: String::new(),
        };
        f.refresh();
        f
    }

    pub fn refresh(&mut self) {
        self.job = None;
        self.results = false;
        self.list.reset();
        match ops::list(&self.dir) {
            Ok(entries) => {
                self.status = format!("{} items", entries.len());
                self.entries = entries;
            }
            Err(e) => {
                self.entries.clear();
                self.status = format!("Cannot read folder: {e}");
            }
        }
    }

    fn go(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.refresh();
    }

    pub fn up(&mut self) {
        if self.results {
            self.refresh();
        } else if let Some(parent) = self.dir.parent() {
            self.go(parent.to_path_buf());
        }
    }

    fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.list.selected?)
    }

    fn open_selected(&mut self) -> Effect {
        match self.selected().cloned() {
            Some(e) if e.dir => {
                self.go(e.path);
                Effect::None
            }
            Some(e) => Effect::Open(e.path),
            None => Effect::None,
        }
    }

    pub fn ask_delete(&mut self) {
        self.confirm = self.selected().map(|e| e.path.clone());
    }

    pub fn scroll(&mut self, steps: i32) {
        self.list.scroll(steps, self.entries.len());
    }

    /// Long scans run on their own thread so the window stays responsive.
    fn start(&mut self, what: &str, work: impl FnOnce(&Path) -> Vec<Entry> + Send + 'static) {
        let (send, receive) = channel();
        let dir = self.dir.clone();
        std::thread::spawn(move || send.send(work(&dir)));
        self.job = Some(receive);
        self.status = format!("{what}...");
    }

    /// Collects a finished scan. Returns true when the view changed.
    pub fn poll(&mut self) -> bool {
        let Some(found) = self.job.as_ref().and_then(|j| j.try_recv().ok()) else {
            return false;
        };
        self.job = None;
        self.results = true;
        self.list.reset();
        self.status = format!("{} results", found.len());
        self.entries = found;
        true
    }

    fn report(&mut self, result: std::io::Result<()>) {
        match result {
            Ok(()) => self.refresh(),
            Err(e) => self.status = format!("Failed: {e}"),
        }
    }

    pub fn handle(&mut self, action: Action) -> Effect {
        match action {
            Action::Edited(FIELD, text) => self.field = text,
            Action::Dismiss => self.confirm = None,
            Action::Activated(id) => match id {
                UP => self.up(),
                OPEN => return self.open_selected(),
                NEW => {
                    let r = ops::new_folder(&self.dir, self.field.text()).map(drop);
                    self.report(r);
                }
                RENAME => {
                    if let Some(path) = self.selected().map(|e| e.path.clone()) {
                        let r = ops::rename(&path, self.field.text());
                        self.report(r);
                    }
                }
                COPY => {
                    self.clipboard = self.selected().map(|e| e.path.clone());
                    if let Some(p) = &self.clipboard {
                        self.status = format!("Copied: {}", p.display());
                    }
                }
                PASTE => {
                    if let Some(from) = self.clipboard.clone() {
                        let r = ops::copy_into(&from, &self.dir).map(drop);
                        self.report(r);
                    }
                }
                DELETE => self.ask_delete(),
                SEARCH if !self.field.text().is_empty() => {
                    let query = self.field.text().to_string();
                    self.start("Searching", move |d| ops::search(d, &query, LIMIT));
                }
                SIZES => self.start("Measuring", |d| ops::sizes(d, LIMIT)),
                DUPES => self.start("Comparing", |d| ops::duplicates(d, LIMIT)),
                CONFIRM => {
                    if let Some(path) = self.confirm.take() {
                        return Effect::Recycle(path);
                    }
                }
                CANCEL => self.confirm = None,
                _ => {
                    if let Some(i) = List::index(ROW, id, self.entries.len()) {
                        // A second activation of the selected row opens it.
                        if self.list.selected == Some(i) {
                            return self.open_selected();
                        }
                        self.list.selected = Some(i);
                        self.field = TextBuffer::new(&self.entries[i].name);
                    }
                }
            },
            _ => {}
        }
        Effect::None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let button = Kind::Button {
            primary: false,
            danger: false,
        };
        let bar = [
            (UP, "Up"),
            (OPEN, "Open"),
            (NEW, "New folder"),
            (RENAME, "Rename"),
            (COPY, "Copy"),
            (PASTE, "Paste"),
            (DELETE, "Delete"),
            (SEARCH, "Search"),
            (SIZES, "Sizes"),
            (DUPES, "Duplicates"),
        ];
        let w = ((width - SPACE) / 5.0 - SPACE).max(40.0);
        for (i, (id, label)) in bar.into_iter().enumerate() {
            let r = Rect::new(
                SPACE + (i % 5) as f32 * (w + SPACE),
                SPACE + (i / 5) as f32 * (CONTROL + SPACE),
                w,
                CONTROL,
            );
            ui.add(id, button.clone(), label, r);
        }
        let full = width - 2.0 * SPACE;
        ui.add(
            100,
            Kind::Label,
            &self.dir.display().to_string(),
            Rect::new(SPACE, 88.0, full, 24.0),
        );
        ui.add(
            FIELD,
            Kind::Field(self.field.clone()),
            "Name or search text",
            Rect::new(SPACE, 112.0, full, CONTROL),
        );
        let area = Rect::new(SPACE, 152.0, full, height - 188.0);
        self.list.build(ui, ROW, area, self.entries.len(), |i| {
            let e = &self.entries[i];
            let name = if self.results {
                e.path.display().to_string()
            } else {
                e.name.clone()
            };
            if e.dir && e.size == 0 {
                format!("[folder]  {name}")
            } else {
                format!("{name}    {}", ops::human(e.size))
            }
        });
        ui.add(
            101,
            Kind::Label,
            &self.status,
            Rect::new(SPACE, height - 32.0, full, 24.0),
        );
        if let Some(path) = &self.confirm {
            let r = Rect::new((width - 360.0) / 2.0, (height - 140.0) / 2.0, 360.0, 140.0);
            ui.add(102, Kind::Dialog, "Move to Recycle Bin?", r).layer = 1;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            ui.add(
                103,
                Kind::Label,
                &name,
                Rect::new(r.x + 16.0, r.y + 44.0, 328.0, 24.0),
            )
            .layer = 1;
            ui.add(
                CANCEL,
                button,
                "Cancel",
                Rect::new(r.x + 96.0, r.y + 92.0, 112.0, CONTROL),
            )
            .layer = 1;
            let danger = Kind::Button {
                primary: false,
                danger: true,
            };
            ui.add(
                CONFIRM,
                danger,
                "Recycle",
                Rect::new(r.x + 232.0, r.y + 92.0, 112.0, CONTROL),
            )
            .layer = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_needs_confirmation() {
        let d = std::env::temp_dir().join(format!("aethryon-fapp-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a"), "x").unwrap();
        let mut f = Files::new(d.clone());
        f.handle(Action::Activated(ROW));
        assert_eq!(f.handle(Action::Activated(DELETE)), Effect::None);
        let mut ui = Ui::default();
        f.build(&mut ui, 760.0, 480.0);
        assert!(ui.get(CONFIRM).is_some());
        assert_eq!(
            f.handle(Action::Activated(CONFIRM)),
            Effect::Recycle(d.join("a"))
        );
        assert_eq!(f.handle(Action::Activated(CONFIRM)), Effect::None);
    }
}
