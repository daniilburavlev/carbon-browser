use crate::{
    css::Value,
    html::Node,
    layout::{dimensions::Dimensions, surface::PageArea},
    style::{Display, StyledNode},
    text::{FontFace, FontMetrics, InlineFragment},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};

pub mod box_type;
pub mod dimensions;
pub mod edge_sizes;
mod inline_style;
pub mod node;
pub mod rectangle;
pub mod surface;
pub mod table;

#[derive(Clone, Debug)]
pub struct PageLayout {
    id_gen: NodeIdGen,
    root_id: NodeId,
    rtree: RTree<PageArea>,
    layouts: HashMap<NodeId, LayoutBox>,
}

impl PageLayout {
    pub fn new(node: StyledNode, mut viewport: Dimensions, metrics: &dyn FontMetrics) -> Self {
        viewport.full.height = 0.0;
        let mut page_layout = Self {
            id_gen: NodeIdGen::default(),
            rtree: RTree::default(),
            layouts: HashMap::new(),
            root_id: NodeId(0),
        };
        let root_id = build_layout_tree(1, &page_layout.id_gen, &mut page_layout.layouts, node);
        page_layout.root_id = root_id;
        page_layout.layout_tree(root_id, viewport, metrics);
        page_layout.index_layouts();
        page_layout
    }

    /// Id of the root box.
    pub fn root(&self) -> NodeId {
        self.root_id
    }

    /// Look up a box by its node id. O(1).
    pub fn get(&self, id: NodeId) -> Option<&LayoutBox> {
        self.layouts.get(&id)
    }

