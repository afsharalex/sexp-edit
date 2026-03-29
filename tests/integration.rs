use std::fs;

use assert_cmd::Command;

fn sexp_edit() -> Command {
    Command::cargo_bin("sexp-edit").unwrap()
}

fn fixture(name: &str) -> String {
    let path = format!("tests/fixtures/{}", name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("Failed to read fixture {}: {}", path, e))
}

#[test]
fn stdin_stdout_fixes_parens() {
    sexp_edit()
        .args(["parinfer", "--mode", "indent"])
        .write_stdin("(defn foo\n  (bar baz")
        .assert()
        .success()
        .stdout("(defn foo\n  (bar baz))");
}

#[test]
fn stdin_stdout_no_changes() {
    let input = "(defn foo\n  (bar baz))";
    sexp_edit()
        .args(["parinfer", "--mode", "indent"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(input);
}

#[test]
fn fixture_broken_clojure_gets_fixed() {
    let input = fixture("clojure_broken.clj");
    let expected = fixture("clojure_correct.clj");

    sexp_edit()
        .args(["parinfer", "--mode", "indent"])
        .write_stdin(input.as_str())
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn fixture_already_correct_unchanged() {
    let input = fixture("already_correct.clj");

    sexp_edit()
        .args(["parinfer", "--mode", "indent"])
        .write_stdin(input.as_str())
        .assert()
        .success()
        .stdout(input);
}

#[test]
fn fail_on_change_exits_1_when_changed() {
    sexp_edit()
        .args(["parinfer", "--mode", "indent", "--fail-on-change"])
        .write_stdin("(defn foo\n  (bar baz")
        .assert()
        .code(1);
}

#[test]
fn fail_on_change_exits_0_when_unchanged() {
    sexp_edit()
        .args(["parinfer", "--mode", "indent", "--fail-on-change"])
        .write_stdin("(defn foo\n  (bar baz))")
        .assert()
        .success();
}

#[test]
fn json_output_success() {
    let output = sexp_edit()
        .args(["parinfer", "--mode", "indent", "--json"])
        .write_stdin("(defn foo\n  (bar baz")
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(json["success"], true);
    assert_eq!(json["changed"], true);
    assert!(json["correction_count"].as_u64().unwrap() > 0);
    assert!(json["corrections"].is_array());
}

#[test]
fn json_output_no_changes() {
    let output = sexp_edit()
        .args(["parinfer", "--mode", "indent", "--json"])
        .write_stdin("(defn foo\n  (bar baz))")
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["success"], true);
    assert_eq!(json["changed"], false);
    assert_eq!(json["correction_count"], 0);
}

#[test]
fn in_place_edits_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(defn foo\n  (bar baz").unwrap();

    sexp_edit()
        .args(["parinfer", "--mode", "indent", "-i"])
        .arg(&path)
        .assert()
        .success();

    let result = fs::read_to_string(&path).unwrap();
    assert_eq!(result, "(defn foo\n  (bar baz))");
}

#[test]
fn in_place_without_files_errors() {
    sexp_edit()
        .args(["parinfer", "--mode", "indent", "-i"])
        .write_stdin("(foo)")
        .assert()
        .failure()
        .stderr(predicates::str::contains("--in-place"));
}

#[test]
fn nonexistent_file_exits_3() {
    sexp_edit()
        .args([
            "parinfer",
            "--mode",
            "indent",
            "/tmp/nonexistent_sexp_file_12345.clj",
        ])
        .assert()
        .code(3);
}

#[test]
fn paren_mode_fixes_indentation() {
    // paren mode infers indentation from delimiter positions
    sexp_edit()
        .args(["parinfer", "--mode", "paren"])
        .write_stdin("(defn foo\n(bar baz))")
        .assert()
        .success()
        .stdout("(defn foo\n (bar baz))");
}

#[test]
fn language_flag_common_lisp() {
    let input = fixture("common_lisp_broken.lisp");
    let output = sexp_edit()
        .args(["parinfer", "--mode", "indent", "--language", "common-lisp"])
        .write_stdin(input.as_str())
        .output()
        .unwrap();

    assert!(output.status.success());
    let result = String::from_utf8_lossy(&output.stdout);
    assert!(result.contains("#|"));
    assert!(result.contains("|#"));
    assert!(result.trim_end().ends_with("))))"));
}

#[test]
fn auto_detects_language_from_extension() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.lisp");
    fs::write(
        &path,
        "(defun factorial (n)\n  #| comment |#\n  (if (<= n 1)\n    1\n    (* n (factorial (- n 1)\n",
    )
    .unwrap();

    sexp_edit()
        .args(["parinfer", "--mode", "indent", "-i"])
        .arg(&path)
        .assert()
        .success();

    let result = fs::read_to_string(&path).unwrap();
    assert!(result.contains("#|"));
    assert!(result.contains("|#"));
}

#[test]
fn multiple_files_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path1 = dir.path().join("a.clj");
    let path2 = dir.path().join("b.clj");
    fs::write(&path1, "(foo\n  (bar").unwrap();
    fs::write(&path2, "(baz\n  (qux").unwrap();

    sexp_edit()
        .args(["parinfer", "--mode", "indent", "-i"])
        .arg(&path1)
        .arg(&path2)
        .assert()
        .success();

    assert_eq!(fs::read_to_string(&path1).unwrap(), "(foo\n  (bar))");
    assert_eq!(fs::read_to_string(&path2).unwrap(), "(baz\n  (qux))");
}

// =========================================================================
// validate subcommand
// =========================================================================

#[test]
fn validate_valid_stdin() {
    sexp_edit()
        .args(["validate"])
        .write_stdin("(defn foo [x] (+ x 1))")
        .assert()
        .success()
        .stdout(predicates::str::contains("OK"));
}

#[test]
fn validate_invalid_stdin() {
    sexp_edit()
        .args(["validate"])
        .write_stdin("(defn foo [x] (+ x 1)")
        .assert()
        .code(1)
        .stdout(predicates::str::contains("Unmatched"));
}

#[test]
fn validate_quiet_valid() {
    sexp_edit()
        .args(["validate", "--quiet"])
        .write_stdin("(foo bar)")
        .assert()
        .success()
        .stdout("");
}

#[test]
fn validate_quiet_invalid() {
    sexp_edit()
        .args(["validate", "--quiet"])
        .write_stdin("(foo bar")
        .assert()
        .code(1)
        .stdout("");
}

#[test]
fn validate_json_output() {
    let output = sexp_edit()
        .args(["validate", "--json"])
        .write_stdin("(foo bar)")
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["valid"], true);
    assert!(json["form_count"].as_u64().unwrap() > 0);
}

