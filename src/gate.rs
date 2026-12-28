//! Compares two reports by fingerprint instead of by line number.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Improved,
    Unchanged,
    Regressed,
}

#[derive(Debug, Serialize)]
pub struct Change {
    pub before: Value,
    pub after: Value,
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub status: Status,
    pub added: Vec<Value>,
    pub resolved: Vec<Value>,
    pub worsened: Vec<Change>,
    pub reduced: Vec<Change>,
}

type Key<'a> = [&'a str; 3];

/// Old and new diagnostics that share a path, rule and fingerprint.
#[derive(Default)]
struct Pair<'a>([Vec<&'a Value>; 2]);

fn key(diagnostic: &Value) -> Result<Key<'_>, String> {
    let read = |name: &str| {
        diagnostic
            .get(name)
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or("Report contains a diagnostic without a path, rule or fingerprint")
    };
    Ok([read("path")?, read("rule")?, read("fingerprint")?])
}

fn measure(diagnostic: &Value) -> Option<f64> {
    diagnostic.get("measure").and_then(Value::as_f64)
}

pub fn compare(before: &[Value], after: &[Value]) -> Result<Comparison, String> {
    let mut order: Vec<Key> = Vec::new();
    let mut pairs: HashMap<Key, Pair> = HashMap::new();
    for (side, diagnostics) in [before, after].into_iter().enumerate() {
        for diagnostic in diagnostics {
            let key = key(diagnostic)?;
            let pair = pairs.entry(key).or_insert_with(|| {
                order.push(key);
                Pair::default()
            });
            pair.0[side].push(diagnostic);
        }
    }

    let mut result = Comparison {
        status: Status::Unchanged,
        added: Vec::new(),
        resolved: Vec::new(),
        worsened: Vec::new(),
        reduced: Vec::new(),
    };
    for key in order {
        let [mut old, mut new] = pairs.remove(&key).unwrap_or_default().0;
        for side in [&mut old, &mut new] {
            side.sort_by(|a, b| {
                let (a, b) = (measure(a).unwrap_or(0.0), measure(b).unwrap_or(0.0));
                a.total_cmp(&b)
            });
        }
        let paired = old.len().min(new.len());
        for (before, after) in old.iter().zip(&new) {
            let (Some(from), Some(to)) = (measure(before), measure(after)) else {
                continue;
            };
            let change = || Change {
                before: (*before).clone(),
                after: (*after).clone(),
            };
            if to > from {
                result.worsened.push(change());
            } else if to < from {
                result.reduced.push(change());
            }
        }
        result.added.extend(new[paired..].iter().copied().cloned());
        result
            .resolved
            .extend(old[paired..].iter().copied().cloned());
    }
    if !result.added.is_empty() || !result.worsened.is_empty() {
        result.status = Status::Regressed;
    } else if !result.resolved.is_empty() || !result.reduced.is_empty() {
        result.status = Status::Improved;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(fingerprint: &str, measure: usize) -> Value {
        json!({ "path": "a.js", "rule": "nesting", "fingerprint": fingerprint, "measure": measure })
    }

    #[test]
    fn regression_outweighs_resolution_and_duplicates_keep_multiplicity() {
        let result = compare(&[item("a", 4), item("b", 4)], &[item("a", 4), item("a", 4)]).unwrap();
        assert_eq!(result.status, Status::Regressed);
        assert_eq!(result.added, [item("a", 4)]);
        assert_eq!(result.resolved, [item("b", 4)]);
    }

    #[test]
    fn compares_measurements_but_ignores_positions() {
        let status = |before: Value, after: Value| compare(&[before], &[after]).unwrap().status;
        let mut moved = item("a", 4);
        moved["line"] = json!(42);
        assert_eq!(status(item("a", 4), moved), Status::Unchanged);
        assert_eq!(status(item("a", 4), item("a", 5)), Status::Regressed);
        assert_eq!(status(item("a", 5), item("a", 4)), Status::Improved);
    }

    #[test]
    fn rejects_diagnostics_without_an_identity() {
        assert!(compare(&[json!({ "path": "a.js", "rule": "nesting" })], &[]).is_err());
    }
}
