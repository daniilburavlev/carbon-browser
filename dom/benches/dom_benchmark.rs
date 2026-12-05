use criterion::{Criterion, criterion_group, criterion_main};
use dom::{css::Stylesheet, html::Html, style::StyledNode};

fn bench_parsing_google_styled_node(c: &mut Criterion) {
    c.bench_function("Google HTML styled", |b| {
        b.iter(|| {
            parse_google_styled();
        })
    });
}

const GOOGLE: &str = include_str!("../../example/html/google.html");

fn parse_google_styled() {
    let dom = Html::parse(GOOGLE);
    let sheet = Stylesheet::document_stylesheet(&dom);
    StyledNode::style_tree(dom, sheet);
}

criterion_group!(benches, bench_parsing_google_styled_node);
criterion_main!(benches);
