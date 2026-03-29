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
