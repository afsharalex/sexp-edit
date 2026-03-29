use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{
        router::tool::ToolRouter,
        wrapper::{Json, Parameters},
    },
    model::{ServerCapabilities, ServerInfo},
    schemars, tool, tool_handler, tool_router,
    transport::stdio,
};

use crate::config::FormatConfig;
use crate::file_state::{FileState, NodeId};
use crate::formatter;
use crate::language::{self, Language};
use crate::parser::{self, Diagnostic};

// ---------------------------------------------------------------------------
// Request types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WriteRequest {
    #[schemars(description = "File path to write to (created if it doesn't exist)")]
    pub path: String,
    #[schemars(description = "The complete s-expression source text")]
    pub text: String,
    #[schemars(description = "Parinfer mode: indent, paren, smart, or none")]
    pub mode: Option<String>,
    #[schemars(description = "Language: clojure, common-lisp, scheme, emacs-lisp, racket, fennel")]
    pub language: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ValidateRequest {
    #[schemars(description = "File path to validate")]
    pub path: Option<String>,
    #[schemars(description = "Source text to validate directly (alternative to path)")]
    pub text: Option<String>,
    #[schemars(description = "Language: clojure, common-lisp, scheme, emacs-lisp, racket, fennel")]
    pub language: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct OpenRequest {
    #[schemars(description = "File path to open")]
    pub path: String,
    #[schemars(description = "Language hint (auto-detected from extension if omitted)")]
    pub language: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct InspectRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Node ID to inspect")]
    pub node_id: u32,
    #[schemars(description = "How many levels of children to include (default: all)")]
    pub depth: Option<usize>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct FindRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Text or symbol to search for")]
    pub query: Option<String>,
    #[schemars(description = "Node type filter (list, symbol, keyword, string, number, etc.)")]
    #[serde(rename = "type")]
    pub node_type: Option<String>,
    #[schemars(description = "Restrict search to subtree of this node ID")]
    pub parent_id: Option<u32>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ReplaceRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Node ID of subtree to replace")]
    pub node_id: u32,
    #[schemars(description = "Replacement s-expression text")]
    pub expr: String,
    #[schemars(description = "Run Parinfer indent-mode on expr before parsing (default: true)")]
    pub auto_fix: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct InsertRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Parent list/vector/map node ID")]
    pub parent_id: u32,
    #[schemars(description = "0-indexed insertion position among children")]
    pub position: usize,
    #[schemars(description = "Expression to insert")]
    pub expr: String,
    #[schemars(description = "Run Parinfer indent-mode on expr (default: true)")]
    pub auto_fix: Option<bool>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DeleteRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Node ID to remove")]
    pub node_id: u32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct FileRequest {
    #[schemars(description = "File path")]
    pub path: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WrapRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Node ID to wrap")]
    pub node_id: u32,
    #[schemars(description = "Symbol/keyword at the head of the wrapper form")]
    pub head: String,
    #[schemars(description = "Additional expressions to insert before the wrapped node")]
    pub extras: Option<Vec<String>>,
    #[schemars(description = "Wrapper delimiter: paren (default), bracket, brace")]
    pub delimiter: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SpliceRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "List node ID to splice (remove delimiters, promote children)")]
    pub node_id: u32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct SlurpRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "List node ID to expand")]
    pub node_id: u32,
    #[schemars(
        description = "Direction: forward (absorb next sibling) or backward (absorb previous)"
    )]
    pub direction: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct BarfRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "List node ID to shrink")]
    pub node_id: u32,
    #[schemars(
        description = "Direction: forward (eject last child) or backward (eject first child)"
    )]
    pub direction: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct RaiseRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "Node ID to raise (replaces its parent)")]
    pub node_id: u32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct TransposeRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "First node ID")]
    pub node_id_a: u32,
    #[schemars(description = "Second node ID (must be sibling of first)")]
    pub node_id_b: u32,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WriteTopLevelRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
    #[schemars(description = "0-based index of the top-level form to replace")]
    pub index: usize,
    #[schemars(description = "New source text for this form")]
    pub text: String,
    #[schemars(description = "Parinfer mode: indent (default), paren, smart, none")]
    pub mode: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct DiffRequest {
    #[schemars(description = "File path (must be open)")]
    pub path: String,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct EvalRequest {
    #[schemars(description = "S-expression to evaluate")]
    pub expr: String,
    #[schemars(
        description = "REPL command to pipe the expression to (e.g., 'clojure', 'sbcl --script', 'guile')"
    )]
    pub command: String,
}

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct WriteResponse {
    success: bool,
    changed: bool,
    corrections: Vec<CorrectionInfo>,
    correction_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct ValidateResponse {
    valid: bool,
    form_count: usize,
    diagnostics: Vec<DiagnosticInfo>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct OpenResponse {
    success: bool,
    tree: String,
    node_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    diagnostics: Vec<DiagnosticInfo>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct InspectResponse {
    id: u32,
    #[serde(rename = "type")]
    node_type: String,
    text: String,
    span: SpanInfo,
    parent: Option<u32>,
    children: Vec<u32>,
    subtree: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct FindResponse {
    results: Vec<FindResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct FindResult {
    id: u32,
    #[serde(rename = "type")]
    node_type: String,
    text: String,
    span: SpanInfo,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct MutationResponse {
    success: bool,
    tree: String,
    node_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct SaveResponse {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct DiffResponse {
    has_changes: bool,
    diff: String,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct UndoRedoResponse {
    success: bool,
    tree: String,
    node_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct EvalResponse {
    success: bool,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct SpanInfo {
    start_line: usize,
    start_col: usize,
    end_line: usize,
    end_col: usize,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct CorrectionInfo {
    line: usize,
    col: usize,
    description: String,
}

#[derive(Debug, serde::Serialize, schemars::JsonSchema)]
struct DiagnosticInfo {
    line: usize,
    col: usize,
    severity: String,
    message: String,
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SexpEditServer {
    tool_router: ToolRouter<Self>,
    sessions: Arc<Mutex<HashMap<String, FileState>>>,
}

impl SexpEditServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn with_session<F, T>(&self, path: &str, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut FileState) -> Result<T, String>,
    {
        let mut sessions = self.sessions.lock().unwrap();
        let state = sessions
            .get_mut(path)
            .ok_or_else(|| format!("File '{}' is not open. Call sexp_open first.", path))?;
        f(state)
    }
}

#[tool_router]
impl SexpEditServer {
    // ---- Write (stateless, from Phase A) ----

    #[tool(
        name = "sexp_write",
        description = "Write an s-expression file with Parinfer paren correction. Parses and validates the text, runs Parinfer to fix delimiters if needed, and writes only if the result is valid."
    )]
    async fn sexp_write(&self, Parameters(req): Parameters<WriteRequest>) -> Json<WriteResponse> {
        let lang = parse_language(req.language.as_deref(), Some(&req.path));
        let mode = req.mode.as_deref().unwrap_or("indent");

        let result = parser::parse(&req.text, lang);
        let has_errors = result
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error);

        if !has_errors {
            let config = FormatConfig::default();
            let formatted = formatter::format_tree(&result.root, &config);
            let changed = formatted != req.text;
            let corrections = if changed {
                compute_corrections(&req.text, &formatted)
            } else {
                vec![]
            };
            let correction_count = corrections.len();

            if let Err(e) = fs::write(&req.path, &formatted) {
                return Json(WriteResponse {
                    success: false,
                    changed: false,
                    corrections: vec![],
                    correction_count: 0,
                    error: Some(format!("Write failed: {}", e)),
                });
            }
            return Json(WriteResponse {
                success: true,
                changed,
                corrections,
                correction_count,
                error: None,
            });
        }

        if mode == "none" {
            return Json(WriteResponse {
                success: false,
                changed: false,
                corrections: vec![],
                correction_count: 0,
                error: Some(format_diagnostics(&result.diagnostics)),
            });
        }

        let opts = crate::language::parinfer_options(lang);
        let answer = match mode {
            "paren" => parinfer_rust::parinfer::paren_mode(&req.text, &opts),
            "smart" => parinfer_rust::parinfer::smart_mode(&req.text, &opts),
            _ => parinfer_rust::parinfer::indent_mode(&req.text, &opts),
        };

        if !answer.success {
            let err_msg = answer
                .error
                .map(|e| e.message)
                .unwrap_or_else(|| "Parinfer could not fix the input".to_string());
            return Json(WriteResponse {
                success: false,
                changed: false,
                corrections: vec![],
                correction_count: 0,
                error: Some(err_msg),
            });
        }

        let corrected = answer.text.into_owned();
        let result2 = parser::parse(&corrected, lang);
        if result2
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error)
        {
            return Json(WriteResponse {
                success: false,
                changed: false,
                corrections: vec![],
                correction_count: 0,
                error: Some(format!(
                    "Parinfer corrected text still has errors: {}",
                    format_diagnostics(&result2.diagnostics)
                )),
            });
        }

        let config = FormatConfig::default();
        let formatted = formatter::format_tree(&result2.root, &config);
        let corrections = compute_corrections(&req.text, &formatted);
        let correction_count = corrections.len();

        if let Err(e) = fs::write(&req.path, &formatted) {
            return Json(WriteResponse {
                success: false,
                changed: false,
                corrections: vec![],
                correction_count: 0,
                error: Some(format!("Write failed: {}", e)),
            });
        }

        Json(WriteResponse {
            success: true,
            changed: true,
            corrections,
            correction_count,
            error: None,
        })
    }

    // ---- Validate (stateless) ----

    #[tool(
        name = "sexp_validate",
        description = "Parse and validate an s-expression file or text. Returns parse diagnostics without modifying anything."
    )]
    async fn sexp_validate(
        &self,
        Parameters(req): Parameters<ValidateRequest>,
    ) -> Json<ValidateResponse> {
        let (source, lang) = match (&req.path, &req.text) {
            (Some(path), _) => {
                let lang = parse_language(req.language.as_deref(), Some(path));
                match fs::read_to_string(path) {
                    Ok(content) => (content, lang),
                    Err(e) => {
                        return Json(ValidateResponse {
                            valid: false,
                            form_count: 0,
                            diagnostics: vec![DiagnosticInfo {
                                line: 0,
                                col: 0,
                                severity: "error".to_string(),
                                message: format!("Could not read file: {}", e),
                            }],
                        });
                    }
                }
            }
            (None, Some(text)) => (text.clone(), parse_language(req.language.as_deref(), None)),
            (None, None) => {
                return Json(ValidateResponse {
                    valid: false,
                    form_count: 0,
                    diagnostics: vec![DiagnosticInfo {
                        line: 0,
                        col: 0,
                        severity: "error".to_string(),
                        message: "Either 'path' or 'text' must be provided".to_string(),
                    }],
                });
            }
        };

        let result = parser::parse(&source, lang);
        let diagnostics = result
            .diagnostics
            .iter()
            .map(|d| DiagnosticInfo {
                line: d.line,
                col: d.col,
                severity: d.severity_str().to_string(),
                message: d.message.clone(),
            })
            .collect();
        let has_errors = result
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error);

        Json(ValidateResponse {
            valid: !has_errors,
            form_count: result.root.children.len(),
            diagnostics,
        })
    }

    // ---- Open / Close (session management) ----

    #[tool(
        name = "sexp_open",
        description = "Open a file, parse it, and return the annotated tree with node IDs. The file is held in memory for subsequent structural editing operations."
    )]
    async fn sexp_open(&self, Parameters(req): Parameters<OpenRequest>) -> Json<OpenResponse> {
        let lang = parse_language(req.language.as_deref(), Some(&req.path));
        let path = PathBuf::from(&req.path);

        match FileState::open(&path, lang) {
            Ok(state) => {
                let tree = state.render_tree(None, true);
                let node_count = state.node_map.len();
                let lang_name = state.language.map(|l| format!("{:?}", l).to_lowercase());

                // Check for parse errors in the source
                let result = parser::parse(&state.source, state.language);
                let diagnostics = result
                    .diagnostics
                    .iter()
                    .map(|d| DiagnosticInfo {
                        line: d.line,
                        col: d.col,
                        severity: d.severity_str().to_string(),
                        message: d.message.clone(),
                    })
                    .collect();

                self.sessions
                    .lock()
                    .unwrap()
                    .insert(req.path.clone(), state);
                Json(OpenResponse {
                    success: true,
                    tree,
                    node_count,
                    language: lang_name,
                    diagnostics,
                })
            }
            Err(e) => Json(OpenResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                language: None,
                diagnostics: vec![DiagnosticInfo {
                    line: 0,
                    col: 0,
                    severity: "error".to_string(),
                    message: e,
                }],
            }),
        }
    }

    #[tool(
        name = "sexp_close",
        description = "Close a file and release its session state. Unsaved changes are discarded."
    )]
    async fn sexp_close(&self, Parameters(req): Parameters<FileRequest>) -> String {
        let removed = self.sessions.lock().unwrap().remove(&req.path);
        if removed.is_some() {
            format!("Closed '{}'", req.path)
        } else {
            format!("'{}' was not open", req.path)
        }
    }

    // ---- Read operations ----

    #[tool(
        name = "sexp_inspect",
        description = "Return detailed information about a specific node by ID, including its type, text, position, parent, children, and subtree rendering."
    )]
    async fn sexp_inspect(
        &self,
        Parameters(req): Parameters<InspectRequest>,
    ) -> Json<InspectResponse> {
        match self.with_session(&req.path, |state| {
            let info = state
                .get_node(req.node_id)
                .ok_or_else(|| format!("Node #{} not found", req.node_id))?;

            let subtree = render_subtree(state, req.node_id, req.depth);

            Ok(InspectResponse {
                id: info.id,
                node_type: format!("{:?}", info.node_type).to_lowercase(),
                text: truncate_text(&info.text, 200),
                span: span_info(&info.span),
                parent: info.parent,
                children: info.children.clone(),
                subtree,
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(InspectResponse {
                id: 0,
                node_type: String::new(),
                text: String::new(),
                span: SpanInfo {
                    start_line: 0,
                    start_col: 0,
                    end_line: 0,
                    end_col: 0,
                },
                parent: None,
                children: vec![],
                subtree: String::new(),
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_find",
        description = "Search the tree for nodes matching criteria. Filter by text content, node type, or restrict to a subtree."
    )]
    async fn sexp_find(&self, Parameters(req): Parameters<FindRequest>) -> Json<FindResponse> {
        match self.with_session(&req.path, |state| {
            let mut results = Vec::new();
            let ids_to_search = if let Some(parent_id) = req.parent_id {
                collect_descendants(state, parent_id)
            } else {
                state.node_map.keys().copied().collect()
            };

            for id in ids_to_search {
                let Some(info) = state.get_node(id) else {
                    continue;
                };

                if let Some(ref type_filter) = req.node_type {
                    let type_name = format!("{:?}", info.node_type).to_lowercase();
                    if type_name != *type_filter {
                        continue;
                    }
                }

                if let Some(ref query) = req.query
                    && !info.text.contains(query.as_str())
                {
                    continue;
                }

                results.push(FindResult {
                    id: info.id,
                    node_type: format!("{:?}", info.node_type).to_lowercase(),
                    text: truncate_text(&info.text, 60),
                    span: span_info(&info.span),
                });
            }

            results.sort_by_key(|r| r.id);
            Ok(FindResponse {
                results,
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(FindResponse {
                results: vec![],
                error: Some(e),
            }),
        }
    }

    // ---- Mutations ----

    #[tool(
        name = "sexp_replace",
        description = "Replace a subtree with new content. The primary edit operation. By default, runs Parinfer indent-mode on the replacement expression to fix delimiters."
    )]
    async fn sexp_replace(
        &self,
        Parameters(req): Parameters<ReplaceRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            let auto_fix = req.auto_fix.unwrap_or(true);
            state.replace_node(req.node_id, &req.expr, auto_fix)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_insert",
        description = "Insert a new node as a child of a list/vector/map node at the given position."
    )]
    async fn sexp_insert(
        &self,
        Parameters(req): Parameters<InsertRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            let auto_fix = req.auto_fix.unwrap_or(true);
            state.insert_node(req.parent_id, req.position, &req.expr, auto_fix)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_delete",
        description = "Remove a node and its children from the tree."
    )]
    async fn sexp_delete(
        &self,
        Parameters(req): Parameters<DeleteRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            state.delete_node(req.node_id)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    // ---- File operations ----

    #[tool(
        name = "sexp_save",
        description = "Flush the current in-memory state to disk. Validates before writing. No-op if the file has no unsaved changes."
    )]
    async fn sexp_save(&self, Parameters(req): Parameters<FileRequest>) -> Json<SaveResponse> {
        match self.with_session(&req.path, |state| state.save()) {
            Ok(()) => Json(SaveResponse {
                success: true,
                error: None,
            }),
            Err(e) => Json(SaveResponse {
                success: false,
                error: Some(e),
            }),
        }
    }

    // ---- Paredit operations ----

    #[tool(
        name = "sexp_wrap",
        description = "Wrap a node in a new form. Example: wrapping `x` with head='let' extras=['[x 1]'] produces `(let [x 1] x)`."
    )]
    async fn sexp_wrap(&self, Parameters(req): Parameters<WrapRequest>) -> Json<MutationResponse> {
        let extras = req.extras.unwrap_or_default();
        let delimiter = req.delimiter.as_deref().unwrap_or("paren");
        match self.with_session(&req.path, |state| {
            state.wrap_node(req.node_id, &req.head, &extras, delimiter)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_splice",
        description = "Remove a list's delimiters, promoting its children into the parent. Example: `(a (b c) d)` splicing `(b c)` produces `(a b c d)`."
    )]
    async fn sexp_splice(
        &self,
        Parameters(req): Parameters<SpliceRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            state.splice_node(req.node_id)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_slurp",
        description = "Expand a list to include an adjacent sibling. Forward: `(a b) c` => `(a b c)`. Backward: `a (b c)` => `(a b c)`."
    )]
    async fn sexp_slurp(
        &self,
        Parameters(req): Parameters<SlurpRequest>,
    ) -> Json<MutationResponse> {
        let forward = req.direction != "backward";
        match self.with_session(&req.path, |state| {
            state.slurp_node(req.node_id, forward)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_barf",
        description = "Shrink a list by pushing a child out. Forward: `(a b c)` => `(a b) c`. Backward: `(a b c)` => `a (b c)`."
    )]
    async fn sexp_barf(&self, Parameters(req): Parameters<BarfRequest>) -> Json<MutationResponse> {
        let forward = req.direction != "backward";
        match self.with_session(&req.path, |state| {
            state.barf_node(req.node_id, forward)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_raise",
        description = "Replace a node's parent with the node itself. Example: `(a (b c) d)` raising `c` produces `(a c d)`."
    )]
    async fn sexp_raise(
        &self,
        Parameters(req): Parameters<RaiseRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            state.raise_node(req.node_id)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_transpose",
        description = "Swap two sibling nodes. Both nodes must share the same parent."
    )]
    async fn sexp_transpose(
        &self,
        Parameters(req): Parameters<TransposeRequest>,
    ) -> Json<MutationResponse> {
        match self.with_session(&req.path, |state| {
            state.transpose_nodes(req.node_id_a, req.node_id_b)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_write_top_level",
        description = "Replace a single top-level form by index with Parinfer fallback."
    )]
    async fn sexp_write_top_level(
        &self,
        Parameters(req): Parameters<WriteTopLevelRequest>,
    ) -> Json<MutationResponse> {
        let auto_fix = req.mode.as_deref() != Some("none");
        match self.with_session(&req.path, |state| {
            state.write_top_level(req.index, &req.text, auto_fix)?;
            Ok(MutationResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(MutationResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_diff",
        description = "Show the diff between the on-disk file and the current in-memory state."
    )]
    async fn sexp_diff(&self, Parameters(req): Parameters<DiffRequest>) -> Json<DiffResponse> {
        match self.with_session(&req.path, |state| state.diff()) {
            Ok(diff_text) => Json(DiffResponse {
                has_changes: !diff_text.is_empty(),
                diff: diff_text,
            }),
            Err(e) => Json(DiffResponse {
                has_changes: false,
                diff: format!("Error: {}", e),
            }),
        }
    }

    // ---- Undo / Redo ----

    #[tool(
        name = "sexp_undo",
        description = "Undo the last mutation to a file. Returns the restored tree."
    )]
    async fn sexp_undo(&self, Parameters(req): Parameters<FileRequest>) -> Json<UndoRedoResponse> {
        match self.with_session(&req.path, |state| {
            state.undo()?;
            Ok(UndoRedoResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(UndoRedoResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    #[tool(
        name = "sexp_redo",
        description = "Redo the last undone mutation to a file. Returns the restored tree."
    )]
    async fn sexp_redo(&self, Parameters(req): Parameters<FileRequest>) -> Json<UndoRedoResponse> {
        match self.with_session(&req.path, |state| {
            state.redo()?;
            Ok(UndoRedoResponse {
                success: true,
                tree: state.render_tree(None, true),
                node_count: state.node_map.len(),
                error: None,
            })
        }) {
            Ok(resp) => Json(resp),
            Err(e) => Json(UndoRedoResponse {
                success: false,
                tree: String::new(),
                node_count: 0,
                error: Some(e),
            }),
        }
    }

    // ---- REPL ----

    #[tool(
        name = "sexp_eval",
        description = "Evaluate an s-expression by piping it to a REPL command. The command receives the expression on stdin and its stdout/stderr are captured."
    )]
    async fn sexp_eval(&self, Parameters(req): Parameters<EvalRequest>) -> Json<EvalResponse> {
        use std::io::Write;
        use std::process::{Command, Stdio};

        let parts: Vec<&str> = req.command.split_whitespace().collect();
        if parts.is_empty() {
            return Json(EvalResponse {
                success: false,
                stdout: String::new(),
                stderr: "Empty command".to_string(),
                exit_code: None,
            });
        }

        let result = Command::new(parts[0])
            .args(&parts[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match result {
            Ok(mut child) => {
                if let Some(ref mut stdin) = child.stdin {
                    let _ = stdin.write_all(req.expr.as_bytes());
                }
                match child.wait_with_output() {
                    Ok(output) => Json(EvalResponse {
                        success: output.status.success(),
                        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
                        exit_code: output.status.code(),
                    }),
                    Err(e) => Json(EvalResponse {
                        success: false,
                        stdout: String::new(),
                        stderr: format!("Failed to wait for process: {}", e),
                        exit_code: None,
                    }),
                }
            }
            Err(e) => Json(EvalResponse {
                success: false,
                stdout: String::new(),
                stderr: format!("Failed to start '{}': {}", req.command, e),
                exit_code: None,
            }),
        }
    }
}

#[tool_handler]
impl ServerHandler for SexpEditServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(
                "sexp-edit: Structure-aware s-expression editing for Lisp family languages. \
                 Provides Parinfer paren correction, validation, and tree-based structural editing with node IDs.",
            )
    }
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub async fn run_mcp_server() -> Result<(), Box<dyn std::error::Error>> {
    let server = SexpEditServer::new();
    let service = server.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse_language(lang_str: Option<&str>, path: Option<&str>) -> Option<Language> {
    if let Some(s) = lang_str {
        match s {
            "clojure" => return Some(Language::Clojure),
            "common-lisp" => return Some(Language::CommonLisp),
            "scheme" => return Some(Language::Scheme),
            "emacs-lisp" => return Some(Language::EmacsLisp),
            "racket" => return Some(Language::Racket),
            "fennel" => return Some(Language::Fennel),
            _ => {}
        }
    }
    if let Some(p) = path {
        return language::detect_language(&PathBuf::from(p));
    }
    None
}

fn format_diagnostics(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| format!("{}:{}: {}", d.line, d.col, d.message))
        .collect::<Vec<_>>()
        .join("; ")
}

fn compute_corrections(input: &str, output: &str) -> Vec<CorrectionInfo> {
    let input_lines: Vec<&str> = input.lines().collect();
    let output_lines: Vec<&str> = output.lines().collect();
    let mut corrections = Vec::new();
    let max_lines = input_lines.len().max(output_lines.len());
    for i in 0..max_lines {
        let il = input_lines.get(i).copied().unwrap_or("");
        let ol = output_lines.get(i).copied().unwrap_or("");
        if il != ol {
            let col = il
                .chars()
                .zip(ol.chars())
                .position(|(a, b)| a != b)
                .unwrap_or(il.len().min(ol.len()));
            corrections.push(CorrectionInfo {
                line: i + 1,
                col: col + 1,
                description: "Closing delimiters adjusted".to_string(),
            });
        }
    }
    corrections
}

fn span_info(span: &crate::parser::Span) -> SpanInfo {
    SpanInfo {
        start_line: span.start.line,
        start_col: span.start.col,
        end_line: span.end.line,
        end_col: span.end.col,
    }
}

fn truncate_text(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}...", &s[..max.saturating_sub(3)])
    }
}

fn render_subtree(state: &FileState, _node_id: NodeId, max_depth: Option<usize>) -> String {
    state.render_tree(max_depth, true) // renders full tree with IDs
}

fn collect_descendants(state: &FileState, root_id: NodeId) -> Vec<NodeId> {
    let mut result = vec![root_id];
    if let Some(info) = state.get_node(root_id) {
        for &child_id in &info.children {
            result.extend(collect_descendants(state, child_id));
        }
    }
    result
}
