use crate::style::{Display, StyledNode};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rectangle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rectangle {
    pub fn expanded_by(self, edge: EdgeSizes) -> Self {
        Self {
            x: self.x - edge.left,
            y: self.y - edge.top,
            width: self.width + edge.left + edge.right,
            height: self.height + edge.top + edge.bottom,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeSizes {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dimensions {
    pub content: Rectangle,
    pub padding: EdgeSizes,
    pub border: EdgeSizes,
    pub margin: EdgeSizes,
}

impl Dimensions {
    pub fn padding_box(self) -> Rectangle {
        self.content.expanded_by(self.padding)
    }

    pub fn border_box(self) -> Rectangle {
        self.padding_box().expanded_by(self.border)
    }

    pub fn margin_box(self) -> Rectangle {
        self.border_box().expanded_by(self.margin)
    }
}

#[derive(Clone, Debug)]
pub struct LayoutBox<'a> {
    pub dimensions: Dimensions,
    pub box_type: BoxType<'a>,
    pub children: Vec<LayoutBox<'a>>,
}

impl<'a> LayoutBox<'a> {
    pub fn tree(node: &'a StyledNode<'a>, mut viewport: Dimensions) -> Self {
        viewport.content.height = 0.0;
        let mut root = build_layout_tree(node);
        root.layout(viewport);
        root
    }

    fn new(box_type: BoxType<'a>) -> Self {
        Self {
            box_type,
            dimensions: Dimensions::default(),
            children: vec![],
        }
    }

    pub fn styled_node(&self) -> Option<&'a StyledNode<'a>> {
        match self.box_type {
            BoxType::Block(node) | BoxType::Inline(node) => Some(node),
            BoxType::Anonymous => None,
        }
    }

    fn inline_contaier(&mut self) -> &mut LayoutBox<'a> {
        let need_new = !matches!(
            self.children.last().map(|c| &c.box_type),
            Some(BoxType::Anonymous) | Some(BoxType::Inline(_))
        );
        if need_new {
            self.children.push(LayoutBox::new(BoxType::Anonymous));
        }
        self.children.last_mut().unwrap()
    }

    pub fn layout(&mut self, containing_block: Dimensions) {
        match self.box_type {
            BoxType::Block(_) => self.layout_block(containing_block),
            BoxType::Anonymous | BoxType::Inline(_) => self.layout_block(containing_block),
        }
    }

    fn layout_block(&mut self, containing_block: Dimensions) {
        self.calculate_block_width(containing_block);
        self.calculate_block_position(containing_block);
        self.layout_block_children();
        self.calculate_block_height();
    }

    fn calculate_block_width(&mut self, containing_block: Dimensions) {
        let style = self.style();
        let zero = LengthOrAuto::Length(0.0);

        let mut width = style
            .map(|s| resolve_width(s, containing_block.content.width))
            .unwrap_or(Auto);

        let margin_left = lookup_len(style, &["margin-left", "margin"], &zero);
        let margin_right = lookup_len(style, &["margin-right", "margin"], &zero);
        let border_left = lookup_len(
            style,
            &["border-left-width", "border-width", "border"],
            &zero,
        );
        let border_right = lookup_len(
            style,
            &["border-right-width", "border-width", "border"],
            &zero,
        );
        let padding_left = lookup_len(style, &["padding-left", "padding"], &zero);
        let padding_right = lookup_len(style, &["padding-right", "padding"], &zero);

        let total: f32 = [
            &margin_left,
            &margin_right,
            &border_left,
            &border_right,
            &padding_left,
            &padding_right,
            &width,
        ]
        .iter()
        .map(|v| v.to_px())
        .sum();

        let mut margin_left = margin_left;
        let mut margin_right = margin_right;

        if width != Auto && total > containing_block.content.width {
            if margin_left == LengthOrAuto::Auto {
                margin_left = LengthOrAuto::Length(0.0);
            }
            if margin_right == Auto {
                margin_right = LengthOrAuto::Length(0.0);
            }
        }

        let underflow = containing_block.content.width - total;
        match (
            width == LengthOrAuto::Auto,
            margin_left == LengthOrAuto::Auto,
            margin_right == LengthOrAuto::Auto,
        ) {
            (false, false, false) => {
                margin_right = LengthOrAuto::Length(margin_right.to_px() + underflow);
            }
            (false, false, true) => margin_right = LengthOrAuto::Length(underflow),
            (false, true, false) => margin_left = Length(underflow),
            (false, true, true) => {
                margin_left = Length(underflow / 2.0);
                margin_right = Length(underflow / 2.0);
            }
            (true, _, _) => {
                if margin_left == Auto {
                    margin_left = Length(0.0);
                }
                if margin_right == Auto {
                    margin_right = Length(0.0);
                }
                width = if underflow >= 0.0 {
                    Length(underflow)
                } else {
                    Length(0.0)
                };
            }
        }
        let d = &mut self.dimensions;
        d.content.width = width.to_px();
        d.padding.left = padding_left.to_px();
        d.padding.right = padding_right.to_px();
        d.border.left = border_left.to_px();
        d.border.right = border_right.to_px();
        d.margin.left = margin_left.to_px();
        d.margin.right = margin_right.to_px();
    }

    fn calculate_block_position(&mut self, containing_block: Dimensions) {
        let style = self.style();
        let zero = Length(0.0);
        let d = &mut self.dimensions;

        d.margin.top = lookup_len(style, &["margin-top", "margin"], &zero).to_px();
        d.margin.bottom = lookup_len(style, &["margin-bottom", "margin"], &zero).to_px();
        d.border.top = lookup_len(
            style,
            &["border-top-width", "border-width", "border"],
            &zero,
        )
        .to_px();
        d.border.bottom = lookup_len(
            style,
            &["border-bottom-width", "border-width", "border"],
            &zero,
        )
        .to_px();
        d.padding.top = lookup_len(style, &["padding-top", "padding"], &zero).to_px();
        d.padding.bottom = lookup_len(style, &["padding-bottom", "padding"], &zero).to_px();

        d.content.x = containing_block.content.x + d.margin.left + d.border.left + d.padding.left;
        d.content.y = containing_block.content.height
            + containing_block.content.y
            + d.margin.top
            + d.border.top
            + d.padding.top;
    }

    fn layout_block_children(&mut self) {
        let mut content_height: f32 = 0.0;
        let self_dims = self.dimensions;
        for child in &mut self.children {
            child.layout(self_dims_with_height(self_dims, content_height));
            content_height += child.dimensions.margin_box().height;
        }
        self.dimensions.content.height = content_height;
    }

    fn calculate_block_height(&mut self) {
        if let Some(h) = self.style().and_then(|s| length_px(s, "height")) {
            self.dimensions.content.height = h;
        }
    }

    fn style(&self) -> Option<&'a StyledNode<'a>> {
        self.styled_node()
    }
}

fn resolve_width(style: &StyledNode, cb_width: f32) -> LengthOrAuto {
    use crate::css::{Unit, Value};

    match style.value("width") {
        Some(Value::Length(n, Unit::Percent)) | Some(Value::Length(n, Unit::Vw)) => {
            Length(n / 100.0 * cb_width)
        }
        Some(v @ Value::Length(..)) => Length(v.to_px()),
        _ => Auto,
    }
}

fn self_dims_with_height(mut d: Dimensions, height: f32) -> Dimensions {
    d.content.height = height;
    d
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LengthOrAuto {
    Length(f32),
    Auto,
}

use LengthOrAuto::{Auto, Length};
use crate::css::Value;

impl LengthOrAuto {
    fn to_px(self) -> f32 {
        match self {
            Length(px) => px,
            Auto => 0.0,
        }
    }
}

fn length_px(style: &StyledNode, name: &str) -> Option<f32> {
    match style.value(name) {
        Some(v @ crate::css::Value::Length(..)) => Some(v.to_px()),
        _ => None,
    }
}

fn lookup_len(style: Option<&StyledNode>, names: &[&str], default: &LengthOrAuto) -> LengthOrAuto {
    let Some(style) = style else { return *default };
    for name in names {
        match style.value(name) {
            Some(crate::css::Value::Keyword(k)) if k == "auto" => return Auto,
            Some(v @ crate::css::Value::Length(..)) => return Length(v.to_px()),
            _ => {}
        }
    }
    *default
}

#[derive(Clone, Debug)]
pub enum BoxType<'a> {
    Block(&'a StyledNode<'a>),
    Inline(&'a StyledNode<'a>),
    Anonymous,
}

fn build_layout_tree<'a>(style_node: &'a StyledNode<'a>) -> LayoutBox<'a> {
    let mut root = LayoutBox::new(match effective_display(style_node) {
        Display::Inline => BoxType::Inline(style_node),
        _ => BoxType::Block(style_node),
    });

    for child in &style_node.children {
        match effective_display(child) {
            Display::None => {}
            Display::Inline => root
                .inline_contaier()
                .children
                .push(build_layout_tree(child)),
            _ => root.children.push(build_layout_tree(child)),
        }
    }
    root
}

fn effective_display(node: &StyledNode) -> Display {
    match node.display() {
        Display::Inline if node.children.iter().any(is_block_level) => Display::Block,
        d => d,
    }
}

fn is_block_level(node: &StyledNode) -> bool {
    match node.display() {
        Display::Block | Display::ListItem => true,
        Display::None => false,
        Display::Inline => node.children.iter().any(is_block_level),
    }
}

pub fn box_tree_to_string(root: &LayoutBox) -> String {
    let mut out = String::new();
    print_box(root, 0, &mut out);
    out
}

fn print_box(b: &LayoutBox, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    let label = match b.box_type {
        BoxType::Block(n) => format!("block <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::Inline(n) => format!("inline <{}>", n.node.tag_name().unwrap_or("#text")),
        BoxType::Anonymous => "anonymous".to_owned(),
    };
    let c = b.dimensions.content;
    out.push_str(&format!(
        "{indent}{label} @ ({:.0},{:.0}) {:.0}x{:.0}\n",
        c.x, c.y, c.width, c.height
    ));
    for child in &b.children {
        print_box(child, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use crate::{css::Stylesheet, html::Html};

    use super::*;

    fn layout(html: &str, css: &str, width: f32) -> String {
        let dom = Html::parse(html);
        let sheet = Stylesheet::parse(css);
        let styled = StyledNode::style_tree(&dom, &sheet);
        let viewport = Dimensions {
            content: Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height: 0.0,
            },
            ..Default::default()
        };
        let lb = LayoutBox::tree(&styled, viewport);
        box_tree_to_string(&lb)
    }

    #[test]
    fn block_fills_container_width() {
        let dump = layout("<div></div>", "div { height: 50px; }", 800.0);
        assert!(dump.contains("800x50"), "got: {dump}");
    }

    #[test]
    fn explicit_width_and_auto_margins_center() {
        let dump = layout(
            "<div></div>",
            "div { width: 400px; height: 10px; margin-left: auto; margin-right: auto; }",
            800.0,
        );
        assert!(dump.contains("@ (200,0) 400x10"), "got: {dump}");
    }

    #[test]
    fn blocks_stack_vertically() {
        let dump = layout("<div></div><div></div>", "div { height: 30px; }", 600.0);
        assert!(dump.contains("@ (0,0) 600x30"), "got: {dump}");
        assert!(dump.contains("@ (0,30) 600x30"), "got: {dump}");
    }

    #[test]
    fn padding_and_margin_offset_content() {
        let dump = layout(
            "<div></div>",
            "div { height: 10px; margin: 5px; padding: 10px; }",
            100.0,
        );
        assert!(dump.contains("@ (15,15) 70x10"), "got: {dump}")
    }

    #[test]
    fn percentage_and_viewport_widths_resolve() {
        let half = layout("<div></div>", "div { width: 50%; height: 10px }", 800.0);
        assert!(half.contains("400x10"), "got: {half}");
        let vw = layout("<div></div>", "div { width: 60vw; height: 10px }", 1000.0);
        assert!(vw.contains("600x10"), "got: {vw}");
    }
}
