//! Colours and metrics. See `docs/DESIGN.md`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    /// WCAG 2 relative luminance.
    fn luminance(self) -> f64 {
        let f = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(self.0) + 0.7152 * f(self.1) + 0.0722 * f(self.2)
    }

    pub fn contrast(self, other: Color) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub border: Color,
    pub focus: Color,
    pub danger: Color,
    pub on_danger: Color,
}

pub const LIGHT: Theme = Theme {
    background: Color(244, 246, 248),
    surface: Color(255, 255, 255),
    text: Color(22, 27, 34),
    muted: Color(82, 91, 102),
    accent: Color(0, 103, 112),
    on_accent: Color(255, 255, 255),
    border: Color(118, 128, 140),
    focus: Color(130, 60, 200),
    danger: Color(176, 32, 48),
    on_danger: Color(255, 255, 255),
};

pub const DARK: Theme = Theme {
    background: Color(16, 19, 24),
    surface: Color(27, 32, 39),
    text: Color(232, 236, 241),
    muted: Color(160, 170, 182),
    accent: Color(72, 205, 205),
    on_accent: Color(6, 30, 32),
    border: Color(112, 122, 136),
    focus: Color(190, 150, 255),
    danger: Color(255, 122, 134),
    on_danger: Color(40, 6, 10),
};

impl Theme {
    /// Uses the colours the user chose in Windows high-contrast settings.
    pub fn high_contrast(
        window: Color,
        text: Color,
        highlight: Color,
        on_highlight: Color,
    ) -> Self {
        Self {
            background: window,
            surface: window,
            text,
            muted: text,
            accent: highlight,
            on_accent: on_highlight,
            border: text,
            focus: highlight,
            danger: highlight,
            on_danger: on_highlight,
        }
    }
}

pub const SPACE: f32 = 8.0;
pub const RADIUS: f32 = 6.0;
/// Height of interactive controls, in device-independent pixels.
pub const CONTROL: f32 = 32.0;
pub const BODY: f32 = 14.0;
pub const TITLE: f32 = 22.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_meet_contrast_targets() {
        for t in [LIGHT, DARK] {
            for bg in [t.background, t.surface] {
                for fg in [t.text, t.muted, t.accent, t.danger] {
                    assert!(fg.contrast(bg) >= 4.5, "{fg:?} on {bg:?}");
                }
                assert!(t.border.contrast(bg) >= 3.0, "border on {bg:?}");
                assert!(t.focus.contrast(bg) >= 3.0, "focus on {bg:?}");
            }
            assert!(t.on_accent.contrast(t.accent) >= 4.5);
            assert!(t.on_danger.contrast(t.danger) >= 4.5);
        }
    }
}
