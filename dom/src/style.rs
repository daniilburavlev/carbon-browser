use std::collections::HashMap;

use crate::{
    css::{Declaration, Rule, Selector, SimpleSelector, Specificity, Stylesheet, Value},
    html::{Node, dom::ElementData},
};

pub type PropertyMap = HashMap<String, Value>;

#[derive(Clone, Debug)]
pub struct StyledNode {
    pub node: Node,
    pub specified_values: PropertyMap,
    pub children: Vec<StyledNode>,
}

impl StyledNode {
    pub fn style_tree(root: Node, author: Stylesheet) -> Self {
        let ua = user_agent_stylesheet();
        Self::style_node(root, &ua, &author, &PropertyMap::new(), &[])
    }

    pub fn tag_name(&self) -> Option<&str> {
        self.node.tag_name()
    }

    pub fn get_attribute(&self, attr: &str) -> Option<&str> {
        self.node.get_attribute(attr)
    }

    fn style_node(
        mut node: Node,
        ua: &Stylesheet,
        author: &Stylesheet,
        inherited: &PropertyMap,
        ancestors: &[&ElementData],
    ) -> Self {
        let specified_values = match &node {
            Node::Element { data, .. } => specified_values(data, ua, author, inherited, ancestors),
            Node::Text(_) | Node::Comment(_) => inherited.clone(),
        };

        let to_inherit = inheritable_subset(&specified_values);

        let raw_children = if let Node::Element { children, .. } = &mut node {
            std::mem::take(children)
        } else {
            vec![]
        };

        let mut child_ancestors: Vec<&ElementData> = ancestors.to_vec();
        if let Node::Element { data, .. } = &node {
            child_ancestors.push(data);
        }

        let children = raw_children
            .into_iter()
            .map(|child| Self::style_node(child, ua, author, &to_inherit, ancestors))
            .collect();
        Self {
            node,
            specified_values,
            children,
        }
    }

    pub fn value(&self, name: &str) -> Option<Value> {
        self.specified_values.get(name).cloned()
    }

    pub fn lookup(&self, name: &str, fallback: &Value) -> Value {
        self.value(name).unwrap_or_else(|| fallback.clone())
    }

    pub fn display(&self) -> Display {
        match self.value("display").as_ref().and_then(Value::keyword) {
            Some("block") => Display::Block,
            Some("list-item") => Display::ListItem,
            Some("none") => Display::None,
            Some("inline") => Display::Inline,
            Some("inline-block") => Display::InlineBlock,
            Some("table") => Display::Table,
            Some("table-row-group") => Display::TableRowGroup,
            Some("table-header-group") => Display::TableHeaderGroup,
            Some("table-footer-group") => Display::TableFooterGroup,
            Some("table-row") => Display::TableRow,
            Some("table-cell") => Display::TableCell,
            Some("table-column") => Display::TableColumn,
            Some("table-caption") => Display::TableCaption,
            Some(_) => Display::Block,
            None => Display::Inline,
        }
    }

    pub fn text(&self) -> Option<&str> {
        self.node.text()
    }
}

fn specified_values(
    elem: &ElementData,
    ua: &Stylesheet,
    author: &Stylesheet,
    inherited: &PropertyMap,
    ancestors: &[&ElementData],
) -> PropertyMap {
    let mut values: PropertyMap = inherited.clone();

    // Presentational attributes (bgcolor, width, height) are old HTML's way of
    // carrying style. Browsers map them to low-priority CSS so author rules can
    // styll override them. Hacker News's orable bar is a `bgcolor` attribute.
    apply_presentational_hints(elem, &mut values);

    let mut matches: Vec<(Specificity, &Rule)> = vec![];
    for rule in ua.rules.iter().chain(author.rules.iter()) {
        if let Some(spec) = match_rule(elem, rule, ancestors) {
            matches.push((spec, rule));
        }
    }
    matches.sort_by_key(|a| a.0);

    for (_, rule) in matches {
        for decl in &rule.declarations {
            values.insert(decl.name.clone(), decl.value.clone());
        }
    }

    if let Some(style_attr) = elem.get_attribute("style") {
        for decl in Declaration::parse_declarations(style_attr) {
            values.insert(decl.name, decl.value);
        }
    }

    values
}