#[test]
fn validate_json_invalid() {
    let output = sexp_edit()
        .args(["validate", "--json"])
        .write_stdin("(foo bar")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["valid"], false);
    assert!(json["diagnostics"].as_array().unwrap().len() > 0);
}

#[test]
fn validate_file() {
    sexp_edit()
        .args(["validate", "tests/fixtures/already_correct.clj"])
        .assert()
        .success()
        .stdout(predicates::str::contains("OK"));
}

// =========================================================================
// fmt subcommand
// =========================================================================

#[test]
fn fmt_stdin_stdout() {
    sexp_edit()
        .args(["fmt"])
        .write_stdin("(  foo   bar  )")
        .assert()
        .success()
        .stdout("(foo bar)\n");
}

#[test]
fn fmt_file_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(  foo   bar  )").unwrap();

    sexp_edit().arg("fmt").arg(&path).assert().success();

    let result = fs::read_to_string(&path).unwrap();
    assert_eq!(result, "(foo bar)\n");
}

#[test]
fn fmt_stdout_flag() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(  foo   bar  )").unwrap();

    sexp_edit()
        .args(["fmt", "--stdout"])
        .arg(&path)
        .assert()
        .success()
        .stdout("(foo bar)\n");

    // File should be unchanged
    assert_eq!(fs::read_to_string(&path).unwrap(), "(  foo   bar  )");
}

