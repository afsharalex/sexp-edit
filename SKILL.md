# sexp-edit: S-Expression Editing Skill

## When to Use
Use sexp-edit whenever you write or edit files with these extensions:
.clj, .cljs, .cljc, .edn, .lisp, .lsp, .cl, .el, .scm, .ss, .rkt, .fnl

## Writing New Files
After writing any s-expression file with `write_file` or `create_file`,
ALWAYS run parinfer to fix parentheses:

    sexp-edit parinfer --mode indent -i <filepath>

## Editing Existing Files
After any `str_replace` edit to an s-expression file, run:

    sexp-edit parinfer --mode indent -i <filepath>

If parinfer reports an unrecoverable error, re-read the file and retry
your edit with corrected indentation.

## Validating
After editing, confirm the result with:

    sexp-edit parinfer --mode indent --fail-on-change <filepath>

Exit code 0 means the file is clean.

## Key Principle
Focus on correct INDENTATION when writing s-expressions. Closing
parentheses will be automatically inferred from your indentation.
You may emit approximate or missing closing delimiters -- sexp-edit
will correct them. Your indentation MUST accurately reflect the
intended nesting structure.
