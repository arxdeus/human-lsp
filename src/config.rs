//! `.human-lsp.json` and paths excluded from scans.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::rules::parse_limit;

const IGNORED_NAMES: [&str; 6] = [
    ".git",
    "node_modules",
    ".dart_tool",
    "dist",
    "build",
    "coverage",
];

#[derive(Clone, Debug, Default, Serialize)]
pub struct Config {
    pub rules: Map<String, Value>,
    pub ignore: Vec<String>,
}

impl Config {
    pub fn load(directory: &Path) -> Result<Self, String> {
        let filename = directory.join(".human-lsp.json");
        let fail = |reason: &str| format!("{}: {reason}", filename.display());
        let source = match std::fs::read_to_string(&filename) {
            Ok(source) => source,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(fail(&error.to_string())),
        };
        let value: Value =
            serde_json::from_str(&source).map_err(|error| fail(&error.to_string()))?;
        let Value::Object(mut config) = value else {
            return Err(fail("expected a configuration object"));
        };
        let rules = match config.remove("rules") {
            None => Map::new(),
            Some(Value::Object(rules))
                if rules.values().all(|value| parse_limit(value).is_some()) =>
            {
                rules
            }
            Some(_) => {
                return Err(fail(
                    "rules must map names to nonnegative integers or false",
                ));
            }
        };
        let ignore = match config.remove("ignore") {
            None => Some(Vec::new()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .filter(|item| !item.is_empty())
                        .map(String::from)
                })
                .collect(),
            Some(_) => None,
        };
        let ignore = ignore.ok_or_else(|| fail("ignore must be an array of nonempty paths"))?;
        Ok(Self { rules, ignore })
    }

    /// Whether an absolute path is excluded from checks under `root`.
    pub fn is_ignored(&self, root: &Path, filename: &Path) -> bool {
        relative(root, filename)
            .components()
            .any(|part| IGNORED_NAMES.iter().any(|name| part.as_os_str() == *name))
            || self
                .ignore
                .iter()
                .any(|item| filename.starts_with(resolve(root, Path::new(item))))
    }
}

/// Join and normalize a path without reading the file system.
pub fn resolve(root: &Path, path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in root.join(path).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                resolved.pop();
            }
            part => resolved.push(part),
        }
    }
    resolved
}

/// The path from `root` to `path`. Both must be absolute and normalized.
pub fn relative(root: &Path, path: &Path) -> PathBuf {
    let shared = root
        .components()
        .zip(path.components())
        .take_while(|(left, right)| left == right)
        .count();
    let up = root.components().skip(shared).map(|_| Component::ParentDir);
    up.chain(path.components().skip(shared)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_generated_directories_and_configured_paths_only() {
        let config = Config {
            ignore: vec!["lib/generated".into(), "./one.js".into()],
            ..Config::default()
        };
        let root = Path::new("/work/build-tools");
        let ignored = |path: &str| config.is_ignored(root, &resolve(root, Path::new(path)));
        assert!(ignored("node_modules/a.js"));
        assert!(ignored("packages/a/build/b.dart"));
        assert!(ignored("lib/generated/a.dart"));
        assert!(ignored("one.js"));
        assert!(!ignored("lib/generated_names.dart"));
        assert!(!ignored("two.js"));
    }

    #[test]
    fn paths_outside_the_root_keep_parent_segments() {
        let path = relative(Path::new("/a/b"), Path::new("/a/c/d.js"));
        assert_eq!(path, Path::new("../c/d.js"));
    }
}
