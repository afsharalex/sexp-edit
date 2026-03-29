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

/// A snapshot of source text for undo/redo.
#[derive(Debug, Clone)]
struct Snapshot {
    source: String,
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
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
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
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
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
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        state.assign_ids();
        state
    }

    /// Save current state to undo stack before a mutation.
    fn push_undo(&mut self) {
        self.undo_stack.push(Snapshot {
            source: self.source.clone(),
        });
        self.redo_stack.clear();
    }

    /// Undo the last mutation.
    pub fn undo(&mut self) -> Result<(), String> {
        let snapshot = self
            .undo_stack
            .pop()
            .ok_or_else(|| "Nothing to undo".to_string())?;

        self.redo_stack.push(Snapshot {
            source: self.source.clone(),
        });

        self.restore_from_source(snapshot.source);
        Ok(())
    }

    /// Redo the last undone mutation.
    pub fn redo(&mut self) -> Result<(), String> {
        let snapshot = self
            .redo_stack
            .pop()
            .ok_or_else(|| "Nothing to redo".to_string())?;

        self.undo_stack.push(Snapshot {
            source: self.source.clone(),
        });

        self.restore_from_source(snapshot.source);
        Ok(())
    }

    /// Restore state from a source string.
    fn restore_from_source(&mut self, source: String) {
        let result = parser::parse(&source, self.language);
        self.source = source;
        self.root = result.root;
        self.assign_ids();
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
    /// Automatically saves an undo snapshot before mutating.
    fn reserialize(&mut self) {
        self.push_undo();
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

    // ---- Paredit operations ----

    /// Wrap a node in a new form. Like Paredit `wrap-around`.
    /// `(a b c)` with wrap on `b` using head="let" extras=["[x 1]"] =>
    /// `(a (let [x 1] b) c)`
    pub fn wrap_node(
        &mut self,
        node_id: NodeId,
        head: &str,
        extras: &[String],
        delimiter: &str,
    ) -> Result<(), String> {
        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;
        if node_id == 0 {
            return Err("Cannot wrap the root node".to_string());
        }

        let (open, close) = match delimiter {
            "bracket" => ("[", "]"),
            "brace" => ("{", "}"),
            _ => ("(", ")"),
        };

        let node_text = info.text.clone();
        let mut wrapper = format!("{}{}", open, head);
        for extra in extras {
            wrapper.push(' ');
            wrapper.push_str(extra);
        }
        wrapper.push(' ');
        wrapper.push_str(&node_text);
        wrapper.push_str(close);

        self.replace_node(node_id, &wrapper, false)?;
        Ok(())
    }

    /// Remove a list's delimiters, promoting children into parent.
    /// Like Paredit `splice-sexp`.
    /// `(a (b c d) e)` with splice on `(b c d)` => `(a b c d e)`
    pub fn splice_node(&mut self, node_id: NodeId) -> Result<(), String> {
        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;

        match info.node_type {
            NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {}
            _ => {
                return Err(format!(
                    "Node #{} is not a collection (type: {:?}), cannot splice",
                    node_id, info.node_type
                ));
            }
        }

        let _child_ids = info.children.clone();
        let _parent_id = info
            .parent
            .ok_or_else(|| "Cannot splice node without parent".to_string())?;

        let path = self
            .path_to_node(node_id)
            .ok_or_else(|| format!("Could not find path to node #{}", node_id))?;

        let parent_path = &path[..path.len() - 1];
        let child_idx = path[path.len() - 1];

        // Collect the child nodes before mutating
        let mut target = &self.root;
        for &idx in &path {
            target = &target.children[idx];
        }
        let children: Vec<Node> = target.children.clone();

        // Navigate to parent and splice
        let mut parent = &mut self.root;
        for &idx in parent_path {
            parent = &mut parent.children[idx];
        }
        parent.children.splice(child_idx..=child_idx, children);

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Expand a list to include an adjacent sibling. Like Paredit `slurp`.
    /// Forward: `(a b) c` => `(a b c)`
    /// Backward: `a (b c)` => `(a b c)`
    pub fn slurp_node(&mut self, node_id: NodeId, forward: bool) -> Result<(), String> {
        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;

        match info.node_type {
            NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {}
            _ => {
                return Err(format!(
                    "Node #{} is not a collection, cannot slurp",
                    node_id
                ));
            }
        }

        let parent_id = info
            .parent
            .ok_or_else(|| "Cannot slurp: node has no parent".to_string())?;
        let parent_info = self
            .node_map
            .get(&parent_id)
            .ok_or_else(|| "Parent not found".to_string())?;
        let siblings = &parent_info.children;
        let my_idx = siblings
            .iter()
            .position(|&c| c == node_id)
            .ok_or_else(|| "Node not found in parent's children".to_string())?;

        if forward {
            if my_idx + 1 >= siblings.len() {
                return Err("No next sibling to slurp forward".to_string());
            }
        } else if my_idx == 0 {
            return Err("No previous sibling to slurp backward".to_string());
        }

        let path = self
            .path_to_node(node_id)
            .ok_or_else(|| format!("Could not find path to #{}", node_id))?;
        let parent_path = &path[..path.len() - 1];
        let my_child_idx = path[path.len() - 1];

        // Navigate to parent
        let mut parent = &mut self.root;
        for &idx in parent_path {
            parent = &mut parent.children[idx];
        }

        if forward {
            let sibling = parent.children.remove(my_child_idx + 1);
            parent.children[my_child_idx].children.push(sibling);
        } else {
            let sibling = parent.children.remove(my_child_idx - 1);
            // my_child_idx shifted left by 1 after removal
            parent.children[my_child_idx - 1]
                .children
                .insert(0, sibling);
        }

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Shrink a list by pushing a child out. Like Paredit `barf`.
    /// Forward: `(a b c)` => `(a b) c`
    /// Backward: `(a b c)` => `a (b c)`
    pub fn barf_node(&mut self, node_id: NodeId, forward: bool) -> Result<(), String> {
        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;

        match info.node_type {
            NodeType::List | NodeType::Vector | NodeType::Map | NodeType::Set => {}
            _ => {
                return Err(format!(
                    "Node #{} is not a collection, cannot barf",
                    node_id
                ));
            }
        }

        if info.children.is_empty() {
            return Err("Cannot barf from an empty collection".to_string());
        }

        let path = self
            .path_to_node(node_id)
            .ok_or_else(|| format!("Could not find path to #{}", node_id))?;
        let parent_path = &path[..path.len() - 1];
        let my_child_idx = path[path.len() - 1];

        let mut parent = &mut self.root;
        for &idx in parent_path {
            parent = &mut parent.children[idx];
        }

        if forward {
            let ejected = parent.children[my_child_idx].children.pop().unwrap();
            parent.children.insert(my_child_idx + 1, ejected);
        } else {
            let ejected = parent.children[my_child_idx].children.remove(0);
            parent.children.insert(my_child_idx, ejected);
        }

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Replace a node's parent with the node itself. Like Paredit `raise-sexp`.
    /// `(a (b c) d)` with raise on `c` => `(a c d)`
    pub fn raise_node(&mut self, node_id: NodeId) -> Result<(), String> {
        let info = self
            .node_map
            .get(&node_id)
            .ok_or_else(|| format!("Node #{} not found", node_id))?;
        let parent_id = info
            .parent
            .ok_or_else(|| "Cannot raise: node has no parent".to_string())?;
        if parent_id == 0 {
            return Err("Cannot raise: parent is the root".to_string());
        }

        let node_text = info.text.clone();
        self.replace_node(parent_id, &node_text, false)?;
        Ok(())
    }

    /// Swap two sibling nodes. Like Paredit `transpose`.
    pub fn transpose_nodes(&mut self, node_id_a: NodeId, node_id_b: NodeId) -> Result<(), String> {
        let info_a = self
            .node_map
            .get(&node_id_a)
            .ok_or_else(|| format!("Node #{} not found", node_id_a))?;
        let info_b = self
            .node_map
            .get(&node_id_b)
            .ok_or_else(|| format!("Node #{} not found", node_id_b))?;

        if info_a.parent != info_b.parent {
            return Err(format!(
                "Nodes #{} and #{} are not siblings",
                node_id_a, node_id_b
            ));
        }

        let parent_id = info_a
            .parent
            .ok_or_else(|| "Cannot transpose root-level nodes this way".to_string())?;
        let parent_info = self
            .node_map
            .get(&parent_id)
            .ok_or_else(|| "Parent not found".to_string())?;

        let idx_a = parent_info
            .children
            .iter()
            .position(|&c| c == node_id_a)
            .ok_or_else(|| "Node A not found in parent".to_string())?;
        let idx_b = parent_info
            .children
            .iter()
            .position(|&c| c == node_id_b)
            .ok_or_else(|| "Node B not found in parent".to_string())?;

        let path_parent = self
            .path_to_node(parent_id)
            .ok_or_else(|| "Could not find path to parent".to_string())?;

        let mut parent = &mut self.root;
        for &idx in &path_parent {
            parent = &mut parent.children[idx];
        }
        parent.children.swap(idx_a, idx_b);

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Replace a top-level form by index with Parinfer fallback.
    pub fn write_top_level(
        &mut self,
        index: usize,
        text: &str,
        auto_fix: bool,
    ) -> Result<(), String> {
        if index >= self.root.children.len() {
            return Err(format!(
                "Top-level index {} out of range (file has {} forms)",
                index,
                self.root.children.len()
            ));
        }

        let fixed = if auto_fix {
            self.parinfer_fix(text)?
        } else {
            text.to_string()
        };

        let parsed = parser::parse(&fixed, self.language);
        if parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error)
        {
            return Err(format!(
                "Replacement has parse errors: {}",
                parsed
                    .diagnostics
                    .iter()
                    .map(|d| format!("{}:{}: {}", d.line, d.col, d.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }

        if parsed.root.children.len() == 1 {
            self.root.children[index] = parsed.root.children.into_iter().next().unwrap();
        } else {
            self.root
                .children
                .splice(index..=index, parsed.root.children);
        }

        self.reserialize();
        self.dirty = true;
        Ok(())
    }

    /// Show diff between on-disk file and in-memory state.
    pub fn diff(&self) -> Result<String, String> {
        let on_disk = std::fs::read_to_string(&self.path)
            .map_err(|e| format!("Could not read file: {}", e))?;

        if on_disk == self.source {
            return Ok(String::new());
        }

        let mut diff = String::new();
        diff.push_str(&format!("--- a/{}\n", self.path.display()));
        diff.push_str(&format!("+++ b/{}\n", self.path.display()));

        let old_lines: Vec<&str> = on_disk.lines().collect();
        let new_lines: Vec<&str> = self.source.lines().collect();

        // Simple line-by-line diff
        let max = old_lines.len().max(new_lines.len());
        for i in 0..max {
            let old = old_lines.get(i).copied().unwrap_or("");
            let new = new_lines.get(i).copied().unwrap_or("");
            if old != new {
                if !old.is_empty() {
                    diff.push_str(&format!("-{}\n", old));
                }
                if !new.is_empty() {
                    diff.push_str(&format!("+{}\n", new));
                }
            }
        }

        Ok(diff)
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
    fn wrap_node() {
        let mut state = FileState::from_text("test.clj", "(a b c)", None);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let b_id = list.children[1]; // "b"

        state
            .wrap_node(b_id, "let", &["[x 1]".to_string()], "paren")
            .unwrap();
        assert!(state.source.contains("let"));
        assert!(state.source.contains("[x 1]"));
        assert!(state.source.contains("b"));
    }

    #[test]
    fn splice_node() {
        let mut state = FileState::from_text("test.clj", "(a (b c) d)", None);
        let root = state.get_node(0).unwrap();
        let outer_id = root.children[0];
        let outer = state.get_node(outer_id).unwrap();
        let inner_id = outer.children[1]; // (b c)

        state.splice_node(inner_id).unwrap();
        // Should be (a b c d) now
        assert!(state.source.contains("a"));
        assert!(state.source.contains("b"));
        assert!(state.source.contains("c"));
        assert!(state.source.contains("d"));
        // Inner parens removed — should be flat
        let root = state.get_node(0).unwrap();
        let list = state.get_node(root.children[0]).unwrap();
        assert_eq!(list.children.len(), 4);
    }

    #[test]
    fn slurp_forward() {
        let mut state = FileState::from_text("test.clj", "((a b) c)", None);
        let root = state.get_node(0).unwrap();
        let outer_id = root.children[0];
        let outer = state.get_node(outer_id).unwrap();
        let inner_id = outer.children[0]; // (a b)

        state.slurp_node(inner_id, true).unwrap();
        // (a b) c => (a b c), so outer becomes ((a b c))
        let root = state.get_node(0).unwrap();
        let outer = state.get_node(root.children[0]).unwrap();
        assert_eq!(outer.children.len(), 1); // inner absorbed c
        let inner = state.get_node(outer.children[0]).unwrap();
        assert_eq!(inner.children.len(), 3); // a, b, c
    }

    #[test]
    fn barf_forward() {
        let mut state = FileState::from_text("test.clj", "((a b c))", None);
        let root = state.get_node(0).unwrap();
        let outer_id = root.children[0];
        let outer = state.get_node(outer_id).unwrap();
        let inner_id = outer.children[0]; // (a b c)

        state.barf_node(inner_id, true).unwrap();
        // (a b c) => (a b) c, so outer becomes ((a b) c)
        let root = state.get_node(0).unwrap();
        let outer = state.get_node(root.children[0]).unwrap();
        assert_eq!(outer.children.len(), 2);
    }

    #[test]
    fn raise_node() {
        let mut state = FileState::from_text("test.clj", "(a (b c) d)", None);
        let root = state.get_node(0).unwrap();
        let outer_id = root.children[0];
        let outer = state.get_node(outer_id).unwrap();
        let inner_id = outer.children[1]; // (b c)
        let inner = state.get_node(inner_id).unwrap();
        let c_id = inner.children[1]; // "c"

        state.raise_node(c_id).unwrap();
        // c replaces (b c), so result is (a c d)
        assert!(state.source.contains("a"));
        assert!(state.source.contains("c"));
        assert!(state.source.contains("d"));
        // "b" should be gone (it was inside the replaced parent)
        let root = state.get_node(0).unwrap();
        let list = state.get_node(root.children[0]).unwrap();
        assert_eq!(list.children.len(), 3); // a, c, d
    }

    #[test]
    fn transpose_nodes() {
        let mut state = FileState::from_text("test.clj", "(a b c)", None);
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let a_id = list.children[0];
        let c_id = list.children[2];

        state.transpose_nodes(a_id, c_id).unwrap();
        // (a b c) => (c b a)
        assert!(state.source.contains("c"));
        assert!(state.source.contains("b"));
        assert!(state.source.contains("a"));
    }

    #[test]
    fn write_top_level() {
        let mut state = FileState::from_text("test.clj", "(foo)\n\n(bar)", None);
        state.write_top_level(1, "(baz qux)", false).unwrap();
        assert!(state.source.contains("baz"));
        assert!(!state.source.contains("bar"));
        assert!(state.source.contains("foo"));
    }

    #[test]
    fn undo_redo() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        let original = state.source.clone();

        // Mutate
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let bar_id = list.children[1];
        state.replace_node(bar_id, "baz", false).unwrap();
        assert!(state.source.contains("baz"));

        // Undo
        state.undo().unwrap();
        assert_eq!(state.source, original);
        assert!(!state.source.contains("baz"));

        // Redo
        state.redo().unwrap();
        assert!(state.source.contains("baz"));
    }

    #[test]
    fn undo_nothing() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        assert!(state.undo().is_err());
    }

    #[test]
    fn redo_nothing() {
        let mut state = FileState::from_text("test.clj", "(foo bar)", None);
        assert!(state.redo().is_err());
    }

    #[test]
    fn multiple_undo() {
        let mut state = FileState::from_text("test.clj", "(foo bar baz)", None);
        let original = state.source.clone();

        // First mutation
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let bar_id = list.children[1];
        state.replace_node(bar_id, "x", false).unwrap();
        let after_first = state.source.clone();

        // Second mutation
        let root = state.get_node(0).unwrap();
        let list_id = root.children[0];
        let list = state.get_node(list_id).unwrap();
        let baz_id = list.children[2];
        state.replace_node(baz_id, "y", false).unwrap();

        // Undo second
        state.undo().unwrap();
        assert_eq!(state.source, after_first);

        // Undo first
        state.undo().unwrap();
        assert_eq!(state.source, original);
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
