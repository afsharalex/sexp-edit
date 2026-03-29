mod check_cmd;
mod cli;
mod config;
mod error;
mod file_state;
mod fmt_cmd;
mod formatter;
mod indent_rules;
mod language;
mod mcp_server;
mod output;
mod parinfer_cmd;
mod parser;
mod setup_cmd;
mod tree_cmd;
mod validate_cmd;

use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();

    if cli.mcp {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Failed to create tokio runtime");

        rt.block_on(async {
            if let Err(e) = mcp_server::run_mcp_server().await {
                eprintln!("sexp-edit: MCP server error: {}", e);
                std::process::exit(1);
            }
        });
        return;
    }

    let Some(command) = cli.command else {
        eprintln!("sexp-edit: no command provided. Run with --help for usage.");
        std::process::exit(1);
    };

    let result = match command {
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
