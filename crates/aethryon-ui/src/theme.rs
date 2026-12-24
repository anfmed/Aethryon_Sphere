//! "Aurora": Aethryon's colours and metrics. See `docs/DESIGN.md`.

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

    /// `self` moved towards `other` by `t` (0 to 1).
    pub fn mix(self, other: Color, t: f32) -> Color {
        let f = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }
}

/// Colour family for icons, resolved by the theme.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    #[default]
    Muted,
    Mint,
    Violet,
    Amber,
    Rose,
    Sky,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub surface: Color,
    pub raised: Color,
    pub hover: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent2: Color,
    pub on_accent: Color,
    /// Decorative hairline.
    pub border: Color,
    /// Boundary that identifies an input control.
    pub outline: Color,
    pub focus: Color,
    pub danger: Color,
    pub on_danger: Color,
    /// Corner radius of controls; larger surfaces scale with it.
    pub radius: f32,
    pub icons: IconStyle,
    /// Window and panel fills are translucent.
    pub glass: bool,
}

/// How the shared icon shapes are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    Line,
    /// Line on a translucent disc.
    Duotone,
    /// Cut out of a solid square.
    Tile,
    /// Thin traces with nodes.
    Circuit,
    /// Heavy rounded line on a soft circle.
    Soft,
}

/// A selectable look.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    #[default]
    Aurora,
    Glass,
    Paper,
    Circuit,
    Bloom,
}

