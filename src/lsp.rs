//! A language server over stdio that publishes diagnostics.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::config::{Config, resolve};
use crate::languages::{supports_file, supports_language};
use crate::{Options, analyze};

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const NOT_INITIALIZED: i32 = -32002;

struct Workspace {
    root: PathBuf,
    config: Config,
    rules: Map<String, Value>,
    send_version: bool,
}

struct Server<W> {
    output: W,
    workspace: Option<Workspace>,
    /// Open documents and their language identifiers.
    documents: HashMap<String, Option<String>>,
    shutting_down: bool,
}

/// Serve until `exit` or the end of input. Returns the process exit code.
pub fn serve(mut input: impl BufRead, output: impl Write) -> io::Result<u8> {
    let mut server = Server {
        output,
        workspace: None,
        documents: HashMap::new(),
        shutting_down: false,
    };
    while let Some(header) = read_header(&mut input)? {
        let Some(length) = content_length(&header) else {
            server.error(Value::Null, PARSE_ERROR, "Invalid Content-Length")?;
            return Ok(1);
        };
        let mut body = Vec::new();
        Read::take(&mut input, length).read_to_end(&mut body)?;
        if (body.len() as u64) < length {
            break;
        }
        let Ok(message) = serde_json::from_slice(&body) else {
            server.error(Value::Null, PARSE_ERROR, "Parse error")?;
            continue;
        };
        if let Some(code) = server.dispatch(&message)? {
            return Ok(code);
        }
    }
    Ok(0)
}

fn read_header(input: &mut impl BufRead) -> io::Result<Option<String>> {
    let mut header = Vec::new();
    while !header.ends_with(b"\r\n\r\n") {
        if input.read_until(b'\n', &mut header)? == 0 {
            return Ok(None);
        }
    }
    Ok(Some(String::from_utf8_lossy(&header).into_owned()))
}

fn content_length(header: &str) -> Option<u64> {
    header.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let value = value.trim_matches([' ', '\t']);
        let digits = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
        (name.eq_ignore_ascii_case("content-length") && digits).then(|| value.parse().ok())?
    })
}

/// Convert a local `file:` URI to a path.
fn file_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let (host, _) = rest.split_once('/')?;
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    let encoded = rest[host.len()..].split(['?', '#']).next()?.as_bytes();
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut index = 0;
    while let Some(byte) = encoded.get(index) {
        if *byte == b'%' {
            let digits = std::str::from_utf8(encoded.get(index + 1..index + 3)?).ok()?;
            bytes.push(u8::from_str_radix(digits, 16).ok()?);
            index += 3;
        } else {
            bytes.push(*byte);
            index += 1;
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let has_drive = cfg!(windows) && path.as_bytes().get(2) == Some(&b':');
    Some(PathBuf::from(if has_drive { &path[1..] } else { &path }))
}

fn text<'a>(value: &'a Value, pointer: &str) -> Option<&'a str> {
    value.pointer(pointer).and_then(Value::as_str)
}

impl Workspace {
    fn load(params: &Value) -> Result<Self, String> {
        let current = std::env::current_dir().map_err(|error| error.to_string())?;
        let uri = text(params, "/rootUri").or_else(|| text(params, "/workspaceFolders/0/uri"));
        let root = match uri.filter(|uri| uri.starts_with("file:")) {
            Some(uri) => file_path(uri).ok_or_else(|| format!("invalid root URI {uri}"))?,
            None => text(params, "/rootPath")
                .filter(|path| !path.is_empty())
                .map_or_else(|| current.clone(), PathBuf::from),
        };
        let root = resolve(&current, &root);
        let config = Config::load(&root)?;
        let mut rules = config.rules.clone();
        if let Some(overrides) = params
            .pointer("/initializationOptions/rules")
            .and_then(Value::as_object)
        {
            rules.extend(overrides.clone());
        }
        let send_version = params
            .pointer("/capabilities/textDocument/publishDiagnostics/versionSupport")
            == Some(&Value::Bool(true));
        Ok(Self {
            root,
            config,
            rules,
            send_version,
        })
    }

    fn diagnostics(&self, uri: &str, language: Option<&str>, source: &str) -> Vec<Value> {
        let filename = file_path(uri);
        // Untitled documents have no file path.
        let language = language.or(filename.is_none().then_some("javascript"));
        let supported = filename.as_deref().is_some_and(supports_file)
            || language.is_some_and(supports_language);
        let ignored = |path: &Path| self.config.is_ignored(&self.root, path);
        if !supported || filename.as_deref().is_some_and(ignored) {
            return Vec::new();
        }
        let filename = filename.as_deref().map(Path::to_string_lossy);
        let options = Options {
            filename: filename.as_deref(),
            language,
            rules: Some(&self.rules),
        };
        analyze(source, options)
            .into_iter()
            .map(|found| {
                json!({
                    "range": {
                        "start": { "line": found.line - 1, "character": found.column - 1 },
                        "end": { "line": found.end_line - 1, "character": found.end_column - 1 },
                    },
                    "severity": 2,
                    "source": "human-lsp",
                    "code": found.rule,
                    "message": format!("{}\nSuggestion: {}", found.message, found.suggestion),
                })
            })
            .collect()
    }
}

