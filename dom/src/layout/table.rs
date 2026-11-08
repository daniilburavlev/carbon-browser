use crate::{
    layout::{
        InlineFlow, LengthOrAuto, NodeId, PageLayout, box_type::BoxType, dimensions::Dimensions,
        lookup_len, rectangle::Rectangle, resolve_width,
    },
    text::FontMetrics,
};

const UNBOUNDED: f32 = 1_000_000.0;

pub(super) fn layout_table(
    page: &mut PageLayout,
    node_id: NodeId,
    containing_block: Dimensions,
    metrics: &dyn FontMetrics,
) {
    let structure = collect_structure(page, node_id);
    let column_count = structure
        .rows
        .iter()
        .map(|row| row.cells.iter().map(|cell| cell.span).sum::<usize>())
        .max()
        .unwrap_or(0);

    let mut preferred = vec![0.0f32; column_count];
    let mut minimum = vec![0.0f32; column_count];
    let mut spanning = vec![];

    for row in &structure.rows {
        let mut col = 0usize;
        for cell in row.cells.iter() {
            let span = cell.span.min(column_count - col).max(1);
            let chrome = horizontal_chrome(page, cell.id);
            let max_content = max_content_width(page, cell.id, metrics) + chrome;
            let min_content = min_content_width(page, cell.id, metrics) + chrome;
            if span == 1 {
                preferred[col] = preferred[col].max(max_content);
                minimum[col] = minimum[col].max(min_content);
                if let Some(hint) = specified_width(page, cell.id) {
                    preferred[col] = preferred[col].max(hint + chrome);
                    minimum[col] = minimum[col].max(hint + chrome);
                }
            } else {
                spanning.push((col, span, max_content, min_content));
            }
            col += span;
        }
    }

    for (start, span, max_content, min_content) in spanning {
        let end = (start + span).min(column_count);
        distribute_deficit(&mut preferred[start..end], max_content);
        distribute_deficit(&mut minimum[start..end], min_content);
    }

    let available = containing_block.content.width;
    let specified = page
        .get(node_id)
        .and_then(|table| table.style())
        .map(|style| resolve_width(style, available));
    let caption_min = structure
        .caption
        .map(|caption| min_content_width(page, caption, metrics))
        .unwrap_or_default();
    let table_width = match specified {
        Some(LengthOrAuto::Length(w)) => w,
        _ => preferred
            .iter()
            .sum::<f32>()
            .max(caption_min)
            .min(available),
    };

    let (table_x, table_y) = match page.get(node_id) {
        Some(table) => (table.dimensions.content.x, table.dimensions.content.y),
        None => return,
    };
    let columns = assign_columns(&preferred, &minimum, table_width);
    let mut column_x = vec![table_x; columns.len()];
    for j in 1..columns.len() {
        column_x[j] = column_x[j - 1] + columns[j - 1];
    }

    let mut cursor_y = table_y;
    if let Some(caption) = structure.caption {
        page.layout_tree(caption, block_at(table_x, table_y, table_width), metrics);
        cursor_y += page
            .get(caption)
            .map(|caption| caption.dimensions.margin_box().height)
            .unwrap_or_default();
    }

    let mut group_top = vec![f32::INFINITY; structure.groups.len()];
    let mut group_bottom = vec![f32::NEG_INFINITY; structure.groups.len()];

    for row in &structure.rows {
        let mut row_height = 0.0f32;
        let mut col = 0usize;
        for cell in &row.cells {
            let span = cell.span.min(column_count - col).max(1);
            let x = column_x[col];
            let width: f32 = columns[col..col + span].iter().sum();
            page.layout_tree(cell.id, block_at(x, cursor_y, width), metrics);
            let cell_height = page
                .get(cell.id)
                .map(|cell| cell.dimensions.margin_box().height)
                .unwrap_or_default();
            row_height = row_height.max(cell_height);
            col += span;
        }
        for cell in &row.cells {
            if let Some(cell_box) = page.layouts.get_mut(&cell.id) {
                let d = &cell_box.dimensions;
                let chrome = d.margin.top
                    + d.margin.bottom
                    + d.border.top
                    + d.border.bottom
                    + d.padding.top
                    + d.padding.bottom;
                cell_box.dimensions.content.height = (row_height - chrome).max(0.0);
            }
        }
        if let Some(group) = row.group {
            group_top[group] = group_top[group].min(cursor_y);
            group_bottom[group] = group_bottom[group].max(cursor_y + row_height);
        }
        if let Some(row_box) = page.layouts.get_mut(&row.id) {
            row_box.dimensions.content = Rectangle {
                x: table_x,
                y: cursor_y,
                width: table_width,
                height: row_height,
            };
        }
        cursor_y += row_height;
    }

    for (g, &group) in structure.groups.iter().enumerate() {
        let (top, bottom) = (group_top[g], group_bottom[g]);
        if top <= bottom
            && let Some(group_box) = page.layouts.get_mut(&group)
        {
            group_box.dimensions.content = Rectangle {
                x: table_x,
                y: top,
                width: table_width,
                height: bottom - top,
            };
        }
    }

    if let Some(table) = page.layouts.get_mut(&node_id) {
        table.dimensions.content.width = table_width;
        table.dimensions.content.height = cursor_y - table_y;
    }
}

