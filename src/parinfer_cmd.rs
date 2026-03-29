use std::fs;
use std::io::{self, Read};
use std::path::Path;

use crate::cli::{ParinferArgs, ParinferMode};
use crate::error::{AppError, EXIT_CHANGES, EXIT_SUCCESS};
use crate::language;
use crate::output;

pub fn run(args: &ParinferArgs) -> Result<i32, AppError> {
    if args.in_place && args.files.is_empty() {
        return Err(AppError::InvalidArgs(
            "--in-place requires at least one file argument".to_string(),
        ));
    }

    if args.files.is_empty() {
        run_stdin(args)
    } else {
        run_files(args)
    }
}

fn run_stdin(args: &ParinferArgs) -> Result<i32, AppError> {
    let mut input = String::new();
    io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| AppError::IoError {
            path: None,
            source: e,
        })?;

    let lang = args.language;
    let result = process_text(&input, lang, args.mode)?;

    handle_output(args, &input, &result, None)
}

fn run_files(args: &ParinferArgs) -> Result<i32, AppError> {
    let mut worst_exit = EXIT_SUCCESS;

    for path in &args.files {
        let input = fs::read_to_string(path).map_err(|e| AppError::IoError {
            path: Some(path.clone()),
            source: e,
        })?;

        let lang = args.language.or_else(|| language::detect_language(path));
        let result = process_text(&input, lang, args.mode);

        let filename = path.to_string_lossy();
        match result {
            Ok(output_text) => {
                let exit = handle_output(args, &input, &output_text, Some(&filename))?;
                if exit > worst_exit {
                    worst_exit = exit;
                }

                if args.in_place && input != output_text {
                    write_atomic(path, &output_text)?;
                }
            }
            Err(e) => {
                if args.json
                    && let AppError::ParinferError { message, line, col } = &e
                {
                    let err = parinfer_rust::types::Error {
                        name: parinfer_rust::types::ErrorName::default(),
                        message: message.clone(),
                        x: *col,
                        line_no: *line,
                        input_x: *col,
                        input_line_no: *line,
                    };
                    let json_out = output::build_error_output(&err, Some(&filename));
                    println!("{}", serde_json::to_string_pretty(&json_out).unwrap());
                }
                if worst_exit < e.exit_code() {
                    worst_exit = e.exit_code();
                }
                if !args.json {
                    eprintln!("sexp-edit: {}: {}", filename, e);
                }
            }
        }
    }

    Ok(worst_exit)
}

fn process_text(
    input: &str,
    lang: Option<language::Language>,
    mode: ParinferMode,
) -> Result<String, AppError> {
    let opts = language::parinfer_options(lang);
    let answer = match mode {
        ParinferMode::Indent => parinfer_rust::parinfer::indent_mode(input, &opts),
        ParinferMode::Paren => parinfer_rust::parinfer::paren_mode(input, &opts),
        ParinferMode::Smart => parinfer_rust::parinfer::smart_mode(input, &opts),
    };

    if !answer.success {
        let err = answer.error.unwrap_or_else(|| parinfer_rust::types::Error {
            name: parinfer_rust::types::ErrorName::default(),
            message: "Unknown parinfer error".to_string(),
            x: 0,
            line_no: 0,
            input_x: 0,
            input_line_no: 0,
        });
        return Err(AppError::ParinferError {
            message: err.message,
            line: err.line_no,
            col: err.x,
        });
    }

    Ok(answer.text.into_owned())
}

fn handle_output(
    args: &ParinferArgs,
    input: &str,
    output_text: &str,
    filename: Option<&str>,
) -> Result<i32, AppError> {
    let changed = input != output_text;

    if args.json {
        let json_out = output::build_success_output(input, output_text, filename);
        println!("{}", serde_json::to_string_pretty(&json_out).unwrap());
    } else if !args.in_place {
        print!("{}", output_text);
    }

    if args.fail_on_change && changed {
        Ok(EXIT_CHANGES)
    } else {
        Ok(EXIT_SUCCESS)
    }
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