impl Style {
    pub const ALL: [Style; 5] = [
        Self::Aurora,
        Self::Glass,
        Self::Paper,
        Self::Circuit,
        Self::Bloom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Aurora => "Aurora",
            Self::Glass => "Glass",
            Self::Paper => "Paper",
            Self::Circuit => "Circuit",
            Self::Bloom => "Bloom",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Aurora => "Ink layers, mint and violet, line icons",
            Self::Glass => "Frosted translucent panels, duotone icons",
            Self::Paper => "Warm, flat and sharp, tile icons",
            Self::Circuit => "Black and lime, square, traced icons",
            Self::Bloom => "Very round, plum and coral, soft icons",
        }
    }

    pub fn parse(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| s.name().eq_ignore_ascii_case(name))
            .unwrap_or_default()
    }

    pub fn theme(self, dark: bool) -> Theme {
        let base = if dark { DARK } else { LIGHT };
        let c = |hex: u32| Color((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        // background, surface, raised, hover, text, muted, accent, accent2, on_accent, border, outline
        let paint = |v: [u32; 11], radius, icons| Theme {
            background: c(v[0]),
            surface: c(v[1]),
            raised: c(v[2]),
            hover: c(v[3]),
            text: c(v[4]),
            muted: c(v[5]),
            accent: c(v[6]),
            accent2: c(v[7]),
            on_accent: c(v[8]),
            border: c(v[9]),
            outline: c(v[10]),
            focus: c(v[7]),
            radius,
            icons,
            ..base
        };
        match (self, dark) {
            (Self::Aurora, _) => base,
            (Self::Glass, true) => Theme {
                glass: true,
                ..paint(
                    [
                        0x101522, 0x1b2234, 0x283149, 0x35405c, 0xf4f7ff, 0xb4bdd6, 0x8fd0ff,
                        0xc9b6ff, 0x081830, 0x46506e, 0x8791b0,
                    ],
                    12.0,
                    IconStyle::Duotone,
                )
            },
            (Self::Glass, false) => Theme {
                glass: true,
                ..paint(
                    [
                        0xe6eefb, 0xf6f9ff, 0xffffff, 0xdfe8fa, 0x131a2c, 0x47506a, 0x0a5ea8,
                        0x5b45b8, 0xffffff, 0xcbd6ee, 0x6d7896,
                    ],
                    12.0,
                    IconStyle::Duotone,
                )
            },
            (Self::Paper, true) => paint(
                [
                    0x1a1815, 0x22201c, 0x2d2a25, 0x39352f, 0xf3eee4, 0xb3aa9a, 0xf2a65a, 0xe8795a,
                    0x2a1605, 0x403b33, 0x857c6d,
                ],
                3.0,
                IconStyle::Tile,
            ),
            (Self::Paper, false) => paint(
                [
                    0xf4f0e8, 0xfbf8f2, 0xffffff, 0xece6da, 0x221f1a, 0x5c554a, 0x9a4a0c, 0xa8371f,
                    0xffffff, 0xddd5c5, 0x81786a,
                ],
                3.0,
                IconStyle::Tile,
            ),
            (Self::Circuit, true) => paint(
                [
                    0x030504, 0x090d0b, 0x111713, 0x1a231d, 0xdfffe8, 0x8fb89c, 0xa6ff4d, 0x3de6e0,
                    0x071200, 0x23402b, 0x5c8a68,
                ],
                1.0,
                IconStyle::Circuit,
            ),
            (Self::Circuit, false) => paint(
                [
                    0xeef5ef, 0xf8fcf8, 0xffffff, 0xdfeee2, 0x07150b, 0x3c5744, 0x1f6b12, 0x00666b,
                    0xffffff, 0xbfd6c4, 0x5d7a65,
                ],
                1.0,
                IconStyle::Circuit,
            ),
            (Self::Bloom, true) => paint(
                [
                    0x1c1220, 0x27192d, 0x35223d, 0x452d4f, 0xfdf0fb, 0xcbaecb, 0xff9e8a, 0xf08cd8,
                    0x34100a, 0x4b3254, 0x967399,
                ],
                16.0,
                IconStyle::Soft,
            ),
            (Self::Bloom, false) => paint(
                [
                    0xfbf0f6, 0xfff8fb, 0xffffff, 0xf6e4ee, 0x2c1530, 0x664a69, 0xa8362a, 0x8e2a86,
                    0xffffff, 0xecd5e3, 0x8a6a8c,
                ],
                16.0,
                IconStyle::Soft,
            ),
        }
    }
}

pub const DARK: Theme = Theme {
    background: Color(13, 14, 20),
    surface: Color(20, 22, 31),
    raised: Color(29, 32, 44),
    hover: Color(39, 43, 59),
    text: Color(236, 238, 247),
    muted: Color(154, 160, 182),
    accent: Color(94, 234, 212),
    accent2: Color(167, 139, 250),
    on_accent: Color(7, 26, 30),
    border: Color(40, 44, 60),
    outline: Color(108, 114, 138),
    focus: Color(167, 139, 250),
    danger: Color(251, 113, 133),
    on_danger: Color(40, 6, 14),
    radius: 9.0,
    icons: IconStyle::Line,
    glass: false,
};

pub const LIGHT: Theme = Theme {
    background: Color(242, 243, 249),
    surface: Color(251, 251, 254),
    raised: Color(255, 255, 255),
    hover: Color(233, 235, 244),
    text: Color(24, 26, 38),
    muted: Color(83, 88, 110),
    accent: Color(9, 110, 100),
    accent2: Color(105, 65, 198),
    on_accent: Color(255, 255, 255),
    border: Color(222, 224, 236),
    outline: Color(122, 127, 148),
    focus: Color(105, 65, 198),
    danger: Color(180, 35, 65),
    on_danger: Color(255, 255, 255),
    radius: 9.0,
    icons: IconStyle::Line,
    glass: false,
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
            raised: window,
            hover: window,
            text,
            muted: text,
            accent: highlight,
            accent2: highlight,
            on_accent: on_highlight,
            border: text,
            outline: text,
            focus: highlight,
            danger: highlight,
            on_danger: on_highlight,
            radius: 4.0,
            icons: IconStyle::Line,
            glass: false,
        }
    }

    pub fn tint(&self, tint: Tint) -> Color {
        if self.text == self.border {
            return self.text; // High contrast: no decorative colour.
        }
        let light = self.background.luminance() > 0.5;
        let pick = |dark: Color, lit: Color| if light { lit } else { dark };
        match tint {
            Tint::Muted => self.muted,
            Tint::Mint => self.accent,
            Tint::Violet => self.accent2,
            Tint::Amber => pick(Color(251, 191, 74), Color(150, 90, 0)),
            Tint::Rose => self.danger,
            Tint::Sky => pick(Color(96, 180, 255), Color(20, 90, 180)),
        }
    }
}

pub const SPACE: f32 = 8.0;
pub const RADIUS: f32 = 9.0;
/// Height of interactive controls, in device-independent pixels.
pub const CONTROL: f32 = 32.0;
pub const BODY: f32 = 13.5;
pub const SMALL: f32 = 12.0;
pub const TITLE: f32 = 20.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_meet_contrast_targets() {
        for t in Style::ALL
            .into_iter()
            .flat_map(|s| [s.theme(true), s.theme(false)])
        {
            for bg in [t.background, t.surface, t.raised] {
                for fg in [t.text, t.muted, t.accent, t.danger] {
                    assert!(fg.contrast(bg) >= 4.5, "{fg:?} on {bg:?}");
                }
                assert!(t.outline.contrast(bg) >= 3.0, "outline on {bg:?}");
                assert!(t.focus.contrast(bg) >= 3.0, "focus on {bg:?}");
            }
            assert!(t.on_accent.contrast(t.accent) >= 4.5);
            assert!(t.on_accent.contrast(t.accent2) >= 4.0);
            assert!(t.on_danger.contrast(t.danger) >= 4.5);
        }
    }
}
