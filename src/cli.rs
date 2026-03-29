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

#[derive(ValueEnum, Clone, Copy)]
pub enum ParinferMode {
    Indent,
    Paren,
    Smart,
}
