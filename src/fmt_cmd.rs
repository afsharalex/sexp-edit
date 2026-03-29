use std::fs;
use std::io::{self, Read};
use std::path::Path;

use crate::cli::FmtArgs;
use crate::config::{self, FormatConfig};
use crate::error::{AppError, EXIT_CHANGES, EXIT_SUCCESS};
use crate::formatter;
use crate::language;
use crate::parser;

pub fn run(args: &FmtArgs) -> Result<i32, AppError> {
    let mut config = config::load_config(args.config.as_deref());
    // CLI flags override config
    config.indent_width = args.indent;
    config.max_line_width = args.max_width;

    if args.files.is_empty() {
        run_stdin(args, &config)
    } else {
        run_files(args, &config)
    }
}

fn run_stdin(args: &FmtArgs, config: &FormatConfig) -> Result<i32, AppError> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| AppError::IoError {
            path: None,
            source: e,
        })?;

    let result = parser::parse(&input, args.language);
    if !result.diagnostics.is_empty() {
        let d = &result.diagnostics[0];
        return Err(AppError::ParseError {
            message: d.message.clone(),
            line: d.line,
            col: d.col,
        });
    }

    let formatted = formatter::format_tree(&result.root, config);

    if args.check {
        if input != formatted {
            return Ok(EXIT_CHANGES);
        }
        return Ok(EXIT_SUCCESS);
    }

    print!("{}", formatted);
    Ok(EXIT_SUCCESS)
}

fn run_files(args: &FmtArgs, config: &FormatConfig) -> Result<i32, AppError> {
    let mut worst_exit = EXIT_SUCCESS;

    for path in &args.files {
        let input = fs::read_to_string(path).map_err(|e| AppError::IoError {
            path: Some(path.clone()),
            source: e,
        })?;

        let lang = args.language.or_else(|| language::detect_language(path));
        let result = parser::parse(&input, lang);

        if !result.diagnostics.is_empty() {
            let d = &result.diagnostics[0];
            let filename = path.to_string_lossy();
            eprintln!(
                "sexp-edit: {}:{}:{}: {}",
                filename, d.line, d.col, d.message
            );
            if worst_exit < crate::error::EXIT_PARSE_ERROR {
                worst_exit = crate::error::EXIT_PARSE_ERROR;
            }
            continue;
        }

        let formatted = formatter::format_tree(&result.root, config);

        if args.check {
            if input != formatted {
                if !args.stdout {
                    eprintln!("sexp-edit: {} needs formatting", path.display());
                }
                if worst_exit < EXIT_CHANGES {
                    worst_exit = EXIT_CHANGES;
                }
            }
            continue;
        }

        if args.stdout {
            print!("{}", formatted);
        } else if input != formatted {
            write_atomic(path, &formatted)?;
        }
    }

    Ok(worst_exit)
}

fn write_atomic(path: &Path, content: &str) -> Result<(), AppError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let temp_path = dir.join(format!(".sexp-edit-tmp-{}", std::process::id()));

    fs::write(&temp_path, content).map_err(|e| {
        let _ = fs::remove_file(&temp_path);
        AppError::IoError {
            path: Some(path.to_path_buf()),
            source: e,
        }
    })?;

    fs::rename(&temp_path, path).map_err(|e| {
        let _ = fs::remove_file(&temp_path);
        AppError::IoError {
            path: Some(path.to_path_buf()),
            source: e,
        }
    })?;

    Ok(())
}
