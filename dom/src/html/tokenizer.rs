use std::{collections::HashSet, sync::LazyLock};

use crate::html::{dom::AttrMap, tree_builder::TreeBuilder};

static VOID_ELEMENTS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let slice: &[&str] = &[
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param",
        "source", "track", "wbr",
    ];
    slice.iter().cloned().collect()
});

static RAW_TEXT_ELEMENTS: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let slice: &[&str] = &["script", "style", "textarea", "title", "noscript"];
    slice.iter().cloned().collect()
});

pub(crate) struct Tokenizer<'a, 'b> {
    input: &'a [u8],
    chars: &'a str,
    pos: usize,
    builder: &'b mut TreeBuilder,
}

impl<'a, 'b> Tokenizer<'a, 'b> {
    pub(crate) fn new(source: &'a str, builder: &'b mut TreeBuilder) -> Self {
        Self {
            input: source.as_bytes(),
            chars: source,
            pos: 0,
            builder,
        }
    }

    pub(crate) fn run(&mut self) {
        while self.pos < self.input.len() {
            if self.starts_with("<!--") {
                self.parse_comment();
            } else if self.starts_with("<!") || self.starts_with("<?") {
                self.parse_instruction();
            } else if self.starts_with("</") {
                self.parse_end_tag();
            } else if self.peek_byte() == Some(b'<') && self.is_tag_start() {
                self.parse_start_tag();
            } else {
                self.parse_text()
            }
        }
    }

    fn parse_instruction(&mut self) {
        let start = self.pos;
        self.skip_until_byte(b'>');
        self.builder
            .instruction(self.chars[start..self.pos].to_string())
    }

    fn is_tag_start(&self) -> bool {
        matches!(self.input.get(self.pos + 1), Some(b) if b.is_ascii_alphabetic())
    }

    fn parse_text(&mut self) {
        let start = self.pos;
        while self.pos < self.input.len() && self.peek_byte() != Some(b'<') {
            self.pos += 1;
        }
        if start == self.pos && self.peek_byte() == Some(b'<') {
            self.pos += 1;
        }
        let raw = &self.chars[start..self.pos];
        self.builder.text(decode_entities(raw));
    }

    fn read_attributes(&mut self) -> (AttrMap, bool) {
        let mut attr = AttrMap::new();
        let mut self_closing = false;

        loop {
            self.skip_whitespace();
            match self.peek_byte() {
                None => break,
                Some(b'>') => {
                    self.pos += 1;
                    break;
                }
                Some(b'/') => {
                    self.pos += 1;
                    if self.peek_byte() == Some(b'>') {
                        self.pos += 1;
                        self_closing = true;
                        break;
                    }
                }
                _ => {
                    let (name, value) = self.read_attribute();
                    if !name.is_empty() {
                        attr.entry(name).or_insert(value);
                    }
                }
            }
        }

        (attr, self_closing)
    }

    fn read_attribute(&mut self) -> (String, String) {
        let name = self.read_attr_name();
        self.skip_whitespace();
        let value = if self.peek_byte() == Some(b'=') {
            self.pos += 1;
            self.skip_whitespace();
            self.read_attr_value()
        } else {
            String::new()
        };
        (name, value)
    }

    fn read_attr_name(&mut self) -> String {
        let start = self.pos;
        while let Some(b) = self.peek_byte() {
            if b == b'=' || b == b'>' || b == b'/' || b.is_ascii_whitespace() {
                break;
            }
            self.pos += 1;
        }
        self.chars[start..self.pos].to_ascii_lowercase()
    }

    fn read_attr_value(&mut self) -> String {
        match self.peek_byte() {
            Some(q @ (b'"' | b'\'')) => {
                self.pos += 1;
                let start = self.pos;
                while let Some(b) = self.peek_byte() {
                    if b == q {
                        break;
                    }
                    self.pos += 1;
                }
                let raw = &self.chars[start..self.pos];
                if self.peek_byte() == Some(q) {
                    self.pos += 1;
                }
                decode_entities(raw)
            }
            _ => {
                let start = self.pos;
                while let Some(b) = self.peek_byte() {
                    if b.is_ascii_whitespace() || b == b'>' {
                        break;
                    }
                    self.pos += 1;
                }
                decode_entities(&self.chars[start..self.pos])
            }
        }
    }

