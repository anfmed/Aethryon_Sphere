//! Clipboard history, held in memory only and gone when the window closes.
use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Kind, List, Rect, TextBuffer, Ui};

const SEARCH: u64 = 1;
const CLEAR: u64 = 2;
const ROW: u64 = 1000;
const LIMIT: usize = 100;
const MAX_BYTES: usize = 100_000;

#[derive(Default)]
pub struct History {
    /// Newest first.
    items: Vec<String>,
    query: TextBuffer,
    list: List,
    pub status: String,
}

impl History {
    pub fn add(&mut self, text: String) {
        if text.trim().is_empty() || text.len() > MAX_BYTES {
            return;
        }
        self.items.retain(|i| *i != text);
        self.items.insert(0, text);
        self.items.truncate(LIMIT);
    }

    fn visible(&self) -> Vec<&String> {
        let q = self.query.text().to_lowercase();
        self.items
            .iter()
            .filter(|i| i.to_lowercase().contains(&q))
            .collect()
    }

    pub fn scroll(&mut self, steps: i32) {
        let n = self.visible().len();
        self.list.scroll(steps, n);
    }

    /// Returns text to put back on the clipboard.
    pub fn handle(&mut self, action: Action) -> Option<String> {
        match action {
            Action::Edited(SEARCH, t) => {
                self.query = t;
                self.list.reset();
            }
            Action::Activated(CLEAR) => {
                self.items.clear();
                self.status = "History cleared".into();
            }
            Action::Activated(id) => {
                let visible = self.visible();
                let chosen = List::index(ROW, id, visible.len()).map(|i| visible[i].clone());
                if chosen.is_some() {
                    self.status = "Copied again".into();
                }
                return chosen;
            }
            _ => {}
        }
        None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let full = width - 2.0 * SPACE;
        ui.add(
            SEARCH,
            Kind::Field(self.query.clone()),
            "Search history",
            Rect::new(SPACE, SPACE, full - 80.0, CONTROL),
        );
        let clear = Kind::Button {
            primary: false,
            danger: true,
        };
        ui.add(
            CLEAR,
            clear,
            "Clear",
            Rect::new(width - 80.0, SPACE, 72.0, CONTROL),
        );
        let items = self.visible();
        let area = Rect::new(SPACE, 48.0, full, height - 84.0);
        self.list.build(ui, ROW, area, items.len(), |i| {
            items[i]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(120)
                .collect()
        });
        let note = if self.status.is_empty() {
            "Text copied while this window is open. Nothing is saved to disk."
        } else {
            &self.status
        };
        ui.add(
            3,
            Kind::Label,
            note,
            Rect::new(SPACE, height - 28.0, full, 22.0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_repeats_and_bounded() {
        let mut h = History::default();
        for i in 0..150 {
            h.add(i.to_string());
        }
        h.add("120".into());
        h.add("  ".into());
        assert_eq!((h.items.len(), h.items[0].as_str()), (LIMIT, "120"));
        assert_eq!(h.handle(Action::Activated(ROW + 1)), Some("149".into()));
        h.handle(Action::Activated(CLEAR));
        assert!(h.items.is_empty());
    }
}
