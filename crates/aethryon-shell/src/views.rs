//! Layout of the bar and the launcher.
use aethryon_ui::theme::{SPACE, Tint};
use aethryon_ui::{Action, Icon, Kind, List, Rect, TextBuffer, Ui};

use crate::model::{Shortcut, rank};

pub const START: u64 = 1;
pub const FILES: u64 = 2;
pub const SYSTEM: u64 = 3;
pub const EXIT: u64 = 4;
pub const PANEL: u64 = 5;
pub const DESK: u64 = 6; // ..9
const SEARCH: u64 = 10;
const COLUMNS: usize = 5;
pub const WINDOW: u64 = 1000;

pub fn bar(
    ui: &mut Ui,
    titles: &[String],
    active: Option<usize>,
    clock: &str,
    desk: usize,
    width: f32,
) {
    let y = 8.0;
    let start = Kind::Button {
        primary: true,
        danger: false,
    };
    ui.add(START, start, "Start", Rect::new(10.0, y, 72.0, 34.0));
    let tool = |icon| Kind::Tool { icon, text: false };
    ui.add(
        FILES,
        tool(Icon::Folder),
        "Files",
        Rect::new(88.0, y, 36.0, 34.0),
    );
    ui.add(
        SYSTEM,
        tool(Icon::Cpu),
        "System",
        Rect::new(126.0, y, 36.0, 34.0),
    );
    ui.add(
        EXIT,
        tool(Icon::Power),
        "Exit",
        Rect::new(width - 46.0, y, 36.0, 34.0),
    );
    ui.add(
        PANEL,
        Kind::Item { selected: false },
        clock,
        Rect::new(width - 150.0, y, 100.0, 34.0),
    );
    for i in 0..4 {
        let r = Rect::new(width - 278.0 + i as f32 * 30.0, y, 28.0, 34.0);
        ui.add(
            DESK + i as u64,
            Kind::Item {
                selected: desk == i,
            },
            &(i + 1).to_string(),
            r,
        );
    }
    let space = (width - 170.0 - 286.0).max(0.0);
    let each = (space / titles.len().max(1) as f32).min(180.0);
    // Window buttons sit in the middle, like a dock.
    let left = 170.0 + (space - each * titles.len() as f32) / 2.0;
    for (i, title) in titles.iter().enumerate() {
        let r = Rect::new(left + i as f32 * each, y, (each - 4.0).max(1.0), 34.0);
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

/// A matching symbol for well-known names; a generic grid otherwise.
fn glyph(name: &str) -> Icon {
    let name = name.to_lowercase();
    let known = [
        ("files", Icon::Folder),
        ("explorer", Icon::Folder),
        ("system", Icon::Cpu),
        ("calculator", Icon::Calc),
        ("notepad", Icon::Note),
        ("terminal", Icon::Terminal),
        ("powershell", Icon::Terminal),
        ("command prompt", Icon::Terminal),
        ("settings", Icon::Gear),
        ("photos", Icon::Image),
        ("paint", Icon::Rename),
        ("camera", Icon::Eye),
        ("snipping", Icon::Cut),
        ("screenshot", Icon::Cut),
        ("clipboard", Icon::Paste),
        ("emoji", Icon::Info),
        ("media", Icon::Video),
        ("music", Icon::Music),
    ];
    known
        .iter()
        .find(|k| name.contains(k.0))
        .map_or(Icon::Grid, |k| k.1)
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
        self.list.scroll(steps.signum() * COLUMNS as i32, n);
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
        let search = (width - 160.0).clamp(200.0, 460.0);
        let field = Rect::new((width - search) / 2.0, 12.0, search, 40.0);
        ui.add(
            SEARCH,
            Kind::Field(self.query.clone()),
            "Search applications",
            field,
        );
        let hits = rank(&self.apps, self.query.text());
        let w = (width - 2.0 * SPACE) / COLUMNS as f32;
        let rows = ((height - 72.0) / 96.0).max(1.0) as usize;
        let first = self.list.offset.min(hits.len().saturating_sub(1)) / COLUMNS * COLUMNS;
        for (n, (i, app)) in hits
            .iter()
            .enumerate()
            .skip(first)
            .take(rows * COLUMNS)
            .enumerate()
        {
            let r = Rect::new(
                SPACE + (n % COLUMNS) as f32 * w,
                68.0 + (n / COLUMNS) as f32 * 96.0,
                w - 4.0,
                92.0,
            );
            let tint = [Tint::Mint, Tint::Violet, Tint::Amber, Tint::Sky, Tint::Rose][i % 5];
            ui.add(
                WINDOW + i as u64,
                Kind::Tile {
                    icon: glyph(&app.name),
                    tint,
                },
                &app.name,
                r,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_windows_stay_on_the_bar_and_enter_launches() {
        let titles: Vec<String> = (0..40).map(|i| i.to_string()).collect();
        let mut ui = Ui::default();
        bar(&mut ui, &titles, None, "12:00", 0, 800.0);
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

        let l = Launcher {
            apps: [
                "Aethryon Files",
                "Aethryon System",
                "Aethryon Calculator",
                "Aethryon Notepad",
                "Microsoft Edge",
                "Paint",
                "Photos",
                "Settings",
                "Terminal",
                "Calendar",
                "Camera",
                "Snipping Tool",
            ]
            .iter()
            .map(|n| Shortcut {
                name: (*n).into(),
                path: Default::default(),
            })
            .collect(),
            ..Launcher::default()
        };
        l.build(&mut ui, 640.0, 480.0);
        ui.frame("Start", 640.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 640.0, 520.0);
        std::fs::write(
            format!("{out}/start.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}

#[cfg(test)]
mod dock_preview {
    use super::*;

    #[test]
    #[ignore = "needs PREVIEW_DIR"]
    fn dump() {
        let Ok(out) = std::env::var("PREVIEW_DIR") else {
            return;
        };
        let mut ui = Ui::default();
        let titles: Vec<String> = ["Projects - Files", "Microsoft Edge", "notes.md - Notepad"]
            .map(String::from)
            .into();
        bar(&mut ui, &titles, Some(0), "24/12  12:35", 0, 1040.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 1040.0, 50.0);
        std::fs::write(
            format!("{out}/dock.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
