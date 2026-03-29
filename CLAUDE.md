# CLAUDE.md

## Project overview

**sexp-edit** is a Rust CLI tool and MCP server for structure-aware s-expression editing, designed primarily to help LLM agents produce correctly balanced Lisp code. The core mechanism is Parinfer: infer correct delimiters from indentation.

## Architecture

- Single Rust binary with two modes: CLI subcommands and `--mcp` server
- CLI is a Unix-philosophy filter: stdin/stdout, files, exit codes. No state, no daemon.
- `--mcp` starts a JSON-RPC over stdio MCP server with `sexp_write` and `sexp_validate` tools (structural editing tools coming next).
- Shared core library: Parinfer engine, s-expr parser, formatter, validation layer, language registry.

## Key files

- `src/main.rs` - Entry point, CLI dispatch, MCP server startup
- `src/cli.rs` - Clap arg definitions for all subcommands
- `src/mcp_server.rs` - MCP server (rmcp-based, sexp_write + sexp_validate tools)
- `src/parser.rs` - Generic s-expression parser (balanced delimiters, strings, comments, reader macros)
- `src/formatter.rs` - S-expression formatter (indentation, line width, delimiter stacking)
- `src/config.rs` - Config file loading (.sexp-edit.json, ~/.config, defaults)
- `src/language.rs` - Language detection and per-language parinfer options
- `src/parinfer_cmd.rs` - Parinfer subcommand
- `src/validate_cmd.rs` - Validate subcommand
- `src/fmt_cmd.rs` - Format subcommand
- `src/tree_cmd.rs` - Tree subcommand
- `src/check_cmd.rs` - Check subcommand
- `src/setup_cmd.rs` - Setup subcommand (generates integration config for LLM tools/editors)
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
- `rmcp` 1 - MCP server SDK (server, macros, transport-io)
- `schemars` 1 - JSON schema generation for MCP tool parameters
- `tokio` 1 - Async runtime for MCP server

## Commands

- `sexp-edit parinfer` - Fix parens via Parinfer (stdin->stdout or in-place)
- `sexp-edit validate` - Parse and report diagnostics
- `sexp-edit fmt` - Format with idiomatic Lisp indentation
- `sexp-edit tree` - Dump annotated parse tree
- `sexp-edit check` - Combined validate + format check for CI
- `sexp-edit setup <tool>` - Generate integration config (claude-code, cursor, codex, gemini, aider, neovim, emacs, vscode, git-hook)
- `sexp-edit --mcp` - Start MCP server (JSON-RPC over stdio)

## MCP tools

**Stateless:**
- `sexp_write` - Write an s-expression file with Parinfer paren correction
- `sexp_validate` - Parse and validate s-expression text or files

**Structural editing (requires sexp_open first):**
- `sexp_open` - Open a file, parse it, return annotated tree with node IDs
- `sexp_inspect` - Detailed info about a node by ID (type, text, span, children)
- `sexp_find` - Search tree by text content, node type, or subtree
- `sexp_replace` - Replace a subtree with new content (auto Parinfer fix)
- `sexp_insert` - Insert a new node as child of a list at a position
- `sexp_delete` - Remove a node and its children
- `sexp_wrap` - Wrap a node in a new form (Paredit wrap-around)
- `sexp_splice` - Remove delimiters, promote children into parent
- `sexp_slurp` - Expand a list to absorb an adjacent sibling
- `sexp_barf` - Shrink a list by ejecting a child
- `sexp_raise` - Replace a node's parent with the node itself
- `sexp_transpose` - Swap two sibling nodes
- `sexp_write_top_level` - Replace a top-level form by index
- `sexp_diff` - Show diff between on-disk and in-memory state
- `sexp_undo` - Undo the last mutation
- `sexp_redo` - Redo the last undone mutation
- `sexp_save` - Flush in-memory state to disk (validates first)
- `sexp_close` - Release file session state
- `sexp_eval` - Evaluate an expression by piping to a REPL command

## Exit codes

- 0: Success
- 1: Validation/formatting issues found
- 2: Unrecoverable parse error
- 3: File I/O error

## Core invariant

**The tool must never write a syntactically invalid s-expression to disk.** If a mutation produces unparseable output, return a structured error. The file on disk always contains valid, parseable code.

## Supported languages

Clojure (`.clj`, `.cljs`, `.cljc`, `.edn`), Common Lisp (`.lisp`, `.lsp`, `.cl`, `.asd`), Scheme (`.scm`, `.ss`, `.sld`), Emacs Lisp (`.el`), Racket (`.rkt`), Fennel (`.fnl`).

## What's next

- Tree-sitter integration for incremental parsing and language-specific node types
- Multi-language tree-sitter grammars
- Macro/special form indentation rules
