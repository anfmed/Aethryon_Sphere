//! Paged list: only the visible rows become widgets.
use crate::theme::CONTROL;
use crate::{Kind, Rect, Ui};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct List {
    pub offset: usize,
    pub selected: Option<usize>,
}

impl List {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn scroll(&mut self, steps: i32, length: usize) {
        let to = self.offset.saturating_add_signed(steps as isize);
        self.offset = to.min(length.saturating_sub(1));
    }

    /// Adds rows with ids `base + index` inside `area`.
    pub fn build(
        &self,
        ui: &mut Ui,
        base: u64,
        area: Rect,
        length: usize,
        text: impl Fn(usize) -> String,
    ) {
        let rows = (area.h / CONTROL).max(0.0) as usize;
        let offset = self.offset.min(length.saturating_sub(rows));
        for (row, i) in (offset..length).take(rows).enumerate() {
            let r = Rect::new(area.x, area.y + row as f32 * CONTROL, area.w, CONTROL);
            let kind = Kind::Item {
                selected: self.selected == Some(i),
            };
            ui.add(base + i as u64, kind, &text(i), r);
        }
    }

    /// The row index for a widget id created by [`List::build`].
    pub fn index(base: u64, id: u64, length: usize) -> Option<usize> {
        let i = usize::try_from(id.checked_sub(base)?).ok()?;
        (i < length).then_some(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_one_page_and_clamps() {
        let mut list = List::default();
        list.scroll(500, 100);
        let mut ui = Ui::default();
        list.build(&mut ui, 1000, Rect::new(0.0, 0.0, 100.0, 320.0), 100, |i| {
            i.to_string()
        });
        assert_eq!((ui.widgets.len(), ui.widgets[0].id), (10, 1090));
        list.scroll(-500, 100);
        assert_eq!(list.offset, 0);
        assert_eq!(List::index(1000, 1099, 100), Some(99));
        assert_eq!(List::index(1000, 1100, 100), None);
    }
}
