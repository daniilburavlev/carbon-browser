use crate::html::{tokenizer::Tokenizer, tree_builder::TreeBuilder};

pub(crate) mod dom;
mod tokenizer;
mod tree_builder;

pub use dom::Node;

pub struct Html;

impl Html {
    pub fn parse(source: &str) -> Node {
        let mut builder = TreeBuilder::new();
        Tokenizer::new(source, &mut builder).run();
        builder.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_html_with_script() {
        let html = r#"
        <!DOCTYPE html>
        <html>
            <div id="root">
                Hello, world
            </div>
            <script>
                () => {
                    console.log(a < b && b > a);
                }();
            </script>
            <style>
                #root {
                    background-color: red;
                }
            </style>
        </html>
        "#;
        let html = Html::parse(html);
        assert_eq!(html.tag_name().unwrap(), "html");
    }

    #[test]
    fn wrap_elements_with_html_tag() {
        let html = Html::parse("<div>1</div><div>2</div>");
        let Node::Element { data, children } = html else {
            panic!("root is not 'html' element");
        };
        assert_eq!(data.tag_name, "html");
        assert_eq!(children[0].tag_name().unwrap(), "div");
        assert_eq!(children[1].tag_name().unwrap(), "div");
    }

    #[test]
    fn multibyte_in_script_and_comments_does_not_panic() {
        // Bytes of '·' and '—' must never be sliced mid-character.
        let dom =
            Html::parse("<style>/* π · ½ — */ a{}</style><!-- café · résumé --><p>after·text</p>");
        assert!(dom.inner_text().contains("after·text"));
    }
}
