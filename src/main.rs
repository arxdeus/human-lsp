use std::collections::BTreeSet;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use human_lsp::config::{Config, relative, resolve};
use human_lsp::gate::{Status, compare};
use human_lsp::{Diagnostic, Options, analyze, languages, lsp};
use serde::Serialize;
use serde_json::{Value, json};

const USAGE: &str = "Usage:
  human-lsp check [--format text|json] [files or directories...]
  human-lsp gate --baseline report.json [files or directories...]
  human-lsp lsp

By default, scan the current directory. Gate emits JSON and only passes
when diagnostics improve without regressions, or both reports are clean.
";
const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
struct FileDiagnostic {
    #[serde(flatten)]
    diagnostic: Diagnostic,
    path: String,
}

#[derive(Serialize)]
struct FileError {
    path: String,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    schema_version: u32,
    tool_version: &'static str,
    config: Config,
    files: Vec<String>,
    diagnostics: Vec<FileDiagnostic>,
    errors: Vec<FileError>,
}

struct Scan<'a> {
    root: &'a Path,
    config: Config,
    files: BTreeSet<String>,
    errors: Vec<FileError>,
}

impl Scan<'_> {
    fn relative(&self, filename: &Path) -> String {
        let path = relative(self.root, filename);
        let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
        parts.join("/")
    }

    fn fail(&mut self, filename: &Path, message: impl ToString) {
        self.errors.push(FileError {
            path: self.relative(filename),
            message: message.to_string(),
        });
    }

    fn collect(&mut self, filename: &Path, explicit: bool) {
        if self.config.is_ignored(self.root, filename) {
            return;
        }
        let kind = match filename.symlink_metadata() {
            Ok(metadata) => metadata.file_type(),
            Err(error) => return self.fail(filename, error),
        };
        if kind.is_dir() {
            let entries: io::Result<Vec<PathBuf>> = filename
                .read_dir()
                .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect());
            match entries {
                Ok(mut entries) => {
                    entries.sort();
                    entries.iter().for_each(|entry| self.collect(entry, false));
                }
                Err(error) => self.fail(filename, error),
            }
        } else if kind.is_file() && languages::supports_file(filename) {
            self.files.insert(filename.to_string_lossy().into_owned());
        } else if explicit {
            self.fail(
                filename,
                "expected a supported source file or a directory (symlinks are not followed)",
            );
        }
    }
}

fn scan(targets: &[String], root: &Path) -> Result<Report, String> {
    let mut scan = Scan {
        root,
        config: Config::load(root)?,
        files: BTreeSet::new(),
        errors: Vec::new(),
    };
    for target in targets {
        scan.collect(&resolve(root, Path::new(target)), true);
    }
    let mut diagnostics = Vec::new();
    let mut files = Vec::new();
    for filename in std::mem::take(&mut scan.files) {
        let path = scan.relative(Path::new(&filename));
        match std::fs::read(&filename) {
            Ok(source) => {
                let options = Options {
                    filename: Some(&filename),
                    language: None,
                    rules: Some(&scan.config.rules),
                };
                let found = analyze(&String::from_utf8_lossy(&source), options);
                diagnostics.extend(found.into_iter().map(|diagnostic| FileDiagnostic {
                    diagnostic,
                    path: path.clone(),
                }));
            }
            Err(error) => scan.fail(Path::new(&filename), error),
        }
        files.push(path);
    }
    Ok(Report {
        schema_version: SCHEMA_VERSION,
        tool_version: env!("CARGO_PKG_VERSION"),
        config: scan.config,
        files,
        diagnostics,
        errors: scan.errors,
    })
}

/// Write to stdout. A reader such as `head` may close it early.
fn print(text: &str) -> Result<(), String> {
    match io::stdout().write_all(text.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(error.to_string()),
        _ => Ok(()),
    }
}

fn print_json(value: &impl Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    print(&format!("{text}\n"))
}

#[derive(Default)]
struct Arguments {
    help: bool,
    format: Option<String>,
    baseline: Option<String>,
    targets: Vec<String>,
}

