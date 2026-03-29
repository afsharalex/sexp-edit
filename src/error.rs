use std::fmt;
use std::path::PathBuf;

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_CHANGES: i32 = 1;
pub const EXIT_PARSE_ERROR: i32 = 2;
pub const EXIT_IO_ERROR: i32 = 3;

pub enum AppError {
    ParinferError {
        message: String,
        line: usize,
        col: usize,
    },
    ParseError {
        message: String,
        line: usize,
        col: usize,
    },
    IoError {
        path: Option<PathBuf>,
        source: std::io::Error,
    },
    InvalidArgs(String),
}

impl AppError {
    pub fn exit_code(&self) -> i32 {
        match self {
            AppError::ParinferError { .. } => EXIT_PARSE_ERROR,
            AppError::ParseError { .. } => EXIT_PARSE_ERROR,
            AppError::IoError { .. } => EXIT_IO_ERROR,
            AppError::InvalidArgs(_) => EXIT_IO_ERROR,
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::ParinferError { message, line, col } => {
                write!(
                    f,
                    "error at line {}, column {}: {}",
                    line + 1,
                    col + 1,
                    message
                )
            }
            AppError::ParseError { message, line, col } => {
                write!(
                    f,
                    "parse error at line {}, column {}: {}",
                    line, col, message
                )
            }
            AppError::IoError {
                path: Some(p),
                source,
            } => {
                write!(f, "{}: {}", p.display(), source)
            }
            AppError::IoError { path: None, source } => {
                write!(f, "{}", source)
            }
            AppError::InvalidArgs(msg) => {
                write!(f, "{}", msg)
            }
        }
    }
}
