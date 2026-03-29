use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::config::FormatConfig;
use crate::formatter;
use crate::language::{self, Language};
use crate::parser::{self, Node, NodeType, Span};

/// Unique node identifier within a session.
pub type NodeId = u32;

/// Information about a node, indexed by ID.
#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub id: NodeId,
    pub node_type: NodeType,
    pub text: String,
    pub span: Span,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

/// Per-file state maintained by the MCP server.
#[derive(Debug)]
pub struct FileState {
    pub path: PathBuf,
    pub source: String,
    pub root: Node,
    pub language: Option<Language>,
    pub node_map: HashMap<NodeId, NodeInfo>,
    pub next_id: NodeId,
    pub dirty: bool,
}

impl FileState {
    /// Open a file, parse it, and assign node IDs.
    pub fn open(path: &Path, lang: Option<Language>) -> Result<Self, String> {
        let source =
            std::fs::read_to_string(path).map_err(|e| format!("Could not read file: {}", e))?;
        let lang = lang.or_else(|| language::detect_language(path));
        let result = parser::parse(&source, lang);

        let mut state = FileState {
            path: path.to_path_buf(),
            source,
            root: result.root,
            language: lang,
            node_map: HashMap::new(),
            next_id: 0,
            dirty: false,
        };
        state.assign_ids();
        Ok(state)
    }

    /// Open from source text (no file on disk).
    #[cfg(test)]
    pub fn from_text(path: &str, source: &str, lang: Option<Language>) -> Self {
        let result = parser::parse(source, lang);
        let mut state = FileState {
            path: PathBuf::from(path),
            source: source.to_string(),
            root: result.root,
            language: lang,
            node_map: HashMap::new(),
            next_id: 0,
            dirty: false,
        };
        state.assign_ids();
        state
    }

    /// Assign node IDs via depth-first pre-order traversal.
    fn assign_ids(&mut self) {
        self.node_map.clear();
        self.next_id = 0;
        self.assign_ids_recursive(&self.root.clone(), None);
    }

    fn assign_ids_recursive(&mut self, node: &Node, parent: Option<NodeId>) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;

        let child_ids: Vec<NodeId> = node
            .children
            .iter()
            .map(|child| self.assign_ids_recursive(child, Some(id)))
            .collect();

        self.node_map.insert(
            id,
            NodeInfo {
                id,
                node_type: node.node_type,
                text: node.text.clone(),
                span: node.span,
                parent,
                children: child_ids,
            },
        );

