use parser::{css::Stylesheet, html::Html};

const HACKERNEWS_PAGE: &str = include_str!("../../example/hackernews.html");

#[test]
fn parse_hackernews_page() {
    let html = Html::parse(HACKERNEWS_PAGE);
    let css = Stylesheet::document_stylesheet(&html);
}
