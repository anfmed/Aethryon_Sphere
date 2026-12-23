//! Text being edited. Offsets are bytes on character boundaries; line ends are `\n`
//! in memory and restored to the file's convention when saved.
use aethryon_core::text_file::{self, Encoding};

#[derive(Debug, Clone)]
struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    /// Revision after this edit.
    revision: u64,
    /// Edits sharing a group are undone together.
    group: u64,
}

#[derive(Debug, Default)]
pub struct Document {
    text: String,
    pub caret: usize,
    pub anchor: usize,
    pub encoding: Encoding,
    pub crlf: bool,
    pub mixed_endings: bool,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    revisions: u64,
    saved: u64,
}

impl Document {
    pub fn new() -> Self {
        Self {
            crlf: true,
            ..Self::default()
        }
    }

    pub fn load(bytes: &[u8]) -> aethryon_core::Result<Self> {
        let (raw, encoding) = text_file::decode(bytes)?;
        let crlf_count = raw.matches("\r\n").count();
        let lf_count = raw.matches('\n').count();
        Ok(Self {
            text: raw.replace("\r\n", "\n"),
            encoding,
            crlf: crlf_count > 0,
            mixed_endings: crlf_count > 0 && crlf_count != lf_count,
            ..Self::default()
        })
    }