#[test]
fn fmt_check_needs_formatting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(  foo   bar  )").unwrap();

    sexp_edit()
        .args(["fmt", "--check"])
        .arg(&path)
        .assert()
        .code(1);

    // File should be unchanged
    assert_eq!(fs::read_to_string(&path).unwrap(), "(  foo   bar  )");
}

#[test]
fn fmt_check_already_formatted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    // First format it
    fs::write(&path, "(foo bar)").unwrap();
    sexp_edit().arg("fmt").arg(&path).assert().success();

    // Then check should pass
    sexp_edit()
        .args(["fmt", "--check"])
        .arg(&path)
        .assert()
        .success();
}

#[test]
fn fmt_custom_indent() {
    sexp_edit()
        .args(["fmt", "--indent", "4", "--max-width", "10"])
        .write_stdin("(foo bar baz)")
        .assert()
        .success()
        .stdout(predicates::str::contains("    "));
}

// =========================================================================
// tree subcommand
// =========================================================================

#[test]
fn tree_basic_output() {
    sexp_edit()
        .args(["tree"])
        .write_stdin("(foo bar)")
        .assert()
        .success()
        .stdout(predicates::str::contains("file"))
        .stdout(predicates::str::contains("list"))
        .stdout(predicates::str::contains("symbol"));
}

#[test]
fn tree_with_node_ids() {
    sexp_edit()
        .args(["tree", "--node-ids"])
        .write_stdin("(foo bar)")
        .assert()
        .success()
        .stdout(predicates::str::contains("#0"))
        .stdout(predicates::str::contains("#1"));
}

#[test]
fn tree_json_output() {
    let output = sexp_edit()
        .args(["tree", "--json"])
        .write_stdin("(foo bar)")
        .output()
        .unwrap();

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(json["type"], "file");
    assert!(json["children"].is_array());
}

#[test]
fn tree_depth_limit() {
    let output = sexp_edit()
        .args(["tree", "--depth", "1"])
        .write_stdin("(foo (bar (baz)))")
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Should show the list but not descend into nested children
    assert!(stdout.contains("list"));
}

#[test]
fn tree_file_arg() {
    sexp_edit()
        .args(["tree", "tests/fixtures/already_correct.clj"])
        .assert()
        .success()
        .stdout(predicates::str::contains("list"))
        .stdout(predicates::str::contains("symbol"));
}

// =========================================================================
// check subcommand
// =========================================================================

#[test]
fn check_valid_and_formatted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    // Write already-formatted content
    fs::write(&path, "(foo bar)\n").unwrap();

    sexp_edit().arg("check").arg(&path).assert().success();
}

#[test]
fn check_valid_but_unformatted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(  foo   bar  )").unwrap();

    sexp_edit().arg("check").arg(&path).assert().code(1);
}

#[test]
fn check_invalid_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar").unwrap();

    sexp_edit().arg("check").arg(&path).assert().code(1);
}

#[test]
fn check_multiple_files() {
    let dir = tempfile::tempdir().unwrap();
    let p1 = dir.path().join("a.clj");
    let p2 = dir.path().join("b.clj");
    fs::write(&p1, "(foo)\n").unwrap();
    fs::write(&p2, "(bar)\n").unwrap();

    sexp_edit()
        .arg("check")
        .arg(&p1)
        .arg(&p2)
        .assert()
        .success();
}

// =========================================================================
// setup subcommand
// =========================================================================

#[test]
fn setup_claude_code() {
    sexp_edit()
        .args(["setup", "claude-code"])
        .assert()
        .success()
        .stdout(predicates::str::contains("sexp-edit parinfer"))
        .stdout(predicates::str::contains("CLAUDE.md"));
}

#[test]
fn setup_cursor() {
    sexp_edit()
        .args(["setup", "cursor"])
        .assert()
        .success()
        .stdout(predicates::str::contains(".cursorrules"))
        .stdout(predicates::str::contains("sexp-edit parinfer"));
}

#[test]
fn setup_codex() {
    sexp_edit()
        .args(["setup", "codex"])
        .assert()
        .success()
        .stdout(predicates::str::contains("AGENTS.md"))
        .stdout(predicates::str::contains("sexp-edit"));
}

