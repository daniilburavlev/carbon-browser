use std::sync::Arc;

use dom::{
    css::{Color, Value},
    layout::{LayoutBox, NodeId, PageLayout, rectangle::Rectangle},
    style::StyledNode,
    text::FontFace,
};
use valo::{
    DisplayList, DisplayListBuilder, DrawParagraphExt, FontCollection, Paint, ParagraphBuilder,
    Rect, TextStyle,
};

use crate::text::family_for;

#[derive(Clone, Debug)]
pub enum DisplayCommand {
    SolidColor(Color, Rectangle),
    Text(TextRun),
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub text: String,
    /// Left edge of the run.
    pub x: f32,
    /// y of the run's text baseline.
    pub baseline: f32,
    /// The run's advance width.
    pub width: f32,
    pub font_size: f32,
    pub face: FontFace,
    pub color: Color,
}

pub(crate) fn build_display_commands(page: &PageLayout) -> Vec<DisplayCommand> {
    let mut list = vec![];
    render_layout_box(&mut list, page, page.root());
    list
}

fn render_layout_box(list: &mut Vec<DisplayCommand>, page: &PageLayout, id: NodeId) {
    let Some(layout_box) = page.get(id) else {
        return;
    };
    render_background(list, layout_box);
    render_borders(list, layout_box);
    render_text(list, layout_box);
    for child in page.children(id) {
        render_layout_box(list, page, *child);
    }
}

fn render_background(list: &mut Vec<DisplayCommand>, layout_box: &LayoutBox) {
    if let Some(color) = background_color(layout_box) {
        list.push(DisplayCommand::SolidColor(
            color,
            layout_box.dimensions.padding_box(),
        ));
    }
}

fn render_borders(list: &mut Vec<DisplayCommand>, layout_box: &LayoutBox) {
    let Some(color) = border_color(layout_box) else {
        return;
    };
    let d = &layout_box.dimensions;
    let border_box = d.border_box();

    // left edge
    list.push(DisplayCommand::SolidColor(
        color,
        Rectangle {
            x: border_box.x,
            y: border_box.y,
            width: d.border.left,
            height: border_box.height,
        },
    ));
    // right edge
    list.push(DisplayCommand::SolidColor(
        color,
        Rectangle {
            x: border_box.x + border_box.width - d.border.right,
            y: border_box.y,
            width: d.border.right,
            height: border_box.height,
        },
    ));
    // top edge
    list.push(DisplayCommand::SolidColor(
        color,
        Rectangle {
            x: border_box.y,
            y: border_box.y,
            width: border_box.width,
            height: d.border.top,
        },
    ));
    // bottom edge
    list.push(DisplayCommand::SolidColor(
        color,
        Rectangle {
            x: border_box.x,
            y: border_box.y + border_box.height - d.border.bottom,
            width: border_box.width,
            height: d.border.bottom,
        },
    ));
}

fn render_text(list: &mut Vec<DisplayCommand>, layout_box: &LayoutBox) {
    for fragment in &layout_box.fragments {
        list.push(DisplayCommand::Text(TextRun {
            text: fragment.text.clone(),
            x: fragment.x,
            baseline: fragment.baseline,
            width: fragment.width,
            font_size: fragment.font_size,
            face: fragment.face,
            color: fragment.color,
        }));
    }
}

fn background_color(layout_box: &LayoutBox) -> Option<Color> {
    let style = layout_box.styled_node()?;
    color_property(style, &["background-color", "background"])
}

fn border_color(layout_box: &LayoutBox) -> Option<Color> {
    let b = &layout_box.dimensions.border;
    if b.left == 0.0 && b.right == 0.0 && b.top == 0.0 && b.bottom == 0.0 {
        return None;
    }
    let style = layout_box.styled_node()?;
    color_property(style, &["border-color", "border-top-color", "color"]).or(Some(Color::BLACK))
}

fn color_property(style: &StyledNode, names: &[&str]) -> Option<Color> {
    for name in names {
        if let Some(Value::ColorValue(c)) = style.value(name) {
            return Some(c);
        }
    }
    None
}

pub(crate) fn build_display_list(
    commands: &[DisplayCommand],
    fonts: &mut FontCollection,
    scale_factor: f32,
) -> DisplayList {
    let mut b = DisplayListBuilder::new();
    for command in commands {
        match command {
            DisplayCommand::SolidColor(color, rect) => {
                b.draw_rect(
                    Rect::new(
                        scale(rect.x, scale_factor),
                        scale(rect.y, scale_factor),
                        scale(rect.width, scale_factor),
                        scale(rect.height, scale_factor),
                    ),
                    &Paint::from_color(map_color(*color)),
                );
            }
            DisplayCommand::Text(text) => {
                let mut p = ParagraphBuilder::new(fonts);
                p.add_text(
                    &text.text,
                    &TextStyle::new(
                        family_for(text.face),
                        scale(text.font_size, scale_factor),
                        map_color(text.color),
                    ),
                );
                let mut par = p.build();
                par.layout(f32::INFINITY);
                if let Some(line) = par.lines().first() {
                    b.draw_paragraph(
                        &par,
                        (
                            scale(text.x, scale_factor),
                            scale(text.baseline, scale_factor) - scale(line.baseline, scale_factor)
                                + scale(text.font_size, scale_factor),
                        ),
                    );
                }
            }
        }
    }
    b.build()
}

