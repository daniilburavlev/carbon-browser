use crate::css::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFace {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Monospace,
}

impl FontFace {
    pub fn from_flags(monospace: bool, bold: bool, italic: bool) -> Self {
        match (monospace, bold, italic) {
            (true, _, _) => Self::Monospace,
            (false, true, true) => Self::BoldItalic,
            (false, true, false) => Self::Bold,
            (false, false, true) => Self::Italic,
            (false, false, false) => Self::Regular,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineMetrics {
    /// Distance from the baseline up to the top of the tallest glyph.
    pub ascent: f32,
    /// Distance from the baseline down to the bottom of the deepest glyph.
    pub descent: f32,
    /// Natural distance from a line's baseline to the next line's baseline
    pub line_height: f32,
}

pub trait FontMetrics {
    fn measure(&self, text: &str, size: f32, face: FontFace) -> f32;

    fn line_metrics(&self, size: f32, face: FontFace) -> LineMetrics;
}

#[derive(Clone, Debug, PartialEq)]
pub struct InlineFragment {
    pub text: String,
    pub x: f32,
    pub baseline: f32,
    pub width: f32,
    pub font_size: f32,
    pub face: FontFace,
    pub color: Color,
}
