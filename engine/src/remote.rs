use dom::layout::DomLayout;
use dom::{css::Stylesheet, html::Html, layout::dimensions::Dimensions, style::StyledNode};
use network::{client::Client, url::TryIntoUrl};
use render::{FontMetricsProvider, event::RenderEvent, render_loop::RenderLoop};

use crate::net::{fetch_linked_css, fetch_text};

pub(crate) async fn run(url: impl TryIntoUrl) -> anyhow::Result<()> {
    let mut client = Client::new();
    let dom_layout = load_page(&mut client, url).await?;

    let mut render_loop = RenderLoop::new()?;
    let (mut tx, _) = render_loop.split()?;

    std::thread::spawn(move || {
        tx.send(RenderEvent::Render(dom_layout))
            .expect("send new event")
    });
    render_loop.run()?;
    Ok(())
}

async fn load_page(client: &mut Client, url: impl TryIntoUrl) -> anyhow::Result<DomLayout> {
    let url = url.try_into_url()?;
    tracing::info!("render from remote: {}", url);
    let base_url = url.base_url();
    let html = fetch_text(client, url).await?;
    let dom = Html::parse(&html);
    let css = fetch_linked_css(client, &dom, &base_url).await;
    let mut sheet = Stylesheet::document_stylesheet(&dom);
    sheet.concat(Stylesheet::parse(&css));
    let styled = StyledNode::style_tree(dom, sheet);
    Ok(DomLayout::new(
        styled,
        Dimensions::viewport(800.0, 600.0),
        &FontMetricsProvider::new(),
    ))
}