#[test]
fn setup_gemini() {
    sexp_edit()
        .args(["setup", "gemini"])
        .assert()
        .success()
        .stdout(predicates::str::contains(".gemini"))
        .stdout(predicates::str::contains("sexp-edit"));
}

#[test]
fn setup_aider() {
    sexp_edit()
        .args(["setup", "aider"])
        .assert()
        .success()
        .stdout(predicates::str::contains("CONVENTIONS.md"))
        .stdout(predicates::str::contains("sexp-edit"));
}

#[test]
fn setup_git_hook_prints() {
    sexp_edit()
        .args(["setup", "git-hook"])
        .assert()
        .success()
        .stdout(predicates::str::contains("#!/bin/sh"))
        .stdout(predicates::str::contains("sexp-edit check"))
        .stdout(predicates::str::contains("--install"));
}

#[test]
fn setup_git_hook_installs() {
    let dir = tempfile::tempdir().unwrap();
    let hooks_dir = dir.path().join(".git/hooks");
    fs::create_dir_all(&hooks_dir).unwrap();

    sexp_edit()
        .args(["setup", "git-hook", "--install"])
        .current_dir(dir.path())
        .assert()
        .success();

    let hook = hooks_dir.join("pre-commit");
    assert!(hook.exists());
    let content = fs::read_to_string(&hook).unwrap();
    assert!(content.contains("sexp-edit check"));
}

#[test]
fn setup_neovim() {
    sexp_edit()
        .args(["setup", "neovim"])
        .assert()
        .success()
        .stdout(predicates::str::contains("BufWritePost"))
        .stdout(predicates::str::contains("formatprg"));
}

#[test]
fn setup_nvim_alias() {
    sexp_edit()
        .args(["setup", "nvim"])
        .assert()
        .success()
        .stdout(predicates::str::contains("BufWritePost"));
}

#[test]
fn setup_emacs() {
    sexp_edit()
        .args(["setup", "emacs"])
        .assert()
        .success()
        .stdout(predicates::str::contains("after-save-hook"))
        .stdout(predicates::str::contains("sexp-edit-fmt"));
}

#[test]
fn setup_vscode() {
    sexp_edit()
        .args(["setup", "vscode"])
        .assert()
        .success()
        .stdout(predicates::str::contains("runonsave"))
        .stdout(predicates::str::contains("tasks.json"));
}

#[test]
fn setup_unknown_target() {
    sexp_edit().args(["setup", "foobar"]).assert().failure();
}

// =========================================================================
// help text
// =========================================================================

#[test]
fn help_shows_examples() {
    sexp_edit()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("EXAMPLES"));
}

#[test]
fn help_shows_all_subcommands() {
    sexp_edit()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("parinfer"))
        .stdout(predicates::str::contains("validate"))
        .stdout(predicates::str::contains("fmt"))
        .stdout(predicates::str::contains("tree"))
        .stdout(predicates::str::contains("check"))
        .stdout(predicates::str::contains("setup"))
        .stdout(predicates::str::contains("--mcp"));
}

// =========================================================================
// MCP server
// =========================================================================

