mod cli;
mod error;
mod language;
mod output;
mod parinfer_cmd;

use clap::Parser;

fn main() {
    let cli = cli::Cli::parse();
    let result = match cli.command {
        cli::Command::Parinfer(ref args) => parinfer_cmd::run(args),
    };

    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("sexp-edit: {}", e);
            std::process::exit(e.exit_code());
        }
    }
}
