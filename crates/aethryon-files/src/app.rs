//! File manager state and layout: tabs, multi-selection and background jobs.
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use aethryon_ui::theme::{CONTROL, SPACE, Tint};
use aethryon_ui::{Action, Cell, Icon, Kind, List, Rect, RowData, TextBuffer, Ui};

use crate::archive;
use crate::details::{self, Preview};
use crate::jobs::{self, CopyFile, Progress};
use crate::ops::{self, Entry};
use crate::places::Saved;
use crate::treemap;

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
const PIN: u64 = 32;
const RECENT: u64 = 33;
const MAP: u64 = 34;
const PINNED: u64 = 80; // ..89
const TILE: u64 = 4000;
const TAB_CLOSE: u64 = 31;
const TAB: u64 = 40; // ..45
const PLACE: u64 = 60; // ..79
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
    places: Vec<Place>,
    pub saved: Saved,
    map: bool,
    #[cfg(test)]
    dir_label: Option<String>,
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
            places: Vec::new(),
            saved: Saved::default(),
            map: false,
            #[cfg(test)]
            dir_label: None,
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
        self.map = false;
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
        self.saved.opened(&entry.path);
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

    fn show_recent(&mut self) {
        self.scan = None;
        self.map = false;
        let entries: Vec<Entry> = self
            .saved
            .recent
            .iter()
            .filter_map(|p| {
                let meta = std::fs::metadata(p).ok()?;
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some(Entry {
                    path: p.clone(),
                    name,
                    dir: false,
                    size: meta.len(),
                    modified: meta.modified().ok(),
                })
            })
            .collect();
        self.status = format!("{} recent files", entries.len());
        let tab = &mut self.tabs[self.current];
        tab.entries = entries;
        tab.results = true;
        tab.list.reset();
        tab.marked.clear();
    }

    fn switch(&mut self, to: usize) {
        self.map = false;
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
                PIN => {
                    let dir = self.tab().dir.clone();
                    let pinned = self.saved.toggle_pin(&dir);
                    self.status = if pinned {
                        "Pinned to the sidebar"
                    } else {
                        "Unpinned"
                    }
                    .into();
                }
                RECENT => self.show_recent(),
                MAP => {
                    self.map = !self.map;
                    if self.map {
                        self.scan("Measuring", |d| ops::sizes(d, LIMIT));
                    }
                }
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
                    } else if let Some(i) = List::index(PINNED, id, self.saved.pinned.len()) {
                        self.go(self.saved.pinned[i].clone());
                    } else if let Some(i) = List::index(TILE, id, self.tab().entries.len()) {
                        if let Some(dir) = self
                            .tab()
                            .entries
                            .get(i)
                            .filter(|e| e.dir)
                            .map(|e| e.path.clone())
                        {
                            self.go(dir);
                            self.map = true;
                            self.scan("Measuring", |d| ops::sizes(d, LIMIT));
                        }
                    } else if let Some(i) = List::index(PLACE, id, self.places.len()) {
                        self.go(self.places[i].path.clone());
                    } else if let Some(i) = List::index(ROW, id, self.tab().entries.len()) {
                        return self.select(i);
                    }
                }
            },
            _ => {}
        }
        None
    }

    pub fn set_places(&mut self, places: Vec<Place>) {
        self.places = places;
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let tab = self.tab();
        let button = Kind::Button {
            primary: false,
            danger: false,
        };
        let tool = |icon, text| Kind::Tool { icon, text };

        // Tabs
        let each = ((width - 120.0) / self.tabs.len() as f32).min(180.0);
        for (i, t) in self.tabs.iter().enumerate() {
            let r = Rect::new(SPACE + i as f32 * each, 2.0, each - 4.0, CONTROL);
            let kind = Kind::Nav {
                selected: i == self.current,
                icon: Icon::Folder,
                tint: Tint::Amber,
            };
            ui.add(TAB + i as u64, kind, &folder_name(&t.dir), r);
        }
        let after = SPACE + self.tabs.len() as f32 * each;
        ui.add(
            TAB_NEW,
            tool(Icon::Plus, false),
            "New tab",
            Rect::new(after, 2.0, 32.0, CONTROL),
        )
        .enabled = self.tabs.len() < MAX_TABS;
        ui.add(
            TAB_CLOSE,
            tool(Icon::Close, false),
            "Close tab",
            Rect::new(after + 34.0, 2.0, 32.0, CONTROL),
        )
        .enabled = self.tabs.len() > 1;

        // Location and search
        ui.add(
            UP,
            tool(Icon::Up, false),
            "Up",
            Rect::new(SPACE, 40.0, 32.0, CONTROL),
        );
        let search = (width * 0.3).clamp(160.0, 300.0);
        let path = Rect::new(48.0, 40.0, width - 48.0 - search - 56.0, CONTROL);
        ui.add(109, Kind::Card, "", path);
        ui.add(
            100,
            Kind::Label,
            &tab.dir.display().to_string(),
            path.inset(12.0, 0.0),
        );
        let field = Rect::new(width - search - 48.0, 40.0, search, CONTROL);
        ui.add(
            FIELD,
            Kind::Field(self.field.clone()),
            "Name or search",
            field,
        );
        ui.add(
            SEARCH,
            tool(Icon::Search, false),
            "Search",
            Rect::new(width - 40.0, 40.0, 32.0, CONTROL),
        );

        // Commands: frequent ones with names on the left, views as icons on the right.
        let named = [
            (NEW, Icon::Plus, "New folder"),
            (CUT, Icon::Cut, "Cut"),
            (COPY, Icon::Copy, "Copy"),
            (PASTE, Icon::Paste, "Paste"),
            (RENAME, Icon::Rename, "Rename"),
            (DELETE, Icon::Trash, "Delete"),
            (ZIP, Icon::Archive, "Zip"),
            (EXTRACT, Icon::Extract, "Extract"),
        ];
        let views = [
            (OPEN, Icon::Open, "Open"),
            (ALL, Icon::Select, "Select all"),
            (SIZES, Icon::Sizes, "Sizes"),
            (DUPES, Icon::Duplicate, "Duplicates"),
            (PREVIEW, Icon::Eye, "Preview"),
            (PROPERTIES, Icon::Info, "Properties"),
        ];
        let wide = |label: &str| 40.0 + label.len() as f32 * 6.6;
        let room = width - 2.0 * SPACE - views.len() as f32 * 34.0;
        let text = named.iter().map(|c| wide(c.2) + 2.0).sum::<f32>() <= room;
        let mut x = SPACE;
        for (id, icon, label) in named {
            let w = if text { wide(label) } else { 34.0 };
            let changes = matches!(id, NEW | RENAME | DELETE | PASTE | ZIP | EXTRACT);
            ui.add(id, tool(icon, text), label, Rect::new(x, 78.0, w, CONTROL))
                .enabled = !(changes && self.busy());
            x += w + 2.0;
        }
        let start = width - SPACE - views.len() as f32 * 34.0;
        for (i, (id, icon, label)) in views.into_iter().enumerate() {
            let r = Rect::new(start + i as f32 * 34.0, 78.0, 32.0, CONTROL);
            ui.add(id, tool(icon, false), label, r);
        }

        // Sidebar
        let side = if width >= 620.0 { 168.0 } else { 0.0 };
        if side > 0.0 {
            for (i, place) in self.places.iter().enumerate() {
                let y = 120.0 + i as f32 * 34.0;
                if y + CONTROL > height - 32.0 {
                    break;
                }
                let kind = Kind::Nav {
                    selected: place.path == tab.dir,
                    icon: place.icon,
                    tint: place.tint,
                };
                ui.add(
                    PLACE + i as u64,
                    kind,
                    &place.name,
                    Rect::new(SPACE, y, side - 8.0, CONTROL),
                );
            }
        }

        if side > 0.0 {
            let mut y = 120.0 + self.places.len() as f32 * 34.0 + 8.0;
            let mut entry = |ui: &mut Ui, id, kind, name: &str| {
                if y + CONTROL <= height - 32.0 {
                    ui.add(id, kind, name, Rect::new(SPACE, y, side - 8.0, CONTROL));
                    y += 34.0;
                }
            };
            let nav = |selected, icon, tint| Kind::Nav {
                selected,
                icon,
                tint,
            };
            entry(ui, RECENT, nav(false, Icon::List, Tint::Violet), "Recent");
            entry(ui, MAP, nav(self.map, Icon::Grid, Tint::Sky), "Disk map");
            let pinned = self.saved.pinned.contains(&tab.dir);
            entry(
                ui,
                PIN,
                nav(pinned, Icon::Plus, Tint::Mint),
                if pinned { "Unpin folder" } else { "Pin folder" },
            );
            for (i, dir) in self.saved.pinned.iter().take(10).enumerate() {
                entry(
                    ui,
                    PINNED + i as u64,
                    nav(*dir == tab.dir, Icon::Folder, Tint::Amber),
                    &folder_name(dir),
                );
            }
        }

        // Table
        let left = SPACE + side;
        let pane = if self.preview.is_some() {
            (width * 0.3).clamp(200.0, 340.0)
        } else {
            0.0
        };
        let listing = width - left - SPACE - if pane > 0.0 { pane + SPACE } else { 0.0 };
        let columns: &[(&str, f32)] = if listing >= 520.0 {
            &[("Modified", 140.0), ("Type", 90.0), ("Size", 84.0)]
        } else {
            &[("Size", 84.0)]
        };
        let header = columns
            .iter()
            .map(|&(t, w)| Cell {
                text: t.into(),
                width: w,
                heat: None,
            })
            .collect();
        ui.add(
            110,
            Kind::Header(header),
            "Name",
            Rect::new(left, 118.0, listing, 26.0),
        );
        let area = Rect::new(left, 148.0, listing, height - 212.0);
        let offset = tab.list.offset;
        let first = ui.widgets.len();
        List {
            offset,
            selected: None,
        }
        .build(ui, ROW, area, tab.entries.len(), |i| {
            let e = &tab.entries[i];
            if tab.results {
                e.path.display().to_string()
            } else {
                e.name.clone()
            }
        });
        for widget in &mut ui.widgets[first..] {
            let i = (widget.id - ROW) as usize;
            let e = &tab.entries[i];
            let (icon, tint, kind) = describe(e);
            let cells = columns
                .iter()
                .map(|&(name, width)| {
                    let text = match name {
                        "Modified" => e
                            .modified
                            .map(|t| details::utc(t).replace(" UTC", ""))
                            .unwrap_or_default(),
                        "Type" => kind.into(),
                        _ if e.dir && e.size == 0 => String::new(),
                        _ => ops::human(e.size),
                    };
                    Cell {
                        text,
                        width,
                        heat: None,
                    }
                })
                .collect();
            let row = RowData {
                selected: tab.marked.contains(&i),
                icon: Some((icon, tint)),
                cells,
            };
            widget.kind = Kind::Row(Box::new(row));
        }
        if tab.entries.is_empty() {
            ui.add(
                111,
                Kind::Label,
                "Nothing here",
                Rect::new(left + 12.0, 152.0, listing, 24.0),
            );
        }

        if self.map {
            // The map replaces the table.
            ui.widgets
                .retain(|w| !matches!(w.kind, Kind::Row(_) | Kind::Header(_)));
            let area = Rect::new(left, 118.0, listing, height - 182.0);
            let shown: Vec<_> = tab
                .entries
                .iter()
                .enumerate()
                .filter(|e| e.1.size > 0)
                .take(60)
                .collect();
            let weights: Vec<u64> = shown.iter().map(|e| e.1.size).collect();
            for ((i, e), r) in shown.iter().zip(treemap::layout(&weights, area)) {
                let label = format!("{}  {}", e.name, ops::human(e.size));
                ui.add(
                    TILE + *i as u64,
                    Kind::Item { selected: e.dir },
                    &label,
                    r.inset(1.0, 1.0),
                );
            }
        }

        if let Some(preview) = &self.preview {
            let r = Rect::new(width - pane - SPACE, 118.0, pane, height - 182.0);
            ui.add(105, Kind::Card, "Preview", r);
            let inner = Rect::new(r.x + 14.0, r.y + 40.0, r.w - 28.0, r.h - 52.0);
            match preview {
                Preview::Image(path) => {
                    ui.add(106, Kind::Image(path.clone()), "Image preview", inner);
                }
                Preview::Lines(lines) => {
                    let rows = (inner.h / 20.0).max(0.0) as usize;
                    for (i, line) in lines.iter().take(rows).enumerate() {
                        let at = Rect::new(inner.x, inner.y + i as f32 * 20.0, inner.w, 20.0);
                        ui.add(2000 + i as u64, Kind::Label, line, at);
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
            let bar = Rect::new(left, height - 58.0, listing - 120.0, 24.0);
            ui.add(
                104,
                Kind::Progress(job.progress.fraction()),
                "Progress",
                bar,
            );
            let stop = Rect::new(left + listing - 104.0, height - 62.0, 104.0, CONTROL);
            ui.add(STOP, button.clone(), "Cancel", stop);
        }
        ui.add(
            101,
            Kind::Label,
            &self.status,
            Rect::new(left + 10.0, height - 28.0, listing, 24.0),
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

/// A sidebar shortcut.
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub icon: Icon,
    pub tint: Tint,
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Icon, colour and type name of an entry.
fn describe(e: &Entry) -> (Icon, Tint, &'static str) {
    if e.dir {
        return (Icon::Folder, Tint::Amber, "Folder");
    }
    let ext = e
        .path
        .extension()
        .map(|x| x.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "ico" => {
            (Icon::Image, Tint::Violet, "Image")
        }
        "zip" | "7z" | "rar" | "gz" | "tar" => (Icon::Archive, Tint::Rose, "Archive"),
        "rs" | "c" | "cpp" | "h" | "py" | "js" | "ts" | "html" | "css" | "json" | "toml" => {
            (Icon::Code, Tint::Mint, "Code")
        }
        "txt" | "md" | "log" | "ini" => (Icon::Note, Tint::Sky, "Text"),
        "mp3" | "wav" | "flac" | "m4a" => (Icon::Music, Tint::Rose, "Audio"),
        "mp4" | "mkv" | "avi" | "mov" => (Icon::Video, Tint::Violet, "Video"),
        "exe" | "msi" | "dll" => (Icon::Grid, Tint::Sky, "Program"),
        _ => (Icon::File, Tint::Muted, "File"),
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
    fn recent_pin_and_disk_map() {
        let (d, mut f) = sample("map");
        click(&mut f, ROW + 1, false, false);
        click(&mut f, OPEN, false, false);
        click(&mut f, RECENT, false, false);
        assert_eq!(f.tab().entries.len(), 1);
        click(&mut f, PIN, false, false);
        assert!(f.saved.pinned.contains(&d));
        click(&mut f, MAP, false, false);
        while f.scan.is_some() {
            f.poll();
            std::thread::yield_now();
        }
        let mut ui = Ui::default();
        f.build(&mut ui, 1000.0, 700.0);
        assert!(ui.widgets.iter().any(|w| w.id >= TILE && w.id < TILE + 10));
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

/// Writes the screen as a draw list; used for design previews, not run by default.
#[cfg(test)]
mod design_preview {
    use super::*;

    #[test]
    #[ignore = "needs PREVIEW_DIR"]
    fn dump() {
        let Ok(out) = std::env::var("PREVIEW_DIR") else {
            return;
        };
        let dir = std::env::temp_dir().join("aethryon-preview/Projects");
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["Aethryon", "Designs", "Invoices", "Screenshots"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        for (name, size) in [
            ("notes.md", 4200),
            ("logo.png", 182_000),
            ("backup.zip", 9_400_000),
            ("main.rs", 12_800),
            ("demo.mp4", 48_000_000),
            ("song.mp3", 5_100_000),
            ("readme.txt", 900),
        ] {
            std::fs::File::create(dir.join(name))
                .unwrap()
                .set_len(size)
                .unwrap();
        }
        std::fs::write(
            dir.join("readme.txt"),
            "Aethryon\n\nA lightweight desktop\nfor older computers.",
        )
        .unwrap();
        let ops = Ops {
            copy: jobs::test_copy,
            recycle: |_| Ok(()),
        };
        let mut f = Files::new(dir.clone(), ops);
        let place = |name: &str, icon, tint| Place {
            name: name.into(),
            path: dir.join(name),
            icon,
            tint,
        };
        f.set_places(vec![
            place("Home", Icon::Home, Tint::Mint),
            place("Desktop", Icon::Desktop, Tint::Sky),
            place("Downloads", Icon::Download, Tint::Violet),
            place("Documents", Icon::Note, Tint::Amber),
            place("Pictures", Icon::Image, Tint::Rose),
            place("Drive C:", Icon::Drive, Tint::Muted),
        ]);
        f.handle(Action::Activated(PREVIEW));
        let i = f
            .tab()
            .entries
            .iter()
            .position(|e| e.name == "readme.txt")
            .unwrap();
        f.handle(Action::Activated(ROW + i as u64));
        f.dir_label = Some(r"C:\Users\you\Projects".into());
        let mut ui = Ui::default();
        f.build(&mut ui, 1040.0, 600.0);
        ui.frame("Aethryon Files", 1040.0);
        let cmds = ui.paint(
            &aethryon_ui::theme::Style::parse(&std::env::var("STYLE").unwrap_or_default())
                .theme(std::env::var("LIGHT").is_err()),
            1040.0,
            640.0,
        );
        std::fs::write(
            format!("{out}/files.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
