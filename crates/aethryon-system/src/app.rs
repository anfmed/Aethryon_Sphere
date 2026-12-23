//! Processes, services, startup entries and system summary.
use std::collections::HashMap;

use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Icon, Kind, List, Rect, TextBuffer, Ui};

const TAB: u64 = 1; // ..5
const FILTER: u64 = 10;
const ACT: u64 = 11;
const SORT: u64 = 12;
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
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    /// Process id, or index into the source list.
    pub key: u32,
    pub name: String,
    pub detail: String,
    pub weight: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Reload,
    EndProcess(u32),
    /// Name and whether it should start at sign-in.
    SetStartup(String, bool),
}

#[derive(Default)]
pub struct System {
    pub page: Page,
    pub rows: Vec<Row>,
    pub by_name: bool,
    pub history: crate::perf::History,
    pub status: String,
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

    pub fn request_action(&mut self) {
        if matches!(self.page, Page::Processes | Page::Startup) {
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
                TAB..=5 => {
                    self.page = [
                        Page::Processes,
                        Page::Services,
                        Page::Startup,
                        Page::Summary,
                        Page::Performance,
                    ][(id - TAB) as usize];
                    self.list.reset();
                    self.rows.clear();
                    self.status.clear();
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
                            _ => Effect::None,
                        };
                    }
                }
                _ => {
                    if let Some(i) = List::index(ROW, id, self.visible().len()) {
                        self.list.selected = Some(i);
                    }
                }
            },
            _ => {}
        }
        Effect::None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let tabs = [
            ("Processes", Icon::Controls),
            ("Services", Icon::Surfaces),
            ("Startup", Icon::Check),
            ("Summary", Icon::Tokens),
            ("Performance", Icon::Controls),
        ];
        let pages = [
            Page::Processes,
            Page::Services,
            Page::Startup,
            Page::Summary,
            Page::Performance,
        ];
        for (i, ((label, icon), page)) in tabs.into_iter().zip(pages).enumerate() {
            let kind = Kind::Tab {
                selected: self.page == page,
                icon,
            };
            ui.add(
                TAB + i as u64,
                kind,
                label,
                Rect::new(SPACE, SPACE + i as f32 * 40.0, 144.0, CONTROL),
            );
        }
        let x = 168.0;
        let wide = width - x - SPACE;
        if self.page == Page::Performance {
            let w = (wide - SPACE) / 2.0;
            let h = (height - SPACE) / 4.0 - SPACE;
            for (i, s) in self.history.series.iter().enumerate() {
                let r = Rect::new(
                    x + (i % 2) as f32 * (w + SPACE),
                    SPACE + (i / 2) as f32 * (h + SPACE),
                    w,
                    h,
                );
                let title = format!("{}   {}", s.name, s.text);
                ui.add(200 + i as u64, Kind::Graph(s.graph()), &title, r);
            }
            return;
        }
        ui.add(
            FILTER,
            Kind::Field(self.filter.clone()),
            "Filter",
            Rect::new(x, SPACE, wide - 256.0, CONTROL),
        );
        let button = |danger| Kind::Button {
            primary: false,
            danger,
        };
        let sort = if self.by_name { "By name" } else { "By memory" };
        ui.add(
            SORT,
            button(false),
            sort,
            Rect::new(x + wide - 248.0, SPACE, 120.0, CONTROL),
        );
        let verb = match self.page {
            Page::Processes => Some("End task"),
            Page::Startup => Some("Toggle"),
            _ => None,
        };
        if let Some(verb) = verb {
            ui.add(
                ACT,
                button(true),
                verb,
                Rect::new(x + wide - 120.0, SPACE, 120.0, CONTROL),
            );
        }
        let rows = self.visible();
        let area = Rect::new(x, 48.0, wide, height - 84.0);
        self.list.build(ui, ROW, area, rows.len(), |i| {
            format!("{}    {}", rows[i].name, rows[i].detail)
        });
        ui.add(
            100,
            Kind::Label,
            &self.status,
            Rect::new(x, height - 32.0, wide, 24.0),
        );
        if let Some((_, name)) = &self.confirm {
            let r = Rect::new((width - 360.0) / 2.0, (height - 140.0) / 2.0, 360.0, 140.0);
            let title = if self.page == Page::Processes {
                "End this task?"
            } else {
                "Change startup?"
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
            detail: String::new(),
            weight,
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
        assert_eq!(s.handle(Action::Activated(TAB + 4)), Effect::Reload);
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
    fn cpu_rates() {
        assert_eq!(cpu_percent(0, 20, 10, 4), 50);
        assert_eq!(cpu_percent(5, 1, 10, 1), 0);
        assert_eq!(cpu_percent(0, 1, 0, 1), 0);
    }
}