#[derive(Default)]
struct Structure {
    caption: Option<NodeId>,
    groups: Vec<NodeId>,
    rows: Vec<RowData>,
}

struct RowData {
    id: NodeId,
    group: Option<usize>,
    cells: Vec<CellData>,
}

#[derive(Clone, Copy)]
struct CellData {
    id: NodeId,
    span: usize,
}

fn collect_structure(page: &PageLayout, table: NodeId) -> Structure {
    let mut structure = Structure::default();
    let Some(table_box) = page.get(table) else {
        return structure;
    };
    for &child in &table_box.children {
        let Some(child_box) = page.get(child) else {
            continue;
        };
        match &child_box.box_type {
            BoxType::TableCaption(_) => {
                if structure.caption.is_none() {
                    structure.caption = Some(child);
                }
            }
            BoxType::TableHeaderGroup(_) | BoxType::TableRowGroup(_) => {
                let group = structure.groups.len();
                structure.groups.push(child);
                for &grand_child in &child_box.children {
                    let is_row = page
                        .get(grand_child)
                        .is_some_and(|row| matches!(row.box_type, BoxType::TableRow(_)));
                    if is_row {
                        structure.rows.push(RowData {
                            id: grand_child,
                            group: Some(group),
                            cells: cells_of(page, grand_child),
                        });
                    }
                }
            }
            BoxType::TableFooterGroup(_) => {
                structure.groups.push(child);
            }
            BoxType::TableRow(_) => structure.rows.push(RowData {
                id: child,
                group: None,
                cells: cells_of(page, child),
            }),
            _ => {}
        }
    }
    structure
}

fn cells_of(page: &PageLayout, row: NodeId) -> Vec<CellData> {
    let Some(row_box) = page.get(row) else {
        return vec![];
    };
    row_box
        .children
        .iter()
        .filter(|&&cell| {
            page.get(cell)
                .is_some_and(|cell_box| matches!(cell_box.box_type, BoxType::TableCell(_)))
        })
        .map(|&cell| CellData {
            id: cell,
            span: span_of(page, cell),
        })
        .collect()
}

fn span_of(page: &PageLayout, cell: NodeId) -> usize {
    page.get(cell)
        .and_then(|cell| cell.styled_node())
        .and_then(|node| node.get_attribute("colspan"))
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(1)
        .max(1)
}

