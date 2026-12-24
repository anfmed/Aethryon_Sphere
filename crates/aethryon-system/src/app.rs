//! Processes, services, startup entries and system summary.
use std::collections::HashMap;

use aethryon_ui::theme::{CONTROL, SPACE, Tint};
use aethryon_ui::{Action, Cell, Icon, Kind, List, Rect, RowData, TextBuffer, Ui};

const TAB: u64 = 1; // ..9
const FILTER: u64 = 10;
const ACT: u64 = 11;
const SORT: u64 = 12;
const BACK: u64 = 13;
const CONFIRM: u64 = 20;
const CANCEL: u64 = 21;
const ROW: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Processes,
    Services,
    Startup,
    Summary,
    Performance,
    Events,
    Registry,
    Devices,
    Disks,
}

const PAGES: [(&str, Icon, Tint, Page); 9] = [
    ("Processes", Icon::List, Tint::Mint, Page::Processes),
    ("Performance", Icon::Cpu, Tint::Rose, Page::Performance),
    ("Services", Icon::Gear, Tint::Violet, Page::Services),
    ("Startup", Icon::Power, Tint::Amber, Page::Startup),
    ("Events", Icon::Note, Tint::Sky, Page::Events),
    ("Registry", Icon::Code, Tint::Violet, Page::Registry),
    ("Devices", Icon::Controls, Tint::Mint, Page::Devices),
    ("Disks", Icon::Drive, Tint::Amber, Page::Disks),
    ("Summary", Icon::Info, Tint::Sky, Page::Summary),
];

#[derive(Debug, Clone, Default)]
pub struct Row {
    /// Process id, or index into the source list.
    pub key: u32,
    pub name: String,
    pub weight: u64,
    /// Table columns as (text, load from 0 to 1).
    pub cells: Vec<(String, Option<f32>)>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Reload,
    EndProcess(u32),
    /// Name and whether it should start at sign-in.
    SetStartup(String, bool),
    /// Service name and whether it should run.
    SetService(String, bool),
}

#[derive(Default)]
pub struct System {
    pub page: Page,
    pub rows: Vec<Row>,
    pub by_name: bool,
    pub history: crate::perf::History,
    pub status: String,
    /// Current registry key, such as `HKCU\\Software`.
    pub key: String,
    filter: TextBuffer,
    list: List,
    confirm: Option<(u32, String)>,
}

/// Percentage of all processors used between two samples; times are in 100 ns.
pub fn cpu_percent(before: u64, after: u64, wall: u64, processors: usize) -> u64 {
    let capacity = wall.saturating_mul(processors.max(1) as u64);
    (after.saturating_sub(before) * 100)
        .checked_div(capacity)
        .unwrap_or(0)
        .min(100)
}

/// Previous CPU times, to turn totals into rates.
#[derive(Default)]
pub struct CpuHistory(HashMap<u32, u64>);

impl CpuHistory {
    pub fn update(&mut self, pid: u32, total: u64, wall: u64, processors: usize) -> u64 {
        self.0
            .insert(pid, total)
            .map_or(0, |before| cpu_percent(before, total, wall, processors))
    }
}

impl System {
    fn visible(&self) -> Vec<&Row> {
        let needle = self.filter.text().to_lowercase();
        let mut rows: Vec<&Row> = self
            .rows
            .iter()
            .filter(|r| r.name.to_lowercase().contains(&needle))
            .collect();
        if self.by_name || self.page != Page::Processes {
            rows.sort_by_key(|r| r.name.to_lowercase());
        } else {
            rows.sort_by_key(|r| std::cmp::Reverse(r.weight));
        }
        rows
    }

    /// Replaces the rows but keeps the same item selected.
    pub fn set_rows(&mut self, rows: Vec<Row>) {
        let selected = self.selected().map(|r| r.key);
        self.rows = rows;
        self.list.selected = selected.and_then(|k| self.visible().iter().position(|r| r.key == k));
    }

