//! Single-line editing. Offsets are bytes and always on character boundaries.

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TextBuffer {
    text: String,
    caret: usize,
    anchor: usize,
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            caret: text.len(),
            anchor: text.len(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> &str {
        let (a, b) = self.range();
        &self.text[a..b]
    }

    /// Replaces the selection; control characters are dropped.
    pub fn insert(&mut self, s: &str) {
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        let (a, b) = self.range();
        self.text.replace_range(a..b, &clean);
        self.caret = a + clean.len();
        self.anchor = self.caret;
    }

    fn previous(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }

    pub fn delete(&mut self, forward: bool) {
        if self.caret == self.anchor {
            self.anchor = if forward {
                self.next(self.caret)
            } else {
                self.previous(self.caret)
            };
        }
        self.insert("");
    }

    pub fn place(&mut self, at: usize, extend: bool) {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        self.caret = at;
        if !extend {
            self.anchor = at;
        }
    }

    pub fn step(&mut self, forward: bool, extend: bool) {
        let at = if forward {
            self.next(self.caret)
        } else {
            self.previous(self.caret)
        };
        self.place(at, extend);
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_bangla_without_splitting_characters() {
        let mut t = TextBuffer::new("বাংলা");
        t.delete(false);
        assert_eq!(t.text(), "বাংল");
        t.place(1, false);
        assert_eq!(t.caret(), 0);
        t.delete(true);
        assert_eq!(t.text(), "াংল");
    }

    #[test]
    fn selection_is_replaced() {
        let mut t = TextBuffer::new("hello");
        t.select_all();
        t.insert("a\r\nb");
        assert_eq!((t.text(), t.caret()), ("ab", 2));
        t.step(false, true);
        assert_eq!(t.selected(), "b");
    }
}
