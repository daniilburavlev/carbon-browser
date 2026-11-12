use common::AppResult;
use dom::html::Node;
use network::{
    client::{Client, headers::Headers},
    url::{TryIntoUrl, Url},
};

pub(crate) async fn fetch_text(client: &mut Client, url: impl TryIntoUrl) -> AppResult<String> {
    let mut headers = Headers::default();
    headers.accept("text/html,text/css,*/*");
    let response = client.get(url, headers).await?;
    Ok(response.get_body_text())
}

pub(crate) async fn fetch_linked_css(client: &mut Client, dom: &Node, base_url: &Url) -> String {
    let mut hrefs = vec![];
    collect_stylesheet_href(dom, &mut hrefs);
    let mut css = String::new();
    for href in hrefs {
        fetch_css(client, base_url, href, &mut css).await;
    }
    css
}

async fn fetch_css(client: &mut Client, base_url: &Url, href: String, css: &mut String) {
    let mut url = match href.try_into_url() {
        Ok(url) => url,
        Err(e) => {
            tracing::warn!("cannot parse url: {}", e);
            return;
        }
    };
    if url.is_path_url() {
        url.replace(base_url);
    }
    if let Ok(text) = fetch_text(client, url).await {
        css.push_str(&text);
        css.push('\n');
    }
}

fn collect_stylesheet_href(node: &Node, hrefs: &mut Vec<String>) {
    let Node::Element { data, children } = node else {
        return;
    };
    if data.tag_name == "link" {
        let is_stylesheet = data
            .get_attribute("rel")
            .map(|rel| {
                rel.split_whitespace()
                    .any(|r| r.eq_ignore_ascii_case("stylesheet"))
            })
            .unwrap_or_default();
        if is_stylesheet && let Some(href) = node.get_attribute("href") {
            hrefs.push(href.to_string());
        }
    }
    for child in children {
        collect_stylesheet_href(child, hrefs);
    }
}

#[cfg(test)]
mod tests {
    use dom::html::Html;

    use super::*;

    #[test]
    fn find_stylesheet_links() {
        let dom = Html::parse(
            r#"
        <head>
          <link rel="stylesheet" href="/site.css">
          <link rel="icon" href="/favicon.css">
          <link rel="stylesheet" href="late.css">
        </head>
        "#,
        );
        let mut hrefs = vec![];
        collect_stylesheet_href(&dom, &mut hrefs);
        assert_eq!(hrefs, ["/site.css".to_owned(), "late.css".to_owned()]);
    }
}
