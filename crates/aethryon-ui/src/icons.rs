//! Original line icons on a unit square.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Logo,
    Check,
    Controls,
    Surfaces,
    Tokens,
    Close,
}

impl Icon {
    pub fn strokes(self) -> &'static [&'static [(f32, f32)]] {
        match self {
            Self::Logo => &[
                &[(0.1, 0.9), (0.5, 0.1), (0.9, 0.9)],
                &[(0.27, 0.66), (0.5, 0.54), (0.73, 0.66)],
            ],
            Self::Check => &[&[(0.15, 0.55), (0.4, 0.8), (0.85, 0.22)]],
            Self::Controls => &[
                &[(0.1, 0.3), (0.9, 0.3)],
                &[(0.1, 0.7), (0.9, 0.7)],
                &[(0.65, 0.15), (0.65, 0.45)],
                &[(0.35, 0.55), (0.35, 0.85)],
            ],
            Self::Surfaces => &[
                &[(0.1, 0.1), (0.7, 0.1), (0.7, 0.7), (0.1, 0.7), (0.1, 0.1)],
                &[(0.3, 0.9), (0.9, 0.9), (0.9, 0.3)],
            ],
            Self::Tokens => &[&[(0.5, 0.1), (0.9, 0.5), (0.5, 0.9), (0.1, 0.5), (0.5, 0.1)]],
            Self::Close => &[&[(0.2, 0.2), (0.8, 0.8)], &[(0.8, 0.2), (0.2, 0.8)]],
        }
    }
}