    fn selected(&self) -> Option<Row> {
        self.visible()
            .get(self.list.selected?)
            .map(|r| (*r).clone())
    }

    pub fn scroll(&mut self, steps: i32) {
        self.list.scroll(steps, self.visible().len());
    }

    fn enter(&mut self) -> Effect {
        // Registry rows with key 0 are subkeys.
        let Some(row) = self.selected().filter(|r| r.key == 0) else {
            return Effect::None;
        };
        self.key = if self.key.is_empty() {
            row.name
        } else {
            format!("{}\\{}", self.key, row.name)
        };
        self.list.reset();
        Effect::Reload
    }

    pub fn request_action(&mut self) {
        if matches!(self.page, Page::Processes | Page::Startup | Page::Services) {
            self.confirm = self.selected().map(|r| (r.key, r.name));
        }
    }

    pub fn handle(&mut self, action: Action) -> Effect {
        match action {
            Action::Edited(FILTER, text) => {
                self.filter = text;
                self.list.reset();
            }
            Action::Dismiss => self.confirm = None,
            Action::Activated(id) => match id {
                TAB..=9 => {
                    self.page = PAGES[(id - TAB) as usize].3;
                    self.list.reset();
                    self.rows.clear();
                    self.status.clear();
                    self.key.clear();
                    return Effect::Reload;
                }
                BACK => {
                    let up = self.key.rsplit_once('\\').map_or("", |p| p.0).to_string();
                    self.key = up;
                    self.list.reset();
                    return Effect::Reload;
                }
                SORT => self.by_name = !self.by_name,
                ACT => self.request_action(),
                CANCEL => self.confirm = None,
                CONFIRM => {
                    if let Some((key, name)) = self.confirm.take() {
                        return match self.page {
                            Page::Processes => Effect::EndProcess(key),
                            // key 1 means currently enabled.
                            Page::Startup => Effect::SetStartup(name, key & 1 == 0),
                            // For services the low bit says it is running.
                            Page::Services => {
                                let service = self.rows.iter().find(|r| r.key == key);
                                match service.and_then(|r| r.cells.get(1)) {
                                    Some((service, _)) => {
                                        Effect::SetService(service.clone(), key & 1 == 0)
                                    }
                                    None => Effect::None,
                                }
                            }
                            _ => Effect::None,
                        };
                    }
                }
                _ => {
                    if let Some(i) = List::index(ROW, id, self.visible().len()) {
                        // Activating a selected registry key opens it.
                        let open = self.page == Page::Registry && self.list.selected == Some(i);
                        self.list.selected = Some(i);
                        if open {
                            return self.enter();
                        }
                    }
                }
            },
            _ => {}
        }
        Effect::None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        for (i, (label, icon, tint, page)) in PAGES.into_iter().enumerate() {
            let kind = Kind::Nav {
                selected: self.page == page,
                icon,
                tint,
            };
            ui.add(
                TAB + i as u64,
                kind,
                label,
                Rect::new(SPACE, SPACE + i as f32 * 36.0, 160.0, 34.0),
            );
        }
        let x = 184.0;
        let wide = width - x - SPACE;
        let title = PAGES.iter().find(|p| p.3 == self.page).map_or("", |p| p.0);
        ui.add(
            103,
            Kind::Heading,
            title,
            Rect::new(x + 4.0, SPACE, 160.0, CONTROL),
        );
        if self.page == Page::Performance {
            let w = (wide - SPACE) / 2.0;
            let h = (height - 48.0) / 4.0 - SPACE;
            for (i, s) in self.history.series.iter().enumerate() {
                let r = Rect::new(
                    x + (i % 2) as f32 * (w + SPACE),
                    48.0 + (i / 2) as f32 * (h + SPACE),
                    w,
                    h,
                );
                let label = format!("{}   {}", s.name, s.text);
                ui.add(200 + i as u64, Kind::Graph(s.graph()), &label, r);
            }
            return;
        }
        let search = (wide - 420.0).clamp(100.0, 240.0);
        let field = Rect::new(x + wide - search, SPACE, search, CONTROL);
        ui.add(FILTER, Kind::Field(self.filter.clone()), "Filter", field);
        let button = |danger| Kind::Button {
            primary: false,
            danger,
        };
        let mut right = field.x - SPACE;
        let verb = match self.page {
            Page::Processes => Some("End task"),
            Page::Startup => Some("Toggle"),
            Page::Services => Some("Start / Stop"),
            _ => None,
        };
        if let Some(verb) = verb {
            right -= 96.0;
            ui.add(
                ACT,
                button(true),
                verb,
                Rect::new(right, SPACE, 96.0, CONTROL),
            );
            right -= SPACE;
        }
        if self.page == Page::Registry && !self.key.is_empty() {
            ui.add(
                BACK,
                button(false),
                "Back",
                Rect::new(right - 80.0, SPACE, 80.0, CONTROL),
            );
        }
        if self.page == Page::Processes {
            let sort = if self.by_name { "By name" } else { "By memory" };
            ui.add(
                SORT,
                button(false),
                sort,
                Rect::new(right - 100.0, SPACE, 100.0, CONTROL),
            );
        }
        let columns: &[(&str, f32)] = match self.page {
            Page::Processes => &[("PID", 70.0), ("CPU", 76.0), ("Memory", 96.0)],
            Page::Services => &[("Status", 90.0), ("Name", 200.0)],
            Page::Events => &[("Level", 90.0), ("ID", 60.0), ("Time (UTC)", 150.0)],
            Page::Registry => &[("Type", 110.0), ("Data", 300.0)],
            Page::Devices => &[("Class", 160.0)],
            Page::Disks => &[
                ("Format", 70.0),
                ("Free", 100.0),
                ("Size", 100.0),
                ("Used", 70.0),
            ],
            _ => &[("Value", 220.0)],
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
            104,
            Kind::Header(header),
            "Name",
            Rect::new(x, 48.0, wide, 26.0),
        );
        let rows = self.visible();
        let area = Rect::new(x, 78.0, wide, height - 110.0);
        let first = ui.widgets.len();
        let shown = List {
            offset: self.list.offset,
            selected: None,
        };
        shown.build(ui, ROW, area, rows.len(), |i| rows[i].name.clone());
        let icon = match self.page {
            Page::Processes => (Icon::Grid, Tint::Sky),
            Page::Services => (Icon::Gear, Tint::Violet),
            Page::Startup => (Icon::Power, Tint::Amber),
            Page::Events => (Icon::Note, Tint::Sky),
            Page::Registry => (Icon::Code, Tint::Violet),
            Page::Devices => (Icon::Controls, Tint::Mint),
            Page::Disks => (Icon::Drive, Tint::Amber),
            _ => (Icon::Info, Tint::Mint),
        };
        for widget in &mut ui.widgets[first..] {
            let i = (widget.id - ROW) as usize;
            let cells = columns
                .iter()
                .enumerate()
                .map(|(c, &(_, width))| {
                    let (text, heat) = rows[i].cells.get(c).cloned().unwrap_or_default();
                    Cell { text, width, heat }
                })
                .collect();
            let data = RowData {
                selected: self.list.selected == Some(i),
                icon: Some(icon),
                cells,
            };
            widget.kind = Kind::Row(Box::new(data));
        }
        ui.add(
            100,
            Kind::Label,
            &self.status,
            Rect::new(x + 10.0, height - 28.0, wide, 24.0),
        );
        if let Some((_, name)) = &self.confirm {
            let r = Rect::new((width - 360.0) / 2.0, (height - 140.0) / 2.0, 360.0, 140.0);
            let title = match self.page {
                Page::Processes => "End this task?",
                Page::Services => "Start or stop this service?",
                _ => "Change startup?",
            };
            ui.add(101, Kind::Dialog, title, r).layer = 1;
            ui.add(
                102,
                Kind::Label,
                name,
                Rect::new(r.x + 16.0, r.y + 44.0, 328.0, 24.0),
            )
            .layer = 1;
            ui.add(
                CANCEL,
                button(false),
                "Cancel",
                Rect::new(r.x + 96.0, r.y + 92.0, 112.0, CONTROL),
            )
            .layer = 1;
            ui.add(
                CONFIRM,
                button(true),
                "Confirm",
                Rect::new(r.x + 232.0, r.y + 92.0, 112.0, CONTROL),
            )
            .layer = 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(key: u32, name: &str, weight: u64) -> Row {
        Row {
            key,
            name: name.into(),
            weight,
            cells: Vec::new(),
        }
    }

    #[test]
    fn selection_follows_the_item_and_end_needs_confirmation() {
        let mut s = System::default();
        s.set_rows(vec![row(10, "a", 1), row(20, "b", 5)]);
        s.handle(Action::Activated(ROW)); // "b" has the most memory
        s.set_rows(vec![row(10, "a", 9), row(20, "b", 5)]);
        assert_eq!(s.handle(Action::Activated(ACT)), Effect::None);
        assert_eq!(s.handle(Action::Activated(CONFIRM)), Effect::EndProcess(20));
    }

    #[test]
    fn performance_page_shows_seven_graphs() {
        let mut s = System::default();
        assert_eq!(s.handle(Action::Activated(TAB + 1)), Effect::Reload);
        let mut ui = Ui::default();
        s.build(&mut ui, 760.0, 480.0);
        let graphs = ui
            .widgets
            .iter()
            .filter(|w| matches!(w.kind, Kind::Graph(_)))
            .count();
        assert_eq!((s.page, graphs), (Page::Performance, 7));
    }

    #[test]
    fn registry_keys_open_and_go_back() {
        let mut s = System::default();
        s.handle(Action::Activated(TAB + 5));
        s.set_rows(vec![row(0, "HKCU", 0)]);
        s.handle(Action::Activated(ROW));
        assert_eq!(s.handle(Action::Activated(ROW)), Effect::Reload);
        assert_eq!(s.key, "HKCU");
        assert_eq!(s.handle(Action::Activated(BACK)), Effect::Reload);
        assert_eq!(s.key, "");
    }

    #[test]
    fn stopping_a_running_service_asks_first() {
        let mut s = System::default();
        s.handle(Action::Activated(TAB + 2));
        let mut service = row(1, "Spooler display", 0);
        service.cells = vec![("running".into(), None), ("Spooler".into(), None)];
        s.set_rows(vec![service]);
        s.handle(Action::Activated(ROW));
        assert_eq!(s.handle(Action::Activated(ACT)), Effect::None);
        assert_eq!(
            s.handle(Action::Activated(CONFIRM)),
            Effect::SetService("Spooler".into(), false)
        );
    }

    #[test]
    fn cpu_rates() {
        assert_eq!(cpu_percent(0, 20, 10, 4), 50);
        assert_eq!(cpu_percent(5, 1, 10, 1), 0);
        assert_eq!(cpu_percent(0, 1, 0, 1), 0);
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

        let mut s = System::default();
        let row = |k, n: &str, cpu: f32, mb: u32| Row {
            key: k,
            name: n.into(),
            weight: u64::from(mb),
            cells: vec![
                (k.to_string(), None),
                (format!("{:.0}%", cpu * 100.0), Some(cpu)),
                (format!("{mb} MB"), Some(mb as f32 / 900.0)),
            ],
        };
        s.set_rows(vec![
            row(4120, "msedge.exe", 0.12, 812),
            row(960, "explorer.exe", 0.02, 164),
            row(7788, "aethryon-shell.exe", 0.0, 14),
            row(5012, "aethryon-files.exe", 0.01, 22),
            row(1020, "svchost.exe", 0.03, 96),
            row(3340, "Code.exe", 0.21, 540),
        ]);
        s.status = "142 processes".into();
        s.handle(Action::Activated(ROW));
        s.build(&mut ui, 900.0, 520.0);
        ui.frame("Aethryon System", 900.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 900.0, 560.0);
        std::fs::write(
            format!("{out}/system.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
