//! The real binary: reports, exit codes, the gate and formatter stability.

mod common;

use std::process::Command;

use common::*;
use serde_json::json;

const NESTED: &str =
    "void run(bool a,bool b,bool c,bool d){if(a){if(b){if(c){if(d){print(\"ok\");}}}}}";
const FLAT: &str =
    "void run(bool a,bool b,bool c,bool d){if(!a || !b || !c || !d)return;print(\"ok\");}";

#[test]
fn text_and_json_reports_describe_the_same_finding() {
    let project = Project::new();
    project.write("lib/a.dart", "send(true, false);\n");
    let text = project.run(&["check"]);
    assert_eq!(text.code, 1);
    assert_eq!(
        text.stdout,
        "lib/a.dart:1:1 positional-flags: Multiple boolean arguments hide which options are enabled (2, limit 1).\n  \
         Use named options where supported, or name the values locally without changing argument order.\n"
    );
    let report = project.run(&["check", "--format=json", "lib"]).json();
    assert_eq!(report["schemaVersion"], 1);
    assert_eq!(report["toolVersion"], env!("CARGO_PKG_VERSION"));
    assert_eq!(report["files"], json!(["lib/a.dart"]));
    assert_eq!(report["errors"], json!([]));
    let finding = &report["diagnostics"][0];
    assert_eq!(finding["path"], "lib/a.dart");
    assert_eq!(
        (&finding["endLine"], &finding["endColumn"]),
        (&json!(1), &json!(19))
    );
    // Reports from version 0.7.0 used the same fingerprint for this row.
    assert_eq!(
        finding["fingerprint"],
        "698754e70053e1433c5f9720ac05a84712bc5bba340210922d0f8505838d37b6"
    );
}

#[test]
fn exit_codes_separate_findings_from_failures() {
    let project = Project::new();
    project.write("clean.js", "act();\n");
    assert_eq!(project.run(&["check"]).code, 0);
    assert_eq!(project.run(&["check", "missing.js"]).code, 2);
    for args in [
        &["unknown"][..],
        &["lsp", "extra"],
        &["check", "--format", "xml"],
        &["check", "--format"],
        &["check", "--other"],
        &["check", "--baseline", "a.json"],
        &["gate"],
        &["gate", "--baseline", "missing.json"],
    ] {
        let run = project.run(args);
        assert_eq!(run.code, 2, "{args:?}");
        assert!(
            run.stderr.starts_with("human-lsp: "),
            "{args:?}: {}",
            run.stderr
        );
    }
    for args in [&[][..], &["--help"], &["check", "-h"]] {
        let run = project.run(args);
        assert_eq!(run.code, 0);
        assert!(run.stdout.starts_with("Usage:"));
    }
}