fn apply_presentational_hints(elem: &ElementData, values: &mut PropertyMap) {
    let mut set = |prop: &str, raw: &str| {
        for decl in Declaration::parse_declarations(&format!("{prop}: {raw}")) {
            values.insert(decl.name, decl.value);
        }
    };
    if let Some(bg) = elem.get_attribute("bgcolor") {
        set("background-color", &normalize_color(bg));
    }
    if let Some(w) = elem.get_attribute("width") {
        set("width", w);
    }
    if let Some(h) = elem.get_attribute("height") {
        set("height", h);
    }
}

fn normalize_color(raw: &str) -> String {
    let t = raw.trim();
    let is_bare_hex = !t.is_empty()
        && !t.starts_with("#")
        && t.len() <= 6
        && t.chars().all(|c| c.is_ascii_hexdigit());
    if is_bare_hex {
        format!("#{t}")
    } else {
        t.to_string()
    }
}

fn match_rule(elem: &ElementData, rule: &Rule, ancestors: &[&ElementData]) -> Option<Specificity> {
    rule.selectors
        .iter()
        .filter(|sel| matches_selector(elem, sel, ancestors))
        .map(Selector::specificity)
        .max()
}

fn matches_selector(elem: &ElementData, selector: &Selector, ancestors: &[&ElementData]) -> bool {
    let Selector::Simple(simple) = selector;
    matches_simple(elem, simple, ancestors)
}

fn matches_simple(
    elem: &ElementData,
    selector: &SimpleSelector,
    ancestors: &[&ElementData],
) -> bool {
    if !matches_compound(elem, selector) {
        return false;
    }
    match &selector.ancestor {
        None => true,
        Some(ancestor) => (0..ancestors.len())
            .rev()
            .any(|i| matches_simple(ancestors[i], ancestor, &ancestors[..i])),
    }
}

fn matches_compound(elem: &ElementData, selector: &SimpleSelector) -> bool {
    if let Some(tag) = &selector.tag_name
        && *tag != elem.tag_name
    {
        return false;
    }
    if selector.id.is_some() && selector.id.as_deref() != elem.id() {
        return false;
    }
    let elem_classes = elem.classes();
    selector
        .classes
        .iter()
        .all(|c| elem_classes.contains(c.as_str()))
}

const INHERITED_PROPERTIES: &[&str] = &[
    "color",
    "font-size",
    "font-weight",
    "font-style",
    "font-family",
    "line-height",
    "text-align",
    "white-space",
    "list-style-type",
    "visibility",
];

fn inheritable_subset(values: &PropertyMap) -> PropertyMap {
    INHERITED_PROPERTIES
        .iter()
        .filter_map(|&prop| values.get(prop).map(|v| (prop.to_string(), v.clone())))
        .collect()
}

const USER_AGENT_STYLESHEET: &str =
    include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/style.css"));

pub fn user_agent_stylesheet() -> Stylesheet {
    Stylesheet::parse(USER_AGENT_STYLESHEET)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Inline,
    InlineBlock,
    Block,
    ListItem,
    Table,
    // These elements behave like '<tbody>' HTML elements
    TableRowGroup,
    // These elements behave like '<thead>' HTML elements
    TableHeaderGroup,
    // These elements behave like '<tfoot>' HTML elements
    TableFooterGroup,
    // These elements behave like '<tr>' HTML elements
    TableRow,
    // These elements behave like '<td>' HTML elements
    TableCell,
    // These elements behave like '<colgroup>' HTML elements
    TableColumnGroup,
    // These elements behave like '<col>' HTML elements
    TableColumn,
    // These elements behave like '<caption>' HTML elements
    TableCaption,
    None,
}

pub fn find_tag<'a>(node: &'a StyledNode, tag: &str) -> Option<&'a StyledNode> {
    if node.node.tag_name() == Some(tag) {
        return Some(node);
    }
    node.children.iter().find_map(|c| find_tag(c, tag))
}

#[cfg(test)]
mod tests {
    use crate::{css, html::Html};

    use super::*;

    fn style(html_src: &str, css_src: &str) -> String {
        let dom = Html::parse(html_src);
        let sheet = Stylesheet::parse(css_src);
        let styled = StyledNode::style_tree(dom, sheet);
        format!("{:?}", styled.value("color"))
    }

