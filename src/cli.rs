use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

use crate::language::Language;

#[derive(Parser)]
#[command(
    name = "sexp-edit",
    version,
    about = "Structure-aware s-expression editing for Lisp family languages",
    long_about = "Structure-aware s-expression editing for Lisp family languages.\n\n\
        Fixes parentheses using Parinfer (infer delimiters from indentation),\n\
        validates, formats, and inspects s-expression source code.\n\n\
        Supports: Clojure, Common Lisp, Scheme, Emacs Lisp, Racket, Fennel.",
    after_help = "EXAMPLES:\n\
        \n  Fix parens in a file:\
        \n    sexp-edit parinfer --mode indent -i src/core.clj\
        \n\
        \n  Pipe through stdin:\
        \n    cat broken.clj | sexp-edit parinfer --mode indent > fixed.clj\
        \n\
        \n  Validate a file:\
        \n    sexp-edit validate src/core.clj\
        \n\
        \n  Format in place:\
        \n    sexp-edit fmt src/core.clj\
        \n\
        \n  CI check (validate + format):\
        \n    sexp-edit check src/**/*.clj\
        \n\
        \n  Inspect the parse tree:\
        \n    sexp-edit tree --node-ids src/core.clj\
        \n\
        \n  Set up for your LLM tool or editor:\
        \n    sexp-edit setup claude-code\
        \n    sexp-edit setup cursor\
        \n    sexp-edit setup codex\
        \n    sexp-edit setup neovim\
        \n    sexp-edit setup emacs\
        \n    sexp-edit setup vscode\
        \n    sexp-edit setup git-hook --install"
)]
pub struct Cli {
    /// Start as an MCP server (JSON-RPC over stdio)
    #[arg(long, global = true)]
    pub mcp: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Fix parentheses using Parinfer (infer delimiters from indentation)
    Parinfer(ParinferArgs),

    /// Parse and validate s-expression files without modifying them
    Validate(ValidateArgs),

    /// Format s-expression files with idiomatic Lisp indentation
    Fmt(FmtArgs),

    /// Parse and dump the annotated s-expression tree
    Tree(TreeArgs),

    /// Validate + format check for CI pipelines (exit 1 on issues)
    Check(CheckArgs),

    /// Generate integration config for LLM tools and git hooks
    Setup(SetupArgs),
}

#[derive(clap::Args)]
pub struct ParinferArgs {
    /// Input file(s). Reads stdin if omitted.
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Parinfer mode
    #[arg(long, default_value = "indent", value_enum)]
    pub mode: ParinferMode,

    /// Edit file(s) in place
    #[arg(short, long)]
    pub in_place: bool,

    /// Output structured JSON
    #[arg(long)]
    pub json: bool,

    /// Exit code 1 if Parinfer made any changes (for CI)
    #[arg(long)]
    pub fail_on_change: bool,

    /// Language hint (auto-detected from file extension if omitted)
    #[arg(long, value_enum)]
    pub language: Option<Language>,
}

#[derive(clap::Args)]
pub struct ValidateArgs {
    /// Input file(s). Reads stdin if omitted.
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Output diagnostics as JSON
    #[arg(long)]
    pub json: bool,

    /// Suppress output; exit code only
    #[arg(long)]
    pub quiet: bool,

    /// Language hint (auto-detected from file extension if omitted)
    #[arg(long, value_enum)]
    pub language: Option<Language>,
}

#[derive(clap::Args)]
pub struct FmtArgs {
    /// Input file(s). Reads stdin if omitted.
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Spaces per indent level
    #[arg(long, default_value = "2")]
    pub indent: usize,

    /// Soft line width limit
    #[arg(long, default_value = "80")]
    pub max_width: usize,

    /// Write to stdout instead of in-place
    #[arg(long)]
    pub stdout: bool,

    /// Exit code 1 if formatting would change the file (for CI)
    #[arg(long)]
    pub check: bool,

    /// Path to .sexp-edit.json config file
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Language hint (auto-detected from file extension if omitted)
    #[arg(long, value_enum)]
    pub language: Option<Language>,
}

#[derive(clap::Args)]
pub struct TreeArgs {
    /// Input file(s). Reads stdin if omitted.
    #[arg(value_name = "FILE")]
    pub files: Vec<PathBuf>,

    /// Max tree depth to display
    #[arg(long)]
    pub depth: Option<usize>,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Include numeric node IDs
    #[arg(long)]
    pub node_ids: bool,

    /// Language hint (auto-detected from file extension if omitted)
    #[arg(long, value_enum)]
    pub language: Option<Language>,
}

#[derive(clap::Args)]
pub struct CheckArgs {
    /// Input file(s)
    #[arg(value_name = "FILE", required = true)]
    pub files: Vec<PathBuf>,

    /// Language hint (auto-detected from file extension if omitted)
    #[arg(long, value_enum)]
    pub language: Option<Language>,

    /// Path to .sexp-edit.json config file
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,
}

#[derive(clap::Args)]
pub struct SetupArgs {
    /// Target: claude-code, cursor, codex, gemini, aider, neovim, emacs, vscode, git-hook
    pub target: String,

    /// Install directly (only for git-hook: writes .git/hooks/pre-commit)
    #[arg(long)]
    pub install: bool,
}

#[derive(ValueEnum, Clone, Copy)]
pub enum ParinferMode {
    Indent,
    Paren,
    Smart,
}
