//! Null-aware operators and assertions crowding one expression.

use std::collections::HashSet;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_closing, is_word, starts_with_any, tokens, trim_start};

struct Expression {
    start: usize,
    end: usize,
    count: usize,
    fallbacks: usize,
    fields: usize,
    complex: bool,
}

/// `outer` is the suspended receiver of a call or index. Plain parentheses
/// have none and keep the same expression.
struct Frame {
    group: bool,
    outer: Option<Expression>,
}

fn operator(rest: &str) -> usize {
    if let Some(after) = rest.strip_prefix("?.") {
        return if after.starts_with(|ch: char| ch.is_ascii_digit()) {
            0
        } else {
            2
        };
    }
    if let Some(after) = rest.strip_prefix("?[") {
        return if trim_start(after).starts_with(']') {
            0
        } else {
            2
        };
    }
    starts_with_any(
        rest,
        &["??=", "??", "!==", "!=", "===", "==", "=>", "&&", "||"],
    )
}

fn continues(token: &str) -> bool {
    matches!(token, "??" | "?." | "?[" | ".")
}

fn is_value(token: &str) -> bool {
    let operand = token.starts_with(is_word) || token == "@" || is_closing(token);
    operand
        && !matches!(
            token,
            "return"
                | "throw"
                | "yield"
                | "await"
                | "case"
                | "typeof"
                | "void"
                | "new"
                | "in"
                | "is"
                | "as"
        )
}

struct Nulls<'r, 'l> {
    expression: Option<Expression>,
    rows: HashSet<usize>,
    reporter: &'r mut Reporter<'l>,
}

impl Nulls<'_, '_> {
    fn finish(&mut self) {
        let Some(expression) = self.expression.take() else {
            return;
        };
        // Flat alternatives like name ?? profile?.name ?? user?.email are
        // still easy to scan. Count decisions, not each single field access.
        let flat = expression.fallbacks >= 2 && !expression.complex;
        let reported = self.reporter.report(
            "null-safety-noise",
            if flat {
                expression.fallbacks
            } else {
                expression.count
            },
            (expression.start, expression.end),
            "Many null checks and assertions obscure which value is used",
            "Name an intermediate value or use a guard, preserving lazy fallback evaluation.",
        );
        if reported {
            self.rows.extend(expression.start..=expression.end);
        }
    }
}

/// Returns the rows covered by a reported expression.
pub fn check(lines: &[Line], reporter: &mut Reporter) -> HashSet<usize> {
    let mut nulls = Nulls {
        expression: None,
        rows: HashSet::new(),
        reporter,
    };
    let mut stack: Vec<Frame> = Vec::new();
    let mut previous = "";
    let mut value = false;
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        for (position, found) in tokens(code, is_word, operator).enumerate() {
            let token = found.text;
            if position == 0 && !continues(token) && !continues(previous) && !is_closing(token) {
                nulls.finish();
                value = false;
            }
            if matches!(
                token,
                "," | ";" | "?" | ":" | "=" | "=>" | "??=" | "&&" | "||"
            ) {
                nulls.finish();
                value = false;
                previous = token;
                continue;
            }
            if is_closing(token)
                && let Some(frame) = stack.pop()
                && !frame.group
            {
                nulls.finish();
                nulls.expression = frame.outer;
            }
            let expression = nulls.expression.get_or_insert(Expression {
                start: row,
                end: row,
                count: 0,
                fallbacks: 0,
                fields: 0,
                complex: false,
            });
            expression.end = row;
            let assertion =
                token == "!" && value && !trim_start(&code[found.at + 1..]).starts_with(':');
            if token == "??" {
                expression.count += 1;
                expression.fallbacks += 1;
                expression.fields = 0;
            } else if token == "?." {
                expression.count += 1;
                expression.fields += 1;
                expression.complex |= expression.fields > 1;
            } else if assertion || (token == "?[" && value) {
                expression.count += 1;
                expression.complex = true;
            }
            // Calls and indexes suspend their receiver. Plain parentheses keep
            // the same expression, as in (user?.profile ?? guest)?.name!.
            if matches!(token, "?[" | "(" | "{" | "[") {
                let group = token == "(" && !value && previous != "?.";
                let outer = if group { None } else { nulls.expression.take() };
                stack.push(Frame { group, outer });
            }
            value = assertion || is_value(token);
            previous = token;
        }
    }
    nulls.finish();
    while let Some(frame) = stack.pop() {
        if !frame.group {
            nulls.expression = frame.outer;
            nulls.finish();
        }
    }
    nulls.rows
}
