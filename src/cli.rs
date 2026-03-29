use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

use crate::language::Language;

#[derive(Parser)]
#[command(
    name = "sexp-edit",
    version,
    about = "Structure-aware s-expression editing"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Run Parinfer on s-expression source code
    Parinfer(ParinferArgs),

    /// Parse and validate s-expression files
    Validate(ValidateArgs),

    /// Format s-expression files with idiomatic indentation
    Fmt(FmtArgs),

    /// Parse and dump the annotated tree
    Tree(TreeArgs),

    /// Combined validate + format check for CI
    Check(CheckArgs),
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

#[derive(ValueEnum, Clone, Copy)]
pub enum ParinferMode {
    Indent,
    Paren,
    Smart,
}
