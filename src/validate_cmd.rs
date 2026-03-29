use std::fs;
use std::io::{self, Read};

use crate::cli::ValidateArgs;
use crate::error::{AppError, EXIT_CHANGES, EXIT_SUCCESS};
use crate::language;
use crate::parser::{self, Diagnostic, Severity};

pub fn run(args: &ValidateArgs) -> Result<i32, AppError> {
    if args.files.is_empty() {
        run_stdin(args)
    } else {
        run_files(args)
    }
}

fn run_stdin(args: &ValidateArgs) -> Result<i32, AppError> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| AppError::IoError {
            path: None,
            source: e,
        })?;

    let result = parser::parse(&input, args.language);
    report(args, &result.diagnostics, None, result.root.children.len())
}

fn run_files(args: &ValidateArgs) -> Result<i32, AppError> {
    let mut worst_exit = EXIT_SUCCESS;

    for path in &args.files {
        let input = fs::read_to_string(path).map_err(|e| AppError::IoError {
            path: Some(path.clone()),
            source: e,
        })?;

        let lang = args.language.or_else(|| language::detect_language(path));
        let result = parser::parse(&input, lang);
        let filename = path.to_string_lossy();
        let exit = report(
            args,
            &result.diagnostics,
            Some(&filename),
            result.root.children.len(),
        )?;
        if exit > worst_exit {
            worst_exit = exit;
        }
    }

    Ok(worst_exit)
}

fn report(
    args: &ValidateArgs,
    diagnostics: &[Diagnostic],
    filename: Option<&str>,
    form_count: usize,
) -> Result<i32, AppError> {
    let errors: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();

    if args.json {
        let json = serde_json::json!({
            "file": filename,
            "valid": errors.is_empty(),
            "form_count": form_count,
            "diagnostics": diagnostics,
        });
        println!("{}", serde_json::to_string_pretty(&json).unwrap());
    } else if !args.quiet {
        let name = filename.unwrap_or("stdin");
        if errors.is_empty() {
            println!("{}: OK ({} forms, 0 errors)", name, form_count);
        } else {
            for diag in diagnostics {
                println!(
                    "{}:{}:{}: {}: {}",
                    name,
                    diag.line,
                    diag.col,
                    diag.severity_str(),
                    diag.message
                );
            }
        }
    }

    if errors.is_empty() {
        Ok(EXIT_SUCCESS)
    } else {
        Ok(EXIT_CHANGES)
    }
}
