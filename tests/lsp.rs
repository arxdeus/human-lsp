//! The language server as an editor talks to it.

mod common;

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use common::*;
use serde_json::{Value, json};

fn frame(message: Value) -> Vec<u8> {
    let body = message.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

fn request(id: Value, method: &str, params: Value) -> Vec<u8> {
    frame(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
}

fn notify(method: &str, params: Value) -> Vec<u8> {
    frame(json!({ "jsonrpc": "2.0", "method": method, "params": params }))
}

fn open(uri: &str, language: &str, text: &str) -> Vec<u8> {
    let document = json!({ "uri": uri, "languageId": language, "version": 1, "text": text });
    notify("textDocument/didOpen", json!({ "textDocument": document }))
}

fn change(uri: &str, version: i32, text: &str) -> Vec<u8> {
    let document = json!({ "uri": uri, "version": version });
    let params = json!({ "textDocument": document, "contentChanges": [{ "text": text }] });
    notify("textDocument/didChange", params)
}

fn close(uri: &str) -> Vec<u8> {
    notify(
        "textDocument/didClose",
        json!({ "textDocument": { "uri": uri } }),
    )
}

fn shut_down() -> Vec<u8> {
    [
        request(json!("stop"), "shutdown", Value::Null),
        notify("exit", Value::Null),
    ]
    .concat()
}

fn decode(mut output: &[u8]) -> Vec<Value> {
    let mut messages = Vec::new();
    while !output.is_empty() {
        let end = output
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap();
        let header = std::str::from_utf8(&output[..end]).unwrap();
        let length: usize = header
            .strip_prefix("Content-Length: ")
            .unwrap()
            .parse()
            .unwrap();
        let body = &output[end + 4..][..length];
        messages.push(serde_json::from_slice(body).unwrap());
        output = &output[end + 4 + length..];
    }
    messages
}

/// Send chunks to a real server and keep its input open until it exits.
fn serve(chunks: &[&[u8]]) -> (i32, Vec<Value>) {
    let mut child = Command::new(BINARY)
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for chunk in chunks {
        input.write_all(chunk).unwrap();
        input.flush().unwrap();
    }
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut output)
        .unwrap();
    let code = child.wait().unwrap().code().unwrap();
    drop(input);
    (code, decode(&output))
}

fn codes(message: &Value) -> Vec<&str> {
    let diagnostics = message["params"]["diagnostics"].as_array().unwrap();
    diagnostics
        .iter()
        .map(|found| found["code"].as_str().unwrap())
        .collect()
}

#[test]
fn publishes_versioned_diagnostics_and_answers_requests_in_order() {
    let uri = "file:///test.js";
    let source = "function run() {\n  send(\"😀\", true, false);\n}";
    let capabilities =
        json!({ "textDocument": { "publishDiagnostics": { "versionSupport": true } } });
    let opened = open(uri, "javascript", source);
    // Split the message inside a multi-byte character.
    let middle = opened
        .windows(4)
        .position(|bytes| bytes == "😀".as_bytes())
        .unwrap()
        + 1;
    let rest = [
        &opened[middle..],
        &change(uri, 2, "act();"),
        &close(uri),
        &request(json!(1), "example/unknown", json!({})),
        &request(json!("stop"), "shutdown", Value::Null),
        &request(json!(2), "example/unknown", json!({})),
        &notify("exit", Value::Null),
    ]
    .concat();
    let initialize = request(
        json!(0),
        "initialize",
        json!({ "capabilities": capabilities }),
    );
    let (code, messages) = serve(&[&initialize, &opened[..10], &opened[10..middle], &rest]);
    assert_eq!(code, 0);
    assert_eq!(messages.len(), 7);
    let sync = json!({ "textDocumentSync": { "openClose": true, "change": 1 } });
    assert_eq!(
        messages[0],
        json!({ "jsonrpc": "2.0", "id": 0, "result": { "capabilities": sync } })
    );

    let published = &messages[1]["params"];
    assert_eq!(
        (&published["uri"], &published["version"]),
        (&json!(uri), &json!(1))
    );
    let [expected] = check_with(source, "test.js", &Value::Null)
        .try_into()
        .unwrap();
    assert_eq!(
        published["diagnostics"],
        json!([{
            "range": {
                "start": { "line": 1, "character": 2 },
                "end": { "line": 1, "character": 26 },
            },
            "severity": 2,
            "source": "human-lsp",
            "code": "positional-flags",
            "message": format!("{}\nSuggestion: {}", expected.message, expected.suggestion),
        }])
    );
    assert_eq!(
        messages[2]["params"],
        json!({ "uri": uri, "version": 2, "diagnostics": [] })
    );
    assert_eq!(
        messages[3]["params"],
        json!({ "uri": uri, "diagnostics": [] })
    );
    assert_eq!(messages[4]["error"]["code"], -32601);
    assert_eq!(
        messages[5],
        json!({ "jsonrpc": "2.0", "id": "stop", "result": null })
    );
    assert_eq!(messages[6]["error"]["code"], -32600);
}

#[test]
fn protocol_errors_have_standard_codes() {
    let broken = b"Content-Length: 1\r\n\r\n{".to_vec();
    let early = request(json!(1), "shutdown", Value::Null);
    let invalid = frame(json!({ "id": 2 }));
    let exit = notify("exit", Value::Null);
    let (code, messages) = serve(&[&broken, &early, &invalid, &exit]);
    assert_eq!(code, 1);
    let codes: Vec<i64> = messages
        .iter()
        .map(|found| found["error"]["code"].as_i64().unwrap())
        .collect();
    assert_eq!(codes, [-32700, -32002, -32600]);
    let (code, messages) = serve(&[b"Content-Length: x\r\n\r\n"]);
    assert_eq!(
        (code, messages[0]["error"]["code"].as_i64()),
        (1, Some(-32700))
    );
}

#[test]
fn untitled_buffers_keep_their_language_and_client_limits() {
    let uri = "untitled:Untitled-1";
    let params = json!({ "initializationOptions": { "rules": { "nesting": 0 } } });
    let source = "void run() {\n  print(r'\\'); // '\n}";
    let (code, messages) = serve(&[
        &request(json!(0), "initialize", params),
        &open(uri, "dart", source),
        &change(uri, 2, source),
        &change(uri, 3, "void run() { print(1); }"),
        &shut_down(),
    ]);
    assert_eq!(code, 0);
    assert_eq!(codes(&messages[1]), ["nesting"]);
    assert_eq!(messages[2]["params"], messages[1]["params"]);
    assert!(codes(&messages[3]).is_empty());
}

#[test]
fn workspace_configuration_applies_to_open_files() {
    let project = Project::new();
    project.write(
        ".human-lsp.json",
        r#"{ "rules": { "nesting": 0 }, "ignore": ["generated"] }"#,
    );
    let root = project.path().canonicalize().unwrap();
    let root = format!("file://{}", root.display());
    let source = "const x = <number>value;\nif (x) {\n  act();\n}";
    let (code, messages) = serve(&[
        &request(json!(0), "initialize", json!({ "rootUri": root })),
        &open(&format!("{root}/source.ts"), "typescript", source),
        &open(&format!("{root}/generated/source.ts"), "typescript", source),
        &open(&format!("{root}/notes.md"), "markdown", source),
        &shut_down(),
    ]);
    assert_eq!(code, 0);
    assert_eq!(codes(&messages[1]), ["nesting"]);
    assert!(codes(&messages[2]).is_empty() && codes(&messages[3]).is_empty());
}

#[test]
fn dart_examples_clear_their_warnings_after_refactoring() {
    let decisions = [
        "null-safety-noise",
        "async-argument-soup",
        "flag-driven-flow",
        "negative-first-branch",
    ];
    for (before, after, rules) in [
        ("decisions_dense", "decisions_clear", &decisions[..]),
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
        let uri = "file:///example.dart";
        let (code, messages) = serve(&[
            &request(json!(0), "initialize", json!({})),
            &open(uri, "dart", &example(before)),
            &change(uri, 2, &example(after)),
            &shut_down(),
        ]);
        assert_eq!(code, 0);
        assert_eq!(codes(&messages[1]), rules, "{before}");
        assert!(codes(&messages[2]).is_empty(), "{after}");
    }
}
