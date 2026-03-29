use crate::config::FormatConfig;
use crate::parser::{Node, NodeType};

/// Format a parsed s-expression tree back to source text.
pub fn format_tree(root: &Node, config: &FormatConfig) -> String {
    let mut out = String::new();
    for (i, child) in root.children.iter().enumerate() {
        if i > 0 {
            // Blank lines between top-level forms (skip between adjacent comments)
            let prev = &root.children[i - 1];
            if prev.node_type == NodeType::Comment || child.node_type == NodeType::Comment {
                out.push('\n');
            } else {
                for _ in 0..=config.blank_lines_between_top_level {
                    out.push('\n');
                }
            }
        }
        format_node(child, 0, config, &mut out);
    }

    if config.trailing_newline && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }

    out
}

fn format_node(node: &Node, indent: usize, config: &FormatConfig, out: &mut String) {
    match node.node_type {
        NodeType::File => {
            // Should not be called directly — use format_tree
            for child in &node.children {
                format_node(child, indent, config, out);
            }
        }
        NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
            format_collection(node, indent, config, out);
        }
        NodeType::Comment => {
            out.push_str(&node.text);
        }
        NodeType::String => {
            out.push('"');
            out.push_str(&node.text);
            out.push('"');
        }
        NodeType::Quote | NodeType::Deref | NodeType::ReaderMacro => {
            format_prefix_node(node, indent, config, out);
        }
        NodeType::Char => {
            out.push_str(&node.text);
        }
        // Symbol, Keyword, Number
        _ => {
            out.push_str(&node.text);
        }
    }
}

fn format_collection(node: &Node, indent: usize, config: &FormatConfig, out: &mut String) {
    let (open, close) = match node.node_type {
        NodeType::List => ("(", ")"),
        NodeType::Vector => ("[", "]"),
        NodeType::Map => ("{", "}"),
        NodeType::Set => ("#{", "}"),
        _ => ("(", ")"),
    };

    if node.children.is_empty() {
        out.push_str(open);
        out.push_str(close);
        return;
    }

    // Try single-line first
    let one_line = format_collection_one_line(node, config);
    let current_col = current_column(out);
    if current_col + one_line.len() <= config.max_line_width
        && one_line.len() <= config.one_line_threshold
    {
        out.push_str(&one_line);
        return;
    }

    // Multi-line format
    out.push_str(open);
    let child_indent = indent + config.indent_width;

    for (i, child) in node.children.iter().enumerate() {
        if i == 0 {
            format_node(child, child_indent, config, out);
        } else {
            out.push('\n');
            push_indent(out, child_indent);
            format_node(child, child_indent, config, out);
        }
    }
    out.push_str(close);
}

fn format_collection_one_line(node: &Node, config: &FormatConfig) -> String {
    let (open, close) = match node.node_type {
        NodeType::List => ("(", ")"),
        NodeType::Vector => ("[", "]"),
        NodeType::Map => ("{", "}"),
        NodeType::Set => ("#{", "}"),
        _ => ("(", ")"),
    };

    let mut parts = Vec::new();
    for child in &node.children {
        parts.push(format_node_inline(child, config));
    }
    format!("{}{}{}", open, parts.join(" "), close)
}

fn format_node_inline(node: &Node, config: &FormatConfig) -> String {
    match node.node_type {
        NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
            format_collection_one_line(node, config)
        }
        NodeType::String => format!("\"{}\"", node.text),
        NodeType::Comment => node.text.clone(),
        NodeType::Quote | NodeType::Deref | NodeType::ReaderMacro => {
            if node.children.is_empty() {
                node.text.clone()
            } else {
                // Reconstruct prefix + child
                let prefix = extract_prefix(&node.text, node.node_type);
                let child_str = format_node_inline(&node.children[0], config);
                format!("{}{}", prefix, child_str)
            }
        }
        _ => node.text.clone(),
    }
}

fn extract_prefix(text: &str, node_type: NodeType) -> &str {
    match node_type {
        NodeType::Quote => {
            if text.starts_with("~@") {
                "~@"
            } else if text.starts_with('~') {
                "~"
            } else if text.starts_with('`') {
                "`"
            } else {
                "'"
            }
        }
        NodeType::Deref => "@",
        NodeType::ReaderMacro => {
            if text.starts_with("#'") {
                "#'"
            } else if text.starts_with("^") {
                "^"
            } else {
                "#"
            }
        }
        _ => "",
    }
}

fn format_prefix_node(node: &Node, indent: usize, config: &FormatConfig, out: &mut String) {
    if node.children.is_empty() {
        out.push_str(&node.text);
        return;
    }
    let prefix = extract_prefix(&node.text, node.node_type);
    out.push_str(prefix);
    format_node(&node.children[0], indent, config, out);
}

fn push_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push(' ');
    }
}

fn current_column(s: &str) -> usize {
    match s.rfind('\n') {
        Some(pos) => s.len() - pos - 1,
        None => s.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

    fn fmt(source: &str) -> String {
        let result = parser::parse(source, None);
        format_tree(&result.root, &FormatConfig::default())
    }

    fn fmt_with(source: &str, config: &FormatConfig) -> String {
        let result = parser::parse(source, None);
        format_tree(&result.root, config)
    }

    #[test]
    fn simple_list() {
        assert_eq!(fmt("(foo bar baz)"), "(foo bar baz)\n");
    }

    #[test]
    fn nested_list() {
        assert_eq!(fmt("(+ (- 1 2) 3)"), "(+ (- 1 2) 3)\n");
    }

    #[test]
    fn empty_list() {
        assert_eq!(fmt("()"), "()\n");
    }

    #[test]
    fn multiline_form() {
        // Long enough to exceed one_line_threshold
        let long = format!(
            "(defn a-very-long-function-name [argument-one argument-two argument-three] (+ argument-one argument-two argument-three))"
        );
        let result = fmt(&long);
        assert!(result.contains('\n'), "should be multi-line: {}", result);
        // Closing paren should be on same line as last child (Lisp convention)
        assert!(!result.trim_end().ends_with("\n)"));
    }

    #[test]
    fn top_level_spacing() {
        let result = fmt("(foo)\n(bar)");
        assert_eq!(result, "(foo)\n\n(bar)\n");
    }

    #[test]
    fn trailing_newline() {
        assert!(fmt("(foo)").ends_with('\n'));
    }

    #[test]
    fn no_trailing_newline() {
        let mut config = FormatConfig::default();
        config.trailing_newline = false;
        assert!(!fmt_with("(foo)", &config).ends_with('\n'));
    }

    #[test]
    fn string_formatting() {
        assert_eq!(fmt("(println \"hello\")"), "(println \"hello\")\n");
    }

    #[test]
    fn keyword_formatting() {
        assert_eq!(fmt("{:a 1 :b 2}"), "{:a 1 :b 2}\n");
    }

    #[test]
    fn vector_formatting() {
        assert_eq!(fmt("[1 2 3]"), "[1 2 3]\n");
    }

    #[test]
    fn indent_width_config() {
        let mut config = FormatConfig::default();
        config.indent_width = 4;
        config.one_line_threshold = 5; // force multi-line
        let result = fmt_with("(foo bar)", &config);
        assert!(
            result.contains("    bar"),
            "expected 4-space indent: {}",
            result
        );
    }

    #[test]
    fn comment_preserved() {
        let result = fmt("; hello\n(foo)");
        assert!(result.starts_with("; hello"));
    }

    #[test]
    fn quote_forms() {
        assert_eq!(fmt("'foo"), "'foo\n");
        assert_eq!(fmt("`foo"), "`foo\n");
    }
}
