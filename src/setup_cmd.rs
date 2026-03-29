use std::fs;
use std::path::Path;

use crate::cli::SetupArgs;
use crate::error::{AppError, EXIT_SUCCESS};

const UNIVERSAL_INSTRUCTIONS: &str = r#"## sexp-edit: S-Expression Editing

Use `sexp-edit` whenever you write or edit Lisp family files
(.clj, .cljs, .cljc, .edn, .lisp, .lsp, .cl, .el, .scm, .ss, .rkt, .fnl).

### After writing or editing an s-expression file

ALWAYS run parinfer to fix parentheses:

    sexp-edit parinfer --mode indent -i <filepath>

### If parinfer reports an error

Inspect the tree to understand the structure, then retry your edit:

    sexp-edit tree <filepath>

### Validate the result

    sexp-edit validate <filepath>

### Format idiomatically

    sexp-edit fmt <filepath>

### Key principle

Focus on correct INDENTATION when writing s-expressions. Closing parentheses
will be automatically inferred from your indentation. You may emit approximate
or missing closing delimiters -- sexp-edit will correct them. Your indentation
MUST accurately reflect the intended nesting structure."#;

const MCP_CONFIG: &str = r#"
# MCP server configuration
# sexp-edit also runs as an MCP server for structured editing.
# Add to your MCP config to enable sexp_write and sexp_validate tools:
#
# {
#   "mcpServers": {
#     "sexp-edit": {
#       "command": "sexp-edit",
#       "args": ["--mcp"]
#     }
#   }
# }"#;

pub fn run(args: &SetupArgs) -> Result<i32, AppError> {
    match args.target.as_str() {
        "claude-code" => print_claude_code(),
        "cursor" => print_cursor(),
        "codex" => print_codex(),
        "gemini" => print_gemini(),
        "aider" => print_aider(),
        "neovim" | "nvim" => print_neovim(),
        "emacs" => print_emacs(),
        "vscode" | "vs-code" => print_vscode(),
        "git-hook" => install_git_hook(args.install)?,
        _ => {
            return Err(AppError::InvalidArgs(format!(
                "Unknown setup target '{}'. Available targets:\n\n\
                 LLM tools:  claude-code, cursor, codex, gemini, aider\n\
                 Editors:    neovim (nvim), emacs, vscode (vs-code)\n\
                 Other:      git-hook",
                args.target
            )));
        }
    }
    Ok(EXIT_SUCCESS)
}

fn print_claude_code() {
    println!("# Add the following to your project's CLAUDE.md:\n");
    println!("{}", UNIVERSAL_INSTRUCTIONS);
    println!();
    println!("---");
    println!("# Or add a hook to .claude/settings.json to auto-run on Lisp files:");
    println!(
        r#"
{{
  "hooks": {{
    "PostToolUse": [
      {{
        "matcher": "Write|Edit",
        "command": "bash -c 'case \"$FILEPATH\" in *.clj|*.cljs|*.cljc|*.edn|*.lisp|*.lsp|*.cl|*.el|*.scm|*.ss|*.rkt|*.fnl) sexp-edit parinfer --mode indent -i \"$FILEPATH\" ;; esac'"
      }}
    ]
  }}
}}

# MCP server (recommended for structured editing via tool calls)
# Add to .claude/mcp.json (project) or ~/.claude/mcp.json (global):

{{
  "mcpServers": {{
    "sexp-edit": {{
      "command": "sexp-edit",
      "args": ["--mcp"]
    }}
  }}
}}"#
    );
}

fn print_cursor() {
    println!("# Add the following to .cursorrules in your project root:\n");
    println!("{}", UNIVERSAL_INSTRUCTIONS);
    println!("{}", MCP_CONFIG);
}

fn print_codex() {
    println!("# Add the following to AGENTS.md in your project root:\n");
    println!("{}", UNIVERSAL_INSTRUCTIONS);
    println!("{}", MCP_CONFIG);
}

fn print_gemini() {
    println!("# Add the following to .gemini/style-guide.md in your project root:\n");
    println!("{}", UNIVERSAL_INSTRUCTIONS);
    println!("{}", MCP_CONFIG);
}

fn print_aider() {
    println!("# Add the following to .aider.conf.yml in your project root:\n");
    println!("read: CONVENTIONS.md\n");
    println!("# Then create CONVENTIONS.md with:\n");
    println!("{}", UNIVERSAL_INSTRUCTIONS);
    println!("{}", MCP_CONFIG);
}

fn print_neovim() {
    println!(
        r#"# Neovim integration for sexp-edit
# =================================

# Option 1: Auto-fix on save (recommended)
# Add to ~/.config/nvim/init.lua or ~/.config/nvim/after/ftplugin/clojure.lua:

vim.api.nvim_create_autocmd("BufWritePost", {{
  pattern = {{ "*.clj", "*.cljs", "*.cljc", "*.edn", "*.lisp", "*.lsp", "*.cl",
               "*.el", "*.scm", "*.ss", "*.rkt", "*.fnl" }},
  callback = function()
    local filepath = vim.fn.expand("%:p")
    vim.fn.system({{ "sexp-edit", "parinfer", "--mode", "indent", "-i", filepath }})
    vim.cmd("edit!")  -- reload buffer after external modification
  end,
}})

# Option 2: Use as formatprg (format with gq)
# Add to ~/.config/nvim/after/ftplugin/clojure.lua (or per-language):

vim.bo.formatprg = "sexp-edit fmt --stdout"

# Option 3: Both — auto-fix parens on save, manual format with gq
# Combine Options 1 and 2 above."#
    );
}

