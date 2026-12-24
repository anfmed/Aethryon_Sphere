use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, KeyStyle, Kind, List, Rect, TextBuffer, Ui};

use crate::eval::{evaluate, show};

const FIELD: u64 = 1;
const KEY: u64 = 100;
const ROW: u64 = 1000;
const KEYS: [&str; 20] = [
    "C", "(", ")", "%", "7", "8", "9", "÷", "4", "5", "6", "×", "1", "2", "3", "-", "0", ".", "=",
    "+",
];
const HISTORY: usize = 100;

#[derive(Default)]
pub struct Calculator {
    input: TextBuffer,
    /// Newest first, as (expression, result).
    history: Vec<(String, String)>,
    list: List,
    message: String,
}

impl Calculator {
    pub fn clear(&mut self) {
        self.input = TextBuffer::default();
        self.message.clear();
    }

    pub fn scroll(&mut self, steps: i32) {
        self.list.scroll(steps, self.history.len());
    }

    fn equals(&mut self) {
        let text = self.input.text().to_string();
        match evaluate(&text) {
            Ok(v) => {
                let result = show(v);
                self.input = TextBuffer::new(&result);
                self.message.clear();
                self.history.insert(0, (text, result));
                self.history.truncate(HISTORY);
                self.list.reset();
            }
            Err(e) => self.message = e.into(),
        }
    }

    pub fn handle(&mut self, action: Action) {
        match action {
            Action::Edited(FIELD, text) => self.input = text,
            Action::Activated(FIELD) => self.equals(),
            Action::Activated(id) => {
                if let Some(i) = List::index(KEY, id, KEYS.len()) {
                    match KEYS[i] {
                        "C" => self.clear(),
                        "=" => self.equals(),
                        key => self.input.insert(key),
                    }
                } else if let Some(i) = List::index(ROW, id, self.history.len()) {
                    self.input = TextBuffer::new(&self.history[i].1);
                }
            }
            _ => {}
        }
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let left = if width >= 480.0 { width - 200.0 } else { width };
        let full = left - 2.0 * SPACE;
        let text = self.input.text();
        let result = if !self.message.is_empty() {
            self.message.clone()
        } else {
            evaluate(text).map_or_else(|_| "0".into(), show)
        };
        let previous = self
            .history
            .first()
            .map_or(String::new(), |h| format!("{} = {}", h.0, h.1));
        ui.add(
            2,
            Kind::Display(previous),
            &result,
            Rect::new(SPACE, 4.0, full, 84.0),
        );
        ui.add(
            FIELD,
            Kind::Field(self.input.clone()),
            "Type an expression",
            Rect::new(SPACE, 96.0, full, CONTROL),
        );
        let w = (full - 3.0 * 6.0) / 4.0;
        let h = ((height - 136.0 - SPACE) / 5.0 - 6.0).max(24.0);
        for (i, key) in KEYS.into_iter().enumerate() {
            let r = Rect::new(
                SPACE + (i % 4) as f32 * (w + 6.0),
                136.0 + (i / 4) as f32 * (h + 6.0),
                w,
                h,
            );
            let style = match key {
                "=" => KeyStyle::Equals,
                "C" => KeyStyle::Clear,
                "(" | ")" | "%" | "÷" | "×" | "-" | "+" => KeyStyle::Operator,
                _ => KeyStyle::Digit,
            };
            ui.add(KEY + i as u64, Kind::Key(style), key, r);
        }
        if width >= 480.0 {
            let card = Rect::new(left, 4.0, width - left - SPACE, height - 12.0);
            ui.add(3, Kind::Card, "History", card);
            let area = Rect::new(card.x + 6.0, card.y + 40.0, card.w - 12.0, card.h - 48.0);
            self.list.build(ui, ROW, area, self.history.len(), |i| {
                format!("{} = {}", self.history[i].0, self.history[i].1)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_compute_and_history_can_be_reused() {
        let mut c = Calculator::default();
        for key in ["7", "×", "6", "="] {
            let i = KEYS.iter().position(|&k| k == key).unwrap() as u64;
            c.handle(Action::Activated(KEY + i));
        }
        assert_eq!(c.input.text(), "42");
        c.clear();
        c.handle(Action::Activated(ROW));
        assert_eq!(c.input.text(), "42");
        c.handle(Action::Edited(FIELD, TextBuffer::new("1/0")));
        c.handle(Action::Activated(FIELD));
        assert_eq!(
            (c.message.as_str(), c.history.len()),
            ("cannot divide by zero", 1)
        );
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

        let mut c = Calculator::default();
        for e in ["200+10%", "1280*0.2"] {
            c.handle(Action::Edited(FIELD, TextBuffer::new(e)));
            c.handle(Action::Activated(FIELD));
        }
        c.build(&mut ui, 600.0, 500.0);
        ui.frame("Aethryon Calculator", 600.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 600.0, 540.0);
        std::fs::write(
            format!("{out}/calc.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
