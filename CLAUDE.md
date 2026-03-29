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
- `src/main.rs` - Entry point, CLI dispatch
- `src/cli.rs` - Clap arg definitions for all subcommands
- `src/parser.rs` - Generic s-expression parser (balanced delimiters, strings, comments, reader macros)
- `src/formatter.rs` - S-expression formatter (indentation, line width, delimiter stacking)
- `src/config.rs` - Config file loading (.sexp-edit.json, ~/.config, defaults)
- `src/language.rs` - Language detection and per-language parinfer options
- `src/parinfer_cmd.rs` - Parinfer subcommand
- `src/validate_cmd.rs` - Validate subcommand
- `src/fmt_cmd.rs` - Format subcommand
- `src/tree_cmd.rs` - Tree subcommand
- `src/check_cmd.rs` - Check subcommand
- `src/error.rs` - Error types and exit codes
- `src/output.rs` - JSON output types for parinfer
- `SKILL.md` - Claude Code skill file

## Build & run

```bash
cargo build
cargo test
make all          # fmt + clippy + test + build
```

## Dependencies

- `parinfer_rust` - Parinfer engine (git dep, not on crates.io)
- `clap` 4 - CLI argument parsing (derive)
- `serde` / `serde_json` - JSON serialization
- `tree-sitter` + language grammars (Phase B only, not yet added)

## CLI subcommands (Phase A)

- `sexp-edit parinfer` - Fix parens via Parinfer (stdin->stdout or in-place)
- `sexp-edit validate` - Parse and report diagnostics
- `sexp-edit fmt` - Format with idiomatic Lisp indentation
- `sexp-edit tree` - Dump annotated parse tree
- `sexp-edit check` - Combined validate + format check for CI
- `sexp-edit setup <tool>` - Generate integration config (claude-code, cursor, codex, gemini, aider, git-hook)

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

Phase A (CLI) is implemented (A.0 + A.1 + A.2 complete). Next up:
- **A.3** (optional) - Ambiguity detection and warnings
- **Phase B** - MCP server with tree-sitter and structural editing