    fn parse_comment(&mut self) {
        self.pos += 4;
        let start = self.pos;
        while self.pos < self.input.len() && !self.starts_with_bytes(b"-->") {
            self.pos += 1;
        }
        let data = self.chars[start..self.pos].to_string();
        if self.starts_with_bytes(b"-->") {
            self.pos += 3;
        }
        self.builder.comment(data);
    }

    fn parse_start_tag(&mut self) {
        self.pos += 1;
        let tag = self.read_tag_name();
        let (attrs, self_closing) = self.read_attributes();

        if self_closing || is_void(&tag) {
            self.builder.open_tag(&tag, attrs);
        } else if RAW_TEXT_ELEMENTS.contains(&tag.as_str()) {
            self.builder.open_tag(&tag, attrs);
            self.consume_raw_text(&tag);
            self.builder.close_tag(&tag);
        } else {
            self.builder.open_tag(&tag, attrs);
        }
    }

    fn consume_raw_text(&mut self, tag: &str) {
        let close = format!("</{tag}");
        let close_bytes = close.as_bytes();
        let start = self.pos;
        while self.pos < self.input.len() && !self.starts_with_case_insensitive(close_bytes) {
            self.pos += 1;
        }
        let raw = self.chars[start..self.pos].to_string();
        let decoded = if matches!(tag, "title" | "textarea") {
            decode_entities(&raw)
        } else {
            raw
        };
        self.builder.text(decoded);
        if self.starts_with_case_insensitive(close_bytes) {
            self.pos += close.len();
            self.skip_until_byte(b'>');
        }
    }

    fn parse_end_tag(&mut self) {
        self.pos += 2;
        let tag = self.read_tag_name();
        self.skip_until_byte(b'>');
        self.builder.close_tag(&tag);
    }

    fn read_tag_name(&mut self) -> String {
        let start = self.pos;
        while let Some(b) = self.peek_byte() {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b':' {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.chars[start..self.pos].to_ascii_lowercase()
    }

    fn peek_byte(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.chars[self.pos..].starts_with(prefix)
    }

    fn starts_with_bytes(&self, prefix: &[u8]) -> bool {
        self.input[self.pos..].starts_with(prefix)
    }

    fn starts_with_case_insensitive(&self, needle: &[u8]) -> bool {
        let hay = &self.input[self.pos..];
        hay.len() >= needle.len() && hay[..needle.len()].eq_ignore_ascii_case(needle)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek_byte(), Some(b) if b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn skip_until_byte(&mut self, target: u8) {
        while let Some(b) = self.peek_byte() {
            self.pos += 1;
            if b == target {
                break;
            }
        }
    }
}

fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'&' {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        let rest = &input[i..];
        if let Some(semi) = rest[1..].find(';').filter(|&n| n < 32) {
            let entity = &rest[1..1 + semi];
            if let Some(decoded) = decode_one_entity(entity) {
                out.push_str(&decoded);
                i += semi + 2;
                continue;
            }
        }
        out.push('&');
        i += 1;
    }
    out
}

fn decode_one_entity(entity: &str) -> Option<String> {
    if let Some(num) = entity.strip_prefix('#') {
        let code = if let Some(hex) = num.strip_prefix(['x', 'X']) {
            u32::from_str_radix(hex, 16).ok()?
        } else {
            num.parse::<u32>().ok()?
        };
        return char::from_u32(code).map(String::from);
    }
    let s = match entity {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{00a0}",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "mdash" => "—",
        "ndash" => "–",
        "hellip" => "…",
        "ldquo" => "“",
        "rdquo" => "”",
        "lsquo" => "‘",
        "rsquo" => "’",
        "middot" => "·",
        "bull" => "•",
        "deg" => "°",
        "times" => "×",
        "divide" => "÷",
        "frac12" => "½",
        "rarr" => "→",
        "larr" => "←",
        "euro" => "€",
        "pound" => "£",
        "cent" => "¢",
        "sect" => "§",
        "para" => "¶",
        _ => return None,
    };
    Some(s.to_string())
}

pub(crate) fn is_void(tag: &str) -> bool {
    VOID_ELEMENTS.contains(&tag)
}
