//! A small VT screen: enough for cmd and PowerShell. Colours are not shown yet.
use aethryon_ui::{Action, EditorLine, EditorView, Key, Kind, LINE, Rect, Ui};

const SCREEN: u64 = 1;
const SCROLLBACK: usize = 2000;

#[derive(Default)]
enum State {
    #[default]
    Text,
    Escape,
    /// Parameters of a control sequence.
    Csi(String),
    /// Title and similar strings, ended by BEL or ESC \.
    Osc(bool),
    /// One byte of a two-byte sequence to skip.
    Skip,
}

pub struct Screen {
    history: Vec<String>,
    lines: Vec<Vec<char>>,
    pub columns: usize,
    pub rows: usize,
    x: usize,
    y: usize,
    state: State,
    /// Bytes of an unfinished UTF-8 character.
    partial: Vec<u8>,
    /// Lines scrolled up from the bottom.
    back: usize,
}

impl Screen {
    pub fn new(columns: usize, rows: usize) -> Self {
        let (columns, rows) = (columns.max(10), rows.max(2));
        Self {
            history: Vec::new(),
            lines: vec![Vec::new(); rows],
            columns,
            rows,
            x: 0,
            y: 0,
            state: State::Text,
            partial: Vec::new(),
            back: 0,
        }
    }

    pub fn resize(&mut self, columns: usize, rows: usize) {
        let (columns, rows) = (columns.max(10), rows.max(2));
        while self.lines.len() > rows
            && self.lines.last().is_some_and(Vec::is_empty)
            && self.y < self.lines.len() - 1
        {
            self.lines.pop();
        }
        while self.lines.len() > rows {
            self.scroll_off();
            self.y = self.y.saturating_sub(1);
        }
        self.lines.resize(rows, Vec::new());
        (self.columns, self.rows) = (columns, rows);
        self.x = self.x.min(columns - 1);
        self.y = self.y.min(rows - 1);
    }

    fn scroll_off(&mut self) {
        let line: String = self.lines.remove(0).into_iter().collect();
        self.history.push(line);
        if self.history.len() > SCROLLBACK {
            self.history.remove(0);
        }
    }

    fn line_feed(&mut self) {
        if self.y + 1 < self.rows {
            self.y += 1;
        } else {
            self.scroll_off();
            self.lines.push(Vec::new());
        }
    }

    fn put(&mut self, c: char) {
        if self.x >= self.columns {
            self.x = 0;
            self.line_feed();
        }
        let line = &mut self.lines[self.y];
        if line.len() <= self.x {
            line.resize(self.x + 1, ' ');
        }
        line[self.x] = c;
        self.x += 1;
    }

    fn control(&mut self, parameters: &str, command: char) {
        let private = parameters.starts_with('?');
        let numbers: Vec<usize> = parameters
            .trim_start_matches('?')
            .split(';')
            .map(|n| n.parse().unwrap_or(0))
            .collect();
        let first = numbers.first().copied().unwrap_or(0);
        let count = first.clamp(1, 1000);
        if private {
            return;
        }
        match command {
            'A' => self.y = self.y.saturating_sub(count),
            'B' => self.y = (self.y + count).min(self.rows - 1),
            'C' => self.x = (self.x + count).min(self.columns - 1),
            'D' => self.x = self.x.saturating_sub(count),
            'G' => self.x = (count - 1).min(self.columns - 1),
            'd' => self.y = (count - 1).min(self.rows - 1),
            'H' | 'f' => {
                self.y = (count - 1).min(self.rows - 1);
                self.x = (numbers.get(1).copied().unwrap_or(1).max(1) - 1).min(self.columns - 1);
            }
            'J' => {
                if first == 2 || first == 3 {
                    self.lines.iter_mut().for_each(Vec::clear);
                } else if first == 0 {
                    self.lines[self.y].truncate(self.x);
                    self.lines[self.y + 1..].iter_mut().for_each(Vec::clear);
                }
                if first == 3 {
                    self.history.clear();
                }
            }
            'K' => match first {
                0 => self.lines[self.y].truncate(self.x),
                1 => {
                    let end = (self.x + 1).min(self.lines[self.y].len());
                    self.lines[self.y][..end].fill(' ');
                }
                _ => self.lines[self.y].clear(),
            },
            'X' => {
                let end = (self.x + count).min(self.lines[self.y].len());
                if self.x < end {
                    self.lines[self.y][self.x..end].fill(' ');
                }
            }
            'P' => {
                let end = (self.x + count).min(self.lines[self.y].len());
                if self.x < end {
                    self.lines[self.y].drain(self.x..end);
                }
            }
            '@' if self.x < self.lines[self.y].len() => {
                for _ in 0..count.min(self.columns) {
                    self.lines[self.y].insert(self.x, ' ');
                }
                self.lines[self.y].truncate(self.columns);
            }
            _ => {}
        }
    }

