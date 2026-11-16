use dom::{
    css::Stylesheet,
    html::Html,
    layout::{PageLayout, dimensions::Dimensions},
    style::StyledNode,
};
use network::{client::Client, url::TryIntoUrl};
use render::{event::RenderEvent, render_loop::RenderLoop, text::FontMetricsProvider};

use crate::net::{fetch_linked_css, fetch_text};

pub(crate) async fn run(url: impl TryIntoUrl) -> anyhow::Result<()> {
    let mut client = Client::new();
    let pl = load_page(&mut client, url).await?;

    let render_loop = RenderLoop::new();
    let (mut tx, _) = render_loop.split();

    std::thread::spawn(move || tx.send(RenderEvent::Render(pl)).expect("send new event"));
    render_loop.run();
    Ok(())
}

async fn load_page(client: &mut Client, url: impl TryIntoUrl) -> anyhow::Result<PageLayout> {
    let url = url.try_into_url()?;
    tracing::info!("render from remote: {}", url);
    let base_url = url.base_url();
    let html = fetch_text(client, url).await?;
    let dom = Html::parse(&html);
    let css = fetch_linked_css(client, &dom, &base_url).await;
    let sheet = Stylesheet::parse(&css);
    let styled = StyledNode::style_tree(dom, sheet);
    Ok(PageLayout::new(
        styled,
        Dimensions::viewport(800.0, 600.0),
        &FontMetricsProvider::new(),
    ))
}
