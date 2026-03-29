use std::fs;
use std::path::PathBuf;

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

use crate::formatter;
use crate::language::{self, Language};
use crate::parser::{self, Diagnostic};

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct WriteRequest {
    /// Absolute or relative path to the file to write
    #[schemars(description = "File path to write to (created if it doesn't exist)")]
    pub path: String,

    /// Full source text to write
    #[schemars(description = "The complete s-expression source text")]
    pub text: String,

    /// Parinfer mode: "indent" (default), "paren", "smart", or "none"
    #[schemars(description = "Parinfer mode: indent, paren, smart, or none")]
    pub mode: Option<String>,

    /// Language hint (auto-detected from extension if omitted)
    #[schemars(description = "Language: clojure, common-lisp, scheme, emacs-lisp, racket, fennel")]
    pub language: Option<String>,
}

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct ValidateRequest {
    /// File path to validate, or omit to validate `text` directly
    #[schemars(description = "File path to validate")]
    pub path: Option<String>,

    /// Source text to validate (used if path is omitted)
    #[schemars(description = "Source text to validate directly (alternative to path)")]
    pub text: Option<String>,

    /// Language hint
    #[schemars(description = "Language: clojure, common-lisp, scheme, emacs-lisp, racket, fennel")]
    pub language: Option<String>,
}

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
}

impl SexpEditServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_router]
impl SexpEditServer {
    /// Write an s-expression file with Parinfer as a safety net.
    /// The text is parsed and validated. If parsing fails and mode is not "none",
    /// Parinfer runs to fix delimiters. The file is only written if the result is valid.
    #[tool(
        name = "sexp_write",
        description = "Write an s-expression file with Parinfer paren correction. Parses and validates the text, runs Parinfer to fix delimiters if needed, and writes only if the result is valid."
    )]
    async fn sexp_write(&self, Parameters(req): Parameters<WriteRequest>) -> Json<WriteResponse> {
        let lang = parse_language(req.language.as_deref(), Some(&req.path));
        let mode = req.mode.as_deref().unwrap_or("indent");

        // Try parsing directly first
        let result = parser::parse(&req.text, lang);
        let has_errors = result
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error);

        if !has_errors {
            // Text parses cleanly — format and write
            let config = crate::config::FormatConfig::default();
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

        // Parsing failed — try Parinfer if mode != "none"
        if mode == "none" {
            return Json(WriteResponse {
                success: false,
                changed: false,
                corrections: vec![],
                correction_count: 0,
                error: Some(format_diagnostics(&result.diagnostics)),
            });
        }

        let opts = language::parinfer_options(lang);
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

        // Re-parse the corrected text
        let result2 = parser::parse(&corrected, lang);
        let still_has_errors = result2
            .diagnostics
            .iter()
            .any(|d| d.severity == parser::Severity::Error);

        if still_has_errors {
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

        let config = crate::config::FormatConfig::default();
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

    /// Parse and validate an s-expression file or text without modifying it.
    /// Returns diagnostics (errors and warnings) if any issues are found.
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
            (None, Some(text)) => {
                let lang = parse_language(req.language.as_deref(), None);
                (text.clone(), lang)
            }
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
        let diagnostics: Vec<DiagnosticInfo> = result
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
}

#[tool_handler]
impl ServerHandler for SexpEditServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            "sexp-edit: Structure-aware s-expression editing for Lisp family languages. \
                 Write and validate s-expression code with automatic Parinfer paren correction.",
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
        let input_line = input_lines.get(i).copied().unwrap_or("");
        let output_line = output_lines.get(i).copied().unwrap_or("");
        if input_line != output_line {
            let col = input_line
                .chars()
                .zip(output_line.chars())
                .position(|(a, b)| a != b)
                .unwrap_or(input_line.len().min(output_line.len()));
            corrections.push(CorrectionInfo {
                line: i + 1,
                col: col + 1,
                description: "Closing delimiters adjusted".to_string(),
            });
        }
    }
    corrections
}