fn distribute_deficit(columns: &mut [f32], wanted: f32) {
    let total: f32 = columns.iter().sum();
    if wanted > total && !columns.is_empty() {
        let extra = (wanted - total) / columns.len() as f32;
        for column in columns.iter_mut() {
            *column += extra;
        }
    }
}

fn horizontal_chrome(page: &PageLayout, cell: NodeId) -> f32 {
    let style = page.get(cell).and_then(|cell| cell.style());
    let zero = LengthOrAuto::Length(0.0);
    [
        lookup_len(style, &["margin-left", "margin"], &zero),
        lookup_len(style, &["margin-right", "margin"], &zero),
        lookup_len(
            style,
            &["border-left-width", "border-width", "border"],
            &zero,
        ),
        lookup_len(
            style,
            &["border-right-width", "border-width", "border"],
            &zero,
        ),
        lookup_len(style, &["padding-left", "padding"], &zero),
        lookup_len(style, &["padding-right", "padding"], &zero),
    ]
    .into_iter()
    .map(LengthOrAuto::to_px)
    .sum()
}

fn specified_width(page: &PageLayout, cell: NodeId) -> Option<f32> {
    let style = page.get(cell)?.style()?;
    match resolve_width(style, 0.0) {
        LengthOrAuto::Length(w) if w > 0.0 => Some(w),
        _ => None,
    }
}

fn max_content_width(page: &PageLayout, cell: NodeId, metrics: &dyn FontMetrics) -> f32 {
    flow_width(page, cell, metrics, UNBOUNDED)
}

fn min_content_width(page: &PageLayout, cell: NodeId, metrics: &dyn FontMetrics) -> f32 {
    flow_width(page, cell, metrics, 0.0)
}

fn flow_width(page: &PageLayout, cell: NodeId, metrics: &dyn FontMetrics, avail: f32) -> f32 {
    let Some(cell_box) = page.get(cell) else {
        return 0.0;
    };
    let origin = cell_box.dimensions.content;
    let mut flow = InlineFlow::new(origin.x, origin.y, avail, metrics, &page.layouts);
    for id in &cell_box.children {
        if let Some(child) = page.layouts.get(id) {
            flow.add_box(child);
        }
    }
    flow.finish();
    (flow.max_x - flow.line_start_x).max(0.0)
}

fn assign_columns(preferred: &[f32], minimum: &[f32], table_width: f32) -> Vec<f32> {
    let count = preferred.len();
    if count == 0 {
        return vec![];
    }
    let total: f32 = preferred.iter().sum();
    let mut columns = preferred.to_vec();
    if table_width > total {
        let extra = (table_width - total) / count as f32;
        for column in &mut columns {
            *column += extra;
        }
    } else if table_width < total {
        let scale = if total > 0.0 {
            table_width / total
        } else {
            0.0
        };
        for column in &mut columns {
            *column += scale;
        }
        for (j, column) in columns.iter_mut().enumerate() {
            *column = column.max(minimum[j]);
        }
        let floored: f32 = columns.iter().sum();
        if floored > table_width && floored > 0.0 {
            let scale = table_width / floored;
            for column in &mut columns {
                *column *= scale;
            }
        }
    }
    columns
}

