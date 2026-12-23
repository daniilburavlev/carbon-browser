use common::point::Point;
use dom::css::{Color, Value};
use dom::layout::LayoutBox;
use dom::style::find_tag;
use dom::{
    css::Stylesheet,
    html::Html,
    layout::{NodeId, PageLayout, dimensions::Dimensions, rectangle::Rectangle},
    style::StyledNode,
    text::{FontMetrics, InlineFragment, LineMetrics},
};

const EPSILON: f32 = 1e-10;
const DEFAULT_WIDTH: f32 = 1280.0f32;

const HACKERNEWS_PAGE: &str = include_str!("../../example/html/hackernews.html");

struct TestFonts;

impl FontMetrics for TestFonts {
    fn measure(&self, text: &str, size: f32, _: dom::text::FontFace) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }

    fn line_metrics(&self, size: f32, _: dom::text::FontFace) -> dom::text::LineMetrics {
        LineMetrics {
            ascent: size * 0.8,
            descent: size * 0.2,
            line_height: size * 1.2,
        }
    }
}

fn hackernews_fragments() -> Vec<InlineFragment> {
    let dom = Html::parse(HACKERNEWS_PAGE);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let viewport = viewport();
    let page = PageLayout::new(styled, viewport, &TestFonts);

    fn walk(page: &PageLayout, id: NodeId, out: &mut Vec<InlineFragment>) {
        if let Some(b) = page.get(id) {
            out.extend(b.fragments.iter().cloned());
            for child in page.children(id) {
                walk(page, *child, out);
            }
        }
    }

    let mut frags = vec![];
    walk(&page, page.root(), &mut frags);
    frags
}

fn viewport() -> Dimensions {
    Dimensions {
        full: Rectangle {
            x: 0.0,
            y: 0.0,
            width: DEFAULT_WIDTH,
            height: 0.0,
        },
        ..Default::default()
    }
}

fn find_page_layout_tags<'a>(page_layout: &'a PageLayout, tag: &str) -> Vec<&'a LayoutBox> {
    let mut layouts = vec![];
    for layout in page_layout.layouts() {
        if layout.tag_name() == Some(tag) {
            layouts.push(layout);
        }
    }
    layouts
}

#[test]
fn hackernews_links_use_the_site_color_not_the_default_blue() {
    let dom = Html::parse(HACKERNEWS_PAGE);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);

    let a = find_tag(&styled, "a").expect("the page must contain an <a> tag");
    let Value::ColorValue(color) = a.value("color").expect("links must have a color") else {
        panic!("invalid value type for 'a' color");
    };
    assert_eq!(
        color,
        Color::rgb(0, 0, 0),
        "a:link from the page styles must override the default link blue"
    );
}

#[test]
fn hackernews_inline_text_keeps_single_spaces() {
    let frags = hackernews_fragments();

    let points_by = frags
        .windows(2)
        .find(|pair| pair[0].text == "points" && pair[1].text == "by");
    let gap = points_by.map(|pair| pair[1].x - (pair[0].x + pair[0].width));
    let gap = gap.expect("a 'points by' word pair must exist on the page");
    assert!(
        gap > 1.0,
        "'points' and 'by' must by separated by a collapsed space, got gap {gap}"
    );

    let news_new = frags
        .windows(2)
        .find(|pair| pair[0].text == "News" && pair[1].text == "new");
    let gap = news_new.map(|pair| pair[1].x - (pair[0].x + pair[0].width));
    let gap = gap.expect("the 'Hacker News'/'new' pair must exist in the header");
    assert!(
        (gap - 5.0).abs() < 0.01,
        "'Hacker News' and 'new' are separated by the 5px hnname margin, got gap {gap}"
    );
}

fn float_equal(a: f32, b: f32, message: &str) {
    assert!((a - b).abs() < EPSILON, "{}", message);
}

#[test]
fn default_links_stylesheet() {
    let dom = Html::parse(
        r#"
    <div>
        <a href="https://example.com">Example</a>
    </div>
    "#,
    );
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let a = find_tag(&styled, "a").unwrap();
    let Value::ColorValue(color) = a.specified_values.get("color").unwrap() else {
        panic!("invalid value type for 'a' color");
    };
    assert_eq!(*color, Color::rgb(0, 0, 238));
}

#[test]
fn redefine_text_color() {
    let html = r#"
    <!doctype html>
    <html>
        <head>
          <style>.redefine { color: black; }</style>
        </head>
        <body>
            <a class="redefine" color="red" href="https://google.com">Google</a>
        </body>
    </html>
    "#;
    let dom = Html::parse(html);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let a = find_tag(&styled, "a").unwrap();
    let Value::ColorValue(color) = a.specified_values.get("color").unwrap() else {
        panic!("invalid value type for 'a' color");
    };
    assert_eq!(*color, Color::BLACK);
}

#[test]
fn index_areas() {
    let html = r#"
    <!doctype html>
    <html lang="en">
    <head>
        <style>
            div {
                width: 100px;
                height: 100px;
            }
        </style>
    </head>
    <body>
        <div></div>
        <div></div>
    </body>
    </html>
    "#;
    let dom = Html::parse(html);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let pl = PageLayout::new(styled, viewport(), &TestFonts);
    assert!(
        pl.find_by_position(Point::new(10f32, 10f32), 1f32)
            .is_some()
    );
    assert!(
        pl.find_by_position(Point::new(10f32, 150f32), 1f32)
            .is_some()
    );
}

#[test]
fn button_click() {
    let html = r#"
    <html>
    <body>
        <div>Test</div>
        <button>Click</button>
    </body>
    </html>
    "#;
    let dom = Html::parse(html);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let pl = PageLayout::new(styled, viewport(), &TestFonts);
    let button = pl
        .find_by_position(Point::new(9.0, 28.0), 1.0)
        .expect("get button");
    assert_eq!(
        button.box_type.get_tag_name().expect("get button tag"),
        "button"
    )
}

#[test]
fn check_calculated_widths() {
    let html = r#"
    <div>Lorem ipsum dolor sit amet, consectetur adipiscing elit</div>
    <div>Lorem ipsum dolor sit amet, consectetur adipiscing elit</div>
    "#;
    let dom = Html::parse(html);
    let sheet = Stylesheet::document_stylesheet(&dom);
    let styled = StyledNode::style_tree(dom, sheet);
    let pl = PageLayout::new(styled, viewport(), &TestFonts);
    for element in find_page_layout_tags(&pl, "div") {
        float_equal(
            element.dimensions.content.width,
            440f32,
            "calculated content width invalid",
        );
        float_equal(
            element.dimensions.full.width,
            DEFAULT_WIDTH,
            "calculated content width invalid",
        );
        float_equal(
            element.dimensions.content.height,
            19.2,
            "calculated content height invalid",
        );
    }
}
