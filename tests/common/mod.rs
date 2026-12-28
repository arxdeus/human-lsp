//! Shared helpers for tests against real files and the real binary.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use human_lsp::{Diagnostic, Options, analyze};
use serde_json::Value;

pub const BINARY: &str = env!("CARGO_BIN_EXE_human-lsp");

/// Rule, measurement, first and last row.
pub type Found = (&'static str, usize, usize, usize);

pub fn check_with(source: &str, filename: &str, rules: &Value) -> Vec<Diagnostic> {
    let options = Options {
        filename: Some(filename),
        language: None,
        rules: rules.as_object(),
    };
    analyze(source, options)
}

pub fn check(source: &str) -> Vec<Diagnostic> {
    check_with(source, "example.dart", &Value::Null)
}

pub fn rules(source: &str) -> Vec<&'static str> {
    check(source).iter().map(|found| found.rule).collect()
}

pub fn found(diagnostics: &[Diagnostic]) -> Vec<Found> {
    diagnostics
        .iter()
        .map(|found| (found.rule, found.measure, found.line, found.end_line))
        .collect()
}

/// Findings of the listed rules only.
pub fn only(names: &[&str], source: &str) -> Vec<Found> {
    let mut found = found(&check(source));
    found.retain(|(rule, ..)| names.contains(rule));
    found
}

pub fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dart")
}

pub fn example(name: &str) -> String {
    let path = examples().join(name).with_extension("dart");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Tests that need the Dart SDK pass without it unless `REQUIRE_DART` is set.
pub fn has_dart() -> bool {
    let found = Command::new("dart")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    assert!(
        found || std::env::var_os("REQUIRE_DART").is_none(),
        "the Dart SDK is required"
    );
    found
}

pub fn dart_format(source: &str) -> String {
    use std::io::Write;
    let mut child = Command::new("dart")
        .args(["format", "--output=show", "--summary=none"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

/// A temporary project directory, removed when the test ends.
pub struct Project(tempfile::TempDir);

impl Project {
    pub fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn write(&self, file: &str, contents: &str) {
        let path = self.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    pub fn run(&self, args: &[&str]) -> Run {
        let output = Command::new(BINARY)
            .args(args)
            .current_dir(self.path())
            .output()
            .unwrap();
        Run::new(output)
    }

    /// Save the current report and return its rules.
    pub fn baseline(&self) -> Vec<String> {
        let run = self.run(&["check", "--format", "json"]);
        assert_ne!(run.code, 2, "{}", run.stderr);
        self.write("baseline.json", &run.stdout);
        run.rules()
    }

    /// Compare the current code with the saved report.
    pub fn gate(&self) -> (i32, String) {
        let run = self.run(&["gate", "--baseline", "baseline.json"]);
        (run.code, run.json()["status"].as_str().unwrap().to_string())
    }
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    fn new(output: Output) -> Self {
        Self {
            code: output.status.code().unwrap(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.stdout)
            .unwrap_or_else(|_| panic!("{}{}", self.stdout, self.stderr))
    }

    pub fn rules(&self) -> Vec<String> {
        let report = self.json();
        let diagnostics = report["diagnostics"].as_array().unwrap();
        diagnostics
            .iter()
            .map(|found| found["rule"].as_str().unwrap().to_string())
            .collect()
    }
}