fn block_at(x: f32, y: f32, width: f32) -> Dimensions {
    Dimensions {
        content: Rectangle {
            x,
            y,
            width,
            height: 0.0,
        },
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        css::Stylesheet,
        html::Html,
        style::StyledNode,
        text::{InlineFragment, LineMetrics},
    };

    use super::*;

    struct TestFonts;

    impl FontMetrics for TestFonts {
        fn measure(&self, text: &str, size: f32, _: crate::text::FontFace) -> f32 {
            text.chars().count() as f32 * size * 0.5
        }

        fn line_metrics(&self, size: f32, _: crate::text::FontFace) -> crate::text::LineMetrics {
            LineMetrics {
                ascent: size * 0.8,
                descent: size * 0.2,
                line_height: size * 1.2,
            }
        }
    }

    fn layout_table_page(html: &str, css: &str, width: f32) -> PageLayout {
        let dom = Html::parse(html);
        let sheet = Stylesheet::parse(css);
        let styled = StyledNode::style_tree(dom, sheet);
        let viewport = Dimensions {
            content: Rectangle {
                x: 0.0,
                y: 0.0,
                width,
                height: 0.0,
            },
            ..Default::default()
        };
        PageLayout::new(styled, viewport, &TestFonts)
    }

    fn find_all(page: &PageLayout, id: NodeId, tag: &str, out: &mut Vec<NodeId>) {
        if let Some(box_) = page.get(id) {
            if box_.box_type.tag_name() == Some(tag) {
                out.push(id);
            }
            for &child in &box_.children {
                find_all(page, child, tag, out);
            }
        }
    }

    fn find_table(page: &PageLayout) -> NodeId {
        let mut tables = vec![];
        find_all(page, page.root(), "table", &mut tables);
        tables.first().copied().expect("a <table> box")
    }

    fn content(page: &PageLayout, id: NodeId) -> Rectangle {
        page.get(id).expect("box exists").dimensions.content
    }

    fn assert_eq_approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.01,
            "expected {expected}, got {actual}"
        )
    }

    fn collect_fragments(page: &PageLayout, id: NodeId, out: &mut Vec<InlineFragment>) {
        if let Some(box_) = page.get(id) {
            out.extend(box_.fragments.iter().cloned());
            for &child in &box_.children {
                collect_fragments(page, child, out);
            }
        }
    }

    const CHAR: f32 = 8.0;
    const LINE: f32 = 16.0 * 1.2;
    const PAD: f32 = 2.0;
    const ROW: f32 = LINE + 2.0 * PAD;

    #[test]
    fn cells_are_placed_side_by_side_and_rows_stack() {
        let html = r#"
        <body>
          <table>
            <tr>
              <th>Id</th>
              <th>Name</th>
            </tr>
            <tr>
              <th>10</th>
              <td>John</td>
            </tr>
          </table>
        </body>"#;
        let page = layout_table_page(html, "body { margin: 0; }", 400.0);
        let table = find_table(&page);

        let mut ths = vec![];
        find_all(&page, table, "th", &mut ths);
        let mut tds = vec![];
        find_all(&page, table, "td", &mut tds);
        assert_eq!(ths.len(), 3, "two header cells in row 1, one in row 2");
        assert_eq!(tds.len(), 1);

        let (col1, col2) = (2.0 * CHAR + 2.0 * PAD, 4.0 * CHAR + 2.0 * PAD);

        let id_cell = content(&page, ths[0]);
        assert_eq_approx(id_cell.x, PAD);
        assert_eq_approx(id_cell.y, PAD);
        assert_eq_approx(id_cell.width, 2.0 * CHAR);

        let name_cell = content(&page, ths[1]);
        assert_eq_approx(name_cell.x, col1 + PAD);
        assert_eq_approx(name_cell.y, PAD);
        assert_eq_approx(name_cell.width, 4.0 * CHAR);

        let ten_cell = content(&page, ths[2]);
        assert_eq_approx(ten_cell.x, PAD);
        assert_eq_approx(ten_cell.y, ROW + PAD);

        let john_cell = content(&page, tds[0]);
        assert_eq_approx(john_cell.x, col1 + PAD);
        assert_eq_approx(john_cell.y, ROW + PAD);

        let table_box = content(&page, table);
        assert_eq_approx(table_box.width, col1 + col2);
        assert_eq_approx(table_box.height, 2.0 * ROW);
    }

    #[test]
    fn caption_sits_above_the_rows() {
        let html = r#"
        <body>
          <table>
            <caption>Caption</caption>
            <tr>
              <td>x</td>
            </tr>
          </table>
        </body>
        "#;
        let page = layout_table_page(html, "body { margin: 0; }", 400.0);
        let table = find_table(&page);

        let mut captions = vec![];
        find_all(&page, table, "caption", &mut captions);
        let mut tds = vec![];
        find_all(&page, table, "td", &mut tds);
        assert_eq!(captions.len(), 1);

        let table_box = content(&page, table);
        let caption_box = content(&page, captions[0]);
        assert_eq_approx(caption_box.y, table_box.y);
        assert_eq_approx(caption_box.height, LINE);

        let cell = content(&page, tds[0]);
        assert_eq_approx(cell.y, LINE + PAD);
        assert_eq_approx(table_box.height, LINE + ROW);
    }

    #[test]
    fn specified_table_width_distributes_extra_space() {
        let html = r#"
        <body>
          <table>
            <tr>
              <td>a</td>
              <td>b</td>
            </tr>
          </table>
        </body>
        "#;
        let page = layout_table_page(html, "body { margin: 0; } table { width: 100px; }", 400.0);
        let table = find_table(&page);

        let mut tds = vec![];
        find_all(&page, table, "td", &mut tds);
        assert_eq!(tds.len(), 2);

        assert_eq_approx(content(&page, table).width, 100.0);
        assert_eq_approx(content(&page, tds[0]).x, PAD);
        assert_eq_approx(content(&page, tds[1]).x, 50.0 + PAD);
    }

    #[test]
    fn row_groups_stretch_over_their_rows() {
        let html = r#"
        <body>
        <table>
            <tbody>
            <tr>
                <td>a</td>
            </tr>
            <tr>
                <td>b</td>
            </tr>
            </tbody>
        </table>
        </body>
        "#;
        let page = layout_table_page(html, "body { margin: 0; }", 400.0);
        let table = find_table(&page);

        let mut tbodies = vec![];
        find_all(&page, table, "tbody", &mut tbodies);
        assert_eq!(tbodies.len(), 1);

        let table_box = content(&page, table);
        let tbody_box = content(&page, tbodies[0]);
        assert_eq_approx(tbody_box.x, table_box.x);
        assert_eq_approx(tbody_box.y, table_box.y);
        assert_eq_approx(tbody_box.width, table_box.width);
        assert_eq_approx(tbody_box.height, table_box.height);
    }

    #[test]
    fn cell_text_fragments_are_positioned_in_the_grid() {
        let html = r#"
        <body>
          <table>
            <tr>
              <th>Id</th>
            </tr>
            <tr>
              <td>John</td>
            </tr>
          </table>
        </body>
        "#;
        let page = layout_table_page(html, "body { margin: 0; }", 400.0);

        let mut frags = vec![];
        collect_fragments(&page, page.root(), &mut frags);
        let texts: Vec<&str> = frags.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(texts, vec!["Id", "John"], "both cell texts are flowed");

        let id = frags.iter().find(|f| f.text == "Id").expect("Id exists");
        assert_eq_approx(id.x, PAD);
        let john = frags
            .iter()
            .find(|f| f.text == "John")
            .expect("John exists");
        assert_eq_approx(john.x, PAD);
        assert!(
            john.baseline > id.baseline,
            "row 2 baseline must be below row 1"
        );
    }

    #[test]
    fn colspan_cell_spans_both_columns() {
        let html = r#"
        <body>
          <table>
            <tr>
              <td>a</td>
              <td>b</td>
            </tr>
            <tr>
              <td colspan="2">subtext line</td>
            </tr>
          </table>
        </body>
        "#;
        let page = layout_table_page(html, "body { margin: 0; }", 400.0);
        let table = find_table(&page);

        let mut tds = vec![];
        find_all(&page, table, "td", &mut tds);
        let table_width = content(&page, table).width;

        let wide = content(&page, tds[2]);
        assert_eq_approx(wide.x, PAD);
        assert_eq_approx(wide.width, table_width - 2.0 * PAD);

        assert_eq_approx(wide.height, LINE);
    }
}
