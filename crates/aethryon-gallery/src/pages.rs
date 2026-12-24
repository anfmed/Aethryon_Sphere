//! Gallery content. Platform independent so it can be tested anywhere.
use aethryon_ui::theme::{self, CONTROL, SPACE, Theme};
use aethryon_ui::{Action, Icon, Kind, Rect, TextBuffer, Ui};

const NAV: u64 = 10; // ..12
const THEME: u64 = 20;
const APPLY: u64 = 30;
const DELETE: u64 = 31;
const DISABLED: u64 = 32;
const CHECK: u64 = 33;
const SWITCH: u64 = 34;
const RADIO: u64 = 35; // ..36
const SLIDER: u64 = 37;
const FIELD: u64 = 38;
const ITEM: u64 = 40; // ..42
const DIALOG_OPEN: u64 = 50;
const MENU_OPEN: u64 = 51;
const OK: u64 = 60;
const CANCEL: u64 = 61;
const MENU: u64 = 70; // ..72

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Dialog,
    Menu(u32, u32),
}

#[derive(Default)]
pub struct Gallery {
    pub page: u64,
    /// 0 follows Windows, 1 light, 2 dark.
    pub theme: u8,
    pub overlay: Overlay,
    check: bool,
    switch: bool,
    radio: u64,
    volume: f32,
    name: TextBuffer,
    item: u64,
    toast: Option<String>,
}

impl Gallery {
    pub fn new() -> Self {
        Self {
            volume: 0.4,
            name: TextBuffer::new("Aethryon"),
            ..Self::default()
        }
    }

    pub fn forced_theme(&self) -> Option<Theme> {
        match self.theme {
            1 => Some(theme::LIGHT),
            2 => Some(theme::DARK),
            _ => None,
        }
    }

    pub fn open_menu(&mut self, x: f32, y: f32) {
        if self.overlay != Overlay::Dialog {
            self.overlay = Overlay::Menu(x.max(0.0) as u32, y.max(0.0) as u32);
        }
    }

