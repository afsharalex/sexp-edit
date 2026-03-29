use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::language::Language;

/// Position in source text (1-indexed line and column).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

/// Span covering a range in source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub start: Pos,
    pub end: Pos,
}

/// Types of s-expression nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    File,
    List,
    Vector,
    Map,
    Set,
    Symbol,
    Keyword,
    Number,
    String,
    Char,
    Comment,
    Quote,
    Deref,
    ReaderMacro,
}

/// A node in the s-expression parse tree.
#[derive(Debug, Clone, Serialize)]
pub struct Node {
    #[serde(rename = "type")]
    pub node_type: NodeType,
    pub text: String,
    pub span: Span,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

impl Node {
    /// Count this node plus all descendants.
    pub fn node_count(&self) -> usize {
        1 + self.children.iter().map(|c| c.node_count()).sum::<usize>()
    }

    /// Short preview of node content (truncated).
    pub fn preview(&self, max_len: usize) -> String {
        match self.node_type {
            NodeType::File => "file".to_string(),
            NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
                let (open, close) = delimiters_for(self.node_type);
                if self.children.is_empty() {
                    return format!("{}{}", open, close);
                }
                let first = &self.children[0];
                let head = &first.text;
                if head.len() + 6 > max_len {
                    format!("{}{} ...{}", open, truncate(head, max_len - 6), close)
                } else {
                    format!("{}{} ...{}", open, head, close)
                }
            }
            NodeType::String => {
                let display = format!("\"{}\"", &self.text);
                truncate(&display, max_len)
            }
            _ => truncate(&self.text, max_len),
        }
    }
}

fn delimiters_for(node_type: NodeType) -> (&'static str, &'static str) {
    match node_type {
        NodeType::List => ("(", ")"),
        NodeType::Vector => ("[", "]"),
        NodeType::Map => ("{", "}"),
        NodeType::Set => ("#{", "}"),
        _ => ("", ""),
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else if max > 3 {
        format!("{}...", &s[..max - 3])
    } else {
        s[..max].to_string()
    }
}

/// A diagnostic produced during parsing.
#[derive(Debug, Clone, Serialize)]
pub struct Diagnostic {
    pub line: usize,
    pub col: usize,
    pub severity: Severity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    #[allow(dead_code)]
    Warning,
}

impl Diagnostic {
    pub fn severity_str(&self) -> &'static str {
        match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.col, self.message)
    }
}

