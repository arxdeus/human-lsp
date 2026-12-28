//! Collects diagnostics that exceed their configured limit.

use std::collections::HashMap;
use std::fmt::Write;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::lines::Line;
use crate::rules::Limits;
use crate::text::{indentation, is_space, trim, utf16_len};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub rule: &'static str,
    pub measure: usize,
    pub limit: usize,
    pub message: String,
    pub suggestion: &'static str,
    /// One-based rows and UTF-16 columns. The end column is exclusive.
    pub line: usize,
    pub column: usize,
    pub end_line: usize,
    pub end_column: usize,
    /// Identifies the finding without depending on its line number.
    pub fingerprint: String,
}

pub struct Reporter<'a> {
    lines: &'a [Line<'a>],
    limits: Limits,
    diagnostics: Vec<Diagnostic>,
    occurrences: HashMap<String, usize>,
}

impl<'a> Reporter<'a> {
    pub fn new(lines: &'a [Line<'a>], limits: Limits) -> Self {
        Self {
            lines,
            limits,
            diagnostics: Vec::new(),
            occurrences: HashMap::new(),
        }
    }

    pub fn active(&self, rule: &str) -> bool {
        self.limits.get(rule).is_some()
    }

    /// Whether the rule is active and `measure` is above its limit.
    pub fn exceeds(&self, rule: &str, measure: usize) -> bool {
        self.limits.get(rule).is_some_and(|limit| measure > limit)
    }

    /// Report zero-based inclusive rows. Returns whether a diagnostic was added.
    pub fn report(
        &mut self,
        rule: &'static str,
        measure: usize,
        rows: (usize, usize),
        message: impl Into<String>,
        suggestion: &'static str,
    ) -> bool {
        self.report_at(rule, measure, rows, message, suggestion, None)
    }

    /// Like `report`, with a fingerprint based on `anchor` instead of the first row.
    pub fn report_at(
        &mut self,
        rule: &'static str,
        measure: usize,
        (start, end): (usize, usize),
        message: impl Into<String>,
        suggestion: &'static str,
        anchor: Option<String>,
    ) -> bool {
        let Some(limit) = self.limits.get(rule).filter(|limit| measure > *limit) else {
            return false;
        };
        let (Some(from), Some(to)) = (self.lines.get(start), self.lines.get(end)) else {
            return false;
        };
        let anchor = anchor.unwrap_or_else(|| {
            let code = trim(&from.code);
            collapse_spaces(if code.is_empty() {
                trim(from.text)
            } else {
                code
            })
        });
        let key = serde_json::json!([rule, anchor]).to_string();
        let occurrence = self.occurrences.entry(key.clone()).or_default();
        let digest = Sha256::digest(serde_json::json!([key, *occurrence]).to_string());
        *occurrence += 1;
        let fingerprint = digest.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
        let column = if trim(from.text).is_empty() {
            1
        } else {
            indentation(from.text).len() + 1
        };
        let message = message.into();
        self.diagnostics.push(Diagnostic {
            rule,
            measure,
            limit,
            message: format!("{message} ({measure}, limit {limit})."),
            suggestion,
            line: start + 1,
            column,
            end_line: end + 1,
            end_column: utf16_len(to.text) + 1,
            fingerprint,
        });
        true
    }

    pub fn finish(mut self) -> Vec<Diagnostic> {
        self.diagnostics
            .sort_by(|a, b| (a.line, a.column, a.rule).cmp(&(b.line, b.column, b.rule)));
        self.diagnostics
    }
}

fn collapse_spaces(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for ch in text.chars() {
        if !is_space(ch) {
            collapsed.push(ch);
        } else if !in_space {
            collapsed.push(' ');
        }
        in_space = is_space(ch);
    }
    collapsed
}
