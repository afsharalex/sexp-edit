use std::path::Path;

use clap::ValueEnum;

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Clojure,
    CommonLisp,
    Scheme,
    EmacsLisp,
    Racket,
    Fennel,
}

pub fn detect_language(path: &Path) -> Option<Language> {
    let ext = path.extension()?.to_str()?;
    match ext {
        "clj" | "cljs" | "cljc" | "edn" => Some(Language::Clojure),
        "lisp" | "lsp" | "cl" | "asd" => Some(Language::CommonLisp),
        "scm" | "ss" | "sld" => Some(Language::Scheme),
        "el" => Some(Language::EmacsLisp),
        "rkt" => Some(Language::Racket),
        "fnl" => Some(Language::Fennel),
        _ => None,
    }
}

pub fn parinfer_options(lang: Option<Language>) -> parinfer_rust::types::Options {
    let mut opts = base_options();
    match lang {
        Some(Language::CommonLisp) => {
            opts.lisp_vline_symbols = true;
            opts.lisp_block_comments = true;
        }
        Some(Language::Scheme) => {
            opts.scheme_sexp_comments = true;
        }
        _ => {}
    }
    opts
}

fn base_options() -> parinfer_rust::types::Options {
    parinfer_rust::types::Options {
        cursor_x: None,
        cursor_line: None,
        prev_cursor_x: None,
        prev_cursor_line: None,
        prev_text: None,
        selection_start_line: None,
        changes: vec![],
        comment_char: ';',
        string_delimiters: vec!["\"".to_string()],
        lisp_vline_symbols: false,
        lisp_block_comments: false,
        guile_block_comments: false,
        scheme_sexp_comments: false,
        janet_long_strings: false,
        hy_bracket_strings: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn detect_clojure() {
        assert_eq!(
            detect_language(&PathBuf::from("foo.clj")),
            Some(Language::Clojure)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.cljs")),
            Some(Language::Clojure)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.cljc")),
            Some(Language::Clojure)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.edn")),
            Some(Language::Clojure)
        );
    }

    #[test]
    fn detect_common_lisp() {
        assert_eq!(
            detect_language(&PathBuf::from("foo.lisp")),
            Some(Language::CommonLisp)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.lsp")),
            Some(Language::CommonLisp)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.cl")),
            Some(Language::CommonLisp)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.asd")),
            Some(Language::CommonLisp)
        );
    }

    #[test]
    fn detect_scheme() {
        assert_eq!(
            detect_language(&PathBuf::from("foo.scm")),
            Some(Language::Scheme)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.ss")),
            Some(Language::Scheme)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.sld")),
            Some(Language::Scheme)
        );
    }

    #[test]
    fn detect_others() {
        assert_eq!(
            detect_language(&PathBuf::from("foo.el")),
            Some(Language::EmacsLisp)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.rkt")),
            Some(Language::Racket)
        );
        assert_eq!(
            detect_language(&PathBuf::from("foo.fnl")),
            Some(Language::Fennel)
        );
    }

    #[test]
    fn detect_unknown() {
        assert_eq!(detect_language(&PathBuf::from("foo.rs")), None);
        assert_eq!(detect_language(&PathBuf::from("foo")), None);
    }

    #[test]
    fn common_lisp_options() {
        let opts = parinfer_options(Some(Language::CommonLisp));
        assert!(opts.lisp_vline_symbols);
        assert!(opts.lisp_block_comments);
        assert!(!opts.scheme_sexp_comments);
    }

    #[test]
    fn scheme_options() {
        let opts = parinfer_options(Some(Language::Scheme));
        assert!(opts.scheme_sexp_comments);
        assert!(!opts.lisp_vline_symbols);
    }

    #[test]
    fn default_options() {
        let opts = parinfer_options(None);
        assert_eq!(opts.comment_char, ';');
        assert!(!opts.lisp_vline_symbols);
        assert!(!opts.lisp_block_comments);
        assert!(!opts.scheme_sexp_comments);
    }
}