impl<W: Write> Server<W> {
    fn send(&mut self, message: &Value) -> io::Result<()> {
        let body = message.to_string();
        write!(self.output, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.output.flush()
    }

    fn reply(&mut self, id: Value, result: Value) -> io::Result<()> {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }

    fn error(&mut self, id: Value, code: i32, message: &str) -> io::Result<()> {
        let error = json!({ "code": code, "message": message });
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "error": error }))
    }

    /// Returns an exit code once the client asks the server to exit.
    fn dispatch(&mut self, message: &Value) -> io::Result<Option<u8>> {
        let method = text(message, "/method").filter(|_| text(message, "/jsonrpc") == Some("2.0"));
        let Some(method) = method else {
            self.error(Value::Null, INVALID_REQUEST, "Invalid Request")?;
            return Ok(None);
        };
        let params = message.get("params").unwrap_or(&Value::Null);
        match message.get("id").cloned() {
            Some(id) => self.request(id, method, params)?,
            None if method == "exit" => return Ok(Some(u8::from(!self.shutting_down))),
            None if !self.shutting_down => self.notification(method, params)?,
            None => {}
        }
        Ok(None)
    }

    fn request(&mut self, id: Value, method: &str, params: &Value) -> io::Result<()> {
        if self.shutting_down {
            return self.error(id, INVALID_REQUEST, "Server has shut down");
        }
        match (method, self.workspace.is_some()) {
            ("initialize", false) => match Workspace::load(params) {
                Ok(workspace) => {
                    self.workspace = Some(workspace);
                    let sync = json!({ "openClose": true, "change": 1 });
                    self.reply(id, json!({ "capabilities": { "textDocumentSync": sync } }))
                }
                Err(cause) => {
                    let message = format!("Could not load human-lsp configuration: {cause}");
                    self.error(id, INVALID_PARAMS, &message)
                }
            },
            (_, false) => self.error(id, NOT_INITIALIZED, "Server not initialized"),
            ("shutdown", true) => {
                self.shutting_down = true;
                self.documents.clear();
                self.reply(id, Value::Null)
            }
            ("initialize", true) => {
                self.error(id, INVALID_REQUEST, "Server is already initialized")
            }
            _ => self.error(id, METHOD_NOT_FOUND, "Method not found"),
        }
    }

    fn notification(&mut self, method: &str, params: &Value) -> io::Result<()> {
        let Some(uri) = text(params, "/textDocument/uri").filter(|_| self.workspace.is_some())
        else {
            return Ok(());
        };
        let version = params.pointer("/textDocument/version");
        match method {
            "textDocument/didOpen" => {
                if let Some(source) = text(params, "/textDocument/text") {
                    let language = text(params, "/textDocument/languageId").map(String::from);
                    self.documents.insert(uri.to_string(), language);
                    self.update(uri, version, source)?;
                }
            }
            "textDocument/didChange" if self.documents.contains_key(uri) => {
                let changes = params.get("contentChanges").and_then(Value::as_array);
                let last = changes
                    .and_then(|changes| changes.last())
                    .filter(|change| change.get("range").is_none_or(Value::is_null));
                if let Some(source) = last.and_then(|change| text(change, "/text")) {
                    self.update(uri, version, source)?;
                }
            }
            "textDocument/didClose" => {
                let was_open = self.documents.remove(uri).is_some();
                if was_open {
                    self.publish(uri, Vec::new(), None)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn update(&mut self, uri: &str, version: Option<&Value>, source: &str) -> io::Result<()> {
        let Some(workspace) = &self.workspace else {
            return Ok(());
        };
        let language = self.documents.get(uri).and_then(Option::as_deref);
        let diagnostics = workspace.diagnostics(uri, language, source);
        let version = version.filter(|version| workspace.send_version && version.is_i64());
        self.publish(uri, diagnostics, version)
    }

    fn publish(
        &mut self,
        uri: &str,
        diagnostics: Vec<Value>,
        version: Option<&Value>,
    ) -> io::Result<()> {
        let mut params = json!({ "uri": uri, "diagnostics": diagnostics });
        if let Some(version) = version {
            params["version"] = version.clone();
        }
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "textDocument/publishDiagnostics",
            "params": params,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_uris_decode_to_local_paths() {
        assert_eq!(
            file_path("file:///a%20b/%C3%A9.dart"),
            Some(PathBuf::from("/a b/é.dart"))
        );
        assert_eq!(
            file_path("file://localhost/a.js"),
            Some(PathBuf::from("/a.js"))
        );
        for uri in [
            "untitled:Untitled-1",
            "file://server/a.js",
            "file:///a%2",
            "file:///%zz",
        ] {
            assert_eq!(file_path(uri), None, "{uri}");
        }
    }

    #[test]
    fn content_length_ignores_case_and_other_headers() {
        let header = "Content-Type: utf-8\r\ncontent-length:\t12 \r\n\r\n";
        assert_eq!(content_length(header), Some(12));
        assert_eq!(content_length("Content-Length: -1\r\n\r\n"), None);
        assert_eq!(content_length("Content-Length: \r\n\r\n"), None);
    }
}
