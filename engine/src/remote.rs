use dom::{css::Stylesheet, html::Html, style::StyledNode};
use network::{client::Client, url::TryIntoUrl};

use crate::net::{fetch_linked_css, fetch_text};

pub(crate) async fn run(url: impl TryIntoUrl) -> anyhow::Result<()> {
    let mut client = Client::new();
    let url = url.try_into_url()?;
    let base_url = url.base_url();
    let html = fetch_text(&mut client, url).await?;
    let dom = Html::parse(&html);
    let css = fetch_linked_css(&mut client, &dom, &base_url).await;
    let sheet = Stylesheet::parse(&css);
    let _ = StyledNode::style_tree(dom, sheet);
    Ok(())
}
