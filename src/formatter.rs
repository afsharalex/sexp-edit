use crate::config::FormatConfig;
use crate::indent_rules::{self, IndentRules, IndentStyle};
use crate::language::Language;
use crate::parser::{Node, NodeType};

/// Format a parsed s-expression tree back to source text.
pub fn format_tree(root: &Node, config: &FormatConfig) -> String {
    format_tree_with_lang(root, config, None)
}

/// Format with language-aware indent rules.
pub fn format_tree_with_lang(root: &Node, config: &FormatConfig, lang: Option<Language>) -> String {
    let rules = config.effective_indent_rules(lang);
    let mut out = String::new();
    for (i, child) in root.children.iter().enumerate() {
        if i > 0 {
            let prev = &root.children[i - 1];
            if prev.node_type == NodeType::Comment || child.node_type == NodeType::Comment {
                out.push('\n');
            } else {
                for _ in 0..=config.blank_lines_between_top_level {
                    out.push('\n');
                }
            }
        }
        format_node(child, 0, config, &rules, &mut out);
    }

    if config.trailing_newline && !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }

    out
}

fn format_node(
    node: &Node,
    indent: usize,
    config: &FormatConfig,
    rules: &IndentRules,
    out: &mut String,
) {
    match node.node_type {
        NodeType::File => {
            for child in &node.children {
                format_node(child, indent, config, rules, out);
            }
        }
        NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
            format_collection(node, indent, config, rules, out);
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
            format_prefix_node(node, indent, config, rules, out);
        }
        NodeType::Char => {
            out.push_str(&node.text);
        }
        _ => {
            out.push_str(&node.text);
        }
    }
}

fn format_collection(
    node: &Node,
    indent: usize,
    config: &FormatConfig,
    rules: &IndentRules,
    out: &mut String,
) {
    let (open, close) = delimiters(node.node_type);

    if node.children.is_empty() {
        out.push_str(open);
        out.push_str(close);
        return;
    }

    // Try single-line first
    let one_line = format_collection_one_line(node, config, rules);
    let current_col = current_column(out);
    if current_col + one_line.len() <= config.max_line_width
        && one_line.len() <= config.one_line_threshold
    {
        out.push_str(&one_line);
        return;
    }

    // Multi-line: determine indent style from head symbol
    let style = head_indent_style(node, rules);

    out.push_str(open);

    match style {
        IndentStyle::Body => {
            // Body indent: head on first line, everything else at +indent_width
            let body_indent = indent + config.indent_width;
            for (i, child) in node.children.iter().enumerate() {
                if i == 0 {
                    format_node(child, body_indent, config, rules, out);
                } else {
                    out.push('\n');
                    push_indent(out, body_indent);
                    format_node(child, body_indent, config, rules, out);
                }
            }
        }
        IndentStyle::ArgAligned => {
            // Arg-aligned: head on first line, remaining aligned to first arg
            // (head arg1     =>  head and arg1 on same line
            //       arg2)        arg2 aligned under arg1
            format_node(
                &node.children[0],
                indent + config.indent_width,
                config,
                rules,
                out,
            );

            if node.children.len() > 1 {
                // First arg on same line as head
                out.push(' ');
                format_node(
                    &node.children[1],
                    indent + config.indent_width,
                    config,
                    rules,
                    out,
                );

                // Calculate alignment column: open delimiter + head + space
                let head_len = format_node_inline(&node.children[0], config, rules).len();
                let align_col = indent + open.len() + head_len + 1;

                // Remaining args aligned
                for child in &node.children[2..] {
                    out.push('\n');
                    push_indent(out, align_col);
                    format_node(child, align_col, config, rules, out);
                }
            }
        }
    }

    out.push_str(close);
}

/// Determine the indent style for a list based on its head symbol.
fn head_indent_style(node: &Node, rules: &IndentRules) -> IndentStyle {
    // Only lists use special indent rules; vectors/maps/sets always use body
    if node.node_type != NodeType::List || node.children.is_empty() {
        return IndentStyle::Body;
    }

    let head = &node.children[0];
    if head.node_type == NodeType::Symbol || head.node_type == NodeType::Keyword {
        indent_rules::lookup(rules, &head.text)
    } else {
        // Head is a complex expression like ((get-fn) args...) — use body indent
        IndentStyle::Body
    }
}

fn format_collection_one_line(node: &Node, config: &FormatConfig, rules: &IndentRules) -> String {
    let (open, close) = delimiters(node.node_type);
    let mut parts = Vec::new();
    for child in &node.children {
        parts.push(format_node_inline(child, config, rules));
    }
    format!("{}{}{}", open, parts.join(" "), close)
}

