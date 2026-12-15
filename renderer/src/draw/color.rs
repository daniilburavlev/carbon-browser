#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub enum Color {
    Rgb(f32, f32, f32),
    Rgba(f32, f32, f32, f32),
}

impl Color {
    pub const BLACK: Self = Color::Rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Color::Rgba(255.0, 255.0, 255.0, 1.0);

    pub fn rgb(self) -> [f32; 3] {
        match self {
            Self::Rgb(r, g, b) => [r, g, b],
            Self::Rgba(r, g, b, _) => [r, g, b],
        }
    }

    pub fn rgba(self) -> [f32; 4] {
        match self {
            Self::Rgb(r, g, b) => [r, g, b, 1.0],
            Self::Rgba(r, g, b, a) => [r, g, b, a],
        }
    }
}