    /// Returns true when the user asked to quit.
    pub fn handle(&mut self, action: Action) -> bool {
        match action {
            Action::Dismiss => self.overlay = Overlay::None,
            Action::Key(..) | Action::Typed(..) | Action::Point(..) => {}
            Action::Slid(_, v) => self.volume = v,
            Action::Edited(_, b) => self.name = b,
            Action::Activated(id) => match id {
                NAV..=12 => self.page = id - NAV,
                THEME => self.theme = (self.theme + 1) % 3,
                APPLY => self.toast = Some(format!("Applied: {}", self.name.text())),
                DELETE | DIALOG_OPEN => self.overlay = Overlay::Dialog,
                CHECK => self.check = !self.check,
                SWITCH => self.switch = !self.switch,
                RADIO..=36 => self.radio = id - RADIO,
                ITEM..=42 => self.item = id - ITEM,
                MENU_OPEN => self.overlay = Overlay::Menu(200, 120),
                OK => {
                    self.overlay = Overlay::None;
                    self.toast = Some("Confirmed".into());
                }
                CANCEL => self.overlay = Overlay::None,
                72 => return true,
                MENU..=71 => {
                    self.overlay = Overlay::None;
                    self.toast = Some(format!("Menu item {}", id - MENU + 1));
                }
                _ => {}
            },
        }
        false
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let row = |y: f32, x: f32, w: f32| Rect::new(x, y, w, CONTROL);
        let button = |primary, danger| Kind::Button { primary, danger };
        ui.add(1, Kind::Heading, "Aethryon", row(12.0, 16.0, 160.0));
        let pages = [
            ("Controls", Icon::Controls),
            ("Surfaces", Icon::Surfaces),
            ("Tokens", Icon::Tokens),
        ];
        for (i, (label, icon)) in pages.into_iter().enumerate() {
            let kind = Kind::Tab {
                selected: self.page == i as u64,
                icon,
            };
            ui.add(
                NAV + i as u64,
                kind,
                label,
                row(56.0 + i as f32 * 40.0, SPACE, 168.0),
            );
        }
        let mode =
            ["Theme: Windows", "Theme: Light", "Theme: Dark"][usize::from(self.theme.min(2))];
        ui.add(
            THEME,
            button(false, false),
            mode,
            row(height - 48.0, 16.0, 152.0),
        );

        let left = 200.0;
        let wide = (width - left - 24.0).clamp(200.0, 520.0);
        let at = |n: f32| row(16.0 + n * 40.0, left, wide);
        let third = |n: f32, i: f32| row(16.0 + n * 40.0, left + i * 128.0, 120.0);
        match self.page {
            0 => {
                ui.add(100, Kind::Label, "Buttons, choices and input", at(0.0));
                ui.add(APPLY, button(true, false), "Apply", third(1.0, 0.0));
                ui.add(DELETE, button(false, true), "Delete", third(1.0, 1.0));
                ui.add(DISABLED, button(false, false), "Disabled", third(1.0, 2.0))
                    .enabled = false;
                ui.add(
                    CHECK,
                    Kind::Checkbox(self.check),
                    "Show hidden files",
                    at(2.0),
                );
                ui.add(SWITCH, Kind::Switch(self.switch), "Focus mode", at(3.0));
                ui.add(
                    RADIO,
                    Kind::Radio(self.radio == 0),
                    "Compact",
                    third(4.0, 0.0),
                );
                ui.add(
                    RADIO + 1,
                    Kind::Radio(self.radio == 1),
                    "Comfortable",
                    third(4.0, 1.0),
                );
                ui.add(SLIDER, Kind::Slider(self.volume), "Volume", at(5.0));
                ui.add(101, Kind::Progress(self.volume), "Volume level", at(6.0));
                ui.add(FIELD, Kind::Field(self.name.clone()), "Name", at(7.0));
            }
            1 => {
                ui.add(
                    102,
                    Kind::Card,
                    "Recent",
                    Rect::new(left, 16.0, wide, 168.0),
                );
                for (i, name) in ["Documents", "Pictures", "বাংলা ফাইল"].into_iter().enumerate()
                {
                    let kind = Kind::Item {
                        selected: self.item == i as u64,
                    };
                    let r = row(52.0 + i as f32 * 40.0, left + SPACE, wide - 2.0 * SPACE);
                    ui.add(ITEM + i as u64, kind, name, r);
                }
                ui.add(
                    DIALOG_OPEN,
                    button(false, false),
                    "Show dialog",
                    third(5.0, 0.0),
                );
                ui.add(
                    MENU_OPEN,
                    button(false, false),
                    "Show menu",
                    third(5.0, 1.0),
                );
            }
            _ => {
                ui.add(
                    103,
                    Kind::Label,
                    "Spacing 8, radius 6, control height 32",
                    at(0.0),
                );
                ui.add(104, Kind::Heading, "Title 22", at(1.0));
                ui.add(
                    105,
                    Kind::Label,
                    "Body 14: আমার সোনার বাংলা, 0123456789",
                    at(2.0),
                );
            }
        }
        if let Some(text) = &self.toast {
            let r = Rect::new(width - 296.0, height - 56.0, 280.0, 40.0);
            ui.add(106, Kind::Toast, text, r);
        }
        match self.overlay {
            Overlay::None => {}
            Overlay::Dialog => {
                let r = Rect::new((width - 320.0) / 2.0, (height - 140.0) / 2.0, 320.0, 140.0);
                ui.add(107, Kind::Dialog, "Confirm action", r).layer = 1;
                let y = r.y + 92.0;
                ui.add(
                    CANCEL,
                    button(false, false),
                    "Cancel",
                    row(y, r.x + 64.0, 112.0),
                )
                .layer = 1;
                ui.add(
                    OK,
                    button(true, false),
                    "Confirm",
                    row(y, r.x + 192.0, 112.0),
                )
                .layer = 1;
            }
            Overlay::Menu(x, y) => {
                let x = (x as f32).min(width - 180.0).max(0.0);
                let y = (y as f32).min(height - 110.0).max(0.0);
                ui.add(108, Kind::Card, "", Rect::new(x, y, 176.0, 108.0))
                    .layer = 1;
                for (i, name) in ["Open", "Properties", "Close gallery"]
                    .into_iter()
                    .enumerate()
                {
                    let r = row(y + 6.0 + i as f32 * 32.0, x + 4.0, 168.0);
                    ui.add(MENU + i as u64, Kind::MenuItem, name, r).layer = 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_state_has_unique_ids_and_fits() {
        let mut g = Gallery::new();
        for page in 0..3 {
            for overlay in [Overlay::None, Overlay::Dialog, Overlay::Menu(9999, 9999)] {
                (g.page, g.overlay, g.toast) = (page, overlay, Some("x".into()));
                let mut ui = Ui::default();
                g.build(&mut ui, 760.0, 440.0);
                let mut ids = HashSet::new();
                for w in &ui.widgets {
                    assert!(w.id != 0 && ids.insert(w.id), "duplicate id {}", w.id);
                    assert!(
                        w.rect.x >= 0.0 && w.rect.x + w.rect.w <= 760.0,
                        "{}",
                        w.label
                    );
                    assert!(
                        w.rect.y >= 0.0 && w.rect.y + w.rect.h <= 440.0,
                        "{}",
                        w.label
                    );
                }
            }
        }
    }

    #[test]
    fn dialog_flow() {
        let mut g = Gallery::new();
        g.handle(Action::Activated(DELETE));
        assert_eq!(g.overlay, Overlay::Dialog);
        g.handle(Action::Activated(OK));
        assert_eq!(
            (g.overlay, g.toast.as_deref()),
            (Overlay::None, Some("Confirmed"))
        );
        assert!(g.handle(Action::Activated(72)));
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

        let g = Gallery::new();
        g.build(&mut ui, 760.0, 480.0);
        ui.frame("Aethryon Gallery", 760.0);
        let cmds = ui.paint(&aethryon_ui::theme::DARK, 760.0, 520.0);
        std::fs::write(
            format!("{out}/gallery.json"),
            aethryon_ui::preview::json(&cmds),
        )
        .unwrap();
    }
}
