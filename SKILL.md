# sexp-edit: S-Expression Editing Skill

## When to Use
Use sexp-edit whenever you write or edit files with these extensions:
.clj, .cljs, .cljc, .edn, .lisp, .lsp, .cl, .el, .scm, .ss, .rkt, .fnl

## Writing or Editing S-Expression Files
After writing or editing any s-expression file, ALWAYS run parinfer
to fix parentheses:

    sexp-edit parinfer --mode indent -i <filepath>

## If Parinfer Reports an Error
Inspect the tree to understand the structure, then retry your edit:

    sexp-edit tree <filepath>

## Validating
Confirm the file parses correctly:

    sexp-edit validate <filepath>

## Formatting
Format with idiomatic Lisp indentation:

    sexp-edit fmt <filepath>

## Key Principle
Focus on correct INDENTATION when writing s-expressions. Closing
parentheses will be automatically inferred from your indentation.
You may emit approximate or missing closing delimiters -- sexp-edit
will correct them. Your indentation MUST accurately reflect the
intended nesting structure.