    /// Child ids of the box belonging to `id`, in layout order.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.layouts
            .get(&id)
            .map(|layout| layout.children.as_slice())
            .unwrap_or(&[])
    }

    pub fn layouts(&self) -> Vec<&LayoutBox> {
        self.layouts.values().collect()
    }

    /// Debug dump of the whole box tree, indented by depth.
    pub fn tree_to_string(&self) -> String {
        let mut out = String::new();
        print_box(&self.layouts, self.root_id, 0, &mut out);
        out
    }

    pub fn find_by_position(&self, point: Point, scale: f32) -> Option<&LayoutBox> {
        let point = AABB::from_point([point.x / scale, point.y / scale]);
        self.rtree
            .locate_in_envelope_intersecting(point)
            .max_by_key(|a| a.level)
            .and_then(|a| self.layouts.get(&a.node_id))
    }

    /// Lays out the subtree rooted at `node_id`: first computes the box's own
    /// dimensions, then dispatches to block or inline layout for its children.
    fn layout_tree(
        &mut self,
        node_id: NodeId,
        containing_block: Dimensions,
        metrics: &dyn FontMetrics,
    ) -> Option<Dimensions> {
        let layout = self.layouts.get_mut(&node_id)?;
        let kind = match &layout.box_type {
            BoxType::Table(_) => FlowKind::Table,
            BoxType::Inline(_) | BoxType::Anonymous => FlowKind::Inline,
            BoxType::InlineBlock(_) => FlowKind::InlineBlock,
            _ => FlowKind::Block,
        };
        match kind {
            FlowKind::Table => {
                self.calculate_block_width(node_id, containing_block);
                self.calculate_block_position(node_id, containing_block);
                table::layout_table(self, node_id, containing_block, metrics);
                None
            }
            FlowKind::Block => {
                self.calculate_block_width(node_id, containing_block);
                self.calculate_block_position(node_id, containing_block);
                self.layout_block_children(node_id, metrics);
                if let Some(layout) = self.layouts.get_mut(&node_id) {
                    layout.calculate_block_height();
                    Some(layout.dimensions)
                } else {
                    None
                }
            }
            FlowKind::InlineBlock => {
                self.calculate_block_width(node_id, containing_block);
                self.calculate_block_position(node_id, containing_block);
                self.layout_block_children(node_id, metrics);
                if let Some(layout) = self.layouts.get_mut(&node_id) {
                    layout.calculate_block_height();
                    layout.dimensions.full = layout.dimensions.content;
                    Some(layout.dimensions)
                } else {
                    None
                }
            }
            FlowKind::Inline => {
                self.calculate_block_width(node_id, containing_block);
                self.calculate_block_position(node_id, containing_block);
                self.layout_inline(node_id, metrics)
            }
        }
    }

    fn calculate_block_width(&mut self, node_id: NodeId, containing_block: Dimensions) {
        let element_lengths = if let Some(layout) = self.layouts.get(&node_id) {
            ElementLengths::get(layout.style(), containing_block.full.width)
        } else {
            return;
        };
        let mut margin_left = element_lengths.margin_left;
        let mut margin_right = element_lengths.margin_right;

        let mut width = element_lengths.width;
        let total_width = element_lengths.total_width();

        if width != Auto && total_width > containing_block.full.width {
            if margin_left == Auto {
                margin_left = Length(0.0);
            }
            if margin_right == Auto {
                margin_right = Length(0.0);
            }
        }

        let underflow = containing_block.full.width - total_width;
        match (width == Auto, margin_left == Auto, margin_right == Auto) {
            (false, false, false) => {
                margin_right = Length(margin_right.to_px() + underflow);
            }
            (false, false, true) => margin_right = Length(underflow),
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
        if let Some(layout) = self.layouts.get_mut(&node_id) {
            let d = &mut layout.dimensions;
            d.full.width = width.to_px();
            d.padding.left = element_lengths.padding_left.to_px();
            d.padding.right = element_lengths.padding_right.to_px();
            d.border.left = element_lengths.border_left.to_px();
            d.border.right = element_lengths.border_right.to_px();
            d.margin.left = margin_left.to_px();
            d.margin.right = margin_right.to_px();
        }
    }

    fn calculate_block_position(&mut self, node_id: NodeId, containing_block: Dimensions) {
        if let Some(layout) = self.layouts.get_mut(&node_id) {
            layout.calculate_block_position(containing_block);
        }
    }

    fn index_layouts(&mut self) {
        let areas: Vec<PageArea> = self
            .layouts
            .iter()
            .filter_map(|(id, layout)| PageArea::new(*id, layout))
            .collect();
        self.rtree = RTree::bulk_load(areas);
    }

    fn layout_inline(&mut self, node_id: NodeId, metrics: &dyn FontMetrics) -> Option<Dimensions> {
        let layout = self.layouts.get(&node_id)?;
        let (origin, children) = {
            if !layout.fragments.is_empty() {
                return None;
            }
            (layout.dimensions, layout.children.clone())
        };
        let content = origin.full;
        let mut flow = InlineFlow::new(content.x, content.y, content.width, metrics, &self.layouts);
        for id in &children {
            if let Some(child) = self.layouts.get(id) {
                flow.add_box(child);
            }
        }
        let dimensions = flow.finish();
        let fragments = flow.fragments;
        let height = flow.height;
        if let Some(layout) = self.layouts.get_mut(&node_id) {
            layout.fragments = fragments;
            layout.dimensions.full.height = height;
        }
        Some(dimensions)
    }

    fn layout_block_children(&mut self, id: NodeId, metrics: &dyn FontMetrics) {
        let (self_dims, children) = match self.layouts.get(&id) {
            Some(layout) => (layout.dimensions, layout.children.clone()),
            None => return,
        };
        let mut content_width = 0.0f32;
        let mut content_height = 0.0f32;
        for child in children {
            if let Some(child_dimensions) = self.layout_tree(
                child,
                self_dims_with_height(self_dims, content_height),
                metrics,
            ) {
                content_width = content_width.max(child_dimensions.content.width);
            }
            if let Some(child_layout) = self.layouts.get(&child) {
                content_height += child_layout.dimensions.margin_box().height;
            }
        }
        if let Some(layout) = self.layouts.get_mut(&id) {
            layout.dimensions.full.height = content_height;
            layout.dimensions.content.height = content_height;
            layout.dimensions.content.width = content_width;
        }
    }
}

#[derive(Clone, Debug)]
pub struct DomLayout {
    layout: Arc<Mutex<PageLayout>>,
}

impl DomLayout {
    pub fn new(node: StyledNode, viewport: Dimensions, metrics: &dyn FontMetrics) -> Self {
        let page_layout = PageLayout::new(node, viewport, metrics);
        Self {
            layout: Arc::new(Mutex::new(page_layout)),
        }
    }