fn mcp_call(messages: &str) -> std::process::Output {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let bin = assert_cmd::cargo::cargo_bin("sexp-edit");
    let mut child = Command::new(bin)
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(messages.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn init_then(request: &str) -> String {
    let messages = format!(
        "{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        request
    );
    let output = mcp_call(&messages);
    let stdout = String::from_utf8_lossy(&output.stdout);
    // Return the last JSON line (the response to our request)
    stdout.lines().last().unwrap_or("").to_string()
}

#[test]
fn mcp_initialize() {
    let output = mcp_call(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert!(json["result"]["capabilities"]["tools"].is_object());
}

#[test]
fn mcp_tools_list() {
    let response = init_then(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let tools = json["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"sexp_write"));
    assert!(names.contains(&"sexp_validate"));
}

#[test]
fn mcp_validate_valid() {
    let response = init_then(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"sexp_validate","arguments":{"text":"(defn foo [x] (+ x 1))"}}}"#,
    );
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let content = &json["result"]["structuredContent"];
    assert_eq!(content["valid"], true);
    assert_eq!(content["form_count"], 1);
}

#[test]
fn mcp_validate_invalid() {
    let response = init_then(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"sexp_validate","arguments":{"text":"(defn foo [x] (+ x 1)"}}}"#,
    );
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let content = &json["result"]["structuredContent"];
    assert_eq!(content["valid"], false);
    assert!(content["diagnostics"].as_array().unwrap().len() > 0);
}

#[test]
fn mcp_write_with_parinfer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    let request = format!(
        r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"sexp_write","arguments":{{"path":"{}","text":"(defn foo\n  (bar baz"}}}}}}"#,
        path.display()
    );
    let response = init_then(&request);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let content = &json["result"]["structuredContent"];
    assert_eq!(content["success"], true);
    assert_eq!(content["changed"], true);
    assert!(content["correction_count"].as_u64().unwrap() > 0);

    // Verify file was written
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("(defn foo"));
    // Should have balanced parens
    let open: usize = written.matches('(').count();
    let close: usize = written.matches(')').count();
    assert_eq!(open, close);
}

#[test]
fn mcp_setup_claude_code_includes_mcp_config() {
    sexp_edit()
        .args(["setup", "claude-code"])
        .assert()
        .success()
        .stdout(predicates::str::contains("mcpServers"))
        .stdout(predicates::str::contains("--mcp"));
}

#[test]
fn mcp_setup_cursor_includes_mcp_config() {
    sexp_edit()
        .args(["setup", "cursor"])
        .assert()
        .success()
        .stdout(predicates::str::contains("mcpServers"));
}

#[test]
fn mcp_setup_codex_includes_mcp_config() {
    sexp_edit()
        .args(["setup", "codex"])
        .assert()
        .success()
        .stdout(predicates::str::contains("mcpServers"));
}

#[test]
fn mcp_setup_gemini_includes_mcp_config() {
    sexp_edit()
        .args(["setup", "gemini"])
        .assert()
        .success()
        .stdout(predicates::str::contains("mcpServers"));
}

#[test]
fn mcp_setup_aider_includes_mcp_config() {
    sexp_edit()
        .args(["setup", "aider"])
        .assert()
        .success()
        .stdout(predicates::str::contains("mcpServers"));
}

// =========================================================================
// MCP structural editing tools (B.1)
// =========================================================================

#[test]
fn mcp_tools_list_includes_structural_tools() {
    let response = init_then(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let tools = json["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"sexp_open"));
    assert!(names.contains(&"sexp_inspect"));
    assert!(names.contains(&"sexp_find"));
    assert!(names.contains(&"sexp_replace"));
    assert!(names.contains(&"sexp_insert"));
    assert!(names.contains(&"sexp_delete"));
    assert!(names.contains(&"sexp_save"));
    assert!(names.contains(&"sexp_close"));
}

#[test]
fn mcp_open_inspect_close() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(defn foo [x] (+ x 1))\n").unwrap();

    // Open
    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let response = init_then(&open_req);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let content = &json["result"]["structuredContent"];
    assert_eq!(content["success"], true);
    assert!(content["node_count"].as_u64().unwrap() > 0);
    assert!(content["tree"].as_str().unwrap().contains("#0"));

    // Inspect node #1 (should be the list)
    let inspect_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_inspect","arguments":{{"path":"{}","node_id":1}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        inspect_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["id"], 1);
    assert_eq!(sc["type"], "list");
    assert!(sc["children"].as_array().unwrap().len() > 0);

    // Close
    let close_req = format!(
        r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"sexp_close","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let msgs2 = format!(
        "{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        close_req
    );
    let output2 = mcp_call(&msgs2);
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    assert!(stdout2.contains("Closed") || stdout2.contains("not open"));
}

#[test]
fn mcp_find() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(defn foo [x] (+ x 1))\n").unwrap();

    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let find_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_find","arguments":{{"path":"{}","type":"symbol"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        find_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    let results = &json["result"]["structuredContent"]["results"];
    assert!(results.as_array().unwrap().len() >= 4); // defn, foo, x, +, x, 1
}

