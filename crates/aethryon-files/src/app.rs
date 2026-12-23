//! File manager state and layout: tabs, multi-selection and background jobs.
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Kind, List, Rect, TextBuffer, Ui};

use crate::archive;
use crate::details::{self, Preview};
use crate::jobs::{self, CopyFile, Progress};
use crate::ops::{self, Entry};

const UP: u64 = 1;
const OPEN: u64 = 2;
const NEW: u64 = 3;
const RENAME: u64 = 4;
const ALL: u64 = 5;
const DELETE: u64 = 6;
const COPY: u64 = 7;
const CUT: u64 = 8;
const PASTE: u64 = 9;
const SEARCH: u64 = 10;
const SIZES: u64 = 11;
const DUPES: u64 = 12;
const FIELD: u64 = 13;
const CONFIRM: u64 = 20;
const CANCEL: u64 = 21;
const STOP: u64 = 22;
const ZIP: u64 = 23;
const EXTRACT: u64 = 24;
const PREVIEW: u64 = 25;
const PROPERTIES: u64 = 26;
const CLOSE: u64 = 27;
const TAB_NEW: u64 = 30;
const TAB_CLOSE: u64 = 31;
const TAB: u64 = 40; // ..45
const ROW: u64 = 1000;
const LIMIT: usize = 200_000;
const MAX_TABS: usize = 6;

/// Platform operations, injected so the logic can be tested anywhere.
#[derive(Clone, Copy)]
pub struct Ops {
    pub copy: CopyFile,
    pub recycle: fn(&Path) -> io::Result<()>,
}

struct Tab {
    dir: PathBuf,
    entries: Vec<Entry>,
    list: List,
    marked: BTreeSet<usize>,
    anchor: usize,
    /// True while the list shows search results rather than the folder.
    results: bool,
}

impl Tab {
    fn open(dir: PathBuf) -> (Self, String) {
        let (entries, status) = match ops::list(&dir) {
            Ok(e) => {
                let n = e.len();
                (e, format!("{n} items"))
            }
            Err(e) => (Vec::new(), format!("Cannot read folder: {e}")),
        };
        let tab = Self {
            dir,
            entries,
            list: List::default(),
            marked: BTreeSet::new(),
            anchor: 0,
            results: false,
        };
        (tab, status)
    }

    fn marked_paths(&self) -> Vec<PathBuf> {
        self.marked
            .iter()
            .filter_map(|&i| self.entries.get(i))
            .map(|e| e.path.clone())
            .collect()
    }

    /// The single marked entry, if exactly one is marked.
    fn one(&self) -> Option<&Entry> {
        if self.marked.len() != 1 {
            return None;
        }
        self.entries.get(*self.marked.first()?)
    }
}

struct Running {
    progress: Arc<Progress>,
    outcome: Receiver<String>,
}

pub struct Files {
    ops: Ops,
    tabs: Vec<Tab>,
    current: usize,
    field: TextBuffer,
    clipboard: Vec<PathBuf>,
    cut: bool,
    confirm: Vec<PathBuf>,
    scan: Option<Receiver<Vec<Entry>>>,
    job: Option<Running>,
    modifiers: (bool, bool),
    preview: Option<Preview>,
    properties: Vec<String>,
    pub status: String,
}

impl Files {
    pub fn new(dir: PathBuf, ops: Ops) -> Self {
        let (tab, status) = Tab::open(dir);
        Self {
            ops,
            tabs: vec![tab],
            current: 0,
            field: TextBuffer::default(),
            clipboard: Vec::new(),
            cut: false,
            confirm: Vec::new(),
            scan: None,
            job: None,
            modifiers: (false, false),
            preview: None,
            properties: Vec::new(),
            status,
        }
    }