    pub fn lock(&self) -> AppResult<MutexGuard<'_, PageLayout>> {
        self.layout
            .lock()
            .map_err(|e| AppError::InvalidState(e.to_string()))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct ElementLengths {
    width: LengthOrAuto,

    margin_left: LengthOrAuto,
    margin_right: LengthOrAuto,

    border_left: LengthOrAuto,
    border_right: LengthOrAuto,

    padding_left: LengthOrAuto,
    padding_right: LengthOrAuto,
}

impl ElementLengths {
    fn get(style: Option<&StyledNode>, cb_width: f32) -> Self {
        let zero = Length(0.0);
        let width = style
            .map(|style| resolve_width(style, cb_width))
            .unwrap_or(Auto);
        Self {
            width,

            margin_left: lookup_len(style, &["margin-left", "margin"], &zero),
            margin_right: lookup_len(style, &["margin-right", "margin"], &zero),

            border_left: lookup_len(
                style,
                &["border-left-width", "border-width", "border"],
                &zero,
            ),
            border_right: lookup_len(
                style,
                &["border-right-width", "border-width", "border"],
                &zero,
            ),

            padding_left: lookup_len(style, &["padding-left", "padding"], &zero),
            padding_right: lookup_len(style, &["padding-right", "padding"], &zero),
        }
    }

    fn total_width(&self) -> f32 {
        [
            &self.width,
            &self.margin_left,
            &self.margin_right,
            &self.border_left,
            &self.border_right,
            &self.padding_left,
            &self.padding_right,
        ]
        .iter()
        .map(|v| v.to_px())
        .sum()
    }
}

#[derive(Clone, Debug)]
pub struct LayoutBox {
    pub level: i32,
    pub dimensions: Dimensions,
    pub box_type: BoxType,
    pub children: Vec<NodeId>,
    /// Positioned text produced whtn this box runs on inline formatting
    /// context. only anonymous/inline boxes fill this in' the renderer reads
    /// it to draw glyphs.
    pub fragments: Vec<InlineFragment>,
}

#[derive(Clone, Copy)]
enum FlowKind {
    Table,
    Block,
    Inline,
    InlineBlock,
}

impl LayoutBox {
    pub fn styled_node(&self) -> Option<&StyledNode> {
        match &self.box_type {
            BoxType::Block(node)
            | BoxType::InlineBlock(node)
            | BoxType::Inline(node)
            | BoxType::Table(node)
            | BoxType::TableCaption(node)
            | BoxType::TableHeaderGroup(node)
            | BoxType::TableRowGroup(node)
            | BoxType::TableRow(node)
            | BoxType::TableCell(node)
            | BoxType::TableFooterGroup(node) => Some(node),
            BoxType::Anonymous => None,
        }
    }

    pub fn tag_name(&self) -> Option<&str> {
        self.box_type.get_tag_name()
    }

    pub fn get_attribute(&self, attr: &str) -> Option<&str> {
        self.box_type.get_attribute(attr)
    }

    pub fn get_text(&self) -> Option<&str> {
        self.box_type.get_text()
    }

    fn new(level: i32, box_type: BoxType) -> Self {
        Self {
            level,
            box_type,
            dimensions: Dimensions::default(),
            children: vec![],
            fragments: vec![],
        }
    }