        id
    }

    /// Get node info by ID.
    pub fn get_node(&self, id: NodeId) -> Option<&NodeInfo> {
        self.node_map.get(&id)
    }

    /// Find the actual Node in the tree by ID (traverses the tree).
    #[allow(dead_code)]
    fn find_node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        let info = self.node_map.get(&id)?;
        let path = self.path_to_node(id)?;
        let mut current = &mut self.root;
        for idx in path {
            current = &mut current.children[idx];
        }
        // Verify we found the right node
        if current.span == info.span && current.node_type == info.node_type {
            Some(current)
        } else {
            None
        }
    }

    /// Get the index path from root to a node (list of child indices).
    fn path_to_node(&self, target_id: NodeId) -> Option<Vec<usize>> {
        if target_id == 0 {
            return Some(vec![]);
        }
        let mut path = Vec::new();
        let mut current_id = target_id;
        while let Some(info) = self.node_map.get(&current_id) {
            if let Some(parent_id) = info.parent {
                let parent = self.node_map.get(&parent_id)?;
                let idx = parent.children.iter().position(|&c| c == current_id)?;
                path.push(idx);
                current_id = parent_id;
            } else {
                break;
            }
        }
        path.reverse();
        Some(path)
    }

    /// Replace a subtree. Returns the new IDs assigned.
    pub fn replace_node(
        &mut self,
        node_id: NodeId,
        new_source: &str,
        auto_fix: bool,
    ) -> Result<Vec<NodeId>, String> {
        if !self.node_map.contains_key(&node_id) {
            return Err(format!("Node #{} not found", node_id));
        }

        let text = if auto_fix {
            self.parinfer_fix(new_source)?
        } else {
            new_source.to_string()
        };

        // Parse the replacement
        let parsed = parser::parse(&text, self.language);
        if parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error)
        {
            return Err(format!(
                "Replacement expression has errors: {}",
                parsed
                    .diagnostics
                    .iter()
                    .map(|d| format!("{}:{}: {}", d.line, d.col, d.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }

        if parsed.root.children.is_empty() {
            return Err("Replacement expression is empty".to_string());
        }

        // Get the path to the target node
        let path = self
            .path_to_node(node_id)
            .ok_or_else(|| format!("Could not find path to node #{}", node_id))?;

        // Navigate to parent and replace the child
        if path.is_empty() {
            // Replacing root — replace all children
            self.root.children = parsed.root.children;
        } else {
            let parent_path = &path[..path.len() - 1];
            let child_idx = path[path.len() - 1];
            let mut parent = &mut self.root;
            for &idx in parent_path {
                parent = &mut parent.children[idx];
            }

            if parsed.root.children.len() == 1 {
                parent.children[child_idx] = parsed.root.children.into_iter().next().unwrap();
            } else {
                // Multiple replacement nodes — splice them in
                parent
                    .children
                    .splice(child_idx..=child_idx, parsed.root.children);
            }
        }

        // Re-serialize and re-parse to get consistent state
        self.reserialize();
        self.dirty = true;

        // Collect newly assigned IDs
        let new_ids: Vec<NodeId> = self.node_map.keys().copied().collect();
        Ok(new_ids)
    }

    /// Insert a new node as a child of a list node at the given position.
    pub fn insert_node(
        &mut self,
        parent_id: NodeId,
        position: usize,
        new_source: &str,
        auto_fix: bool,
    ) -> Result<Vec<NodeId>, String> {
        let parent_info = self
            .node_map
            .get(&parent_id)
            .ok_or_else(|| format!("Node #{} not found", parent_id))?;

        match parent_info.node_type {
            NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set | NodeType::File => {}
            _ => {
                return Err(format!(
                    "Node #{} is not a collection (type: {:?})",
                    parent_id, parent_info.node_type
                ));
            }
        }

        let text = if auto_fix {
            self.parinfer_fix(new_source)?
        } else {
            new_source.to_string()
        };

        let parsed = parser::parse(&text, self.language);
        if parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error)
        {
            return Err(format!(
                "Inserted expression has errors: {}",
                parsed
                    .diagnostics
                    .iter()
                    .map(|d| format!("{}:{}: {}", d.line, d.col, d.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }

        let path = self
            .path_to_node(parent_id)
            .ok_or_else(|| format!("Could not find path to node #{}", parent_id))?;

        let mut target = &mut self.root;
        for &idx in &path {
            target = &mut target.children[idx];
        }

        let insert_pos = position.min(target.children.len());
        for (i, child) in parsed.root.children.into_iter().enumerate() {
            target.children.insert(insert_pos + i, child);
        }

        self.reserialize();
        self.dirty = true;

        let new_ids: Vec<NodeId> = self.node_map.keys().copied().collect();
        Ok(new_ids)
    }

    /// Delete a node from the tree.
    pub fn delete_node(&mut self, node_id: NodeId) -> Result<(), String> {
        if node_id == 0 {
            return Err("Cannot delete the root node".to_string());
        }

        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;
        let _parent_id = info
            .parent
            .ok_or_else(|| "Cannot delete node without parent".to_string())?;

        let path = self
            .path_to_node(node_id)
            .ok_or_else(|| format!("Could not find path to node #{}", node_id))?;

        let parent_path = &path[..path.len() - 1];
        let child_idx = path[path.len() - 1];

        let mut parent = &mut self.root;
        for &idx in parent_path {
            parent = &mut parent.children[idx];
        }
        parent.children.remove(child_idx);

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Save the current state to disk.
    pub fn save(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }

        // Validate before writing
        let result = parser::parse(&self.source, self.language);
        if result
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error)
        {
            return Err("Cannot save: current state has parse errors".to_string());
        }

        std::fs::write(&self.path, &self.source).map_err(|e| format!("Write failed: {}", e))?;
        self.dirty = false;
        Ok(())
    }

    /// Re-serialize the tree to source text and re-parse for consistent state.
    fn reserialize(&mut self) {
        let config = FormatConfig::default();
        self.source = formatter::format_tree(&self.root, &config);
        let result = parser::parse(&self.source, self.language);
        self.root = result.root;
        self.assign_ids();
    }

    /// Run Parinfer indent mode on text.
    fn parinfer_fix(&self, text: &str) -> Result<String, String> {
        let opts = language::parinfer_options(self.language);
        let answer = parinfer_rust::parinfer::indent_mode(text, &opts);
        if answer.success {
            Ok(answer.text.into_owned())
        } else {
            let msg = answer
                .error
                .map(|e| e.message)
                .unwrap_or_else(|| "Parinfer could not fix the input".to_string());
            Err(msg)
        }
    }

    /// Render the tree as an annotated ASCII string.
    pub fn render_tree(&self, max_depth: Option<usize>, show_ids: bool) -> String {
        let mut out = String::new();
        let count = self.node_map.len();
        let span = format_span(&self.root.span);

        if show_ids {
            out.push_str(&format!("#0 file {} ({} nodes)\n", span, count));
        } else {
            out.push_str(&format!("file {} ({} nodes)\n", span, count));
        }

        let max_depth = max_depth.unwrap_or(usize::MAX);
        let root_info = self.node_map.get(&0);
        if let Some(info) = root_info {
            for (i, &child_id) in info.children.iter().enumerate() {
                let is_last = i == info.children.len() - 1;
                self.render_node(&mut out, child_id, "", is_last, 1, max_depth, show_ids);
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn render_node(
        &self,
        out: &mut String,
        id: NodeId,
        prefix: &str,
        is_last: bool,
        depth: usize,
        max_depth: usize,
        show_ids: bool,
    ) {
        let Some(info) = self.node_map.get(&id) else {
            return;
        };

        let connector = if is_last { "└── " } else { "├── " };
        let span = format_span(&info.span);
        let type_name = format!("{:?}", info.node_type).to_lowercase();
        let preview = truncate_preview(&info.text, info.node_type, 40);

        if show_ids {
            out.push_str(&format!(
                "{}{}#{} {} {} {}\n",
                prefix, connector, id, type_name, preview, span
            ));
        } else {
            out.push_str(&format!(
                "{}{}{} {} {}\n",
                prefix, connector, type_name, preview, span
            ));
        }

        if depth >= max_depth {
            return;
        }

        let child_prefix = format!("{}{}", prefix, if is_last { "    " } else { "│   " });
        for (i, &child_id) in info.children.iter().enumerate() {
            let child_is_last = i == info.children.len() - 1;
            self.render_node(
                out,
                child_id,
                &child_prefix,
                child_is_last,
                depth + 1,
                max_depth,
                show_ids,
            );
        }
    }
}

fn format_span(span: &Span) -> String {
    format!(
        "[{}:{}-{}:{}]",
        span.start.line, span.start.col, span.end.line, span.end.col
    )
}

fn truncate_preview(text: &str, node_type: NodeType, max_len: usize) -> String {
    match node_type {
        NodeType::String => {
            let display = format!("\"{}\"", text);
            if display.len() > max_len {
                format!("\"{}...\"", &text[..max_len.saturating_sub(5)])
            } else {
                display
            }
        }
        NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {
            // Show abbreviated form like (defn ...) or [x ...]
            let first_line = text.lines().next().unwrap_or(text);
            if first_line.len() > max_len {
                format!("{}...", &first_line[..max_len.saturating_sub(3)])
            } else if text.contains('\n') {
                format!("{}...", first_line)
            } else {
                text.to_string()
            }
        }
        _ => {
            if text.len() > max_len {
                format!("{}...", &text[..max_len.saturating_sub(3)])
            } else {
                text.to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_assign_ids() {
        let state = FileState::from_text("test.clj", "(defn foo [x] (+ x 1))", None);
        assert_eq!(state.next_id, 10); // file + list + defn + foo + vec + x + list + + + x + 1
        assert!(state.get_node(0).is_some()); // root
        assert_eq!(state.get_node(0).unwrap().node_type, NodeType::File);
    }

    #[test]
    fn node_parent_child_links() {
        let state = FileState::from_text("test.clj", "(foo bar)", None);
        let root = state.get_node(0).unwrap();
        assert_eq!(root.children.len(), 1); // one list
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        assert_eq!(list.parent, Some(0));
        assert_eq!(list.children.len(), 2); // foo, bar
    }

    #[test]
    fn replace_node() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        // Find "bar" node
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let bar_id = list.children[1];

        state.replace_node(bar_id, "baz", false).unwrap();
        assert!(state.source.contains("baz"));
        assert!(!state.source.contains("bar"));
        assert!(state.dirty);
    }

    #[test]
    fn insert_node() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];

        state.insert_node(list_id, 2, "baz", false).unwrap();
        assert!(state.source.contains("baz"));
        assert!(state.source.contains("foo"));
        assert!(state.source.contains("bar"));
    }

    #[test]
    fn delete_node() {
        let mut state = FileState::from_text("test.clj", "(foo bar baz)", None);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let bar_id = list.children[1];

        state.delete_node(bar_id).unwrap();
        assert!(!state.source.contains("bar"));
        assert!(state.source.contains("foo"));
        assert!(state.source.contains("baz"));
    }

    #[test]
    fn render_tree_with_ids() {
        let state = FileState::from_text("test.clj", "(foo bar)", None);
        let tree = state.render_tree(None, true);
        assert!(tree.contains("#0 file"));
        assert!(tree.contains("#1"));
        assert!(tree.contains("list"));
        assert!(tree.contains("symbol"));
    }

    #[test]
    fn dirty_tracking() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        assert!(!state.dirty);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let bar_id = list.children[1];
        state.replace_node(bar_id, "baz", false).unwrap();
        assert!(state.dirty);
    }

    #[test]
    fn auto_fix_on_replace() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];

        // Replace the list with broken parens — auto_fix should fix it
        state.replace_node(list_id, "(baz\n  (qux", true).unwrap();
        assert!(state.source.contains("baz"));
        // Should be balanced
        let open: usize = state.source.matches('(').count();
        let close: usize = state.source.matches(')').count();
        assert_eq!(open, close);
    }
}