    #[test]
    fn author_rules_override_user_agent() {
        let dom = Html::parse("<a href='x'>link</a>");
        let sheet = Stylesheet::parse("a { color: red; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let body_or_a = find_tag(&styled, "a").expect("an <a> in the tree");
        assert_eq!(
            body_or_a.value("color"),
            Some(Value::ColorValue(css::Color::rgb(255, 0, 0)))
        );
    }

    #[test]
    fn specificity_decides_between_author_rules() {
        let dom = Html::parse("<p id=lead class=intro>hi</p>");
        let sheet =
            Stylesheet::parse("p { color: red; } .into { color: green; } #lead { color: blue; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let p = find_tag(&styled, "p").unwrap();
        assert_eq!(
            p.value("color"),
            Some(Value::ColorValue(css::Color::rgb(0, 0, 255)))
        );
    }

    #[test]
    fn inline_style_wins() {
        let dom = Html::parse("<p id=lead style='color: orange'>hi</p>");
        let sheet = Stylesheet::parse("#lead { color: blue; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let p = find_tag(&styled, "p").unwrap();
        assert_eq!(
            p.value("color"),
            Some(Value::ColorValue(css::Color::rgb(255, 165, 0)))
        );
    }

    #[test]
    fn color_is_inherited() {
        let dom = Html::parse("<div style='color: green'><span>child</span></div>");
        let sheet = Stylesheet::parse("");
        let styled = StyledNode::style_tree(dom, sheet);
        let span = find_tag(&styled, "span").unwrap();
        assert_eq!(
            span.value("color"),
            Some(Value::ColorValue(css::Color::rgb(0, 128, 0)))
        );
    }

    #[test]
    fn descendant_selectors_match_only_below_the_ancestor() {
        let dom = Html::parse("<div class=outer><em>in</em></div><strong>out</strong>");
        let sheet = Stylesheet::parse(".outer em { color: red }");
        let styled = StyledNode::style_tree(dom, sheet);
        let em = find_tag(&styled, "em").unwrap();
        assert_eq!(
            em.value("color"),
            Some(Value::ColorValue(css::Color::rgb(255, 0, 0)))
        );
        let strong = find_tag(&styled, "strong").unwrap();
        assert_eq!(strong.value("color"), None);
    }

    #[test]
    fn descendant_selectors_match_deep_ancestors() {
        let dom = Html::parse("<div class=a><div class=b><p>x</p></div></div>");
        let sheet = Stylesheet::parse(".a .b p { color: blue; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let p = find_tag(&styled, "p").unwrap();
        assert_eq!(
            p.value("color"),
            Some(Value::ColorValue(css::Color::rgb(0, 0, 255)))
        );
    }

    #[test]
    fn more_specific_descendant_selector_wind_the_cascade() {
        let dom = Html::parse("<td class=subtext><a href=x>link</a></td>");
        let sheet =
            Stylesheet::parse("a:link { color: #000000; } .substext a:link { color: #828282; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let a = find_tag(&styled, "a").unwrap();
        assert_eq!(
            a.value("color"),
            Some(Value::ColorValue(css::Color::rgb(130, 130, 130)))
        );
    }

    #[test]
    fn ua_stylesheet_sets_display() {
        let dom = Html::parse("<div>a</div><span>b</span><script>x</script>");
        let sheet = Stylesheet::parse("");
        let styled = StyledNode::style_tree(dom, sheet);

        assert_eq!(find_tag(&styled, "div").unwrap().display(), Display::Block);
        assert_eq!(
            find_tag(&styled, "span").unwrap().display(),
            Display::Inline
        );
        assert_eq!(
            find_tag(&styled, "script").unwrap().display(),
            Display::None
        );
    }

    #[test]
    fn presentational_attributes_become_styles() {
        let dom = Html::parse("<table bgcolor=#ff6600 width=85%><tr><td>x</td></tr></table>");
        let sheet = Stylesheet::parse("");
        let styled = StyledNode::style_tree(dom, sheet);
        let table = find_tag(&styled, "table").unwrap();
        assert_eq!(
            table.value("background-color"),
            Some(Value::ColorValue(css::Color::rgb(255, 102, 0)))
        );
        assert_eq!(
            table.value("width"),
            Some(Value::Length(85.0, css::Unit::Percent))
        );
    }

    #[test]
    fn author_css_overrides_presentational_attribute() {
        let dom = Html::parse("<td bgcolor=red>x</td>");
        let sheet = Stylesheet::parse("td { background-color: green; }");
        let styled = StyledNode::style_tree(dom, sheet);
        let td = find_tag(&styled, "td").unwrap();
        assert_eq!(
            td.value("background-color"),
            Some(Value::ColorValue(css::Color::rgb(0, 128, 0)))
        );
    }

    #[test]
    fn unmatched_color_is_none_at_root() {
        assert_eq!(style("<html></html>", ""), "None");
    }
}
