use std::{fs, path::PathBuf};

use dom::{
    css::Stylesheet,
    html::Html,
    layout::{DomLayout, dimensions::Dimensions, rectangle::Rectangle},
    style::StyledNode,
};
use render::{FontMetricsProvider, event::RenderEvent, render_loop::RenderLoop};

pub(crate) fn run(html: PathBuf, css: Option<PathBuf>) -> anyhow::Result<()> {
    tracing::info!("render from file: {}", html.to_str().unwrap());
    let html = fs::read_to_string(&html)?;
    let css = if let Some(css) = css {
        fs::read_to_string(css)?
    } else {
        String::default()
    };
    run_engine_with_html_css(&html, &css)
}

fn run_engine_with_html_css(html: &str, sheet: &str) -> anyhow::Result<()> {
    let html = Html::parse(html);
    let mut css = Stylesheet::document_stylesheet(&html);
    let sheet = Stylesheet::parse(sheet);
    css.concat(sheet);

    let styled = StyledNode::style_tree(html, css);
    let viewport = Dimensions {
        full: Rectangle {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
        ..Default::default()
    };
    let metrics = FontMetricsProvider::new(2.0);
    let layout = DomLayout::new(styled, viewport, &metrics);

    let mut render_loop = RenderLoop::new()?;
    let (mut tx, _) = render_loop.split()?;

    std::thread::spawn(move || {
        tx.send(RenderEvent::Render(layout))
            .expect("send new event");
    });
    render_loop.run()?;
    Ok(())
}