fn print_emacs() {
    println!(
        r#";; Emacs integration for sexp-edit
;; ================================

;; Option 1: Auto-fix on save
;; Add to your init.el or .emacs:

(defun sexp-edit-parinfer-on-save ()
  "Run sexp-edit parinfer on the current file after saving."
  (when (and buffer-file-name
             (string-match-p "\\.\\(clj[sc]?\\|edn\\|lisp\\|lsp\\|cl\\|el\\|scm\\|ss\\|rkt\\|fnl\\)$"
                             buffer-file-name))
    (let ((file buffer-file-name))
      (call-process "sexp-edit" nil nil nil
                    "parinfer" "--mode" "indent" "-i" file)
      (revert-buffer t t t))))

(add-hook 'after-save-hook #'sexp-edit-parinfer-on-save)

;; Option 2: Format buffer command
;; M-x sexp-edit-fmt to format the current buffer:

(defun sexp-edit-fmt ()
  "Format the current buffer with sexp-edit fmt."
  (interactive)
  (let ((file buffer-file-name))
    (when file
      (save-buffer)
      (call-process "sexp-edit" nil nil nil "fmt" file)
      (revert-buffer t t t))))

;; Option 3: Validate command
;; M-x sexp-edit-validate to check the current file:

(defun sexp-edit-validate ()
  "Validate the current buffer with sexp-edit."
  (interactive)
  (let ((output (shell-command-to-string
                 (format "sexp-edit validate %s" (shell-quote-argument buffer-file-name)))))
    (message "%s" (string-trim output))))

;; Optional: bind to keys
;; (define-key lisp-mode-map (kbd "C-c f") #'sexp-edit-fmt)
;; (define-key lisp-mode-map (kbd "C-c v") #'sexp-edit-validate)"#
    );
}

fn print_vscode() {
    println!(
        r#"// VS Code / Cursor / Windsurf integration for sexp-edit
// =====================================================
//
// Option 1: Run on Save (recommended)
// Install the "Run on Save" extension (emeraldwalk.runonsave),
// then add to .vscode/settings.json:

{{
  "emeraldwalk.runonsave": {{
    "commands": [
      {{
        "match": "\\.(clj|cljs|cljc|edn|lisp|lsp|cl|el|scm|ss|rkt|fnl)$",
        "cmd": "sexp-edit parinfer --mode indent -i ${{file}}"
      }}
    ]
  }}
}}

// Option 2: As a task (manual trigger)
// Add to .vscode/tasks.json:

{{
  "version": "2.0.0",
  "tasks": [
    {{
      "label": "sexp-edit: fix parens",
      "type": "shell",
      "command": "sexp-edit parinfer --mode indent -i ${{file}}",
      "problemMatcher": []
    }},
    {{
      "label": "sexp-edit: format",
      "type": "shell",
      "command": "sexp-edit fmt ${{file}}",
      "problemMatcher": []
    }},
    {{
      "label": "sexp-edit: validate",
      "type": "shell",
      "command": "sexp-edit validate ${{file}}",
      "problemMatcher": []
    }}
  ]
}}

// Then run tasks with Ctrl+Shift+P > "Tasks: Run Task""#
    );
}

fn install_git_hook(install: bool) -> Result<(), AppError> {
    let hook_content = format!(
        r#"#!/bin/sh
# sexp-edit pre-commit hook
# Ensures all staged Lisp files have balanced parens and canonical formatting.

staged_lisp=$(git diff --cached --name-only --diff-filter=ACM | grep -E '\.({})$')

if [ -n "$staged_lisp" ]; then
  echo "$staged_lisp" | xargs sexp-edit check
  if [ $? -ne 0 ]; then
    echo ""
    echo "sexp-edit: Fix paren/formatting issues before committing."
    echo "Run: sexp-edit parinfer --mode indent -i <file>"
    echo "     sexp-edit fmt <file>"
    exit 1
  fi
fi
"#,
        "clj|cljs|cljc|edn|lisp|lsp|cl|el|scm|ss|rkt|fnl"
    );

    if install {
        let hooks_dir = Path::new(".git/hooks");
        if !hooks_dir.exists() {
            return Err(AppError::InvalidArgs(
                "Not in a git repository (no .git/hooks directory found)".to_string(),
            ));
        }
        let hook_path = hooks_dir.join("pre-commit");
        if hook_path.exists() {
            eprintln!(
                "sexp-edit: {} already exists — printing hook to stdout instead.",
                hook_path.display()
            );
            eprintln!("Append or merge manually.\n");
            println!("{}", hook_content);
        } else {
            fs::write(&hook_path, &hook_content).map_err(|e| AppError::IoError {
                path: Some(hook_path.clone()),
                source: e,
            })?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let perms = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(&hook_path, perms).map_err(|e| AppError::IoError {
                    path: Some(hook_path.clone()),
                    source: e,
                })?;
            }
            eprintln!(
                "sexp-edit: Installed pre-commit hook at {}",
                hook_path.display()
            );
        }
    } else {
        println!("{}", hook_content);
        println!("# To install automatically, run:");
        println!("#   sexp-edit setup git-hook --install");
    }

    Ok(())
}