impl Arguments {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut parsed = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let (name, value) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };
            match name {
                "-h" | "--help" if value.is_none() => parsed.help = true,
                "--format" | "--baseline" => {
                    let value = value
                        .or_else(|| args.next().cloned())
                        .ok_or_else(|| format!("{name} requires a value"))?;
                    if name == "--format" {
                        parsed.format = Some(value);
                    } else {
                        parsed.baseline = Some(value);
                    }
                }
                "--" => parsed.targets.extend(args.by_ref().cloned()),
                _ if arg.starts_with('-') && arg != "-" => {
                    return Err(format!("Unknown option: {arg}"));
                }
                _ => parsed.targets.push(arg.clone()),
            }
        }
        if parsed.targets.is_empty() {
            parsed.targets.push(".".to_string());
        }
        Ok(parsed)
    }
}

fn check(args: Arguments, root: &Path) -> Result<u8, String> {
    if args.baseline.is_some() {
        return Err("--baseline requires gate".into());
    }
    let format = args.format.as_deref().unwrap_or("text");
    if !matches!(format, "text" | "json") {
        return Err("--format must be text or json".into());
    }
    let report = scan(&args.targets, root)?;
    if format == "json" {
        print_json(&report)?;
    } else {
        let mut text = String::new();
        for FileDiagnostic { diagnostic, path } in &report.diagnostics {
            let Diagnostic {
                line,
                column,
                rule,
                message,
                suggestion,
                ..
            } = diagnostic;
            text += &format!("{path}:{line}:{column} {rule}: {message}\n  {suggestion}\n");
        }
        print(&text)?;
        for FileError { path, message } in &report.errors {
            eprintln!("{path}: {message}");
        }
    }
    Ok(
        match (report.errors.is_empty(), report.diagnostics.is_empty()) {
            (false, _) => 2,
            (true, false) => 1,
            (true, true) => 0,
        },
    )
}

fn gate(args: Arguments, root: &Path) -> Result<u8, String> {
    let baseline = args
        .baseline
        .filter(|baseline| !baseline.is_empty() && args.format.is_none());
    let Some(baseline) = baseline else {
        return Err("gate requires --baseline and always emits JSON".into());
    };
    let report = scan(&args.targets, root)?;
    let after = serde_json::to_value(&report).map_err(|error| error.to_string())?;
    let source = std::fs::read(&baseline).map_err(|error| format!("{baseline}: {error}"))?;
    let before: Value =
        serde_json::from_slice(&source).map_err(|error| format!("{baseline}: {error}"))?;

    let same = |keys: [&str; 2]| keys.iter().all(|key| before.get(key) == after.get(key));
    let complete = before["errors"].as_array().is_some_and(Vec::is_empty);
    let mut errors: Vec<Value> = report.errors.iter().map(|error| json!(error)).collect();
    let old = before["diagnostics"]
        .as_array()
        .filter(|_| complete && same(["schemaVersion", "toolVersion"]));
    if old.is_none() {
        errors.push(json!({
            "message": "Baseline must be a successful analysis report from this version",
        }));
    } else if !same(["files", "config"]) {
        errors.push(json!({
            "message": "Baseline and current report must cover the same files with the same configuration",
        }));
    }
    let (Some(old), Some(new), true) = (old, after["diagnostics"].as_array(), errors.is_empty())
    else {
        print_json(&json!({ "status": "invalid", "errors": errors }))?;
        return Ok(2);
    };
    let result = compare(old, new)?;
    print_json(&result)?;
    let clean = result.status == Status::Unchanged && new.is_empty();
    Ok(u8::from(result.status != Status::Improved && !clean))
}

fn run(args: &[String]) -> Result<u8, String> {
    let Some((command, rest)) = args.split_first() else {
        return print(USAGE).map(|()| 0);
    };
    match command.as_str() {
        "--help" | "-h" | "help" => return print(USAGE).map(|()| 0),
        "lsp" if rest.is_empty() => {
            return lsp::serve(io::stdin().lock(), io::stdout().lock())
                .map_err(|error| error.to_string());
        }
        "lsp" => return Err("lsp takes no arguments".into()),
        "check" | "gate" => {}
        _ => return Err(format!("Unknown command: {command}")),
    }
    let args = Arguments::parse(rest)?;
    if args.help {
        return print(USAGE).map(|()| 0);
    }
    let root = std::env::current_dir().map_err(|error| error.to_string())?;
    if command == "check" {
        check(args, &root)
    } else {
        gate(args, &root)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("human-lsp: {message}");
            ExitCode::from(2)
        }
    }
}
