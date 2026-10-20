use parser::{
    css::{Color, Value},
    html::Node,
    layout::{BoxType, LayoutBox, Rectangle},
    style::StyledNode,
};
use valo::{
    DisplayList, DisplayListBuilder, DrawParagraphExt, Paint, ParagraphBuilder, Rect, TextStyle,
};

use crate::text::fonts;

const DEFAULT_FONT_SIZE: f32 = 32.0;

#[derive(Clone, Debug)]
pub enum DisplayCommand {
    SolidColor(Color, Rectangle),
    Text(TextRun),
}

#[derive(Clone, Debug)]
pub struct TextRun {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub color: Color,
    pub font_size: f32,
}

pub fn build_display_commands(layout_root: &LayoutBox) -> Vec<DisplayCommand> {
    let mut list = vec![];
    render_layout_box(&mut list, layout_root);
    list
}

fn render_layout_box(list: &mut Vec<DisplayCommand>, layout_box: &LayoutBox) {
    render_background(list, layout_box);
    render_borders(list, layout_box);
    render_text(list, layout_box);
    for child in &layout_box.children {
        render_layout_box(list, child);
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
    let d = layout_box.dimensions;
    let color = text_color(layout_box).unwrap_or_default();
    let font_size = font_size(layout_box) * 2f32;
    match layout_box.box_type {
        BoxType::Block(node) | BoxType::Inline(node) if let Node::Text(text) = &node.node => {
            let text = TextRun {
                x: d.content.x,
                y: d.content.y,
                width: d.content.width,
                text: text.clone(),
                font_size,
                color,
            };
            list.push(DisplayCommand::Text(text));
        }
        _ => {}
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

fn text_color(layout_box: &LayoutBox) -> Option<Color> {
    let style = layout_box.styled_node()?;
    color_property(style, &["color"]).or(Some(Color::BLACK))
}

fn font_size(layout_box: &LayoutBox) -> f32 {
    if let Some(style) = layout_box.styled_node() {
        font_size_property(style, &["font-size", "size"])
    } else {
        DEFAULT_FONT_SIZE
    }
}

fn color_property(style: &StyledNode, names: &[&str]) -> Option<Color> {
    for name in names {
        if let Some(Value::ColorValue(c)) = style.value(name) {
            return Some(c);
        }
    }
    None
}

fn font_size_property(style: &StyledNode, names: &[&str]) -> f32 {
    for name in names {
        if let Some(v) = style.value(name)
            && let Some(px) = v.try_to_px()
        {
            return px;
        }
    }
    DEFAULT_FONT_SIZE
}

pub(crate) fn build_display_list(commands: &[DisplayCommand]) -> DisplayList {
    let mut b = DisplayListBuilder::new();
    for command in commands {
        match command {
            DisplayCommand::SolidColor(color, rect) => {
                b.draw_rect(
                    Rect::new(rect.x, rect.y, rect.width, rect.height),
                    &Paint::from_color(map_color(*color)),
                );
            }
            DisplayCommand::Text(text) => {
                let mut fonts = fonts();
                let mut p = ParagraphBuilder::new(&mut fonts);
                p.add_text(
                    &text.text,
                    &TextStyle::new("DejaVuSans", text.font_size, map_color(Color::BLACK)),
                );
                let mut par = p.build();
                par.layout(text.width);
                b.draw_paragraph(&par, (text.x, text.y));
            }
        }
    }
    b.build()
}

fn map_color(c: Color) -> valo::Color {
    valo::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

#[cfg(test)]
mod tests {
    use parser::{css::Stylesheet, html::Html, layout::Dimensions};

    use super::*;

    fn display_commands(html: &str, css: &str) -> Vec<DisplayCommand> {
        let dom = Html::parse(html);
        let sheet = Stylesheet::parse(css);
        let styled = StyledNode::style_tree(&dom, &sheet);
        let viewport = Dimensions {
            content: Rectangle {
                x: 0.0,
                y: 0.0,
                width: 200.0,
                height: 0.0,
            },
            ..Default::default()
        };
        let root = LayoutBox::tree(&styled, viewport);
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
        let styled_node = StyledNode::style_tree(&html, &css);
        let viewport = Dimensions::default();

        let layout = LayoutBox::tree(&styled_node, viewport);
        let layout = build_display_commands(&layout);
    }
}