    fn inline_container<'a>(
        &mut self,
        id_gen: &NodeIdGen,
        layouts: &'a mut HashMap<NodeId, LayoutBox>,
    ) -> &'a mut LayoutBox {
        let need_new = if let Some(last) = self.children.last()
            && let Some(last) = layouts.get(last)
            && matches!(last.box_type, BoxType::Anonymous | BoxType::Inline(_))
        {
            false
        } else {
            true
        };
        if need_new {
            let id = id_gen.next();
            layouts.insert(id, LayoutBox::new(self.level + 1, BoxType::Anonymous));
            self.children.push(id);
        }
        let id = self.children.last().unwrap();
        layouts.get_mut(id).unwrap()
    }

    fn calculate_block_position(&mut self, containing_block: Dimensions) {
        let style = self.style();
        let zero = Length(0.0);

        let d = &self.dimensions;

        let margin_top = lookup_len(style, &["margin-top", "margin"], &zero).to_px();
        let margin_bottom = lookup_len(style, &["margin-bottom", "margin"], &zero).to_px();
        let border_top = lookup_len(
            style,
            &["border-top-width", "border-width", "border"],
            &zero,
        )
        .to_px();
        let border_bottom = lookup_len(
            style,
            &["border-bottom-width", "border-width", "border"],
            &zero,
        )
        .to_px();
        let padding_top = lookup_len(style, &["padding-top", "padding"], &zero).to_px();
        let padding_bottom = lookup_len(style, &["padding-bottom", "padding"], &zero).to_px();

        let content_x = containing_block.full.x + d.margin.left + d.border.left + d.padding.left;
        let content_y = containing_block.full.height
            + containing_block.full.y
            + margin_top
            + border_top
            + padding_top;

        let d = &mut self.dimensions;

        d.margin.top = margin_top;
        d.margin.bottom = margin_bottom;
        d.border.top = border_top;
        d.border.bottom = border_bottom;
        d.padding.top = padding_top;
        d.padding.bottom = padding_bottom;

        d.full.x = content_x;
        d.full.y = content_y;

        d.content.x = content_x;
        d.content.y = content_y;
    }

    fn calculate_block_height(&mut self) {
        if let Some(h) = self.style().and_then(|s| length_px(s, "height")) {
            self.dimensions.full.height = h;
        }
    }

    fn style(&self) -> Option<&StyledNode> {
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
    d.full.height = height;
    d
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum LengthOrAuto {
    Length(f32),
    #[default]
    Auto,
}

pub use box_type::BoxType;
pub use node::NodeId;

use crate::layout::inline_style::InlineStyle;
use crate::layout::rectangle::Rectangle;
use LengthOrAuto::{Auto, Length};
use common::{AppResult, error::AppError, point::Point};
use node::NodeIdGen;
use rstar::{AABB, RTree};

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
            Some(Value::Keyword(k)) if k == "auto" => return Auto,
            Some(v @ Value::Length(..)) => return Length(v.to_px()),
            _ => {}
        }
    }
    *default
}

// --- Inline formatting context
// This is the line-breaker: it walks the inline boxes, splits their text into
// words, and flows the words left-to-right, wrapping to a new line whenever the
// next word would overshoot the available widthd. Mixed styles (a bold word
// next to a link next to plain text) all share the same line.

const DEFAULT_FONT_SIZE: f32 = 16.0;

/// A fragment still on the line being build; the baseline is assigned once we
/// know the line's tallest glyph
struct PendingFragment {
    frag: InlineFragment,
    ascent: f32,
    line_height: f32,
}

/// Flows inline content into wrapped lines, accumulation [`InlineFragment`]s.
struct InlineFlow<'m> {
    /// original coordinates
    x: f32,
    y: f32,

    /// fit in containing block
    layouts: &'m HashMap<NodeId, LayoutBox>,
    metrics: &'m dyn FontMetrics,
    available_width: f32,
    cursor_x: f32,
    line_top: f32,
    /// Fragments on the line currently being build (baseline filled in by `break_line`).
    current_line: Vec<PendingFragment>,
    fragments: Vec<InlineFragment>,
    pending_space: bool,
    height: f32,
    max_x: f32,
    size: f32,
}

impl<'m> InlineFlow<'m> {
    fn new(
        x: f32,
        y: f32,
        available_width: f32,
        metrics: &'m dyn FontMetrics,
        layouts: &'m HashMap<NodeId, LayoutBox>,
    ) -> Self {
        Self {
            x,
            y,

            layouts,
            metrics,
            available_width,

            cursor_x: x,
            line_top: y,
            current_line: vec![],
            fragments: vec![],
            pending_space: false,
            max_x: 0.0,
            height: 0.0,
            size: DEFAULT_FONT_SIZE,
        }
    }

    fn add_box(&mut self, b: &LayoutBox) {
        if let Some(node) = b.styled_node() {
            if let Node::Text(text) = &node.node {
                self.add_text(text, InlineStyle::from_node(node));
                return;
            }
            if node.node.is_br() {
                self.break_line();
                return;
            }
        }
        // Horizontal margins of inline elements take part in the line box
        let style = b.styled_node();
        self.add_left_margin(style);
        for child in &b.children {
            if let Some(child) = self.layouts.get(child) {
                self.add_box(child);
            }
        }
        self.add_right_margin(style);
    }

    fn add_left_margin(&mut self, style: Option<&StyledNode>) {
        self.add_margin(style, &["margin-left", "margin"]);
    }

    fn add_right_margin(&mut self, style: Option<&StyledNode>) {
        self.add_margin(style, &["margin-right", "margin"]);
    }

