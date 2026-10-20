use std::{cell::RefCell, collections::HashMap};

use parser::text::{FontFace, FontMetrics, LineMetrics};
use valo::{FontCollection, ParagraphBuilder, TextStyle};

const FAMILY_SANS: &str = "DejaVuSans";
const FAMILY_SANS_BOLD: &str = "DejaVuSans-Bold";
const FAMILY_SANS_ITALIC: &str = "DejaVuSans-Oblique";
const FAMILY_SANS_BOLD_ITALIC: &str = "DejaVuSans-BoldOblique";
const FAMILY_MONO: &str = "DejaVuSansMono";

const FONT_FILES: [(FontFace, &str, &str); 5] = [
    (FontFace::Regular, FAMILY_SANS, "DejaVuSans.ttf"),
    (FontFace::Regular, FAMILY_SANS_BOLD, "DejaVuSans-Bold.ttf"),
    (
        FontFace::Regular,
        FAMILY_SANS_ITALIC,
        "DejaVuSans-Oblique.ttf",
    ),
    (
        FontFace::Regular,
        FAMILY_SANS_BOLD_ITALIC,
        "DejaVuSans-BoldOblique.ttf",
    ),
    (FontFace::Regular, FAMILY_MONO, "DejaVuSansMono.ttf"),
];

/// The family label a `FontFace` is registered under.
pub(crate) fn family_for(face: FontFace) -> &'static str {
    FONT_FILES
        .iter()
        .find(|(f, _, _)| *f == face)
        .map(|(_, family, _)| *family)
        .unwrap_or(FAMILY_SANS)
}

/// Build a collection with every bundled face registered.
pub(crate) fn fonts() -> FontCollection {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts");
    let mut c = FontCollection::new();
    for (_, family, file) in FONT_FILES {
        let bytes = std::fs::read(format!("{dir}/{file}")).unwrap_or_else(|_| {
            panic!("missing bundled fond: {dir}/{file}");
        });
        c.register(family, bytes).expect("register bundled font");
    }
    if let Some(id) = c.family(FAMILY_SANS) {
        c.add_fallback(id);
    }
    c
}

pub struct FontMetricsProvider {
    fonts: RefCell<FontCollection>,
    cache: RefCell<HashMap<(FontFace, u32, String), f32>>,
}

impl FontMetricsProvider {
    pub fn new() -> Self {
        Self {
            fonts: RefCell::new(fonts()),
            cache: RefCell::new(HashMap::new()),
        }
    }

    fn measure_raw(&self, text: &str, size: f32, face: FontFace) -> f32 {
        let mut fonts = self.fonts.borrow_mut();
        let mut builder = ParagraphBuilder::new(&mut fonts);
        builder.add_text(
            text,
            &TextStyle::new(family_for(face), size, valo::Color::WHITE),
        );
        let mut paragraph = builder.build();
        paragraph.layout(f32::INFINITY);
        // `advance` is the real pen position, including trailing space glyphs
        // that `width` may trim for layout.
        let advance = paragraph.advance();
        if advance > 0.0 {
            advance
        } else {
            size * 0.3 * text.chars().count() as f32
        }
    }
}

impl Default for FontMetricsProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FontMetrics for FontMetricsProvider {
    fn measure(&self, text: &str, size: f32, face: FontFace) -> f32 {
        let key = (face, size.to_bits(), text.to_string());
        if let Some(width) = self.cache.borrow().get(&key) {
            return *width;
        }
        let width = self.measure_raw(text, size, face);
        self.cache.borrow_mut().insert(key, width);
        width
    }

    fn line_metrics(&self, size: f32, face: FontFace) -> parser::text::LineMetrics {
        let mut fonts = self.fonts.borrow_mut();
        let mut builder = ParagraphBuilder::new(&mut fonts);
        builder.add_text(
            "M",
            &TextStyle::new(family_for(face), size, valo::Color::WHITE),
        );
        let mut paragraph = builder.build();
        paragraph.layout(f32::INFINITY);
        let (ascent, descent) = paragraph
            .lines()
            .first()
            .map(|line| (line.ascent, line.descent))
            .unwrap_or((size * 0.8, size * 0.2));
        LineMetrics {
            ascent,
            descent,
            line_height: ascent + descent,
        }
    }
}