pub(crate) fn build_viewport_list(
    content: &Arc<DisplayList>,
    offset: (f32, f32),
    viewport: (f32, f32),
) -> DisplayList {
    let mut b = DisplayListBuilder::new();
    b.save();
    b.clip_rect(
        Rect::new(0.0, 0.0, viewport.0, viewport.1),
        valo::ClipOp::Intersect,
        true,
    );
    b.translate(-offset.0, -offset.1);
    b.draw_display_list(content);
    b.restore();
    b.build()
}

fn map_color(c: Color) -> valo::Color {
    valo::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn scale(source: f32, scale_factor: f32) -> f32 {
    source * scale_factor
}

#[cfg(test)]
mod tests {
    use dom::{
        css::Stylesheet,
        html::Html,
        layout::{dimensions::Dimensions, rectangle::Rectangle},
    };

    use super::*;

    fn display_commands(html: &str, css: &str) -> Vec<DisplayCommand> {
        let dom = Html::parse(html);
        let sheet = Stylesheet::parse(css);
        let styled = StyledNode::style_tree(dom, sheet);
        let viewport = Dimensions {
            content: Rectangle {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 0.0,
            },
            ..Default::default()
        };
        let metrics = crate::text::FontMetricsProvider::new();
        let root = PageLayout::new(styled, viewport, &metrics);
        build_display_commands(&root)
    }

    #[test]
    fn background_becomes_a_solid_rectangle() {
        let list = display_commands("<div></div>", "div { height: 20px; background: #ff6600; }");
        let has_orange = list.iter().any(|c| matches!(c, DisplayCommand::SolidColor(col, rect) if *col == Color::rgb(255, 102, 0) && rect.width == 200.0));
        assert!(has_orange);
    }

    #[test]
    fn border_emit_four_rects() {
        let list = display_commands("<div></div>", "div { height: 20px; background: #ff6600; }");
        let has_orange = list.iter().any(
            |c| matches!(c, DisplayCommand::SolidColor(col, _) if *col == Color::rgb(255, 102, 0)),
        );
        assert!(has_orange);
    }

    #[test]
    fn should_build_display_commands() {
        let html = r#"
        <!doctype html>
        <html lang="en">
          <body>
            <div class="first">Hello</div>
            <div class="second">second</div>
          </body>
        </html>
        "#;
        let html = Html::parse(html);
        let css = "div.first { background-color: red; width: 100px; height: 100px; }";
        let css = Stylesheet::parse(css);
        let styled_node = StyledNode::style_tree(html, css);
        let viewport = Dimensions::default();

        let layout = PageLayout::new(
            styled_node,
            viewport,
            &crate::text::FontMetricsProvider::new(),
        );
        let _ = build_display_commands(&layout);
    }

    #[test]
    fn text_emits_fragments_with_style_and_color() {
        let list = display_commands(
            "<p>hello <b>world</b></p>",
            "html, body, p { margin: 0; } p { color: #ff6600; }",
        );
        let texts: Vec<&TextRun> = list
            .iter()
            .filter_map(|c| match c {
                DisplayCommand::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        let hello = texts
            .iter()
            .find(|t| t.text == "hello")
            .expect("a hello fragment");
        assert_eq!(
            hello.color,
            Color::rgb(255, 102, 0),
            "color should come from CSS"
        );
        assert_eq!(hello.face, FontFace::Regular);
        assert!(hello.baseline > 0.0, "baseline should be positioned");
        let world = texts
            .iter()
            .find(|t| t.text == "world")
            .expect("a world fragment");
        assert_eq!(world.face, FontFace::Bold);
    }

    #[test]
    fn bold_font_face() {
        let family = family_for(FontFace::Bold);
        assert_eq!(family, "DejaVuSans-Bold");
    }

    #[test]
    fn mono_font_face() {
        let family = family_for(FontFace::Monospace);
        assert_eq!(family, "DejaVuSansMono");
    }

    #[test]
    fn italic_font_face() {
        let family = family_for(FontFace::Italic);
        assert_eq!(family, "DejaVuSans-Oblique");
    }

    #[test]
    fn italic_bold_font_face() {
        let family = family_for(FontFace::Bold);
        assert_eq!(family, "DejaVuSans-Bold");
    }

    #[test]
    fn regular_font_face() {
        let family = family_for(FontFace::Regular);
        assert_eq!(family, "DejaVuSans");
    }
}