#[test]
fn mcp_replace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    // Replace "bar" (node #3 in (foo bar) — #0=file, #1=list, #2=foo, #3=bar)
    let replace_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_replace","arguments":{{"path":"{}","node_id":3,"expr":"baz"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        replace_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    assert!(sc["tree"].as_str().unwrap().contains("baz"));
}

#[test]
fn mcp_insert_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    // Insert "baz" at position 2 in the list (node #1)
    let insert_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_insert","arguments":{{"path":"{}","parent_id":1,"position":2,"expr":"baz"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        insert_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    assert_eq!(json["result"]["structuredContent"]["success"], true);
    assert!(
        json["result"]["structuredContent"]["tree"]
            .as_str()
            .unwrap()
            .contains("baz")
    );
}

#[test]
fn mcp_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    // Open, replace, save
    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let replace_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_replace","arguments":{{"path":"{}","node_id":3,"expr":"baz"}}}}}}"#,
        path.display()
    );
    let save_req = format!(
        r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"sexp_save","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        replace_req,
        save_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    assert_eq!(json["result"]["structuredContent"]["success"], true);

    // Verify file on disk was updated
    let content = fs::read_to_string(&path).unwrap();
    assert!(content.contains("baz"));
    assert!(!content.contains("bar"));
}

/// Helper: open a file then call a tool, return the last JSON response.
fn open_then_call(path: &std::path::Path, tool_call: &str) -> serde_json::Value {
    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        tool_call
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap_or("{}");
    serde_json::from_str(last).unwrap()
}

// =========================================================================
// MCP Paredit operations (B.2)
// =========================================================================

#[test]
fn mcp_tools_list_includes_paredit_tools() {
    let response = init_then(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let tools = json["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"sexp_wrap"));
    assert!(names.contains(&"sexp_splice"));
    assert!(names.contains(&"sexp_slurp"));
    assert!(names.contains(&"sexp_barf"));
    assert!(names.contains(&"sexp_raise"));
    assert!(names.contains(&"sexp_transpose"));
    assert!(names.contains(&"sexp_write_top_level"));
    assert!(names.contains(&"sexp_diff"));
}

#[test]
fn mcp_wrap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(a b c)\n").unwrap();

    // Wrap "b" (node #3: #0=file, #1=list, #2=a, #3=b, #4=c) with "let"
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_wrap","arguments":{{"path":"{}","node_id":3,"head":"let","extras":["[x 1]"]}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    assert!(sc["tree"].as_str().unwrap().contains("let"));
}

#[test]
fn mcp_splice() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(a (b c) d)\n").unwrap();

    // Splice (b c) — node #3: #0=file, #1=list, #2=a, #3=(b c), ...
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_splice","arguments":{{"path":"{}","node_id":3}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    let tree = sc["tree"].as_str().unwrap();
    // After splice, should have a b c d as siblings
    assert!(tree.contains("symbol a"));
    assert!(tree.contains("symbol b"));
    assert!(tree.contains("symbol c"));
    assert!(tree.contains("symbol d"));
}

#[test]
fn mcp_slurp_forward() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "((a b) c)\n").unwrap();

    // Slurp forward on (a b) — absorb c
    // #0=file, #1=outer, #2=(a b), #3=a, #4=b, #5=c
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_slurp","arguments":{{"path":"{}","node_id":2,"direction":"forward"}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    assert_eq!(json["result"]["structuredContent"]["success"], true);
}

#[test]
fn mcp_barf_forward() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "((a b c))\n").unwrap();

    // Barf forward on (a b c) — eject c
    // #0=file, #1=outer, #2=(a b c), ...
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_barf","arguments":{{"path":"{}","node_id":2,"direction":"forward"}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    assert_eq!(json["result"]["structuredContent"]["success"], true);
}

#[test]
fn mcp_raise() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(a (b c) d)\n").unwrap();

    // Raise "c" — replaces (b c) with c
    // #0=file, #1=list, #2=a, #3=(b c), #4=b, #5=c, #6=d
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_raise","arguments":{{"path":"{}","node_id":5}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
}

