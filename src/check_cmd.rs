use std::fs;

use crate::cli::CheckArgs;
use crate::config;
use crate::error::{AppError, EXIT_CHANGES, EXIT_SUCCESS};
use crate::formatter;
use crate::language;
use crate::parser;

pub fn run(args: &CheckArgs) -> Result<i32, AppError> {
    let config = config::load_config(args.config.as_deref());
    let mut worst_exit = EXIT_SUCCESS;
    let mut errors = 0usize;
    let mut fmt_issues = 0usize;

    for path in &args.files {
        let input = fs::read_to_string(path).map_err(|e| AppError::IoError {
            path: Some(path.clone()),
            source: e,
        })?;

        let lang = args.language.or_else(|| language::detect_language(path));
        let result = parser::parse(&input, lang);
        let filename = path.to_string_lossy();

        // Check parse errors
        let parse_errors: Vec<_> = result
            .diagnostics
            .iter()
            .filter(|d| d.severity == parser::Severity::Error)
            .collect();

        if !parse_errors.is_empty() {
            for diag in &parse_errors {
                eprintln!(
                    "{}:{}:{}: error: {}",
                    filename, diag.line, diag.col, diag.message
                );
            }
            errors += parse_errors.len();
            if worst_exit < EXIT_CHANGES {
                worst_exit = EXIT_CHANGES;
            }
            continue;
        }

        // Check formatting
        let formatted = formatter::format_tree(&result.root, &config);
        if input != formatted {
            eprintln!("{}: needs formatting", filename);
            fmt_issues += 1;
            if worst_exit < EXIT_CHANGES {
                worst_exit = EXIT_CHANGES;
            }
        }
    }

    if worst_exit == EXIT_SUCCESS {
        eprintln!("sexp-edit: {} files checked, all OK", args.files.len());
    } else {
        if errors > 0 {
            eprintln!("sexp-edit: {} parse error(s)", errors);
        }
        if fmt_issues > 0 {
            eprintln!("sexp-edit: {} file(s) need formatting", fmt_issues);
        }
    }

    Ok(worst_exit)
}
