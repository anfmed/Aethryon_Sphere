//! Calendar, volume and links to Windows settings.
use aethryon_ui::theme::Tint;
use aethryon_ui::{Action, Icon, KeyStyle, Kind, Rect, Ui};

const PREVIOUS: u64 = 1;
const NEXT: u64 = 2;
const VOLUME: u64 = 10; // ..12
const LINK: u64 = 20; // ..23

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const LINKS: [(&str, &str, Icon); 4] = [
    ("Network", "ms-settings:network", Icon::Surfaces),
    ("Bluetooth", "ms-settings:bluetooth", Icon::Controls),
    ("Display", "ms-settings:display", Icon::Desktop),
    ("Alerts", "ms-settings:notifications", Icon::Info),
];

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    /// -1 quieter, 0 mute, 1 louder.
    Volume(i32),
    Open(&'static str),
}

/// Days in a month and the weekday of its first day (0 is Sunday).
pub fn month(year: i32, month: u32) -> (u32, u32) {
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // Sakamoto's method.
    let offsets = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = year - i32::from(month < 3);
    let first = (y + y / 4 - y / 100 + y / 400 + offsets[(month - 1) as usize] + 1).rem_euclid(7);
    (days, first as u32)
}

pub struct Panel {
    year: i32,
    month: u32,
    today: (i32, u32, u32),
}

impl Panel {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        let month = month.clamp(1, 12);
        Self {
            year,
            month,
            today: (year, month, day),
        }
    }

    pub fn handle(&mut self, action: Action) -> Option<Effect> {
        let Action::Activated(id) = action else {
            return None;
        };
        match id {
            PREVIOUS if self.month == 1 => (self.year, self.month) = (self.year - 1, 12),
            PREVIOUS => self.month -= 1,
            NEXT if self.month == 12 => (self.year, self.month) = (self.year + 1, 1),
            NEXT => self.month += 1,
            VOLUME..=12 => return Some(Effect::Volume((id - VOLUME) as i32 - 1)),
            _ => {
                return LINKS
                    .get(id.checked_sub(LINK)? as usize)
                    .map(|l| Effect::Open(l.1));
            }
        }
        None
    }

    pub fn build(&self, ui: &mut Ui, width: f32, _height: f32) {
        let button = Kind::Button {
            primary: false,
            danger: false,
        };
        let title = format!("{} {}", MONTHS[(self.month - 1) as usize], self.year);
        ui.add(
            100,
            Kind::Heading,
            &title,
            Rect::new(14.0, 6.0, width - 110.0, 32.0),
        );
        ui.add(
            PREVIOUS,
            button.clone(),
            "<",
            Rect::new(width - 82.0, 6.0, 34.0, 32.0),
        );
        ui.add(
            NEXT,
            button.clone(),
            ">",
            Rect::new(width - 42.0, 6.0, 34.0, 32.0),
        );
        let cell = (width - 16.0) / 7.0;
        for (i, day) in ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]
            .into_iter()
            .enumerate()
        {
            ui.add(
                101 + i as u64,
                Kind::Label,
                day,
                Rect::new(16.0 + i as f32 * cell, 44.0, cell, 20.0),
            );
        }
        let (days, first) = month(self.year, self.month);
        for d in 1..=days {
            let at = first + d - 1;
            let r = Rect::new(
                8.0 + (at % 7) as f32 * cell,
                68.0 + (at / 7) as f32 * 34.0,
                cell - 3.0,
                31.0,
            );
            let today = self.today == (self.year, self.month, d);
            let style = if today {
                KeyStyle::Equals
            } else {
                KeyStyle::Digit
            };
            ui.add(200 + u64::from(d), Kind::Key(style), &d.to_string(), r);
        }
        let w = (width - 24.0) / 3.0;
        for (i, name) in ["Quieter", "Mute", "Louder"].into_iter().enumerate() {
            let r = Rect::new(8.0 + i as f32 * (w + 4.0), 282.0, w, 32.0);
            ui.add(VOLUME + i as u64, button.clone(), name, r);
        }
        let w = (width - 16.0) / 4.0;
        for (i, (name, _, icon)) in LINKS.into_iter().enumerate() {
            let r = Rect::new(8.0 + i as f32 * w, 322.0, w - 4.0, 90.0);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_and_actions() {
        assert_eq!(month(2026, 12), (31, 2)); // 1 December 2026 is a Tuesday.
        assert_eq!(month(2028, 2), (29, 2));
        let mut p = Panel::new(2026, 12, 24);
        p.handle(Action::Activated(NEXT));
        assert_eq!((p.year, p.month), (2027, 1));
        assert_eq!(
            p.handle(Action::Activated(VOLUME + 1)),
            Some(Effect::Volume(0))
        );
    }
}
