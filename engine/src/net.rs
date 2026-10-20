use common::AppResult;
use network::{
    client::{Client, headers::Headers},
    url::TryIntoUrl,
};
use parser::html::Node;

pub async fn fetch_text(client: &mut Client, url: impl TryIntoUrl) -> AppResult<String> {
    let mut headers = Headers::default();
    headers.accept("text/html,text/css,*/*");
    let response = client.get(url, headers).await?;
    Ok(response.get_body_text())
}

pub async fn fetch_linked_css(client: &mut Client, dom: &Node, base_url: &str) -> String {
    let mut hrefs = vec![];
    collect_stylesheet_href(dom, &mut hrefs);

    let mut css = String::new();
    for href in hrefs {
        if let Ok(text) = fetch_text(client, href).await {
            css.push_str(&text);
            css.push('\n');
        }
    }
    css
}

fn collect_stylesheet_href(node: &Node, out: &mut Vec<String>) {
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
        if is_stylesheet && let Some(href) = data.get_attribute("href") {
            out.push(href.to_string());
        }
    }

    for child in children {
        collect_stylesheet_href(child, out);
    }
}

#[cfg(test)]
mod tests {
    use parser::html::Html;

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