    fn character(&mut self, c: char) {
        match std::mem::take(&mut self.state) {
            State::Text => match c {
                '\u{1b}' => self.state = State::Escape,
                '\r' => self.x = 0,
                '\n' => self.line_feed(),
                '\u{8}' => self.x = self.x.saturating_sub(1),
                '\t' => self.x = ((self.x / 8 + 1) * 8).min(self.columns - 1),
                c if !c.is_control() => self.put(c),
                _ => {}
            },
            State::Escape => match c {
                '[' => self.state = State::Csi(String::new()),
                ']' => self.state = State::Osc(false),
                '(' | ')' => self.state = State::Skip,
                _ => {}
            },
            State::Csi(mut p) => {
                if ('@'..='~').contains(&c) {
                    self.control(&p, c);
                } else if p.len() < 64 {
                    p.push(c);
                    self.state = State::Csi(p);
                }
            }
            State::Osc(escaped) => {
                if c != '\u{7}' && !(escaped && c == '\\') {
                    self.state = State::Osc(c == '\u{1b}');
                }
            }
            State::Skip => {}
        }
    }

    pub fn feed(&mut self, data: &[u8]) {
        self.partial.extend_from_slice(data);
        let bytes = std::mem::take(&mut self.partial);
        let mut rest = bytes.as_slice();
        loop {
            let (valid, bad) = match std::str::from_utf8(rest) {
                Ok(text) => (text, None),
                Err(e) => (
                    std::str::from_utf8(&rest[..e.valid_up_to()]).unwrap_or(""),
                    Some(e),
                ),
            };
            valid.chars().for_each(|c| self.character(c));
            let Some(error) = bad else { break };
            rest = &rest[error.valid_up_to()..];
            match error.error_len() {
                Some(n) => {
                    self.character('\u{fffd}');
                    rest = &rest[n..];
                }
                None => {
                    self.partial = rest.to_vec();
                    break;
                }
            }
        }
    }

    pub fn scroll(&mut self, steps: i32) {
        // Positive steps move towards the newest output.
        self.back = self
            .back
            .saturating_add_signed(-steps as isize)
            .min(self.history.len());
    }

    pub fn text(&self, row: usize) -> String {
        self.lines
            .get(row)
            .map_or(String::new(), |l| l.iter().collect())
    }

    fn view(&self) -> EditorView {
        let start = self.history.len() - self.back.min(self.history.len());
        let lines = (start..start + self.rows)
            .map(|i| {
                let text = self
                    .history
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| self.text(i - self.history.len()));
                let caret = (i == self.history.len() + self.y).then(|| {
                    text.char_indices()
                        .nth(self.x)
                        .map_or(text.len(), |(b, _)| b)
                });
                EditorLine {
                    text,
                    caret,
                    marked: (0, 0),
                }
            })
            .collect();
        EditorView {
            lines,
            selected: String::new(),
        }
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        ui.focus.get_or_insert(SCREEN);
        let area = Rect::new(6.0, 2.0, width - 12.0, height - 8.0);
        ui.add(
            SCREEN,
            Kind::Editor(Box::new(self.view())),
            "Terminal",
            area,
        );
    }

    /// The window size in characters for a content area.
    pub fn fit(width: f32, height: f32) -> (usize, usize) {
        (
            ((width - 28.0) / 7.7).max(10.0) as usize,
            ((height - 16.0) / LINE).max(2.0) as usize,
        )
    }

    /// Bytes to send to the program.
    pub fn input(&mut self, action: Action) -> Option<Vec<u8>> {
        let bytes: Vec<u8> = match action {
            Action::Typed(SCREEN, s) => s.replace("\r\n", "\r").replace('\n', "\r").into_bytes(),
            Action::Key(SCREEN, key, _) => match key {
                Key::Enter => b"\r".to_vec(),
                Key::Backspace => vec![0x7f],
                Key::Delete => b"\x1b[3~".to_vec(),
                Key::Up => b"\x1b[A".to_vec(),
                Key::Down => b"\x1b[B".to_vec(),
                Key::Right => b"\x1b[C".to_vec(),
                Key::Left => b"\x1b[D".to_vec(),
                Key::Home => b"\x1b[H".to_vec(),
                Key::End => b"\x1b[F".to_vec(),
                Key::Escape => vec![0x1b],
                Key::SelectAll => vec![1],
                Key::Space | Key::Tab => return None,
            },
            _ => return None,
        };
        self.back = 0;
        Some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cursor_erase_and_scrollback() {
        let mut s = Screen::new(20, 3);
        s.feed(b"\x1b]0;title\x07\x1b[32mhello\x1b[0m\r\nworld\x1b[1;1HJ\x1b[2;3H\x1b[K");
        assert_eq!((s.text(0).as_str(), s.text(1).as_str()), ("Jello", "wo"));
        s.feed(b"\x1b[3;1Ha\r\nb\r\nc");
        assert_eq!(s.history.len(), 2);
        s.scroll(-10);
        assert_eq!(s.view().lines[0].text, "Jello");
    }

    #[test]
    fn utf8_split_across_reads_and_keys() {
        let mut s = Screen::new(20, 3);
        let bytes = "বা✓".as_bytes();
        for b in bytes {
            s.feed(&[*b]);
        }
        assert_eq!(s.text(0), "বা✓");
        assert_eq!(
            s.input(Action::Key(SCREEN, Key::Up, false)),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            s.input(Action::Typed(SCREEN, "a\nb".into())),
            Some(b"a\rb".to_vec())
        );
    }
}
