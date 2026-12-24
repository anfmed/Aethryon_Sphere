//! Four workspaces made by hiding and showing windows.

#[derive(Default)]
pub struct Desks {
    pub current: usize,
    hidden: [Vec<isize>; 4],
}

impl Desks {
    /// Moves to another desk. Returns the windows to hide and those to show.
    pub fn switch(&mut self, to: usize, open: &[isize]) -> (Vec<isize>, Vec<isize>) {
        if to == self.current || to >= self.hidden.len() {
            return (Vec::new(), Vec::new());
        }
        self.hidden[self.current] = open.to_vec();
        self.current = to;
        let show = std::mem::take(&mut self.hidden[to]);
        (open.to_vec(), show)
    }

    pub fn hidden_text(&self) -> String {
        self.hidden
            .iter()
            .flatten()
            .map(|h| format!("{h}\n"))
            .collect()
    }

    pub fn parse_hidden(text: &str) -> Vec<isize> {
        text.lines().filter_map(|l| l.parse().ok()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_return_with_their_desk() {
        let mut d = Desks::default();
        assert_eq!(d.switch(1, &[10, 11]), (vec![10, 11], vec![]));
        assert_eq!(Desks::parse_hidden(&d.hidden_text()), [10, 11]);
        assert_eq!(d.switch(0, &[20]), (vec![20], vec![10, 11]));
        assert_eq!(Desks::parse_hidden(&d.hidden_text()), [20]);
        assert_eq!(d.switch(0, &[1]), (vec![], vec![]));
    }
}
