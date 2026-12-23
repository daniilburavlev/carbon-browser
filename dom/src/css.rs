use crate::html::Node;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stylesheet {
    pub rules: Vec<Rule>,
}

impl Stylesheet {
    pub fn parse(source: &str) -> Stylesheet {
        let mut parser = Parser {
            input: source,
            pos: 0,
        };
        Self {
            rules: parser.parse_rules(),
        }
    }

    pub fn document_stylesheet(dom: &Node) -> Self {
        let mut text = String::new();
        collect_style_text(dom, &mut text);
        Self::parse(&text)
    }

    pub fn concat(&mut self, other: Self) {
        self.rules.extend(other.rules);
    }
}

fn collect_style_text(node: &Node, out: &mut String) {
    if let Node::Element { data, children } = node {
        if data.tag_name == "style" {
            out.push_str(&node.inner_text());
            out.push('\n');
        }
        for child in children {
            collect_style_text(child, out);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub selectors: Vec<Selector>,
    pub declarations: Vec<Declaration>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Selector {
    Simple(SimpleSelector),
}

impl Selector {
    pub fn specificity(&self) -> Specificity {
        let Selector::Simple(s) = self;
        s.specificity()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleSelector {
    pub tag_name: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub ancestor: Option<Box<SimpleSelector>>,
}

impl SimpleSelector {
    fn specificity(&self) -> Specificity {
        let mut spec = (
            self.id.iter().count(),
            self.classes.len(),
            self.tag_name.iter().count(),
        );
        if let Some(ancestor) = &self.ancestor {
            let a = ancestor.specificity();
            spec = (spec.0 + a.0, spec.1 + a.1, spec.2 + a.2);
        }
        spec
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    pub name: String,
    pub value: Value,
}

impl Declaration {
    pub fn parse_declarations(source: &str) -> Vec<Declaration> {
        let mut parser = Parser {
            input: source,
            pos: 0,
        };
        parser.parse_declarations_until_end()
    }
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn parse_rules(&mut self) -> Vec<Rule> {
        let mut rules = vec![];
        loop {
            self.skip_ws_and_comments();
            if self.eof() {
                break;
            }
            if self.next_char() == '@' {
                self.skip_at_rule();
                continue;
            }
            if let Some(rule) = self.parse_rule() {
                rules.push(rule);
            }
        }
        rules
    }

    fn parse_rule(&mut self) -> Option<Rule> {
        let selectors = self.parse_selectors();
        let declarations = self.parse_declarations_block();
        if selectors.is_empty() {
            None
        } else {
            Some(Rule {
                selectors,
                declarations,
            })
        }
    }

    fn parse_selectors(&mut self) -> Vec<Selector> {
        let mut selectors = vec![];
        loop {
            self.skip_ws_and_comments();
            match self.next_char() {
                '{' => {
                    self.bump();
                    break;
                }
                ',' => {
                    self.bump();
                }
                '\0' => break,
                _ => {
                    let parsed = self.parse_complex_selector();
                    self.skip_ws_and_comments();
                    match (parsed, self.next_char()) {
                        (Some(sel), ',' | '{' | '\0') => selectors.push(Selector::Simple(sel)),
                        _ => self.skip_until_any(&['{', ',']),
                    }
                }
            }
        }
        selectors.sort_by_key(|a| std::cmp::Reverse(a.specificity()));
        selectors
    }

    fn parse_simple_selector(&mut self) -> Option<SimpleSelector> {
        let mut selector = SimpleSelector::default();
        let mut matched_something = false;
        loop {
            match self.next_char() {
                '#' => {
                    self.bump();
                    selector.id = Some(self.parse_identifier());
                    matched_something = true;
                }
                '.' => {
                    self.bump();
                    selector.classes.push(self.parse_identifier());
                    matched_something = true;
                }
                '*' => {
                    self.bump();
                    matched_something = true;
                }
                ':' => {
                    self.bump();
                    if self.next_char() == ':' {
                        return None;
                    }
                    let pseudo = self.parse_identifier().to_ascii_lowercase();
                    if pseudo != "link" {
                        return None;
                    }
                    matched_something = true;
                }
                c if is_identifier_char(c) => {
                    selector.tag_name = Some(self.parse_identifier().to_ascii_lowercase());
                    matched_something = true;
                }
                _ => break,
            }
        }
        if matched_something {
            Some(selector)
        } else {
            None
        }
    }

    fn parse_complex_selector(&mut self) -> Option<SimpleSelector> {
        let mut subject = self.parse_simple_selector()?;
        loop {
            self.skip_ws_and_comments();
            match self.next_char() {
                ',' | '{' | '\0' => return Some(subject),
                c if is_selector_start(c) => {
                    let next = self.parse_simple_selector()?;
                    subject = SimpleSelector {
                        ancestor: Some(Box::new(subject)),
                        ..next
                    };
                }
                _ => return None,
            }
        }
    }

    fn parse_declarations_block(&mut self) -> Vec<Declaration> {
        let decls = self.parse_declarations_until_end();
        if self.next_char() == '}' {
            self.bump();
        }
        decls
    }

    fn parse_declarations_until_end(&mut self) -> Vec<Declaration> {
        let mut declarations = vec![];
        loop {
            self.skip_ws_and_comments();
            match self.next_char() {
                '}' | '\0' => break,
                ';' => {
                    self.bump();
                }
                _ => {
                    if let Some(decl) = self.parse_declaration() {
                        declarations.push(decl);
                    } else {
                        self.skip_until_any(&[';', '}']);
                    }
                }
            }
        }
        declarations
    }

    fn parse_declaration(&mut self) -> Option<Declaration> {
        let name = self.parse_identifier().to_ascii_lowercase();
        self.skip_ws_and_comments();
        if self.next_char() != ':' {
            return None;
        }
        self.bump();
        self.skip_ws_and_comments();
        let value = self.parse_value()?;
        self.skip_until_any(&[';', '}']);
        if name.is_empty() {
            None
        } else {
            Some(Declaration { name, value })
        }
    }

    fn parse_value(&mut self) -> Option<Value> {
        match self.next_char() {
            '#' => self.parse_hex_color(),
            c if c.is_ascii_digit() || c == '-' || c == '.' || c == '+' => self.parse_length(),
            _ => {
                let word = self.parse_value_word();
                if word.is_empty() {
                    return None;
                }
                if let Some(color) = parse_color_function(&word, self) {
                    return Some(Value::ColorValue(color));
                }
                if let Some(color) = named_color(&word) {
                    Some(Value::ColorValue(color))
                } else {
                    Some(Value::Keyword(word.to_ascii_lowercase()))
                }
            }
        }
    }

    fn parse_length(&mut self) -> Option<Value> {
        let number = self.parse_number()?;
        let unit = match self
            .parse_identifier_or_percent()
            .to_ascii_lowercase()
            .as_str()
        {
            "px" | "" => Unit::Px,
            "em" => Unit::Em,
            "rem" => Unit::Rem,
            "pt" => Unit::Pt,
            "%" => Unit::Percent,
            "vw" => Unit::Vw,
            "vh" => Unit::Vh,
            _ => Unit::Px,
        };
        Some(Value::Length(number, unit))
    }

    fn parse_hex_color(&mut self) -> Option<Value> {
        self.bump(); // consume '#'
        let start = self.pos;
        while self.pos < self.input.len() && self.next_char().is_ascii_hexdigit() {
            self.bump();
        }
        let hex = &self.input[start..self.pos];
        parse_hex(hex).map(Value::ColorValue)
    }

    fn parse_identifier(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.input.len() && is_identifier_char(self.next_char()) {
            self.bump();
        }
        self.input[start..self.pos].to_string()
    }

    fn parse_identifier_or_percent(&mut self) -> String {
        if self.next_char() == '%' {
            self.bump();
            return '%'.to_string();
        }
        self.parse_identifier()
    }

    fn parse_value_word(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.input.len() {
            let c = self.next_char();
            if c.is_whitespace() || c == ';' || c == '}' || c == ',' || c == '(' {
                break;
            }
            self.bump();
        }
        self.input[start..self.pos].to_string()
    }

    fn parse_number(&mut self) -> Option<f32> {
        let start = self.pos;
        while self.pos < self.input.len() {
            let c = self.next_char();
            if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
                self.bump();
            } else {
                break;
            }
        }
        self.input[start..self.pos].parse().ok()
    }

    fn skip_at_rule(&mut self) {
        while !self.eof() {
            match self.next_char() {
                ';' => {
                    self.bump();
                    return;
                }
                '(' => {
                    self.skip_balanced_braces();
                    return;
                }
                _ => self.bump(),
            }
        }
    }

    fn skip_balanced_braces(&mut self) {
        let mut depth = 0;
        while !self.eof() {
            match self.next_char() {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    self.bump();
                    if depth == 0 {
                        return;
                    }
                    continue;
                }
                _ => {}
            }
            self.bump();
        }
    }

    fn skip_until_any(&mut self, stops: &[char]) {
        while !self.eof() && !stops.contains(&self.next_char()) {
            self.bump();
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            let before = self.pos;
            while !self.eof() && self.next_char().is_whitespace() {
                self.bump();
            }
            if self.input[self.pos..].starts_with("/*") {
                if let Some(end) = self.input[self.pos..].find("*/") {
                    self.pos += end + 2;
                } else {
                    self.pos = self.input.len();
                }
            }
            if self.pos == before {
                break;
            }
        }
    }

    fn next_char(&self) -> char {
        self.input[self.pos..].chars().next().unwrap_or('\0')
    }

    fn bump(&mut self) {
        if self.pos < self.input.len() {
            self.pos += self.next_char().len_utf8();
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.input.len()
    }
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn is_selector_start(c: char) -> bool {
    c == '#' || c == '.' || c == '*' || c == ':' || is_identifier_char(c)
}

fn parse_color_function(word: &str, parser: &mut Parser) -> Option<Color> {
    let fname = word.to_ascii_lowercase();
    if fname != "rgb" && fname != "rgba" {
        return None;
    }
    if parser.next_char() != '(' {
        return None;
    }
    let start = parser.pos + 1;
    let end = parser.input[start..].find(')').map(|i| start + i)?;

    let args: Vec<(f32, bool)> = parser.input[start..end]
        .split([',', ' ', '/'])
        .filter_map(|raw| {
            let raw = raw.trim();
            if raw.is_empty() {
                return None;
            }
            match raw.strip_suffix('%') {
                Some(num) => num.trim().parse::<f32>().ok().map(|v| (v, true)),
                None => raw.parse::<f32>().ok().map(|v| (v, false)),
            }
        })
        .collect();
    parser.pos = end + 1;
    if args.len() < 3 {
        return None;
    }

    // Color channels: a percentage is scaled from `0..100%` to `0..255`,
    // plain numbers are used as is. Both are clamped to the byte range.
    let channel = |arg: (f32, bool)| {
        let (value, is_percent) = arg;
        let scaled = if is_percent {
            value * 255.0 / 100.0
        } else {
            value
        };
        scaled.round().clamp(0.0, 255.0) as u8
    };

    // Alpha: a `0..1` number or a percentage
    let a = match args.get(3) {
        Some(&(value, true)) => (value * 255.0 / 100.0).round().clamp(0.0, 255.0) as u8,
        Some(&(value, false)) => (value * 255.0).round().clamp(0.0, 255.0) as u8,
        None => 255,
    };

    Some(Color {
        r: channel(args[0]),
        g: channel(args[1]),
        b: channel(args[2]),
        a,
    })
}

fn parse_hex(hex: &str) -> Option<Color> {
    let parse2 = |s: &str| u8::from_str_radix(s, 16).ok();
    match hex.len() {
        3 => {
            // #rgb -> #rrggbb
            let r = parse2(&hex[0..1].repeat(2))?;
            let g = parse2(&hex[1..2].repeat(2))?;
            let b = parse2(&hex[2..3].repeat(2))?;
            Some(Color::rgb(r, g, b))
        }
        6 => Some(Color::rgb(
            parse2(&hex[0..2])?,
            parse2(&hex[2..4])?,
            parse2(&hex[4..6])?,
        )),
        8 => Some(Color {
            r: parse2(&hex[0..2])?,
            g: parse2(&hex[2..4])?,
            b: parse2(&hex[4..6])?,
            a: parse2(&hex[6..8])?,
        }),
        _ => None,
    }
}

fn named_color(name: &str) -> Option<Color> {
    let (r, g, b) = match name.to_ascii_lowercase().as_str() {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "navy" => (0, 0, 128),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "lightgray" | "lightgrey" => (211, 211, 211),
        "darkgray" | "darkgrey" => (169, 169, 169),
        "whitesmoke" => (245, 245, 245),
        "gainsboro" => (220, 220, 220),
        "yellow" => (255, 255, 0),
        "orange" => (255, 165, 0),
        "purple" => (128, 0, 128),
        "teal" => (0, 128, 128),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "lime" => (0, 255, 0),
        "aqua" | "cyan" => (0, 255, 255),
        "fuchsia" | "magenta" => (255, 0, 255),
        "transparent" => return Some(Color::TRANSPARENT),
        _ => return None,
    };
    Some(Color::rgb(r, g, b))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Keyword(String),
    Length(f32, Unit),
    ColorValue(Color),
}

impl Value {
    pub fn to_px(&self) -> f32 {
        self.try_to_px().unwrap_or_default()
    }

    pub fn try_to_px(&self) -> Option<f32> {
        match self {
            Self::Length(n, Unit::Px) => Some(*n),
            Self::Length(n, Unit::Pt) => Some(n * 96.0 / 72.0),
            Self::Length(n, Unit::Em) | Self::Length(n, Unit::Rem) => Some(n * 16.0),
            _ => None,
        }
    }

    pub fn keyword(&self) -> Option<&str> {
        match self {
            Self::Keyword(k) => Some(k.as_str()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Px,
    Em,
    Rem,
    Pt,
    Percent,
    Vw,
    Vh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 255)
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn as_rgba(self) -> [f32; 4] {
        tracing::info!("color to rgba: {:?}", self);
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    pub fn as_linear_rgba(self) -> [f32; 4] {
        fn srgb_to_linear(c: f32) -> f32 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        [
            srgb_to_linear(self.r as f32 / 255.0),
            srgb_to_linear(self.g as f32 / 255.0),
            srgb_to_linear(self.b as f32 / 255.0),
            self.a as f32 / 255.0,
        ]
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::BLACK
    }
}

pub type Specificity = (usize, usize, usize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_a_rule_with_multiply_selectors() {
        let ss = Stylesheet::parse("a.story, h1 { color: #ff6600; font-weight: bold; }");
        assert!(!ss.rules.is_empty());
        let rule = &ss.rules[0];
        assert_eq!(rule.selectors.len(), 2);
        assert_eq!(rule.declarations.len(), 2);
        assert_eq!(rule.declarations[0].name, "color");
        assert_eq!(
            rule.declarations[0].value,
            Value::ColorValue(Color::rgb(255, 102, 0))
        );
    }

    #[test]
    fn specificity_ordering() {
        let id: Specificity = Selector::Simple(SimpleSelector {
            id: Some("x".into()),
            ..Default::default()
        })
        .specificity();
        let class: Specificity = Selector::Simple(SimpleSelector {
            classes: vec!["c".into()],
            ..Default::default()
        })
        .specificity();
        assert!(id > class);
    }

    #[test]
    fn lengths_and_units() {
        let ss = Stylesheet::parse("p {margin: 10px; padding: 1.5em; width: 12pt }");
        let d = &ss.rules[0].declarations;
        assert_eq!(d[0].value, Value::Length(10.0, Unit::Px));
        assert_eq!(d[1].value, Value::Length(1.5, Unit::Em));
        assert_eq!(d[1].value.to_px(), 24.0);
        assert!((d[2].value.to_px() - 16.0).abs() < 0.01);
    }

    #[test]
    fn unsupported_selectors_are_dropped_not_misread() {
        let ss = Stylesheet::parse(
            "article > p { color: green; } a:hover { color: blue; } a::before { context: 'x'; }",
        );
        assert!(ss.rules.is_empty());

        let ss = Stylesheet::parse(".nav a { color: red; }");
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(
            ss.rules[0].selectors[0],
            Selector::Simple(SimpleSelector {
                tag_name: Some("a".into()),
                ancestor: Some(Box::new(SimpleSelector {
                    classes: vec!["nav".into()],
                    ..Default::default()
                })),
                ..Default::default()
            })
        )
    }

    #[test]
    fn linear_rgba_converts_srgb_channels() {
        let [r, g, b, a] = Color::rgb(255, 102, 0).as_linear_rgba();
        assert_eq!(r, 1.0);
        assert_eq!(b, 1.0);
        assert_eq!(a, 1.0);
        assert!((g - 0.1329).abs() < 1e-3, "green was {g}");
        assert_eq!(Color::BLACK.as_linear_rgba(), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(Color::WHITE.as_linear_rgba(), [1.0, 1.0, 1.0, 1.0]);
        let [lr, lg, lb, _] = Color::rgb(130, 130, 130).as_linear_rgba();
        for l in [lr, lg, lb] {
            let stored = if l < 0.031308 {
                l * 12.92
            } else {
                1.055 * l.powf(1.0 / 2.4) - 0.05
            };
            assert!((stored - 130.0 / 255.0).abs() < 1e-5, "gray was {stored}");
        }
    }

    #[test]
    fn compound_without_combinator_still_parses() {
        let ss = Stylesheet::parse("a.story { color: red; } li, .item { color: blue; }");
        assert_eq!(ss.rules.len(), 2);
        let first = &ss.rules[0].selectors[0];
        assert_eq!(
            *first,
            Selector::Simple(SimpleSelector {
                tag_name: Some("a".into()),
                classes: vec!["story".into()],
                ..Default::default()
            })
        );
        assert_eq!(ss.rules[1].selectors.len(), 2);
    }

    #[test]
    fn link_pseudo_class_is_stripped_from_the_selector() {
        let ss = Stylesheet::parse("a:link { color: #000000; }");
        assert_eq!(ss.rules.len(), 1);
        assert_eq!(
            ss.rules[0].selectors[0],
            Selector::Simple(SimpleSelector {
                tag_name: Some("a".into()),
                ..Default::default()
            })
        );
        assert_eq!(
            ss.rules[0].declarations[0].value,
            Value::ColorValue(Color::rgb(0, 0, 0))
        );
    }

    #[test]
    fn unmatchable_pseudo_classes_drop_the_rule() {
        let ss = Stylesheet::parse(
            "a:visited { color: gray; } a:hover { color: red; } a:focus { color: blue; } a::before { content: 'x'; }",
        );
        assert!(
            ss.rules.is_empty(),
            "pseudo-classes this engine can never match must drop the rule"
        );
    }

    #[test]
    fn rgb_functions_accept_percentages() {
        let ss = Stylesheet::parse(
            "p { color: rgb(100%, 0%, 50%); background-color: rgba(0, 0, 0, 50%); }",
        );
        assert_eq!(ss.rules.len(), 1);
        let d = &ss.rules[0].declarations;
        assert_eq!(d[0].value, Value::ColorValue(Color::rgb(255, 0, 128)));
        assert_eq!(
            d[1].value,
            Value::ColorValue(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 128
            })
        );
    }
}