    fn add_margin(&mut self, style: Option<&StyledNode>, names: &[&str]) {
        let zero = Length(0.0);
        let len = lookup_len(style, names, &zero).to_px();
        self.cursor_x += len;
    }

    fn add_text(&mut self, text: &str, style: InlineStyle) {
        // 'white-spze: normal': every run of whitespace collapses into a
        // single space that is honored between words. Only ASCII whitespace
        // collapsed; '&nbsp;' (U+00A0) stays glued to its neighbours, which
        // keeps runs like "47&nbsp;comments" from breaking apart.
        let leading_ws = text.starts_with(|c: char| c.is_ascii_whitespace());
        let trailing_ws = text.ends_with(|c: char| c.is_ascii_whitespace());
        let words: Vec<&str> = text.split_ascii_whitespace().collect();

        if words.is_empty() {
            self.pending_space |= leading_ws || trailing_ws;
            return;
        }
        if leading_ws {
            self.pending_space = true;
        }
        let last = words.len() - 1;
        for (i, word) in words.into_iter().enumerate() {
            self.place_word(word, style);
            if i < last {
                self.pending_space = true;
            }
        }
        if trailing_ws {
            self.pending_space = true;
        }
    }

    fn place_word(&mut self, word: &str, style: InlineStyle) {
        let word_w = self.metrics.measure(word, style.size, style.face);
        // A collapsible space at the start of a line is removed, so the
        // pending space is only honored when the line already has content.
        let at_line_start = self.current_line.is_empty();
        let space_w = if self.pending_space && !at_line_start {
            self.metrics.measure(" ", style.size, style.face)
        } else {
            0.0
        };

        let overflows = self.cursor_x + space_w + word_w > self.x + self.available_width;
        let m = self.metrics.line_metrics(style.size, style.face);
        self.size = style.size;
        if overflows && !at_line_start {
            self.break_line();
        } else {
            self.cursor_x += space_w;
        }
        self.pending_space = false;

        self.current_line.push(PendingFragment {
            frag: InlineFragment {
                text: word.to_string(),
                x: self.cursor_x,
                baseline: 0.0,
                width: word_w,
                font_size: style.size,
                face: style.face,
                color: style.color,
            },
            ascent: m.ascent,
            line_height: m.line_height,
        });
        self.cursor_x += word_w;
        self.max_x = self.max_x.max(self.cursor_x);
    }

    /// End the current line: align everyone to the tallest baseline, commit the
    /// fragments, and drop down to the next line.
    fn break_line(&mut self) {
        let (max_ascent, line_height) = self.get_max_ascent_and_line_height();
        let baseline = self.line_top + max_ascent;

        for mut pf in self.current_line.drain(..) {
            pf.frag.baseline = baseline;
            self.fragments.push(pf.frag);
        }
        self.line_top += line_height;
        self.cursor_x = self.x;
        self.pending_space = false;
        self.height = self.line_top - self.y;
    }

    fn get_max_ascent_and_line_height(&self) -> (f32, f32) {
        let (max_ascent, line_height) = self
            .current_line
            .iter()
            .fold((0.0_f32, 0.0_f32), |(a, h), pf| {
                (a.max(pf.ascent), h.max(pf.line_height))
            });
        // An empty line (e.g. a leading <br>) still advances by a default height.
        let line_height = if self.current_line.is_empty() {
            self.metrics
                .line_metrics(self.size, FontFace::Regular)
                .line_height
        } else {
            line_height
        };
        (max_ascent, line_height)
    }

    fn finish(&mut self) -> Dimensions {
        if !self.current_line.is_empty() {
            self.break_line();
        }
        let content = Rectangle::new(self.x, self.y, self.max_x, self.line_top);
        Dimensions {
            full: content,
            content,
            ..Default::default()
        }
    }
}

fn build_layout_tree(
    level: i32,
    id_gen: &NodeIdGen,
    layouts: &mut HashMap<NodeId, LayoutBox>,
    mut style_node: StyledNode,
) -> NodeId {
    let id = id_gen.next();
    let children = std::mem::take(&mut style_node.children);
    let mut root = LayoutBox::new(level, box_type_for(style_node));
    for child in children {
        match effective_display(&child) {
            Display::None => {}
            Display::Inline => {
                let child = build_layout_tree(level + 1, id_gen, layouts, child);
                root.inline_container(id_gen, layouts).children.push(child);
            }
            _ => root
                .children
                .push(build_layout_tree(level + 1, id_gen, layouts, child)),
        }
    }
    layouts.insert(id, root);
    id
}

