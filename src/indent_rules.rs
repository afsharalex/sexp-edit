use std::collections::HashMap;

use serde::Deserialize;

use crate::language::Language;

/// How a special form's children should be indented when the form is multi-line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IndentStyle {
    /// Body indent: all children at +indent_width from the opening paren.
    /// Used for: defn, defmacro, fn, do, let, when, loop, etc.
    /// ```
    /// (defn foo
    ///   [x]
    ///   (+ x 1))
    /// ```
    Body,

    /// First arg on the same line as head, remaining args aligned to first arg.
    /// Used for: function calls, +, -, map, filter, etc.
    /// ```
    /// (+ 1
    ///    2
    ///    3)
    /// ```
    ArgAligned,
}

pub type IndentRules = HashMap<String, IndentStyle>;

/// Build the default indent rules for a given language.
pub fn default_rules(lang: Option<Language>) -> IndentRules {
    let mut rules = HashMap::new();

    // Universal Lisp body-indent forms
    for name in &["if", "when", "unless", "cond", "do"] {
        rules.insert(name.to_string(), IndentStyle::Body);
    }

    match lang {
        Some(Language::Clojure) | None => {
            for name in CLOJURE_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
        Some(Language::CommonLisp) => {
            for name in COMMON_LISP_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
        Some(Language::Scheme) => {
            for name in SCHEME_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
        Some(Language::EmacsLisp) => {
            for name in EMACS_LISP_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
        Some(Language::Racket) => {
            // Racket shares most Scheme forms
            for name in SCHEME_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
            for name in &["match", "struct", "class", "interface"] {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
        Some(Language::Fennel) => {
            for name in FENNEL_BODY_FORMS {
                rules.insert(name.to_string(), IndentStyle::Body);
            }
        }
    }

    rules
}

const CLOJURE_BODY_FORMS: &[&str] = &[
    "defn",
    "defn-",
    "defmacro",
    "defmethod",
    "defmulti",
    "defprotocol",
    "defrecord",
    "deftype",
    "definterface",
    "fn",
    "let",
    "letfn",
    "binding",
    "loop",
    "recur",
    "for",
    "doseq",
    "dotimes",
    "dorun",
    "doall",
    "try",
    "catch",
    "finally",
    "case",
    "condp",
    "ns",
    "comment",
    "->",
    "->>",
    "as->",
    "cond->",
    "cond->>",
    "some->",
    "some->>",
    "with-open",
    "with-redefs",
    "with-bindings",
    "future",
    "delay",
    "lazy-seq",
    "reify",
    "proxy",
    "extend-type",
    "extend-protocol",
    "testing",
    "deftest",
    "are",
    "is",
];

const COMMON_LISP_BODY_FORMS: &[&str] = &[
    "defun",
    "defmacro",
    "defmethod",
    "defgeneric",
    "defclass",
    "lambda",
    "let",
    "let*",
    "flet",
    "labels",
    "macrolet",
    "block",
    "progn",
    "prog1",
    "prog2",
    "loop",
    "do",
    "do*",
    "dolist",
    "dotimes",
    "handler-case",
    "handler-bind",
    "restart-case",
    "unwind-protect",
    "with-open-file",
    "with-output-to-string",
    "with-slots",
    "with-accessors",
    "defpackage",
    "in-package",
    "multiple-value-bind",
    "destructuring-bind",
    "typecase",
    "etypecase",
    "ctypecase",
    "case",
    "ecase",
    "ccase",
];

const SCHEME_BODY_FORMS: &[&str] = &[
    "define",
    "define-syntax",
    "define-record-type",
    "lambda",
    "let",
    "let*",
    "letrec",
    "letrec*",
    "let-values",
    "let*-values",
    "do",
    "case",
    "when",
    "unless",
    "with-exception-handler",
    "guard",
    "parameterize",
    "dynamic-wind",
    "syntax-rules",
    "syntax-case",
    "call-with-current-continuation",
    "call/cc",
    "call-with-values",
    "receive",
    "begin",
];

const EMACS_LISP_BODY_FORMS: &[&str] = &[
    "defun",
    "defmacro",
    "defsubst",
    "defvar",
    "defconst",
    "defcustom",
    "lambda",
    "let",
    "let*",
    "progn",
    "prog1",
    "prog2",
    "save-excursion",
    "save-restriction",
    "save-match-data",
    "with-current-buffer",
    "with-temp-buffer",
    "with-temp-file",
    "condition-case",
    "unwind-protect",
    "dolist",
    "dotimes",
    "while",
    "cl-defun",
    "cl-defmacro",
    "cl-loop",
    "cl-flet",
    "cl-labels",
    "use-package",
    "require",
];

const FENNEL_BODY_FORMS: &[&str] = &[
    "fn",
    "lambda",
    "let",
    "local",
    "var",
    "do",
    "each",
    "for",
    "while",
    "match",
    "case",
    "macro",
    "macros",
    "when",
    "if",
    "collect",
    "icollect",
    "accumulate",
];

/// Look up the indent style for a head symbol.
pub fn lookup(rules: &IndentRules, head: &str) -> IndentStyle {
    rules.get(head).copied().unwrap_or(IndentStyle::ArgAligned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clojure_defaults() {
        let rules = default_rules(Some(Language::Clojure));
        assert_eq!(lookup(&rules, "defn"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "let"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "->"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "fn"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "cond"), IndentStyle::Body);
        // Unknown form defaults to arg-aligned
        assert_eq!(lookup(&rules, "my-func"), IndentStyle::ArgAligned);
    }

    #[test]
    fn common_lisp_defaults() {
        let rules = default_rules(Some(Language::CommonLisp));
        assert_eq!(lookup(&rules, "defun"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "loop"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "handler-case"), IndentStyle::Body);
    }

    #[test]
    fn scheme_defaults() {
        let rules = default_rules(Some(Language::Scheme));
        assert_eq!(lookup(&rules, "define"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "lambda"), IndentStyle::Body);
        assert_eq!(lookup(&rules, "syntax-rules"), IndentStyle::Body);
    }

    #[test]
    fn user_override() {
        let mut rules = default_rules(Some(Language::Clojure));
        // User can override a form to arg-aligned
        rules.insert("defn".to_string(), IndentStyle::ArgAligned);
        assert_eq!(lookup(&rules, "defn"), IndentStyle::ArgAligned);
        // Or add custom forms
        rules.insert("my-macro".to_string(), IndentStyle::Body);
        assert_eq!(lookup(&rules, "my-macro"), IndentStyle::Body);
    }
}
