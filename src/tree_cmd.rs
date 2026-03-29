use std::fs;
use std::io::{self, Read};

use crate::cli::TreeArgs;
use crate::error::{AppError, EXIT_SUCCESS};
use crate::language;
use crate::parser::{self, Node, NodeType};

pub fn run(args: &TreeArgs) -> Result<i32, AppError> {
    if args.files.is_empty() {
        run_stdin(args)
    } else {
        run_files(args)
    }
}

fn run_stdin(args: &TreeArgs) -> Result<i32, AppError> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| AppError::IoError {
            path: None,
            source: e,
        })?;

    let result = parser::parse(&input, args.language);
    print_tree(args, &result.root);
    Ok(EXIT_SUCCESS)
}

fn run_files(args: &TreeArgs) -> Result<i32, AppError> {
    for path in &args.files {
        let input = fs::read_to_string(path).map_err(|e| AppError::IoError {
            path: Some(path.clone()),
            source: e,
        })?;

        let lang = args.language.or_else(|| language::detect_language(path));
        let result = parser::parse(&input, lang);

        if args.files.len() > 1 {
            println!("==> {} <==", path.display());
        }
        print_tree(args, &result.root);
    }
    Ok(EXIT_SUCCESS)
}

fn print_tree(args: &TreeArgs, root: &Node) {
    if args.json {
        print_tree_json(root, args.node_ids);
    } else {
        print_tree_ascii(root, args);
    }
}

fn print_tree_json(root: &Node, include_ids: bool) {
    if include_ids {
        let mut id_counter = 0;
        let json = node_to_json_with_ids(root, &mut id_counter);
        println!("{}", serde_json::to_string_pretty(&json).unwrap());
    } else {
        println!("{}", serde_json::to_string_pretty(root).unwrap());
    }
}

fn node_to_json_with_ids(node: &Node, counter: &mut usize) -> serde_json::Value {
    let id = *counter;
    *counter += 1;

    let children: Vec<serde_json::Value> = node
        .children
        .iter()
        .map(|c| node_to_json_with_ids(c, counter))
        .collect();

    let mut obj = serde_json::json!({
        "id": id,
        "type": node.node_type,
        "text": node.text,
        "span": node.span,
    });

    if !children.is_empty() {
        obj["children"] = serde_json::Value::Array(children);
    }

    obj
}

fn print_tree_ascii(root: &Node, args: &TreeArgs) {
    let count = root.node_count();
    let span = format!(
        "[{}:{}-{}:{}]",
        root.span.start.line, root.span.start.col, root.span.end.line, root.span.end.col
    );

    let mut id_counter = 0u32;
    if args.node_ids {
        println!("#{} file {} ({} nodes)", id_counter, span, count);
    } else {
        println!("file {} ({} nodes)", span, count);
    }
    id_counter += 1;

    let max_depth = args.depth.unwrap_or(usize::MAX);
    for (i, child) in root.children.iter().enumerate() {
        let is_last = i == root.children.len() - 1;
        print_node_ascii(
            child,
            "",
            is_last,
            1,
            max_depth,
            args.node_ids,
            &mut id_counter,
        );
    }
}

fn print_node_ascii(
    node: &Node,
    prefix: &str,
    is_last: bool,
    depth: usize,
    max_depth: usize,
    show_ids: bool,
    id_counter: &mut u32,
) {
    let id = *id_counter;
    *id_counter += 1;

    let connector = if is_last { "└── " } else { "├── " };
    let span = format!(
        "[{}:{}-{}:{}]",
        node.span.start.line, node.span.start.col, node.span.end.line, node.span.end.col
    );

    let type_name = type_name(node.node_type);
    let preview = node.preview(40);

    if show_ids {
        println!(
            "{}{}#{} {} {} {}",
            prefix, connector, id, type_name, preview, span
        );
    } else {
        println!("{}{}{} {} {}", prefix, connector, type_name, preview, span);
    }

    if depth >= max_depth {
        // Count children that we're hiding
        count_descendants(node, id_counter);
        return;
    }

    let child_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
    for (i, child) in node.children.iter().enumerate() {
        let child_is_last = i == node.children.len() - 1;
        print_node_ascii(
            child,
            &child_prefix,
            child_is_last,
            depth + 1,
            max_depth,
            show_ids,
            id_counter,
        );
    }
}

fn count_descendants(node: &Node, id_counter: &mut u32) {
    for child in &node.children {
        *id_counter += 1;
        count_descendants(child, id_counter);
    }
}

fn type_name(nt: NodeType) -> &'static str {
    match nt {
        NodeType::File => "file",
        NodeType::List => "list",
        NodeType::Vector => "vector",
        NodeType::Map => "map",
        NodeType::Set => "set",
        NodeType::Symbol => "symbol",
        NodeType::Keyword => "keyword",
        NodeType::Number => "number",
        NodeType::String => "string",
        NodeType::Char => "char",
        NodeType::Comment => "comment",
        NodeType::Quote => "quote",
        NodeType::Deref => "deref",
        NodeType::ReaderMacro => "reader_macro",
    }
}