    fn tab(&self) -> &Tab {
        &self.tabs[self.current]
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn stop(&mut self) {
        if let Some(job) = &self.job {
            job.progress.cancel();
            self.status = "Cancelling...".into();
        }
    }

    pub fn modifiers(&mut self, control: bool, shift: bool) {
        self.modifiers = (control, shift);
    }

    fn go(&mut self, dir: PathBuf) {
        self.scan = None;
        let (tab, status) = Tab::open(dir);
        self.tabs[self.current] = tab;
        self.status = status;
    }

    fn update_preview(&mut self) {
        if self.preview.is_some() {
            self.preview = Some(match self.tab().one() {
                Some(e) => details::preview(&e.path),
                None => Preview::None("Select one file"),
            });
        }
    }

    fn zip(&mut self) {
        let sources = self.tab().marked_paths();
        let Some(first) = sources.first() else { return };
        let name = first
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let target = self.tab().dir.join(format!("{name}.zip"));
        self.run("Compressing", move |p| {
            match archive::create(&sources, &target, p) {
                Ok(n) => format!("{n} items added to {}", target.display()),
                Err(e) => format!("Stopped: {e}"),
            }
        });
    }

    fn extract(&mut self) {
        let Some(source) = self.tab().one().map(|e| e.path.clone()) else {
            return;
        };
        let is_zip = source
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        let Some(name) = source.file_stem().filter(|_| is_zip).map(|n| n.to_owned()) else {
            self.status = "Select one .zip file".into();
            return;
        };
        let target = self.tab().dir.join(name);
        self.run("Extracting", move |p| {
            match archive::extract(&source, &target, p) {
                Ok(n) => format!("{n} items extracted to {}", target.display()),
                Err(e) => format!("Stopped: {e}"),
            }
        });
    }

    pub fn refresh(&mut self) {
        self.go(self.tab().dir.clone());
    }

    pub fn up(&mut self) {
        if self.tab().results {
            self.refresh();
        } else if let Some(parent) = self.tab().dir.parent() {
            self.go(parent.to_path_buf());
        }
    }

    fn open_selected(&mut self) -> Option<PathBuf> {
        let entry = self.tab().one()?.clone();
        if entry.dir {
            self.go(entry.path);
            return None;
        }
        Some(entry.path)
    }

    pub fn ask_delete(&mut self) {
        if !self.busy() {
            self.confirm = self.tab().marked_paths();
        }
    }

    pub fn scroll(&mut self, steps: i32) {
        let tab = &mut self.tabs[self.current];
        tab.list.scroll(steps, tab.entries.len());
    }

    fn select(&mut self, i: usize) -> Option<PathBuf> {
        let (control, shift) = self.modifiers;
        let tab = &mut self.tabs[self.current];
        if shift {
            let (a, b) = (tab.anchor.min(i), tab.anchor.max(i));
            if !control {
                tab.marked.clear();
            }
            tab.marked.extend(a..=b);
        } else if control {
            if !tab.marked.remove(&i) {
                tab.marked.insert(i);
            }
            tab.anchor = i;
        } else if tab.marked.len() == 1 && tab.marked.contains(&i) {
            // A second activation of the only marked row opens it.
            return self.open_selected();
        } else {
            tab.marked = BTreeSet::from([i]);
            tab.anchor = i;
            self.field = TextBuffer::new(&tab.entries[i].name);
        }
        self.status = format!("{} selected", self.tabs[self.current].marked.len());
        self.update_preview();
        None
    }

    /// Runs file work off the UI thread.
    fn run(&mut self, what: &str, work: impl FnOnce(&Progress) -> String + Send + 'static) {
        let progress = Arc::new(Progress::default());
        let (send, outcome) = channel();
        let shared = Arc::clone(&progress);
        std::thread::spawn(move || send.send(work(&shared)));
        self.status = format!("{what}...");
        self.job = Some(Running { progress, outcome });
    }

    fn paste(&mut self) {
        if self.busy() || self.clipboard.is_empty() {
            return;
        }
        let (sources, into) = (self.clipboard.clone(), self.tab().dir.clone());
        let (moving, copy) = (self.cut, self.ops.copy);
        if moving {
            self.clipboard.clear();
        }
        self.run(
            if moving { "Moving" } else { "Copying" },
            move |p| match jobs::transfer(&sources, &into, moving, copy, p) {
                Ok(n) => format!("{n} items {}", if moving { "moved" } else { "copied" }),
                Err(e) => format!("Stopped: {e}"),
            },
        );
    }

    fn recycle(&mut self) {
        let paths = std::mem::take(&mut self.confirm);
        if paths.is_empty() || self.busy() {
            return;
        }
        let recycle = self.ops.recycle;
        self.run("Recycling", move |p| {
            p.total
                .store(paths.len() as u64, std::sync::atomic::Ordering::Relaxed);
            for (done, path) in paths.iter().enumerate() {
                if p.cancelled() {
                    return format!("Cancelled after {done} items");
                }
                if let Err(e) = recycle(path) {
                    return format!("Stopped after {done} items: {e}");
                }
                p.done
                    .store(done as u64 + 1, std::sync::atomic::Ordering::Relaxed);
            }
            format!("{} items moved to the Recycle Bin", paths.len())
        });
    }

    fn scan(&mut self, what: &str, work: impl FnOnce(&Path) -> Vec<Entry> + Send + 'static) {
        let (send, receive) = channel();
        let dir = self.tab().dir.clone();
        std::thread::spawn(move || send.send(work(&dir)));
        self.scan = Some(receive);
        self.status = format!("{what}...");
    }

    /// Collects finished work. Returns true when the view changed.
    pub fn poll(&mut self) -> bool {
        if let Some(found) = self.scan.as_ref().and_then(|s| s.try_recv().ok()) {
            self.scan = None;
            self.status = format!("{} results", found.len());
            let tab = &mut self.tabs[self.current];
            tab.entries = found;
            tab.results = true;
            tab.list.reset();
            tab.marked.clear();
            return true;
        }
        let Some(job) = &self.job else { return false };
        let message = match job.outcome.try_recv() {
            Err(TryRecvError::Empty) => return true, // Progress moved.
            Ok(message) => message,
            Err(TryRecvError::Disconnected) => "The operation ended unexpectedly".into(),
        };
        self.job = None;
        self.refresh();
        self.status = message;
        true
    }

    fn switch(&mut self, to: usize) {
        self.scan = None;
        self.current = to;
        self.status = format!("{} items", self.tab().entries.len());
    }

    /// Returns a file to open with its default program.
    pub fn handle(&mut self, action: Action) -> Option<PathBuf> {
        match action {
            Action::Edited(FIELD, text) => self.field = text,
            Action::Dismiss => {
                self.confirm.clear();
                self.properties.clear();
            }
            Action::Activated(id) => match id {
                UP => self.up(),
                OPEN => return self.open_selected(),
                NEW => match ops::new_folder(&self.tab().dir, self.field.text()) {
                    Ok(_) => self.refresh(),
                    Err(e) => self.status = format!("Failed: {e}"),
                },
                RENAME => {
                    if let Some(path) = self.tab().one().map(|e| e.path.clone()) {
                        match ops::rename(&path, self.field.text()) {
                            Ok(()) => self.refresh(),
                            Err(e) => self.status = format!("Failed: {e}"),
                        }
                    }
                }
                ALL => {
                    let tab = &mut self.tabs[self.current];
                    tab.marked = (0..tab.entries.len()).collect();
                    self.status = format!("{} selected", tab.marked.len());
                }
                DELETE => self.ask_delete(),
                COPY | CUT => {
                    self.clipboard = self.tab().marked_paths();
                    self.cut = id == CUT;
                    let verb = if self.cut { "move" } else { "copy" };
                    self.status = format!("{} items ready to {verb}", self.clipboard.len());
                }
                PASTE => self.paste(),
                SEARCH if !self.field.text().is_empty() => {
                    let query = self.field.text().to_string();
                    self.scan("Searching", move |d| ops::search(d, &query, LIMIT));
                }
                SIZES => self.scan("Measuring", |d| ops::sizes(d, LIMIT)),
                DUPES => self.scan("Comparing", |d| ops::duplicates(d, LIMIT)),
                CONFIRM => self.recycle(),
                CANCEL => self.confirm.clear(),
                STOP => self.stop(),
                ZIP if !self.busy() => self.zip(),
                EXTRACT if !self.busy() => self.extract(),
                PREVIEW => {
                    self.preview = match self.preview {
                        Some(_) => None,
                        None => Some(Preview::None("")),
                    };
                    self.update_preview();
                }
                PROPERTIES => {
                    if let Some(path) = self.tab().one().map(|e| e.path.clone()) {
                        self.properties = details::properties(&path);
                    }
                }
                CLOSE => self.properties.clear(),
                TAB_NEW if self.tabs.len() < MAX_TABS => {
                    let (tab, _) = Tab::open(self.tab().dir.clone());
                    self.tabs.push(tab);
                    self.switch(self.tabs.len() - 1);
                }
                TAB_CLOSE if self.tabs.len() > 1 => {
                    self.tabs.remove(self.current);
                    self.switch(self.current.min(self.tabs.len() - 1));
                }
                _ => {
                    if let Some(i) = List::index(TAB, id, self.tabs.len()) {
                        self.switch(i);
                    } else if let Some(i) = List::index(ROW, id, self.tab().entries.len()) {
                        return self.select(i);
                    }
                }
            },
            _ => {}
        }
        None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let button = Kind::Button {
            primary: false,
            danger: false,
        };
        let full = width - 2.0 * SPACE;
        let tab = self.tab();
        let each = ((full - 112.0) / self.tabs.len() as f32).min(140.0);
        for (i, t) in self.tabs.iter().enumerate() {
            let name = t.dir.file_name().map_or_else(
                || t.dir.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            let r = Rect::new(SPACE + i as f32 * each, SPACE, each - 4.0, CONTROL);
            ui.add(
                TAB + i as u64,
                Kind::Item {
                    selected: i == self.current,
                },
                &name,
                r,
            );
        }
        ui.add(
            TAB_NEW,
            button.clone(),
            "New tab",
            Rect::new(width - 112.0, SPACE, 68.0, CONTROL),
        )
        .enabled = self.tabs.len() < MAX_TABS;
        ui.add(
            TAB_CLOSE,
            button.clone(),
            "X",
            Rect::new(width - 40.0, SPACE, 32.0, CONTROL),
        )
        .enabled = self.tabs.len() > 1;

        let bar = [
            (UP, "Up"),
            (OPEN, "Open"),
            (NEW, "New folder"),
            (RENAME, "Rename"),
            (ALL, "Select all"),
            (DELETE, "Delete"),
            (COPY, "Copy"),
            (CUT, "Cut"),
            (PASTE, "Paste"),
            (SEARCH, "Search"),
            (SIZES, "Sizes"),
            (DUPES, "Duplicates"),
            (ZIP, "Zip"),
            (EXTRACT, "Extract"),
            (PREVIEW, "Preview"),
            (PROPERTIES, "Properties"),
        ];
        let w = ((width - SPACE) / 8.0 - SPACE).max(40.0);
        for (i, (id, label)) in bar.into_iter().enumerate() {
            let r = Rect::new(
                SPACE + (i % 8) as f32 * (w + SPACE),
                48.0 + (i / 8) as f32 * 40.0,
                w,
                CONTROL,
            );
            let changes = matches!(id, NEW | RENAME | DELETE | PASTE | ZIP | EXTRACT);
            ui.add(id, button.clone(), label, r).enabled = !(changes && self.busy());
        }
        ui.add(
            100,
            Kind::Label,
            &tab.dir.display().to_string(),
            Rect::new(SPACE, 128.0, full, 20.0),
        );
        let field = Rect::new(SPACE, 152.0, full, CONTROL);
        ui.add(
            FIELD,
            Kind::Field(self.field.clone()),
            "Name or search text",
            field,
        );

        let listing = if self.preview.is_some() {
            full * 0.55
        } else {
            full
        };
        let area = Rect::new(SPACE, 192.0, listing, height - 256.0);
        let offset = tab.list.offset;
        let shown = List {
            offset,
            selected: None,
        };
        let first = ui.widgets.len();
        shown.build(ui, ROW, area, tab.entries.len(), |i| {
            let e = &tab.entries[i];
            let name = if tab.results {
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
        for widget in &mut ui.widgets[first..] {
            let i = (widget.id - ROW) as usize;
            widget.kind = Kind::Item {
                selected: tab.marked.contains(&i),
            };
        }
        if let Some(preview) = &self.preview {
            let pane = Rect::new(
                area.x + listing + SPACE,
                area.y,
                full - listing - SPACE,
                area.h,
            );
            ui.add(105, Kind::Card, "Preview", pane);
            let inner = Rect::new(
                pane.x + SPACE,
                pane.y + 36.0,
                pane.w - 2.0 * SPACE,
                pane.h - 44.0,
            );
            match preview {
                Preview::Image(path) => {
                    ui.add(106, Kind::Image(path.clone()), "Image preview", inner);
                }
                Preview::Lines(lines) => {
                    let rows = (inner.h / 20.0).max(0.0) as usize;
                    for (i, line) in lines.iter().take(rows).enumerate() {
                        let r = Rect::new(inner.x, inner.y + i as f32 * 20.0, inner.w, 20.0);
                        ui.add(2000 + i as u64, Kind::Label, line, r);
                    }
                }
                Preview::None(why) => {
                    ui.add(
                        107,
                        Kind::Label,
                        why,
                        Rect::new(inner.x, inner.y, inner.w, 24.0),
                    );
                }
            }
        }
        if let Some(job) = &self.job {
            let bar = Rect::new(SPACE, height - 60.0, full - 120.0, 24.0);
            ui.add(
                104,
                Kind::Progress(job.progress.fraction()),
                "Progress",
                bar,
            );
            let stop = Rect::new(width - 112.0, height - 64.0, 104.0, CONTROL);
            ui.add(STOP, button.clone(), "Cancel", stop);
        }
        ui.add(
            101,
            Kind::Label,
            &self.status,
            Rect::new(SPACE, height - 32.0, full, 24.0),
        );

        if !self.properties.is_empty() {
            let h = 100.0 + self.properties.len() as f32 * 24.0;
            let r = Rect::new((width - 560.0) / 2.0, (height - h) / 2.0, 560.0, h);
            ui.add(108, Kind::Dialog, "Properties", r).layer = 1;
            for (i, line) in self.properties.iter().enumerate() {
                let at = Rect::new(r.x + 16.0, r.y + 40.0 + i as f32 * 24.0, 528.0, 24.0);
                ui.add(3000 + i as u64, Kind::Label, line, at).layer = 1;
            }
            let at = Rect::new(r.x + 432.0, r.y + h - 44.0, 112.0, CONTROL);
            ui.add(CLOSE, button.clone(), "Close", at).layer = 1;
        }
        if !self.confirm.is_empty() {
            let r = Rect::new((width - 360.0) / 2.0, (height - 140.0) / 2.0, 360.0, 140.0);
            ui.add(102, Kind::Dialog, "Move to Recycle Bin?", r).layer = 1;
            let what = format!("{} selected items", self.confirm.len());
            ui.add(
                103,
                Kind::Label,
                &what,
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
    use std::fs;

    const OPS: Ops = Ops {
        copy: jobs::test_copy,
        recycle: |p| fs::remove_file(p),
    };

    fn sample(name: &str) -> (PathBuf, Files) {
        let d = std::env::temp_dir().join(format!("aethryon-fapp-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("sub")).unwrap();
        for f in ["a", "b", "c"] {
            fs::write(d.join(f), f).unwrap();
        }
        (d.clone(), Files::new(d, OPS))
    }

    fn click(f: &mut Files, id: u64, control: bool, shift: bool) {
        f.modifiers(control, shift);
        f.handle(Action::Activated(id));
    }

    fn finish(f: &mut Files) {
        while f.busy() {
            f.poll();
            std::thread::yield_now();
        }
    }

    #[test]
    fn ctrl_and_shift_select() {
        let (_, mut f) = sample("select");
        click(&mut f, ROW + 1, false, false);
        click(&mut f, ROW + 3, false, true);
        assert_eq!(f.tab().marked, BTreeSet::from([1, 2, 3]));
        click(&mut f, ROW + 2, true, false);
        assert_eq!(f.tab().marked, BTreeSet::from([1, 3]));
    }

    #[test]
    fn cut_and_paste_moves_every_marked_item() {
        let (d, mut f) = sample("cut");
        click(&mut f, ROW + 1, false, false);
        click(&mut f, ROW + 2, true, false);
        click(&mut f, CUT, false, false);
        click(&mut f, ROW, false, false);
        click(&mut f, ROW, false, false); // opens "sub"
        click(&mut f, PASTE, false, false);
        finish(&mut f);
        assert!(d.join("sub/a").exists() && d.join("sub/b").exists() && !d.join("a").exists());
    }

    #[test]
    fn zip_then_extract_with_preview_and_properties() {
        let (d, mut f) = sample("zip");
        click(&mut f, PREVIEW, false, false);
        click(&mut f, ROW + 1, false, false);
        assert_eq!(f.preview, Some(Preview::Lines(vec!["a".into()])));
        click(&mut f, ZIP, false, false);
        finish(&mut f);
        assert!(d.join("a.zip").exists());
        fs::remove_file(d.join("a")).unwrap();
        f.refresh();
        let i = f
            .tab()
            .entries
            .iter()
            .position(|e| e.name == "a.zip")
            .unwrap();
        click(&mut f, ROW + i as u64, false, false);
        click(&mut f, PROPERTIES, false, false);
        assert!(!f.properties.is_empty());
        click(&mut f, CLOSE, false, false);
        click(&mut f, EXTRACT, false, false);
        finish(&mut f);
        assert!(d.join("a/a").exists());
    }

    #[test]
    fn delete_needs_confirmation() {
        let (d, mut f) = sample("delete");
        click(&mut f, ROW + 1, false, false);
        click(&mut f, DELETE, false, false);
        assert!(d.join("a").exists());
        let mut ui = Ui::default();
        f.build(&mut ui, 760.0, 480.0);
        assert!(ui.get(CONFIRM).is_some());
        click(&mut f, CONFIRM, false, false);
        finish(&mut f);
        assert!(!d.join("a").exists());
    }

    #[test]
    fn tabs_keep_their_own_folder() {
        let (d, mut f) = sample("tabs");
        click(&mut f, TAB_NEW, false, false);
        click(&mut f, ROW, false, false);
        click(&mut f, ROW, false, false);
        assert_eq!(f.tab().dir, d.join("sub"));
        click(&mut f, TAB, false, false);
        assert_eq!(f.tab().dir, d);
        click(&mut f, TAB + 1, false, false);
        click(&mut f, TAB_CLOSE, false, false);
        assert_eq!((f.tabs.len(), f.current), (1, 0));
    }
}
