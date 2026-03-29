mod check_cmd;
mod cli;
mod config;
mod error;
mod fmt_cmd;
mod formatter;
mod language;
mod output;
mod parinfer_cmd;
mod parser;
mod setup_cmd;
mod tree_cmd;
mod validate_cmd;

use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();
    let result = match cli.command {
        cli::Command::Parinfer(ref args) => parinfer_cmd::run(args),
        cli::Command::Validate(ref args) => validate_cmd::run(args),
        cli::Command::Fmt(ref args) => fmt_cmd::run(args),
        cli::Command::Tree(ref args) => tree_cmd::run(args),
        cli::Command::Check(ref args) => check_cmd::run(args),
        cli::Command::Setup(ref args) => setup_cmd::run(args),
    };

    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("sexp-edit: {}", e);
            std::process::exit(e.exit_code());
        }
    }
}