#[test]
fn scans_skip_ignored_directories_and_unsupported_files() {
    let project = Project::new();
    project.write(".human-lsp.json", r#"{ "ignore": ["ignored.js"] }"#);
    project.write("ignored.js", &"  a()\n".repeat(30));
    project.write(".dart_tool/generated.dart", &"  a()\n".repeat(30));
    project.write("notes.txt", "text");
    project.write("one.ts", "const count: number = 1;");
    let checked = project.run(&["check", "--format", "json"]);
    assert_eq!(checked.code, 0);
    assert_eq!(checked.json()["files"], json!(["one.ts"]));
    assert_eq!(project.run(&["check", "notes.txt"]).code, 2);
}

#[test]
fn configuration_changes_limits_and_rejects_invalid_values() {
    let project = Project::new();
    project.write("a.js", "send(true, false);\n");
    project.write(
        ".human-lsp.json",
        r#"{ "rules": { "positional-flags": false } }"#,
    );
    assert_eq!(project.run(&["check"]).code, 0);
    for invalid in [
        "[]",
        "{",
        r#"{ "rules": [] }"#,
        r#"{ "rules": { "nesting": -1 } }"#,
        r#"{ "rules": { "nesting": 1.5 } }"#,
        r#"{ "rules": { "nesting": true } }"#,
        r#"{ "ignore": [""] }"#,
        r#"{ "ignore": "lib" }"#,
    ] {
        project.write(".human-lsp.json", invalid);
        let run = project.run(&["check"]);
        assert_eq!(run.code, 2, "{invalid}");
        assert!(run.stderr.contains(".human-lsp.json"), "{}", run.stderr);
    }
}

#[test]
fn gate_rejects_reports_that_cannot_be_compared() {
    let project = Project::new();
    project.write("one.js", "send(true, false);\n");
    project.baseline();
    assert_eq!(project.gate(), (1, "unchanged".into()));

    project.write("two.js", "act();\n");
    assert_eq!(project.gate(), (2, "invalid".into()));
    project.baseline();
    project.write(".human-lsp.json", r#"{ "rules": { "nesting": 1 } }"#);
    assert_eq!(project.gate(), (2, "invalid".into()));

    let mut report = project.run(&["check", "--format", "json"]).json();
    report["toolVersion"] = json!("0.0.1");
    project.write("baseline.json", &report.to_string());
    assert_eq!(project.gate(), (2, "invalid".into()));
}

#[test]
fn gate_accepts_clean_code_and_rejects_new_findings() {
    let project = Project::new();
    project.write("a.js", "act();\n");
    project.baseline();
    assert_eq!(project.gate(), (0, "unchanged".into()));
    project.write("a.js", "send(true, false);\n");
    assert_eq!(project.gate(), (1, "regressed".into()));
}

#[test]
fn gate_ignores_changes_that_dart_format_reverts() {
    if !has_dart() {
        return;
    }
    let project = Project::new();
    project.write("sample.js", "const value = 42;");
    project.write("sample.dart", &dart_format(NESTED));
    assert_eq!(project.baseline(), ["nesting"]);
    project.write("sample.dart", &dart_format(&NESTED.replace('{', "{\n")));
    assert_eq!(project.gate(), (1, "unchanged".into()));
    project.write("sample.dart", &dart_format(FLAT));
    assert_eq!(project.gate(), (0, "improved".into()));
}

#[test]
fn dart_examples_survive_formatting_and_pass_the_gate_once_readable() {
    if !has_dart() {
        return;
    }
    let decisions = [
        "null-safety-noise",
        "async-argument-soup",
        "flag-driven-flow",
        "negative-first-branch",
    ];
    for (before, after, rules) in [
        (
            "async_compact",
            "async_steps",
            &["mixed-async-style", "nested-await"][..],
        ),
        ("decisions_dense", "decisions_clear", &decisions),
        (
            "details_hidden",
            "details_clear",
            &["broken-pattern", "negated-group"],
        ),
        (
            "cart_subtle",
            "cart_plain",
            &["hidden-write", "unclear-precedence", "logic-in-string"],
        ),
        (
            "contact_swapped",
            "contact_named",
            &["echo-doc", "swappable-parameters"],
        ),
    ] {
        let project = Project::new();
        project.write("sample.dart", &dart_format(&example(before)));
        assert_eq!(project.baseline(), rules, "{before}");
        project.write("sample.dart", &dart_format(&example(after)));
        assert_eq!(project.gate(), (0, "improved".into()), "{after}");
        assert_eq!(project.run(&["check"]).code, 0, "{after}");
    }
}

#[test]
fn checkout_example_removes_several_distinct_problems() {
    let rules = |name: &str| {
        let project = Project::new();
        project.write("checkout.dart", &example(name));
        project.baseline()
    };
    let mut nested = rules("checkout_nested");
    assert!(nested.iter().any(|rule| rule == "nesting"));
    nested.sort();
    nested.dedup();
    assert!(nested.len() >= 2);
    assert!(rules("checkout_readable").is_empty());
}

fn dart_run(name: &str) -> Vec<String> {
    let output = Command::new("dart")
        .arg("run")
        .arg(examples().join(name))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    stdout.lines().map(String::from).collect()
}

#[test]
fn runnable_dart_examples_keep_their_behavior() {
    if !has_dart() {
        return;
    }
    let checkout = dart_run("checkout_compare.dart");
    assert_eq!(checkout.len(), 9);
    assert_eq!(checkout[0], "(emptyCart, 0, 0, 0, 0)");
    assert_eq!(checkout[8], "(accepted, 5000, 5000, 0, 0)");
    assert_eq!(
        dart_run("async_compare.dart"),
        [
            "id id.done load:42 load:42.done close close.done receipt",
            "id close close.done error:id",
            "id id.done load:42 close close.done error:load:42",
            "id id.done load:42 load:42.done close error:close",
        ]
    );
}
