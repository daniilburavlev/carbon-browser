use std::collections::{HashMap, HashSet};

pub type AttrMap = HashMap<String, String>;

#[allow(dead_code)]
pub(crate) fn new_attrs(elements: &[(&str, &str)]) -> AttrMap {
    let mut attrs = HashMap::with_capacity(elements.len());
    for (key, value) in elements {
        attrs.insert((*key).to_string(), (*value).to_string());
    }
    attrs
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementData {
    pub tag_name: String,
    pub attributes: AttrMap,
}

impl ElementData {
    pub fn new(tag_name: impl ToString, attributes: AttrMap) -> Self {
        Self {
            tag_name: tag_name.to_string(),
            attributes,
        }
    }

    pub fn empty(tag_name: impl ToString) -> Self {
        Self {
            tag_name: tag_name.to_string(),
            attributes: AttrMap::new(),
        }
    }

    pub fn tag_name(&self) -> &str {
        self.tag_name.as_str()
    }

    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    pub fn id(&self) -> Option<&str> {
        self.get_attribute("id")
    }

    pub fn classes(&self) -> HashSet<&str> {
        match self.attributes.get("class") {
            Some(s) => s.split(' ').collect(),
            None => HashSet::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    Comment(String),
    Element {
        data: ElementData,
        children: Vec<Node>,
    },
}

impl Node {
    pub fn new_element(data: ElementData, children: Vec<Self>) -> Self {
        Self::Element { data, children }
    }

    pub fn new_text(text: impl ToString) -> Self {
        Self::Text(text.to_string())
    }

    pub fn new_comment(comment: impl ToString) -> Self {
        Self::Comment(comment.to_string())
    }

    pub fn tag_name(&self) -> Option<&str> {
        if let Self::Element { data, .. } = self {
            Some(data.tag_name())
        } else {
            None
        }
    }

    pub fn is_br(&self) -> bool {
        self.tag_name() == Some("br")
    }

    pub fn get_attribute(&self, attr: &str) -> Option<&str> {
        match self {
            Self::Element { data, .. } => data.get_attribute(attr),
            _ => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Self::Text(text) = self {
            Some(text.as_str())
        } else {
            None
        }
    }

    pub fn inner_text(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn collect_text(&self, out: &mut String) {
        if let Node::Text(text) = self {
            out.push_str(text.as_str());
        }
        if let Self::Element { children, .. } = self {
            for child in children {
                child.collect_text(out);
            }
        }
    }
}

impl std::fmt::Display for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(t) | Self::Comment(t) => write!(f, "{}", t),
            Self::Element { data, .. } => write!(f, "{}", data,),
        }
    }
}

impl std::fmt::Display for ElementData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{}", self.tag_name)?;
        for (attr, val) in self.attributes.iter() {
            write!(f, " {}=\"{}\"", attr, val)?;
        }
        write!(f, ">")
    }
}

#[allow(dead_code)]
pub fn pretty_print(node: &Node, indent_size: usize) {
    let indent = (0..indent_size).map(|_| " ").collect::<String>();

    match node {
        Node::Element { children, .. } => {
            for child in children.iter() {
                pretty_print(child, indent_size + 2);
            }
            if let Node::Element { data, .. } = node {
                println!("{}</{}>", indent, data.tag_name);
            }
        }
        Node::Text(e) => println!("{}{}", indent, e),
        Node::Comment(e) => println!("{}<!--{}-->", indent, e),
    }
}
