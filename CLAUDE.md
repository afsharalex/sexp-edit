# CLAUDE.md

## Project overview

**sexp-edit** is a Rust CLI tool (and eventually MCP server) for structure-aware s-expression editing, designed primarily to help LLM agents produce correctly balanced Lisp code. The core mechanism is Parinfer: infer correct delimiters from indentation.

## Architecture

- Single Rust binary, two modes: stateless CLI (Phase A) and stateful MCP server (Phase B)
- Phase A is a Unix-philosophy filter: stdin/stdout, files, exit codes. No state, no daemon.
- Phase B adds `--mcp` flag for JSON-RPC over stdio with tree-sitter parsing, node IDs, and Paredit-like structural operations.
- Shared core library: Parinfer engine, s-expr parser, formatter, validation layer, language registry.

## Key files

- `docs/spec.md` - Full specification (v0.2.0)
- `docs/phase-a-tracker.md` - Phase A implementation checklist
- `src/main.rs` - Entry point (currently scaffold)
- `Cargo.toml` - Rust 2024 edition

## Build & run

```bash
cargo build
cargo run
cargo test
```

## Key dependencies (planned)

- `parinfer-rust` - Parinfer indent/paren/smart mode engine
- `clap` - CLI argument parsing
- `serde` / `serde_json` - JSON serialization
- `tree-sitter` + language grammars (Phase B only)

## CLI subcommands (Phase A)

- `sexp-edit parinfer` - Parinfer filter (stdin->stdout or in-place)
- `sexp-edit validate` - Parse and report diagnostics
- `sexp-edit fmt` - Format with idiomatic Lisp indentation
- `sexp-edit tree` - Dump annotated parse tree
- `sexp-edit check` - Combined validate + format check for CI

## Exit codes

- 0: Success
- 1: Validation/formatting issues found
- 2: Unrecoverable parse error
- 3: File I/O error
- 4: Invalid arguments

## Core invariant

**The tool must never write a syntactically invalid s-expression to disk.** If a mutation produces unparseable output, return a structured error. The file on disk always contains valid, parseable code.

## Supported languages

Clojure (`.clj`, `.cljs`, `.cljc`, `.edn`), Common Lisp (`.lisp`, `.lsp`, `.cl`, `.asd`), Scheme (`.scm`, `.ss`, `.sld`), Emacs Lisp (`.el`), Racket (`.rkt`), Fennel (`.fnl`).

## Development focus

Currently working on Phase A (CLI). Implementation phases:
- **A.0** - Proof of concept: minimal `parinfer` subcommand
- **A.1** - Full CLI: all subcommands, parser, formatter, config
- **A.2** - Integration polish: SKILL.md, git hooks, editor plugins, distribution
