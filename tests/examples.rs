//! Integration tests for the example programs in `examples/`.
//!
//! Every example is executed twice: once through the compiled `nova`
//! binary (the real command-line path) and once through the library
//! `run_source` entry point. Both must produce exactly the bytes stored in
//! the `.expected` files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use nova_lang::run_source;

/// Examples that must run successfully; their stdout lives in
/// `<name>.expected`.
const RUN_OK: &[&str] = &[
    "hello", "arith", "fib", "loops", "scope", "strings", "lists",
];

/// Directory holding the example programs.
fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}

/// Reads a file, failing the test with the path on error.
fn read(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => panic!("cannot read {}: {err}", path.display()),
    }
}

#[test]
fn binary_runs_examples_and_matches_expected_output() {
    let dir = examples_dir();
    for name in RUN_OK {
        let file = dir.join(format!("{name}.nova"));
        let expected = read(&dir.join(format!("{name}.expected")));
        let output = Command::new(env!("CARGO_BIN_EXE_nova"))
            .arg("run")
            .arg(&file)
            .output()
            .unwrap_or_else(|err| panic!("cannot run nova on {name}: {err}"));
        assert!(
            output.status.success(),
            "{name} exited with {:?}; stderr: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "stdout mismatch for {name}"
        );
    }
}

#[test]
fn binary_reports_core_error_on_stderr_with_exit_code_one() {
    let dir = examples_dir();
    let expected = read(&dir.join("core_error.expected_err"));
    let output = Command::new(env!("CARGO_BIN_EXE_nova"))
        .arg("run")
        .arg(dir.join("core_error.nova"))
        .output()
        .expect("cannot run nova");
    assert_eq!(output.status.code(), Some(1), "core_error must exit with 1");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        expected,
        "stderr mismatch for core_error"
    );
}

#[test]
fn library_runs_examples_and_matches_expected_output() {
    let dir = examples_dir();
    for name in RUN_OK {
        let source = read(&dir.join(format!("{name}.nova")));
        let expected = read(&dir.join(format!("{name}.expected")));
        let mut out: Vec<u8> = Vec::new();
        if let Err(errors) = run_source(&source, &mut out) {
            panic!("{name} failed: {errors:?}");
        }
        assert_eq!(
            String::from_utf8_lossy(&out),
            expected,
            "output mismatch for {name}"
        );
    }
}

#[test]
fn library_reports_core_error() {
    let dir = examples_dir();
    let source = read(&dir.join("core_error.nova"));
    let expected = read(&dir.join("core_error.expected_err"));
    let mut out: Vec<u8> = Vec::new();
    let errors = match run_source(&source, &mut out) {
        Ok(()) => panic!("core_error.nova should not run successfully"),
        Err(errors) => errors,
    };
    let text: String = errors.iter().map(|err| format!("{err}\n")).collect();
    assert_eq!(text, expected, "diagnostic mismatch for core_error");
}
