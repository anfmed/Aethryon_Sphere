use aethryon_ui::theme::{CONTROL, SPACE};
use aethryon_ui::{Action, Kind, List, Rect, TextBuffer, Ui};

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
        let left = (width * 0.6).max(240.0);
        let full = left - 2.0 * SPACE;
        ui.add(
            FIELD,
            Kind::Field(self.input.clone()),
            "Expression",
            Rect::new(SPACE, SPACE, full, CONTROL),
        );
        ui.add(
            2,
            Kind::Label,
            &self.message,
            Rect::new(SPACE, 44.0, full, 24.0),
        );
        let w = (full - 3.0 * SPACE) / 4.0;
        let h = ((height - 72.0) / 5.0 - SPACE).max(24.0);
        for (i, key) in KEYS.into_iter().enumerate() {
            let r = Rect::new(
                SPACE + (i % 4) as f32 * (w + SPACE),
                72.0 + (i / 4) as f32 * (h + SPACE),
                w,
                h,
            );
            ui.add(
                KEY + i as u64,
                Kind::Button {
                    primary: key == "=",
                    danger: false,
                },
                key,
                r,
            );
        }
        let area = Rect::new(left, SPACE, width - left - SPACE, height - 2.0 * SPACE);
        self.list.build(ui, ROW, area, self.history.len(), |i| {
            format!("{} = {}", self.history[i].0, self.history[i].1)
        });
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
