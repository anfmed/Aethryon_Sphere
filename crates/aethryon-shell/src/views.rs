//! Layout of the bar and the launcher.
use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Kind, List, Rect, TextBuffer, Ui};

use crate::model::{Shortcut, rank};

pub const START: u64 = 1;
pub const FILES: u64 = 2;
pub const SYSTEM: u64 = 3;
pub const EXIT: u64 = 4;
const SEARCH: u64 = 10;
pub const WINDOW: u64 = 1000;

pub fn bar(ui: &mut Ui, titles: &[String], active: Option<usize>, clock: &str, width: f32) {
    let button = Kind::Button {
        primary: false,
        danger: false,
    };
    let y = 6.0;
    let primary = Kind::Button {
        primary: true,
        danger: false,
    };
    ui.add(START, primary, "Start", Rect::new(SPACE, y, 72.0, CONTROL));
    ui.add(
        FILES,
        button.clone(),
        "Files",
        Rect::new(88.0, y, 56.0, CONTROL),
    );
    ui.add(
        SYSTEM,
        button.clone(),
        "System",
        Rect::new(152.0, y, 72.0, CONTROL),
    );
    ui.add(
        EXIT,
        button,
        "Exit",
        Rect::new(width - 56.0, y, 48.0, CONTROL),
    );
    ui.add(
        100,
        Kind::Label,
        clock,
        Rect::new(width - 184.0, y, 120.0, CONTROL),
    );
    let space = width - 232.0 - 192.0;
    let each = (space / titles.len().max(1) as f32).min(180.0);
    for (i, title) in titles.iter().enumerate() {
        let r = Rect::new(232.0 + i as f32 * each, y, (each - 4.0).max(1.0), CONTROL);
        ui.add(
            WINDOW + i as u64,
            Kind::Item {
                selected: active == Some(i),
            },
            title,
            r,
        );
    }
}

#[derive(Default)]
pub struct Launcher {
    pub apps: Vec<Shortcut>,
    query: TextBuffer,
    list: List,
}

impl Launcher {
    pub fn scroll(&mut self, steps: i32) {
        let n = rank(&self.apps, self.query.text()).len();
        self.list.scroll(steps, n);
    }

    /// Returns the shortcut to start, if the action chose one.
    pub fn handle(&mut self, action: Action) -> Option<Shortcut> {
        match action {
            Action::Edited(SEARCH, text) => {
                self.query = text;
                self.list.reset();
                None
            }
            Action::Activated(id) => {
                let hits = rank(&self.apps, self.query.text());
                // Enter in the search box starts the best match.
                let i = if id == SEARCH {
                    Some(0)
                } else {
                    List::index(WINDOW, id, hits.len())
                };
                i.and_then(|i| hits.get(i)).map(|s| (*s).clone())
            }
            _ => None,
        }
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let full = width - 2.0 * SPACE;
        ui.add(
            SEARCH,
            Kind::Field(self.query.clone()),
            "Search applications",
            Rect::new(SPACE, SPACE, full, CONTROL),
        );
        let hits = rank(&self.apps, self.query.text());
        let area = Rect::new(SPACE, 48.0, full, height - 56.0);
        self.list
            .build(ui, WINDOW, area, hits.len(), |i| hits[i].name.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_windows_stay_on_the_bar_and_enter_launches() {
        let titles: Vec<String> = (0..40).map(|i| i.to_string()).collect();
        let mut ui = Ui::default();
        bar(&mut ui, &titles, None, "12:00", 800.0);
        assert!(ui.widgets.iter().all(|w| w.rect.x + w.rect.w <= 800.0));
        let mut l = Launcher::default();
        l.apps.push(Shortcut {
            name: "Paint".into(),
            path: "p.lnk".into(),
        });
        l.handle(Action::Edited(SEARCH, TextBuffer::new("pa")));
        assert_eq!(l.handle(Action::Activated(SEARCH)).unwrap().name, "Paint");
    }
}