/// Result of parsing a source file.
pub struct ParseResult {
    pub root: Node,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parse s-expression source text into a tree.
pub fn parse(source: &str, _lang: Option<Language>) -> ParseResult {
    let mut parser = Parser::new(source);
    let children = parser.parse_top_level();
    let end = parser.pos();
    let root = Node {
        node_type: NodeType::File,
        text: String::new(),
        span: Span {
            start: Pos { line: 1, col: 1 },
            end,
        },
        children,
    };
    ParseResult {
        root,
        diagnostics: parser.diagnostics,
    }
}

/// Convenience: parse a file from disk.
#[allow(dead_code)]
pub fn parse_file(path: &Path, lang: Option<Language>) -> Result<ParseResult, std::io::Error> {
    let source = std::fs::read_to_string(path)?;
    Ok(parse(&source, lang))
}

// ---------------------------------------------------------------------------
// Internal parser
// ---------------------------------------------------------------------------

struct Parser<'a> {
    src: &'a [u8],
    offset: usize,
    line: usize,
    col: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Parser {
            src: source.as_bytes(),
            offset: 0,
            line: 1,
            col: 1,
            diagnostics: Vec::new(),
        }
    }

    fn pos(&self) -> Pos {
        Pos {
            line: self.line,
            col: self.col,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.offset).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let ch = self.src.get(self.offset).copied()?;
        self.offset += 1;
        if ch == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch == b' ' || ch == b'\t' || ch == b'\n' || ch == b'\r' || ch == b',' {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn parse_top_level(&mut self) -> Vec<Node> {
        let mut nodes = Vec::new();
        loop {
            self.skip_whitespace();
            if self.peek().is_none() {
                break;
            }
            if let Some(node) = self.parse_node() {
                nodes.push(node);
            }
        }
        nodes
    }

    fn parse_node(&mut self) -> Option<Node> {
        self.skip_whitespace();
        let ch = self.peek()?;

        match ch {
            b';' => Some(self.parse_line_comment()),
            b'"' => Some(self.parse_string()),
            b'(' => Some(self.parse_collection(b'(', b')', NodeType::List)),
            b'[' => Some(self.parse_collection(b'[', b']', NodeType::Vector)),
            b'{' => Some(self.parse_collection(b'{', b'}', NodeType::Map)),
            b')' | b']' | b'}' => {
                let start = self.pos();
                self.advance();
                self.diagnostics.push(Diagnostic {
                    line: start.line,
                    col: start.col,
                    severity: Severity::Error,
                    message: format!("Unmatched closing delimiter '{}'", ch as char),
                    suggestion: None,
                });
                None
            }
            b'#' => self.parse_hash_dispatch(),
            b'\'' | b'`' => Some(self.parse_quote_prefix()),
            b'~' => Some(self.parse_unquote()),
            b'@' => Some(self.parse_deref()),
            b'^' => Some(self.parse_meta()),
            b'\\' => Some(self.parse_char_literal()),
            b':' => Some(self.parse_keyword()),
            _ => Some(self.parse_symbol_or_number()),
        }
    }

    fn parse_line_comment(&mut self) -> Node {
        let start = self.pos();
        let begin = self.offset;
        while let Some(ch) = self.peek() {
            if ch == b'\n' {
                break;
            }
            self.advance();
        }
        let text = std::str::from_utf8(&self.src[begin..self.offset])
            .unwrap_or("")
            .to_string();
        Node {
            node_type: NodeType::Comment,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn parse_string(&mut self) -> Node {
        let start = self.pos();
        let begin = self.offset;
        self.advance(); // opening "
        let mut closed = false;
        while let Some(ch) = self.advance() {
            if ch == b'\\' {
                self.advance(); // skip escaped char
            } else if ch == b'"' {
                closed = true;
                break;
            }
        }
        if !closed {
            self.diagnostics.push(Diagnostic {
                line: start.line,
                col: start.col,
                severity: Severity::Error,
                message: "Unclosed string literal".to_string(),
                suggestion: Some("Add closing '\"'".to_string()),
            });
        }
        // Store content without surrounding quotes
        let raw = std::str::from_utf8(
            &self.src[begin + 1..self.offset.saturating_sub(if closed { 1 } else { 0 })],
        )
        .unwrap_or("")
        .to_string();
        Node {
            node_type: NodeType::String,
            text: raw,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn parse_collection(&mut self, open: u8, close: u8, node_type: NodeType) -> Node {
        let start = self.pos();
        self.advance(); // consume open delimiter
        let mut children = Vec::new();

        loop {
            self.skip_whitespace();
            match self.peek() {
                None => {
                    self.diagnostics.push(Diagnostic {
                        line: start.line,
                        col: start.col,
                        severity: Severity::Error,
                        message: format!("Unmatched opening '{}'", open as char),
                        suggestion: Some(format!("Add '{}' to close this form", close as char)),
                    });
                    break;
                }
                Some(ch) if ch == close => {
                    self.advance();
                    break;
                }
                Some(ch) if ch == b')' || ch == b']' || ch == b'}' => {
                    // Wrong closing delimiter
                    let pos = self.pos();
                    self.diagnostics.push(Diagnostic {
                        line: pos.line,
                        col: pos.col,
                        severity: Severity::Error,
                        message: format!(
                            "Mismatched delimiter: expected '{}' but found '{}'",
                            close as char, ch as char
                        ),
                        suggestion: None,
                    });
                    self.advance();
                    break;
                }
                _ => {
                    if let Some(node) = self.parse_node() {
                        children.push(node);
                    }
                }
            }
        }

        let text = std::str::from_utf8(&self.src[start_offset(start, self.src)..self.offset])
            .unwrap_or("")
            .to_string();
        Node {
            node_type,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children,
        }
    }

    fn parse_hash_dispatch(&mut self) -> Option<Node> {
        let start = self.pos();
        self.advance(); // consume '#'
        match self.peek() {
            Some(b'{') => {
                // Set literal #{...}
                let mut node = self.parse_collection(b'{', b'}', NodeType::Set);
                node.span.start = start;
                // Rebuild text to include the #
                node.text =
                    std::str::from_utf8(&self.src[start_offset(start, self.src)..self.offset])
                        .unwrap_or("")
                        .to_string();
                Some(node)
            }
            Some(b'(') => {
                // Anonymous fn #(...)
                let mut node = self.parse_collection(b'(', b')', NodeType::ReaderMacro);
                node.span.start = start;
                node.text =
                    std::str::from_utf8(&self.src[start_offset(start, self.src)..self.offset])
                        .unwrap_or("")
                        .to_string();
                Some(node)
            }
            Some(b'"') => {
                // Regex #"..."
                let mut node = self.parse_string();
                node.node_type = NodeType::ReaderMacro;
                node.span.start = start;
                node.text =
                    std::str::from_utf8(&self.src[start_offset(start, self.src)..self.offset])
                        .unwrap_or("")
                        .to_string();
                Some(node)
            }
            Some(b'\'') => {
                // Var quote #'sym
                self.advance();
                let inner = self.parse_node()?;
                let end = self.pos();
                Some(Node {
                    node_type: NodeType::ReaderMacro,
                    text: format!("#'{}", inner.text),
                    span: Span { start, end },
                    children: vec![inner],
                })
            }
            Some(b'_') => {
                // Discard / sexp comment #_form
                self.advance();
                let inner = self.parse_node()?;
                let end = self.pos();
                Some(Node {
                    node_type: NodeType::Comment,
                    text: format!("#_{}", inner.text),
                    span: Span { start, end },
                    children: vec![inner],
                })
            }
            Some(b'|') => {
                // Block comment #| ... |#
                Some(self.parse_block_comment(start))
            }
            Some(b';') => {
                // Scheme sexp comment #; form
                self.advance();
                self.skip_whitespace();
                let inner = self.parse_node()?;
                let end = self.pos();
                Some(Node {
                    node_type: NodeType::Comment,
                    text: format!("#;{}", inner.text),
                    span: Span { start, end },
                    children: vec![inner],
                })
            }
            _ => {
                // Generic reader macro: #foo or just bare #
                let text = self.read_symbol_chars();
                let combined = format!("#{}", text);
                Some(Node {
                    node_type: NodeType::ReaderMacro,
                    text: combined,
                    span: Span {
                        start,
                        end: self.pos(),
                    },
                    children: vec![],
                })
            }
        }
    }

    fn parse_block_comment(&mut self, start: Pos) -> Node {
        self.advance(); // consume '|'
        let mut depth = 1;
        while depth > 0 {
            match self.advance() {
                None => {
                    self.diagnostics.push(Diagnostic {
                        line: start.line,
                        col: start.col,
                        severity: Severity::Error,
                        message: "Unclosed block comment".to_string(),
                        suggestion: Some("Add '|#' to close the block comment".to_string()),
                    });
                    break;
                }
                Some(b'|') if self.peek() == Some(b'#') => {
                    self.advance();
                    depth -= 1;
                }
                Some(b'#') if self.peek() == Some(b'|') => {
                    self.advance();
                    depth += 1;
                }
                _ => {}
            }
        }
        let text = std::str::from_utf8(&self.src[start_offset(start, self.src)..self.offset])
            .unwrap_or("")
            .to_string();
        Node {
            node_type: NodeType::Comment,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn parse_quote_prefix(&mut self) -> Node {
        let start = self.pos();
        let quote_char = self.advance().unwrap();
        let inner = self.parse_node();
        let end = self.pos();
        let prefix = (quote_char as char).to_string();
        match inner {
            Some(inner) => {
                let text = format!("{}{}", prefix, inner.text);
                Node {
                    node_type: NodeType::Quote,
                    text,
                    span: Span { start, end },
                    children: vec![inner],
                }
            }
            None => Node {
                node_type: NodeType::Quote,
                text: prefix,
                span: Span { start, end },
                children: vec![],
            },
        }
    }

    fn parse_unquote(&mut self) -> Node {
        let start = self.pos();
        self.advance(); // ~
        let splicing = self.peek() == Some(b'@');
        if splicing {
            self.advance();
        }
        let prefix = if splicing { "~@" } else { "~" };
        let inner = self.parse_node();
        let end = self.pos();
        match inner {
            Some(inner) => {
                let text = format!("{}{}", prefix, inner.text);
                Node {
                    node_type: NodeType::Quote,
                    text,
                    span: Span { start, end },
                    children: vec![inner],
                }
            }
            None => Node {
                node_type: NodeType::Quote,
                text: prefix.to_string(),
                span: Span { start, end },
                children: vec![],
            },
        }
    }

    fn parse_deref(&mut self) -> Node {
        let start = self.pos();
        self.advance(); // @
        let inner = self.parse_node();
        let end = self.pos();
        match inner {
            Some(inner) => {
                let text = format!("@{}", inner.text);
                Node {
                    node_type: NodeType::Deref,
                    text,
                    span: Span { start, end },
                    children: vec![inner],
                }
            }
            None => Node {
                node_type: NodeType::Deref,
                text: "@".to_string(),
                span: Span { start, end },
                children: vec![],
            },
        }
    }

    fn parse_meta(&mut self) -> Node {
        let start = self.pos();
        self.advance(); // ^
        let inner = self.parse_node();
        let end = self.pos();
        match inner {
            Some(inner) => {
                let text = format!("^{}", inner.text);
                Node {
                    node_type: NodeType::ReaderMacro,
                    text,
                    span: Span { start, end },
                    children: vec![inner],
                }
            }
            None => Node {
                node_type: NodeType::ReaderMacro,
                text: "^".to_string(),
                span: Span { start, end },
                children: vec![],
            },
        }
    }

    fn parse_char_literal(&mut self) -> Node {
        let start = self.pos();
        let begin = self.offset;
        self.advance(); // backslash
        // Read the char name (e.g., \newline, \space, \a)
        if let Some(ch) = self.peek() {
            if ch.is_ascii_alphabetic() {
                while let Some(c) = self.peek() {
                    if c.is_ascii_alphanumeric() {
                        self.advance();
                    } else {
                        break;
                    }
                }
            } else {
                self.advance();
            }
        }
        let text = std::str::from_utf8(&self.src[begin..self.offset])
            .unwrap_or("")
            .to_string();
        Node {
            node_type: NodeType::Char,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn parse_keyword(&mut self) -> Node {
        let start = self.pos();
        let begin = self.offset;
        self.advance(); // first ':'
        // Handle ::keyword (auto-resolved)
        if self.peek() == Some(b':') {
            self.advance();
        }
        self.read_symbol_chars();
        let text = std::str::from_utf8(&self.src[begin..self.offset])
            .unwrap_or("")
            .to_string();
        Node {
            node_type: NodeType::Keyword,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn parse_symbol_or_number(&mut self) -> Node {
        let start = self.pos();
        let begin = self.offset;
        self.read_symbol_chars();
        let text = std::str::from_utf8(&self.src[begin..self.offset])
            .unwrap_or("")
            .to_string();
        let node_type = if looks_like_number(&text) {
            NodeType::Number
        } else {
            NodeType::Symbol
        };
        Node {
            node_type,
            text,
            span: Span {
                start,
                end: self.pos(),
            },
            children: vec![],
        }
    }

    fn read_symbol_chars(&mut self) -> String {
        let begin = self.offset;
        while let Some(ch) = self.peek() {
            if is_delimiter(ch)
                || ch == b' '
                || ch == b'\t'
                || ch == b'\n'
                || ch == b'\r'
                || ch == b','
            {
                break;
            }
            self.advance();
        }
        std::str::from_utf8(&self.src[begin..self.offset])
            .unwrap_or("")
            .to_string()
    }
}

fn is_delimiter(ch: u8) -> bool {
    matches!(ch, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b'"' | b';')
}

fn looks_like_number(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let s = if s.starts_with('+') || s.starts_with('-') {
        &s[1..]
    } else {
        s
    };
    if s.is_empty() {
        return false;
    }
    // Integer, float, ratio (1/3), hex (0x1f), octal (0o17), etc.
    let first = s.as_bytes()[0];
    if first.is_ascii_digit() {
        return true;
    }
    // .5 style floats
    if first == b'.' && s.len() > 1 && s.as_bytes()[1].is_ascii_digit() {
        return true;
    }
    false
}

/// Compute byte offset from a Pos. This does a linear scan — only used for
/// extracting text from already-visited regions, so it's fine.
fn start_offset(pos: Pos, src: &[u8]) -> usize {
    let mut line = 1;
    let mut col = 1;
    for (i, &ch) in src.iter().enumerate() {
        if line == pos.line && col == pos.col {
            return i;
        }
        if ch == b'\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    src.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_list() {
        let result = parse("(foo bar)", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children.len(), 1);
        let list = &result.root.children[0];
        assert_eq!(list.node_type, NodeType::List);
        assert_eq!(list.children.len(), 2);
        assert_eq!(list.children[0].text, "foo");
        assert_eq!(list.children[1].text, "bar");
    }

    #[test]
    fn parse_nested_forms() {
        let result = parse("(defn foo [x] (+ x 1))", None);
        assert!(result.diagnostics.is_empty());
        let defn = &result.root.children[0];
        assert_eq!(defn.node_type, NodeType::List);
        assert_eq!(defn.children.len(), 4); // defn, foo, [x], (+ x 1)
        assert_eq!(defn.children[2].node_type, NodeType::Vector);
        assert_eq!(defn.children[3].node_type, NodeType::List);
    }

    #[test]
    fn parse_string_literal() {
        let result = parse("(println \"hello world\")", None);
        assert!(result.diagnostics.is_empty());
        let list = &result.root.children[0];
        let s = &list.children[1];
        assert_eq!(s.node_type, NodeType::String);
        assert_eq!(s.text, "hello world");
    }

    #[test]
    fn parse_keyword() {
        let result = parse(":foo ::bar", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Keyword);
        assert_eq!(result.root.children[0].text, ":foo");
        assert_eq!(result.root.children[1].text, "::bar");
    }

    #[test]
    fn parse_number() {
        let result = parse("42 3.14 -7 1/3", None);
        assert!(result.diagnostics.is_empty());
        for child in &result.root.children {
            assert_eq!(
                child.node_type,
                NodeType::Number,
                "expected number for {}",
                child.text
            );
        }
    }

    #[test]
    fn parse_comment() {
        let result = parse("; this is a comment\n(foo)", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Comment);
        assert_eq!(result.root.children[1].node_type, NodeType::List);
    }

    #[test]
    fn parse_map_and_set() {
        let result = parse("{:a 1 :b 2} #{1 2 3}", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Map);
        assert_eq!(result.root.children[1].node_type, NodeType::Set);
    }

    #[test]
    fn unmatched_open_paren() {
        let result = parse("(foo bar", None);
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].severity, Severity::Error);
        assert!(result.diagnostics[0].message.contains("Unmatched"));
    }

    #[test]
    fn unmatched_close_paren() {
        let result = parse("foo)", None);
        assert_eq!(result.diagnostics.len(), 1);
        assert!(result.diagnostics[0].message.contains("Unmatched closing"));
    }

    #[test]
    fn unclosed_string() {
        let result = parse("(foo \"bar)", None);
        assert!(!result.diagnostics.is_empty());
    }

    #[test]
    fn parse_quote_forms() {
        let result = parse("'foo `bar ~baz ~@qux", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children.len(), 4);
        assert_eq!(result.root.children[0].node_type, NodeType::Quote);
    }

    #[test]
    fn parse_block_comment() {
        let result = parse("#| a block comment |# (foo)", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Comment);
        assert_eq!(result.root.children[1].node_type, NodeType::List);
    }

    #[test]
    fn parse_discard() {
        let result = parse("#_(ignored form) (real)", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Comment);
        assert_eq!(result.root.children[1].node_type, NodeType::List);
    }

    #[test]
    fn position_tracking() {
        let result = parse("(foo\n  bar)", None);
        assert!(result.diagnostics.is_empty());
        let list = &result.root.children[0];
        assert_eq!(list.span.start, Pos { line: 1, col: 1 });
        assert_eq!(list.span.end, Pos { line: 2, col: 7 });
        let bar = &list.children[1];
        assert_eq!(bar.span.start, Pos { line: 2, col: 3 });
    }

    #[test]
    fn multiple_top_level_forms() {
        let result = parse("(ns foo)\n\n(defn bar [] nil)", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children.len(), 2);
    }

    #[test]
    fn node_count() {
        let result = parse("(defn foo [x] (+ x 1))", None);
        // file -> list -> (defn, foo, [x], (+ x 1))
        //                              [x] -> x
        //                              (+ x 1) -> +, x, 1
        // total: 1(file) + 1(list) + 4(defn,foo,vec,inner_list) + 1(x) + 3(+,x,1) = 10
        assert_eq!(result.root.node_count(), 10);
    }

    #[test]
    fn char_literal() {
        let result = parse("\\a \\newline", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Char);
        assert_eq!(result.root.children[0].text, "\\a");
        assert_eq!(result.root.children[1].text, "\\newline");
    }

    #[test]
    fn deref() {
        let result = parse("@atom", None);
        assert!(result.diagnostics.is_empty());
        assert_eq!(result.root.children[0].node_type, NodeType::Deref);
    }
}
