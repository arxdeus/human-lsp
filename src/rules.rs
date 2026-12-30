//! Rule names and their default limits.

use std::collections::HashMap;

use serde_json::{Map, Value};

/// A rule reports when its measurement exceeds the limit.
pub const DEFAULT_LIMITS: [(&str, usize); 45] = [
    ("nesting", 3),
    ("visual-indent", 16),
    ("line-width", 100),
    ("visual-gap", 2),
    ("callback-nesting", 2),
    ("dense-condition", 3),
    ("nested-ternary", 1),
    ("nested-calls", 4),
    ("statement-load", 12),
    ("scattered-declarations", 3),
    ("mixed-declarations", 1),
    ("repeated-wrapper", 2),
    ("positional-flags", 1),
    ("busy-switch", 2),
    ("guard-wall", 2),
    ("guard-run", 4),
    ("mixed-contexts", 2),
    ("missing-group-gap", 1),
    ("sparse-declarations", 2),
    ("horizontal-nesting", 3),
    ("long-chain", 6),
    ("fragmented-helpers", 2),
    ("mixed-abstraction", 1),
    ("distant-use", 5),
    ("double-negative", 0),
    ("lookalike-names", 1),
    ("echo-comment", 0),
    ("magic-literal", 2),
    ("redundant-type", 2),
    ("nested-await", 1),
    ("mixed-async-style", 0),
    ("async-chain", 2),
    ("async-for-each", 0),
    ("await-in-batch", 0),
    ("async-argument-soup", 1),
    ("null-safety-noise", 3),
    ("flag-driven-flow", 1),
    ("negative-first-branch", 3),
    ("negated-group", 0),
    ("broken-pattern", 0),
    ("unclear-precedence", 0),
    ("hidden-write", 0),
    ("logic-in-string", 1),
    ("echo-doc", 0),
    ("swappable-parameters", 2),
];

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Read a configured limit. `Some(None)` disables the rule and `None` is invalid.
pub fn parse_limit(value: &Value) -> Option<Option<usize>> {
    if value == &Value::Bool(false) {
        return Some(None);
    }
    let number = value.as_f64()?;
    let valid = number.fract() == 0.0 && (0.0..=MAX_SAFE_INTEGER).contains(&number);
    valid.then_some(Some(number as usize))
}

/// Active limits. A missing rule is disabled.
pub struct Limits(HashMap<&'static str, usize>);

impl Limits {
    pub fn new(overrides: &Map<String, Value>) -> Self {
        let mut limits = HashMap::from(DEFAULT_LIMITS);
        for (rule, _) in DEFAULT_LIMITS {
            match overrides.get(rule).and_then(parse_limit) {
                Some(Some(limit)) => {
                    limits.insert(rule, limit);
                }
                Some(None) => {
                    limits.remove(rule);
                }
                None => {}
            }
        }
        Self(limits)
    }

    pub fn get(&self, rule: &str) -> Option<usize> {
        self.0.get(rule).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn overrides_replace_disable_or_keep_defaults() {
        let overrides = json!({ "nesting": 5, "line-width": false, "visual-gap": -1, "other": 1 });
        let limits = Limits::new(overrides.as_object().unwrap());
        assert_eq!(limits.get("nesting"), Some(5));
        assert_eq!(limits.get("line-width"), None);
        assert_eq!(limits.get("visual-gap"), Some(2));
        assert_eq!(limits.get("other"), None);
    }
}