fn format_node_inline(node: &Node, config: &FormatConfig, rules: &IndentRules) -> String {
    match node.node_type {
        NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
            format_collection_one_line(node, config, rules)
        }
        NodeType::String => format!("\"{}\"", node.text),
        NodeType::Comment => node.text.clone(),
        NodeType::Quote | NodeType::Deref | NodeType::ReaderMacro => {
            if node.children.is_empty() {
                node.text.clone()
            } else {
                let prefix = extract_prefix(&node.text, node.node_type);
                let child_str = format_node_inline(&node.children[0], config, rules);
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

fn format_prefix_node(
    node: &Node,
    indent: usize,
    config: &FormatConfig,
    rules: &IndentRules,
    out: &mut String,
) {
    if node.children.is_empty() {
        out.push_str(&node.text);
        return;
    }
    let prefix = extract_prefix(&node.text, node.node_type);
    out.push_str(prefix);
    format_node(&node.children[0], indent, config, rules, out);
}

fn delimiters(node_type: NodeType) -> (&'static str, &'static str) {
    match node_type {
        NodeType::List => ("(", ")"),
        NodeType::Vector => ("[", "]"),
        NodeType::Map => ("{", "}"),
        NodeType::Set => ("#{", "}"),
        _ => ("(", ")"),
    }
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

    fn fmt_lang(source: &str, lang: Language) -> String {
        let result = parser::parse(source, Some(lang));
        format_tree_with_lang(&result.root, &FormatConfig::default(), Some(lang))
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
        let long = "(defn a-very-long-function-name [argument-one argument-two argument-three] (+ argument-one argument-two argument-three))";
        let result = fmt(long);
        assert!(result.contains('\n'), "should be multi-line: {}", result);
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
        let result = fmt_with("(foo bar-argument baz-argument)", &config);
        assert!(result.contains('\n'), "should be multi-line: {}", result);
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

    // ---- Indent rule tests ----

    #[test]
    fn defn_body_indent() {
        // defn uses body indent: all children at +2
        let src = "(defn my-function [arg1 arg2] (+ arg1 arg2) (println \"done\"))";
        let result = fmt_lang(src, Language::Clojure);
        // Each child should be indented at 2 spaces
        let lines: Vec<&str> = result.lines().collect();
        assert!(lines.len() > 1, "should be multi-line: {}", result);
        // Second line should start with 2 spaces
        assert!(
            lines[1].starts_with("  "),
            "expected body indent: {}",
            result
        );
    }

    #[test]
    fn let_body_indent() {
        let src = "(let [first-var 1 second-var 2] (+ first-var second-var) (println first-var))";
        let result = fmt_lang(src, Language::Clojure);
        let lines: Vec<&str> = result.lines().collect();
        assert!(lines.len() > 1, "should be multi-line: {}", result);
        assert!(
            lines[1].starts_with("  "),
            "let should use body indent: {}",
            result
        );
    }

    #[test]
    fn function_call_arg_aligned() {
        // Regular function calls use arg-aligned indent
        let mut config = FormatConfig::default();
        config.one_line_threshold = 10; // force multi-line
        let rules = config.effective_indent_rules(Some(Language::Clojure));
        let src = "(my-func arg1 arg2 arg3)";
        let result = parser::parse(src, None);
        let formatted = format_tree_with_lang(&result.root, &config, Some(Language::Clojure));
        let lines: Vec<&str> = formatted.lines().collect();
        if lines.len() > 2 {
            // arg2 and arg3 should be aligned with arg1
            let arg1_indent = lines[1].len() - lines[1].trim_start().len();
            let arg2_indent = lines[2].len() - lines[2].trim_start().len();
            assert_eq!(
                arg1_indent, arg2_indent,
                "args should be aligned: {}",
                formatted
            );
        }
    }

    #[test]
    fn common_lisp_defun_body_indent() {
        let src = "(defun factorial (n) (if (<= n 1) 1 (* n (factorial (- n 1)))))";
        let result = fmt_lang(src, Language::CommonLisp);
        let lines: Vec<&str> = result.lines().collect();
        assert!(lines.len() > 1);
        assert!(
            lines[1].starts_with("  "),
            "defun should use body indent: {}",
            result
        );
    }

    #[test]
    fn scheme_define_body_indent() {
        let src = "(define (factorial n) (if (<= n 1) 1 (* n (factorial (- n 1)))))";
        let result = fmt_lang(src, Language::Scheme);
        let lines: Vec<&str> = result.lines().collect();
        assert!(lines.len() > 1);
        assert!(
            lines[1].starts_with("  "),
            "define should use body indent: {}",
            result
        );
    }

    #[test]
    fn threading_macro_body_indent() {
        let src = "(-> x (foo a b) (bar c d) (baz e f))";
        let result = fmt_lang(src, Language::Clojure);
        let lines: Vec<&str> = result.lines().collect();
        if lines.len() > 1 {
            assert!(
                lines[1].starts_with("  "),
                "-> should use body indent: {}",
                result
            );
        }
    }

    #[test]
    fn user_override_indent_rule() {
        let mut config = FormatConfig::default();
        config.one_line_threshold = 5;
        // Override "my-macro" to use body indent
        config
            .indent_rules
            .insert("my-macro".to_string(), IndentStyle::Body);
        let src = "(my-macro foo bar baz)";
        let result = parser::parse(src, None);
        let formatted = format_tree(&result.root, &config);
        let lines: Vec<&str> = formatted.lines().collect();
        assert!(lines.len() > 1);
        assert!(
            lines[1].starts_with("  "),
            "custom body indent: {}",
            formatted
        );
    }
}