    pub fn bytes(&self) -> Vec<u8> {
        if self.crlf {
            text_file::encode(&self.text.replace('\n', "\r\n"), self.encoding)
        } else {
            text_file::encode(&self.text, self.encoding)
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn revision(&self) -> u64 {
        self.undo.last().map_or(0, |e| e.revision)
    }

    pub fn dirty(&self) -> bool {
        self.revision() != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.revision();
        self.mixed_endings = false;
    }

    pub fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> &str {
        let (a, b) = self.range();
        &self.text[a..b]
    }

    fn change(&mut self, from: usize, to: usize, with: &str, group: Option<u64>) {
        if from == to && with.is_empty() {
            return;
        }
        let removed = self.text[from..to].to_string();
        self.text.replace_range(from..to, with);
        self.caret = from + with.len();
        self.anchor = self.caret;
        self.redo.clear();
        self.revisions += 1;
        let revision = self.revisions;
        // Join ordinary typing into one undo step, but never across a save.
        let typing = group.is_none()
            && removed.is_empty()
            && with.chars().count() == 1
            && with != "\n"
            && self.revision() != self.saved;
        if typing
            && let Some(last) = self.undo.last_mut()
            && last.removed.is_empty()
            && last.at + last.inserted.len() == from
            && !last.inserted.ends_with([' ', '\n'])
        {
            last.inserted.push_str(with);
            last.revision = revision;
            return;
        }
        let group = group.unwrap_or(revision);
        self.undo.push(Edit {
            at: from,
            removed,
            inserted: with.into(),
            revision,
            group,
        });
    }

    /// Replaces the selection.
    pub fn insert(&mut self, s: &str) {
        let clean: String = s
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .chars()
            .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
            .collect();
        let (a, b) = self.range();
        self.change(a, b, &clean, None);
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
        let (mut a, mut b) = self.range();
        if a == b {
            if forward {
                b = self.next(b);
            } else {
                a = self.previous(a);
            }
        }
        self.change(a, b, "", None);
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

    pub fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }

    pub fn line_end(&self, at: usize) -> usize {
        self.text[at..]
            .find('\n')
            .map_or(self.text.len(), |i| at + i)
    }

    /// Zero-based line and column (in characters) of the caret.
    pub fn position(&self) -> (usize, usize) {
        let line = self.text[..self.caret].matches('\n').count();
        (
            line,
            self.text[self.line_start(self.caret)..self.caret]
                .chars()
                .count(),
        )
    }

    fn column(&self, start: usize, column: usize) -> usize {
        let line = &self.text[start..self.line_end(start)];
        start
            + line
                .char_indices()
                .nth(column)
                .map_or(line.len(), |(i, _)| i)
    }

    pub fn left_right(&mut self, forward: bool, extend: bool) {
        let at = if forward {
            self.next(self.caret)
        } else {
            self.previous(self.caret)
        };
        self.place(at, extend);
    }

    pub fn up_down(&mut self, down: bool, extend: bool) {
        let (_, column) = self.position();
        let start = self.line_start(self.caret);
        let to = if down {
            let end = self.line_end(self.caret);
            if end == self.text.len() {
                end
            } else {
                self.column(end + 1, column)
            }
        } else if start == 0 {
            0
        } else {
            self.column(self.line_start(start - 1), column)
        };
        self.place(to, extend);
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }

    pub fn undo(&mut self) {
        let Some(group) = self.undo.last().map(|e| e.group) else {
            return;
        };
        while self.undo.last().is_some_and(|e| e.group == group) {
            let Some(e) = self.undo.pop() else { break };
            self.text
                .replace_range(e.at..e.at + e.inserted.len(), &e.removed);
            self.place(e.at + e.removed.len(), false);
            self.redo.push(e);
        }
    }

    pub fn redo(&mut self) {
        let Some(group) = self.redo.last().map(|e| e.group) else {
            return;
        };
        while self.redo.last().is_some_and(|e| e.group == group) {
            let Some(e) = self.redo.pop() else { break };
            self.text
                .replace_range(e.at..e.at + e.removed.len(), &e.inserted);
            self.place(e.at + e.inserted.len(), false);
            self.undo.push(e);
        }
    }

    /// Selects the next match after the selection, wrapping. ASCII case is ignored.
    pub fn find(&mut self, query: &str) -> bool {
        if query.is_empty() {
            return false;
        }
        let haystack = self.text.to_ascii_lowercase();
        let needle = query.to_ascii_lowercase();
        let from = self.range().1;
        let found = haystack[from..]
            .find(&needle)
            .map(|i| i + from)
            .or_else(|| haystack.find(&needle));
        if let Some(at) = found {
            self.anchor = at;
            self.caret = at + needle.len();
        }
        found.is_some()
    }

    /// Replaces the selection if it is a match, then finds the next one.
    pub fn replace(&mut self, query: &str, with: &str) -> bool {
        if !query.is_empty() && self.selected().eq_ignore_ascii_case(query) {
            let (a, b) = self.range();
            self.change(a, b, with, Some(self.revisions + 1));
        }
        self.find(query)
    }

    /// Replaces every match as one undo step and returns how many.
    pub fn replace_all(&mut self, query: &str, with: &str) -> usize {
        if query.is_empty() {
            return 0;
        }
        let haystack = self.text.to_ascii_lowercase();
        let needle = query.to_ascii_lowercase();
        let matches: Vec<usize> = haystack.match_indices(&needle).map(|m| m.0).collect();
        let group = self.revisions + 1;
        // Back to front, so earlier offsets stay valid.
        for &at in matches.iter().rev() {
            self.change(at, at + needle.len(), with, Some(group));
        }
        matches.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(s: &str) -> Document {
        let mut d = Document::new();
        for c in s.chars() {
            d.insert(&c.to_string());
        }
        d
    }

    #[test]
    fn typing_undoes_by_word_and_redo_restores() {
        let mut d = typed("ab cd");
        d.undo();
        assert_eq!(d.text(), "ab ");
        d.undo();
        assert_eq!(d.text(), "");
        d.redo();
        d.redo();
        assert_eq!(d.text(), "ab cd");
    }

    #[test]
    fn save_point_tracks_dirtiness_through_undo() {
        let mut d = typed("a");
        d.mark_saved();
        d.insert("b");
        assert!(d.dirty());
        d.undo();
        assert!(!d.dirty());
    }

    #[test]
    fn keeps_encoding_and_line_endings() {
        let bytes = text_file::encode("এক\r\ntwo\r\n", Encoding::Utf16Le);
        let d = Document::load(&bytes).unwrap();
        assert_eq!(
            (d.text(), d.crlf, d.mixed_endings),
            ("এক\ntwo\n", true, false)
        );
        assert_eq!(d.bytes(), bytes);
        assert!(Document::load(b"a\r\nb\n").unwrap().mixed_endings);
    }

    #[test]
    fn replace_all_is_one_step() {
        let mut d = Document::load("Cat cat CAT".as_bytes()).unwrap();
        assert_eq!(d.replace_all("cat", "dog"), 3);
        assert_eq!(d.text(), "dog dog dog");
        d.undo();
        assert_eq!(d.text(), "Cat cat CAT");
        assert!(d.find("cat") && d.replace("cat", "x"));
        assert_eq!(d.text(), "x cat CAT");
    }

    #[test]
    fn vertical_movement_keeps_the_column() {
        let mut d = Document::load("abcd\nবা\nwxyz".as_bytes()).unwrap();
        d.place(3, false);
        d.up_down(true, false);
        assert_eq!(d.position(), (1, 2));
        d.up_down(true, false);
        assert_eq!(d.position(), (2, 2));
        d.up_down(false, true);
        assert!(!d.selected().is_empty());
    }
}