fn box_type_for(node: StyledNode) -> BoxType {
    match effective_display(&node) {
        Display::Inline => BoxType::Inline(node),
        Display::InlineBlock => BoxType::InlineBlock(node),
        Display::Table => BoxType::Table(node),
        Display::TableRow => BoxType::TableRow(node),
        Display::TableCell => BoxType::TableCell(node),
        Display::TableCaption => BoxType::TableCaption(node),
        Display::TableRowGroup => BoxType::TableRowGroup(node),
        Display::TableHeaderGroup => BoxType::TableHeaderGroup(node),
        Display::TableFooterGroup => BoxType::TableFooterGroup(node),
        _ => BoxType::Block(node),
    }
}

fn effective_display(node: &StyledNode) -> Display {
    match node.display() {
        Display::Inline if node.children.iter().any(is_block_level) => Display::Block,
        d => d,
    }
}

fn is_block_level(node: &StyledNode) -> bool {
    match node.display() {
        Display::Inline => node.children.iter().any(is_block_level),
        Display::None => false,
        Display::TableCell => false,
        Display::TableRow => false,
        _ => true,
    }
}

fn print_box(layouts: &HashMap<NodeId, LayoutBox>, id: NodeId, depth: usize, out: &mut String) {
    let Some(b) = layouts.get(&id) else {
        return;
    };
    let indent = "  ".repeat(depth);
    let label = match &b.box_type {
        BoxType::Block(n) => format!("block <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::Inline(n) => format!("inline <{}>", n.node.tag_name().unwrap_or("#text")),
        BoxType::InlineBlock(n) => format!("inline block <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::Table(n) => format!("table <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::TableCaption(n) => {
            format!("table-caption <{}>", n.node.tag_name().unwrap_or("?"))
        }
        BoxType::TableHeaderGroup(n) => {
            format!("table-header-group <{}>", n.node.tag_name().unwrap_or("?"))
        }
        BoxType::TableRowGroup(n) => {
            format!("table-row-group <{}>", n.node.tag_name().unwrap_or("?"))
        }
        BoxType::TableRow(n) => format!("table-row <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::TableCell(n) => format!("table-cell <{}>", n.node.tag_name().unwrap_or("?")),
        BoxType::TableFooterGroup(n) => {
            format!("table-footer-group <{}>", n.node.tag_name().unwrap_or("?"))
        }
        BoxType::Anonymous => "anonymous".to_owned(),
    };
    let c = b.dimensions.full;
    out.push_str(&format!(
        "{indent}{label} @ ({:.0},{:.0}) {:.0}x{:.0}\n",
        c.x, c.y, c.width, c.height
    ));
    for child in &b.children {
        print_box(layouts, *child, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use crate::{css::Stylesheet, html::Html, layout::rectangle::Rectangle, text::LineMetrics};

    use super::*;

    /// Deterministic stand-in for a real font stack: each character is half an
    /// em wide and lines are 1.2em tall.
    struct TestFonts;

    impl FontMetrics for TestFonts {
        fn measure(&self, text: &str, size: f32, _: FontFace) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }

        fn line_metrics(&self, size: f32, _: FontFace) -> crate::text::LineMetrics {
            LineMetrics {
                ascent: size * 0.8,
                descent: size * 0.2,
                line_height: size * 1.2,
            }
        }
    }

    fn page_layout(styled: StyledNode, width: f32) -> PageLayout {
        let viewport = Dimensions {
            full: Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height: 0.0,
            },
            ..Default::default()
        };
        PageLayout::new(styled, viewport, &TestFonts)
    }

    fn layout(html: &str, css: &str, width: f32) -> String {
        let dom = Html::parse(html);
        let sheet = Stylesheet::parse(css);
        let styled = StyledNode::style_tree(dom, sheet);
        page_layout(styled, width).tree_to_string()
    }

    fn all_fragments(page: &PageLayout, out: &mut Vec<InlineFragment>) {
        fn walk(page: &PageLayout, id: NodeId, out: &mut Vec<InlineFragment>) {
            if let Some(b) = page.get(id) {
                out.extend(b.fragments.iter().cloned());
                for c in &b.children {
                    walk(page, *c, out);
                }
            }
        }
        walk(page, page.root(), out);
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

    #[test]
    fn text_flows_into_wrapped_lines() {
        let dom = Html::parse("<p>one two three four five</p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 40.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);
        let distinct_baselines: std::collections::BTreeSet<i32> =
            frags.iter().map(|f| f.baseline as i32).collect();
        assert!(
            distinct_baselines.len() >= 4,
            "expected wrapping onto multiply lines, got {frags:#?}"
        );
        assert!(frags.iter().any(|f| f.text == "four"));
    }

    #[test]
    fn br_forces_a_line_break() {
        let dom = Html::parse("<p>line one<br>line two</p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);
        let one = frags.iter().find(|f| f.text == "one").unwrap().baseline;
        let two = frags.iter().find(|f| f.text == "two").unwrap().baseline;
        assert!(two > one, "second line should be below the first");
    }

    #[test]
    fn words_share_a_line_and_acuumulate_x() {
        let dom = Html::parse("<p>html world</p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);
        assert_eq!(frags.len(), 2);
        assert!(
            frags[0].baseline > 0.0,
            "fragments need a positive baseline"
        );
        assert_eq!(frags[0].baseline, frags[1].baseline);
        assert!(frags[1].x > frags[0].x);
    }

    #[test]
    fn bold_and_italic_markup_select_the_right_face() {
        let dom = Html::parse("<p>plain <b>strong</b> <i>slanted</i></p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);
        assert!(
            frags
                .iter()
                .any(|f| f.text == "plain" && f.face == FontFace::Regular)
        );
        assert!(
            frags
                .iter()
                .any(|f| f.text == "strong" && f.face == FontFace::Bold)
        );
        assert!(
            frags
                .iter()
                .any(|f| f.text == "slanted" && f.face == FontFace::Italic)
        );
    }

    #[test]
    fn whitespace_between_inline_elements_collapsed_to_one_space() {
        let dom = Html::parse(
            "<p><span>106 points</span> by <a href='u'>user</a> | <a href='h'>hide</a></p>",
        );
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);

        let texts: Vec<&str> = frags.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["106", "points", "by", "user", "|", "hide"],
            "inline siblings must stay separated by collapsed spaces"
        );
        for pair in frags.windows(2) {
            let gap = pair[1].x - (pair[0].x + pair[0].width);
            let space_w = 0.5 * pair[0].font_size;
            assert!(
                (gap - space_w).abs() < 0.01,
                "expected a single space between {:?} and {:?}, got gap {gap}",
                pair[0].text,
                pair[1].text
            );
        }
    }

    #[test]
    fn leading_whitespace_is_dropped_at_line_start() {
        let dom = Html::parse("<p>  lots  of space</p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);

        assert_eq!(frags[0].text, "lots");
        assert_eq!(
            frags[0].x, 0.0,
            "leading whitespace must not indent the first line"
        );
        let gap = frags[1].x - (frags[0].x + frags[0].width);
        assert!(
            (gap - 0.5 * frags[0].font_size).abs() < 0.01,
            "inner whitespace still collapses to one space, got gap {gap}"
        );
    }

    #[test]
    fn nbsp_keeps_words_glued_together() {
        let dom = Html::parse("<p>47&nbsp;comments</p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);

        assert_eq!(
            frags.len(),
            1,
            "&nbsp; must not act as a word separator or collapse away"
        );
        assert_eq!(frags[0].text, "47\u{a0}comments");
    }

    #[test]
    fn inline_horizontal_margins_take_part_in_the_line() {
        let dom = Html::parse("<p><b class='name'>News</b><a href='x'>new</a></p>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; } .name { margin-right: 5px; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let lb = page_layout(styled, 400.0);
        let mut frags = vec![];
        all_fragments(&lb, &mut frags);

        assert_eq!(frags.len(), 2);
        let gap = frags[1].x - (frags[0].x + frags[0].width);
        assert!(
            (gap - 5.0).abs() < 0.01,
            "margin-right: 5px should open the gap, got {gap}"
        );
    }

    #[test]
    fn rtree_indexing() {
        let dom = Html::parse("<div>Hello world</div>");
        let sheet = Stylesheet::parse("html, body, p { margin: 0; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let pl = page_layout(styled, 400.0);
        pl.find_by_position(Point::new(5f32, 2f32), 1f32)
            .expect("found 'Hello world' text");
    }
}
