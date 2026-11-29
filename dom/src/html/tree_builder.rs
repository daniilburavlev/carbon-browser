use std::str::Chars;

use crate::html::{
    Node,
    dom::{AttrMap, ElementData},
    tokenizer::is_void,
};

const DEFAULT_INSTRUCTION: &str = "<!DOCTYPE html>";
const HTML_TAG: &str = "html";

pub(crate) struct TreeBuilder {
    instruction: String,
    stack: Vec<Node>,
}

impl TreeBuilder {
    pub(crate) fn new() -> Self {
        Self {
            instruction: DEFAULT_INSTRUCTION.to_string(),
            stack: vec![Node::new_element(ElementData::empty("html"), vec![])],
        }
    }

    pub(crate) fn instruction(&mut self, data: String) {
        self.instruction = data;
    }

    pub(crate) fn comment(&mut self, data: String) {
        self.append(Node::Comment(data))
    }

    pub(crate) fn text(&mut self, text: String) {
        // Text nodes are kept vebatim: whitespace processing belongs to the
        // inline layout stage ('white-space: normal'), which collapses every
        // run of whitespace into a single space. Dropping whitespace here
        // would glue inline siblings together, e.g. '106 points' + ' by ' +
        // 'work' would render as '106 pointsbyworik'
        if text.is_empty() || is_ascii_whitespace(text.chars()) {
            return;
        }
        self.append(Node::Text(text));
    }

    pub(crate) fn open_tag(&mut self, tag: &str, attrs: AttrMap) {
        if tag == HTML_TAG {
            return;
        }
        self.apply_implied_end_tag(tag);
        let node = Node::Element {
            data: ElementData::new(tag, attrs),
            children: vec![],
        };
        if is_void(tag) {
            self.append(node);
        } else {
            self.stack.push(node);
        }
    }

    pub(crate) fn close_tag(&mut self, tag: &str) {
        if tag == HTML_TAG {
            return;
        }
        if let Some(idx) = self.stack.iter().rposition(|n| n.tag_name() == Some(tag)) {
            if idx == 0 {
                return;
            }
            while self.stack.len() > idx {
                let node = self.stack.pop().unwrap();
                self.append(node);
            }
        }
    }

    pub(crate) fn append(&mut self, node: Node) {
        if let Some(Node::Element { children, .. }) = self.stack.last_mut() {
            children.push(node);
        }
    }

    fn apply_implied_end_tag(&mut self, opening: &str) {
        loop {
            let Some(Node::Element { data, .. }) = self.stack.last() else {
                return;
            };
            let current = data.tag_name.as_str();
            let should_close = match opening {
                "li" => current == "li",
                "dt" | "dd" => current == "dt" || current == "dd",
                "option" => current == "option",
                "tr" => matches!(current, "tr" | "td" | "th"),
                "td" | "th" => matches!(current, "td" | "th"),
                "thead" | "tbody" | "tfoot" => {
                    matches!(current, "td" | "th" | "tr" | "thead" | "tbody" | "tfoot")
                }
                "p" | "div" | "ul" | "ol" | "table" | "blockquote" | "pre" | "section"
                | "article" | "header" | "footer" | "nav" | "aside" | "form" | "hr" | "h1"
                | "h2" | "h3" | "h4" | "h5" | "h6" => current == "p",
                _ => false,
            };
            if should_close && self.stack.len() > 1 {
                let node = self.stack.pop().unwrap();
                self.append(node);
            } else {
                return;
            }
        }
    }

    pub(crate) fn finish(mut self) -> Node {
        while self.stack.len() > 1 {
            let node = self.stack.pop().unwrap();
            self.append(node);
        }
        let root = self.stack.pop().unwrap();
        let Node::Element { mut children, .. } = root else {
            return Node::Element {
                data: ElementData::new("html", Default::default()),
                children: vec![],
            };
        };
        let html_children: Vec<usize> = children
            .iter()
            .enumerate()
            .filter(|(_, n)| n.tag_name() == Some("html"))
            .map(|(i, _)| i)
            .collect();
        if html_children.len() == 1 {
            return children.remove(html_children[0]);
        }
        Node::Element {
            data: ElementData::new("html", Default::default()),
            children,
        }
    }
}

fn is_ascii_whitespace(chars: Chars<'_>) -> bool {
    for c in chars {
        if !c.is_ascii_whitespace() {
            return false;
        }
    }
    true
}
