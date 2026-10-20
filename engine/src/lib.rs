use std::fs;

use clap::Parser;
use parser::{
    css::Stylesheet,
    html::Html,
    layout::{Dimensions, LayoutBox, Rectangle},
    style::StyledNode,
};
use render::{
    command::build_display_commands, event::RenderEvent, render_loop::RenderLoop,
    text::FontMetricsProvider,
};

use crate::cli::Cli;

mod cli;
mod net;

pub fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if let Some(_) = cli.url {
    } else if let Some(html) = cli.html {
        let html = fs::read_to_string(&html)?;
        let css = if let Some(css) = cli.css {
            fs::read_to_string(css)?
        } else {
            String::default()
        };
        run_engine_with_html_css(&html, &css)?;
    }
    Ok(())
}

fn run_engine_with_html_css(html: &str, css: &str) -> anyhow::Result<()> {
    let html = Html::parse(html);
    let css = Stylesheet::document_stylesheet(&html);
    // let css = Stylesheet::parse(css);

    let styled = StyledNode::style_tree(&html, &css);
    let viewport = Dimensions {
        content: Rectangle {
            x: 0.0,
            y: 0.0,
            width: 800.0,
            height: 600.0,
        },
        ..Default::default()
    };
    let metrics = FontMetricsProvider::new();
    let layout = LayoutBox::tree(&styled, viewport, &metrics);
    let commands = build_display_commands(&layout);

    let render_loop = RenderLoop::new();
    let (mut tx, _) = render_loop.split();

    std::thread::spawn(move || {
        tx.send(RenderEvent::Render(commands))
            .expect("send new event");
    });
    render_loop.run();
    Ok(())
}
