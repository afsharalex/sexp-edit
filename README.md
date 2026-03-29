# sexp-edit

Whenever I use LLMs with Scheme, Common Lisp, or Clojure, they do quite well -- but they inevitably need to reach for the Python tool to fix the parentheses they mucked up. This is a tool to help our LLM friends edit s-expressions more precisely.

The core insight: LLMs are actually good at *indentation* (which reflects nesting structure), they're just bad at *counting parentheses*. That's exactly what [Parinfer](https://shaunlebron.github.io/parinfer/) was built to fix -- infer the right parens from indentation. So we let the LLM focus on what it's good at and let the tool handle the delimiter bookkeeping.

## Supported languages

Clojure/ClojureScript (`.clj`, `.cljs`, `.cljc`, `.edn`), Common Lisp (`.lisp`, `.lsp`, `.cl`, `.asd`), Scheme (`.scm`, `.ss`, `.sld`), Emacs Lisp (`.el`), Racket (`.rkt`), Fennel (`.fnl`).

Language is auto-detected from file extensions, or can be specified with `--language`.

## Installation

```bash
# From source
git clone <repo-url>
cd sexp-edit
cargo build --release
cp target/release/sexp-edit ~/.local/bin/  # or wherever you keep binaries
```

## Quick start

```bash
# Fix parens in a file (the main thing)
sexp-edit parinfer --mode indent -i src/core.clj

# Set up your LLM tool or editor
sexp-edit setup claude-code    # or: cursor, codex, gemini, aider
sexp-edit setup neovim         # or: emacs, vscode
sexp-edit setup git-hook --install
```

## Commands

### `parinfer` -- fix parentheses

The workhorse. Runs [Parinfer](https://shaunlebron.github.io/parinfer/) on s-expression source code. In indent mode (the default), it treats your indentation as the source of truth and infers the correct closing delimiters.

```bash
# Pipe mode (stdin -> stdout)
cat broken.clj | sexp-edit parinfer --mode indent > fixed.clj

# In-place editing
sexp-edit parinfer --mode indent -i src/core.clj

# Multiple files
sexp-edit parinfer --mode indent -i src/**/*.clj

# JSON output with correction details
sexp-edit parinfer --mode indent --json < src/core.clj

# CI mode: exit 1 if any changes were needed
sexp-edit parinfer --mode indent --fail-on-change src/core.clj
```

**Modes:**

| Mode | When to use |
|------|-------------|
| `indent` (default) | After the LLM writes code -- indentation controls, parens are inferred |
| `paren` | When parens are known-correct -- indentation is corrected to match |
| `smart` | Incremental edits with change tracking |

### `validate` -- check for errors

Parses a file and reports diagnostics without modifying anything.

```bash
sexp-edit validate src/core.clj
# src/core.clj: OK (12 forms, 0 errors)

sexp-edit validate broken.clj
# broken.clj:5:1: error: Unmatched opening '('

# JSON diagnostics
sexp-edit validate --json src/core.clj

# Quiet mode (exit code only, no output)
sexp-edit validate --quiet src/core.clj
```

### `fmt` -- format idiomatically

Formats s-expression code with idiomatic Lisp indentation: 2-space indent, closing delimiters stacked on the last child's line, blank lines between top-level forms.

```bash
# In-place (default for file args)
sexp-edit fmt src/core.clj

# To stdout
sexp-edit fmt --stdout src/core.clj

# Stdin -> stdout
cat src/core.clj | sexp-edit fmt

# CI mode: exit 1 if formatting would change the file
sexp-edit fmt --check src/core.clj

# Custom settings
sexp-edit fmt --indent 4 --max-width 100 src/core.clj
```

Formatting can also be configured via `.sexp-edit.json` in your project root:

```json
{
  "indent_width": 2,
  "max_line_width": 80,
  "trailing_newline": true,
  "blank_lines_between_top_level": 1,
  "one_line_threshold": 40
}
```

Config is loaded from (highest priority first): `--config` flag, `.sexp-edit.json` in the project root, `~/.config/sexp-edit/config.json`, built-in defaults.

### `tree` -- inspect the parse tree

Dumps the annotated s-expression tree. Useful for debugging and for LLMs to understand file structure.

```bash
sexp-edit tree src/core.clj
# file [1:1-8:32] (25 nodes)
# ├── list (ns ...) [1:1-2:18]
# │   ├── symbol ns [1:2-1:4]
# │   └── symbol myapp.core [1:5-1:15]
# └── list (defn ...) [4:1-8:32]
#     ├── symbol defn [4:2-4:6]
#     ├── symbol greet [4:7-4:12]
#     └── ...

# With node IDs (for structural editing reference)
sexp-edit tree --node-ids src/core.clj

# Limit depth
sexp-edit tree --depth 2 src/core.clj

# JSON output
sexp-edit tree --json src/core.clj
```

### `check` -- CI validation

Combined validate + format check. Exits 0 if all files parse correctly *and* are formatted canonically. Designed for CI pipelines.

```bash
sexp-edit check src/**/*.clj
# sexp-edit: 5 files checked, all OK

sexp-edit check src/**/*.clj
# src/core.clj: needs formatting
# sexp-edit: 1 file(s) need formatting
```

### `setup` -- integrate with your tools

Generates integration config for LLM coding tools, editors, and git hooks. Prints to stdout with instructions on where to put it.

```bash
# LLM tools
sexp-edit setup claude-code   # CLAUDE.md instructions + optional hook
sexp-edit setup cursor        # .cursorrules snippet
sexp-edit setup codex         # AGENTS.md snippet
sexp-edit setup gemini        # .gemini/style-guide.md snippet
sexp-edit setup aider         # CONVENTIONS.md snippet

# Editors
sexp-edit setup neovim        # BufWritePost autocmd + formatprg
sexp-edit setup emacs         # after-save-hook + interactive commands
sexp-edit setup vscode        # Run on Save config + tasks.json

# Git
sexp-edit setup git-hook              # print pre-commit hook to stdout
sexp-edit setup git-hook --install    # write it to .git/hooks/pre-commit
```

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Validation/formatting issues found (or changes detected with `--fail-on-change` / `--check`) |
| 2 | Unrecoverable parse error |
| 3 | File I/O error |

## How it works

The LLM writes Lisp code with correct indentation but possibly wrong parentheses. `sexp-edit parinfer --mode indent` reads that indentation and infers what the closing delimiters should be. The file on disk always ends up with balanced, correct s-expressions.

## MCP server

sexp-edit also runs as an MCP server for direct integration with LLM coding tools. Start it with:

```bash
sexp-edit --mcp
```

This exposes `sexp_write` (write files with Parinfer correction) and `sexp_validate` (parse and check files) as MCP tools over JSON-RPC on stdio. Configure it in your MCP client:

```json
{
  "mcpServers": {
    "sexp-edit": {
      "command": "sexp-edit",
      "args": ["--mcp"]
    }
  }
}
```

Tree-based structural editing operations (Paredit-like wrap, splice, slurp, barf addressed by node ID) are coming next.

## Development

```bash
cargo build
cargo test           # 102 tests
make all             # fmt + clippy + test + build
```

## License

[MIT](LICENSE)
