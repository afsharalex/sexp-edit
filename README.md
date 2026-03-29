# sexp-edit

Whenever I use LLMs with Scheme, Common Lisp, or Clojure, they do quite well -- but they inevitably need to reach for the Python tool to fix the parentheses they mucked up. This is a tool to help our LLM friends edit s-expressions more precisely.

The core insight: LLMs are actually good at *indentation* (which reflects nesting structure), they're just bad at *counting parentheses*. That's exactly what [Parinfer](https://shaunlebron.github.io/parinfer/) was built to fix -- infer the right parens from indentation. So we let the LLM focus on what it's good at and let the tool handle the delimiter bookkeeping.

## What it does

**Phase A (CLI):** A stateless Unix filter that runs Parinfer on s-expression code, plus validation, formatting, and tree dumping. Pipe your LLM's Lisp output through it and get balanced parens out the other end.

```bash
# Fix parens based on indentation
cat broken.clj | sexp-edit parinfer --mode indent > fixed.clj

# In-place
sexp-edit parinfer --mode indent -i src/core.clj

# Validate
sexp-edit validate src/core.clj

# Format
sexp-edit fmt src/core.clj

# CI check
sexp-edit check src/**/*.clj
```

**Phase B (MCP Server):** A stateful MCP server with tree-based structural editing -- Paredit-like operations addressed by node ID. The LLM says "replace node #7" or "wrap node #5 in a let" and the tool handles all the delimiter mechanics.

## Supported languages

Clojure/ClojureScript, Common Lisp, Scheme, Emacs Lisp, Racket, Fennel (and more via generic s-expr parser).

## Building

```bash
cargo build
```

## Status

Early development. See [docs/spec.md](docs/spec.md) for the full specification and [docs/phase-a-tracker.md](docs/phase-a-tracker.md) for implementation progress.
