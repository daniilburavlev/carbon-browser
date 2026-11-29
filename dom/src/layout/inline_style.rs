use crate::css::{Color, Value};
use crate::layout::DEFAULT_FONT_SIZE;
use crate::style::StyledNode;
use crate::text::FontFace;

/// The visual style of a run of inline text, pulled_off a styled node.
#[derive(Clone, Copy)]
pub(crate) struct InlineStyle {
    pub(super) size: f32,
    pub(super) face: FontFace,
    pub(super) color: Color,
}

impl InlineStyle {
    pub(crate) fn from_node(node: &StyledNode) -> Self {
        let size = node
            .value("font-size")
            .map(|v| v.to_px())
            .filter(|&px| px > 0.0)
            .unwrap_or(DEFAULT_FONT_SIZE);

        let bold = match node.value("font-weight") {
            Some(Value::Keyword(k)) => k == "bold" || k == "bolder",
            Some(v @ Value::Length(..)) => v.to_px() >= 600.0,
            _ => false,
        };
        let italic = matches!(
            node.value("font-style").as_ref().and_then(Value::keyword),
            Some("italic") | Some("oblique")
        );
        let monospace = node
            .value("font-family")
            .and_then(|v| v.keyword().map(str::to_string))
            .map(|f| f.contains("mono"))
            .unwrap_or_default();
        let color = match node.value("color") {
            Some(Value::ColorValue(c)) => c,
            _ => Color::BLACK,
        };
        Self {
            size,
            face: FontFace::from_flags(monospace, bold, italic),
            color,
        }
    }
}
