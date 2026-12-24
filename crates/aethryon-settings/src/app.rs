//! Appearance settings shared by every Aethryon program, and links to Windows settings.
use std::path::PathBuf;

use aethryon_core::config::Config;
use aethryon_ui::theme::{CONTROL, SPACE, Style, Tint};
use aethryon_ui::{Action, Icon, Kind, Rect, Ui};

const TAB: u64 = 1; // ..3
const STYLE: u64 = 20; // ..24
const MODE: u64 = 30; // ..32
const LINK: u64 = 100;

const MODES: [(&str, &str); 3] = [("", "Follow Windows"), ("light", "Light"), ("dark", "Dark")];
const LINKS: [(&str, &str, Icon); 10] = [
    ("Display", "ms-settings:display", Icon::Desktop),
    ("Sound", "ms-settings:sound", Icon::Music),
    ("Network", "ms-settings:network", Icon::Surfaces),
    ("Bluetooth", "ms-settings:bluetooth", Icon::Controls),
    ("Power", "ms-settings:powersleep", Icon::Power),
    ("Storage", "ms-settings:storagesense", Icon::Drive),
    ("Apps", "ms-settings:appsfeatures", Icon::Grid),
    ("Notifications", "ms-settings:notifications", Icon::Info),
    ("Privacy", "ms-settings:privacy", Icon::Eye),
    ("Updates", "ms-settings:windowsupdate", Icon::Download),
];

pub struct Settings {
    file: PathBuf,
    config: Config,
    page: u64,
    status: String,
}

impl Settings {
    pub fn new(file: PathBuf) -> Self {
        let config = Config::load(&file).map(|c| c.0).unwrap_or_default();
        Self {
            file,
            config,
            page: 0,
            status: String::new(),
        }
    }

    fn style(&self) -> Style {
        Style::parse(self.config.get("style").unwrap_or(""))
    }

    fn set(&mut self, key: &str, value: &str) {
        let result = self
            .config
            .set(key, value)
            .and_then(|()| self.config.save(&self.file));
        self.status = match result {
            Ok(()) => "Saved. Open windows update within a second.".into(),
            Err(e) => format!("Not saved: {e}"),
        };
    }

    /// Returns a Windows settings address to open.
    pub fn handle(&mut self, action: Action) -> Option<&'static str> {
        let Action::Activated(id) = action else {
            return None;
        };
        match id {
            TAB..=3 => self.page = id - TAB,
            STYLE..=24 => self.set("style", Style::ALL[(id - STYLE) as usize].name()),
            MODE..=32 => self.set("mode", MODES[(id - MODE) as usize].0),
            _ => return LINKS.get(id.checked_sub(LINK)? as usize).map(|l| l.1),
        }
        None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, height: f32) {
        let pages = [
            ("Appearance", Icon::Surfaces, Tint::Violet),
            ("Windows", Icon::Gear, Tint::Sky),
            ("About", Icon::Info, Tint::Mint),
        ];
        for (i, (name, icon, tint)) in pages.into_iter().enumerate() {
            let kind = Kind::Nav {
                selected: self.page == i as u64,
                icon,
                tint,
            };
            ui.add(
                TAB + i as u64,
                kind,
                name,
                Rect::new(SPACE, SPACE + i as f32 * 38.0, 160.0, 34.0),
            );
        }
        let x = 184.0;
        let wide = width - x - 12.0;
        ui.add(
            10,
            Kind::Heading,
            pages[self.page as usize].0,
            Rect::new(x, SPACE, wide, CONTROL),
        );
        match self.page {
            0 => {
                ui.add(11, Kind::Label, "Style", Rect::new(x, 48.0, wide, 20.0));
                for (i, style) in Style::ALL.into_iter().enumerate() {
                    let y = 72.0 + i as f32 * 58.0;
                    ui.add(40 + i as u64, Kind::Card, "", Rect::new(x, y, wide, 52.0));
                    ui.add(
                        STYLE + i as u64,
                        Kind::Radio(self.style() == style),
                        style.name(),
                        Rect::new(x + 14.0, y + 10.0, 140.0, CONTROL),
                    );
                    ui.add(
                        50 + i as u64,
                        Kind::Label,
                        style.about(),
                        Rect::new(x + 160.0, y + 10.0, wide - 172.0, CONTROL),
                    );
                }
                ui.add(
                    12,
                    Kind::Label,
                    "Light or dark",
                    Rect::new(x, 370.0, wide, 20.0),
                );
                let mode = self.config.get("mode").unwrap_or("");
                for (i, (value, name)) in MODES.into_iter().enumerate() {
                    let r = Rect::new(x + i as f32 * 150.0, 394.0, 144.0, CONTROL);
                    ui.add(MODE + i as u64, Kind::Radio(mode == value), name, r);
                }
            }
            1 => {
                ui.add(
                    11,
                    Kind::Label,
                    "These open the matching page of Windows Settings.",
                    Rect::new(x, 48.0, wide, 20.0),
                );
                let w = (wide - SPACE) / 4.0;
                for (i, (name, _, icon)) in LINKS.into_iter().enumerate() {
                    let r = Rect::new(
                        x + (i % 4) as f32 * w,
                        80.0 + (i / 4) as f32 * 96.0,
                        w - 6.0,
                        90.0,
                    );
                    ui.add(
                        LINK + i as u64,
                        Kind::Tile {
                            icon,
                            tint: Tint::Sky,
                        },
                        name,
                        r,
                    );
                }
            }
            _ => {
                let lines = [
                    concat!("Aethryon ", env!("CARGO_PKG_VERSION")),
                    "A lightweight Windows desktop written in Rust.",
                    "Apache-2.0. github.com/anfmed/Aethryon_Sphere",
                    "No telemetry and no network connections.",
                ];
                for (i, line) in lines.into_iter().enumerate() {
                    ui.add(
                        11 + i as u64,
                        Kind::Label,
                        line,
                        Rect::new(x, 56.0 + i as f32 * 26.0, wide, 22.0),
                    );
                }
            }
        }
        ui.add(
            90,
            Kind::Label,
            &self.status,
            Rect::new(x, height - 28.0, wide, 22.0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_saved_and_reloaded() {
        let file = std::env::temp_dir().join(format!("aethryon-set-{}.conf", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut s = Settings::new(file.clone());
        s.handle(Action::Activated(STYLE + 1));
        s.handle(Action::Activated(MODE + 2));
        let again = Settings::new(file);
        assert_eq!(
            (again.style(), again.config.get("mode")),
            (Style::Glass, Some("dark"))
        );
        assert_eq!(
            s.handle(Action::Activated(LINK)),
            Some("ms-settings:display")
        );
        assert_eq!(s.handle(Action::Activated(5000)), None);
    }
}