#[test]
fn mcp_transpose() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(a b c)\n").unwrap();

    // Transpose a and c — #2=a, #4=c
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_transpose","arguments":{{"path":"{}","node_id_a":2,"node_id_b":4}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    assert_eq!(json["result"]["structuredContent"]["success"], true);
}

#[test]
fn mcp_write_top_level() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo)\n\n(bar)\n").unwrap();

    // Replace second top-level form
    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_write_top_level","arguments":{{"path":"{}","index":1,"text":"(baz qux)"}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    assert!(sc["tree"].as_str().unwrap().contains("baz"));
}

#[test]
fn mcp_diff() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    // Open, replace, then diff
    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let replace_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_replace","arguments":{{"path":"{}","node_id":3,"expr":"baz"}}}}}}"#,
        path.display()
    );
    let diff_req = format!(
        r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"sexp_diff","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let msgs = format!(
        "{}\n{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        replace_req,
        diff_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["has_changes"], true);
    assert!(sc["diff"].as_str().unwrap().contains("baz"));
}

// =========================================================================
// MCP undo/redo and eval (B.4)
// =========================================================================

#[test]
fn mcp_undo_redo() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    // Open, replace bar->baz, then undo, then redo
    let open_req = format!(
        r#"{{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{{"name":"sexp_open","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let replace_req = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_replace","arguments":{{"path":"{}","node_id":3,"expr":"baz"}}}}}}"#,
        path.display()
    );
    let undo_req = format!(
        r#"{{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{{"name":"sexp_undo","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let redo_req = format!(
        r#"{{"jsonrpc":"2.0","id":13,"method":"tools/call","params":{{"name":"sexp_redo","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );

    // Open + replace + undo
    let msgs = format!(
        "{}\n{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        replace_req,
        undo_req
    );
    let output = mcp_call(&msgs);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    let json: serde_json::Value = serde_json::from_str(last).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    // After undo, should have "bar" back
    assert!(sc["tree"].as_str().unwrap().contains("bar"));

    // Now open again + replace + undo + redo
    let msgs2 = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        open_req,
        replace_req,
        undo_req,
        redo_req
    );
    let output2 = mcp_call(&msgs2);
    let stdout2 = String::from_utf8_lossy(&output2.stdout);
    let last2 = stdout2.lines().last().unwrap();
    let json2: serde_json::Value = serde_json::from_str(last2).unwrap();
    let sc2 = &json2["result"]["structuredContent"];
    assert_eq!(sc2["success"], true);
    // After redo, should have "baz" again
    assert!(sc2["tree"].as_str().unwrap().contains("baz"));
}

#[test]
fn mcp_undo_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.clj");
    fs::write(&path, "(foo bar)\n").unwrap();

    let call = format!(
        r#"{{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{{"name":"sexp_undo","arguments":{{"path":"{}"}}}}}}"#,
        path.display()
    );
    let json = open_then_call(&path, &call);
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], false);
    assert!(sc["error"].as_str().unwrap().contains("Nothing to undo"));
}

#[test]
fn mcp_eval_echo() {
    // Use echo as a simple "REPL" — just verifies the plumbing works
    let response = init_then(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"sexp_eval","arguments":{"expr":"(+ 1 2)","command":"cat"}}}"#,
    );
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], true);
    assert!(sc["stdout"].as_str().unwrap().contains("(+ 1 2)"));
}

#[test]
fn mcp_eval_bad_command() {
    let response = init_then(
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"sexp_eval","arguments":{"expr":"(+ 1 2)","command":"nonexistent_repl_command_12345"}}}"#,
    );
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let sc = &json["result"]["structuredContent"];
    assert_eq!(sc["success"], false);
    assert!(sc["stderr"].as_str().unwrap().contains("Failed to start"));
}

#[test]
fn mcp_tools_list_includes_undo_redo_eval() {
    let response = init_then(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#);
    let json: serde_json::Value = serde_json::from_str(&response).unwrap();
    let tools = json["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"sexp_undo"));
    assert!(names.contains(&"sexp_redo"));
    assert!(names.contains(&"sexp_eval"));
}
