//! Decisions inside string interpolation, where they look like plain text.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_word, starts_with_any, tokens};

/// Choices and closures inside one `${...}`. A choice between strings that
/// contain more code counts once more.
fn decisions(line: &Line) -> usize {
    let operators = |rest: &str| starts_with_any(rest, &["??=", "??", "&&", "||", "=>"]);
    let own = tokens(&line.code, is_word, operators).filter(|token| match token.text {
        // Without spaces this is a nullable type or a null-aware access.
        "?" => line.code[..token.at].ends_with(' ') && line.code[token.at + 1..].starts_with(' '),
        text => matches!(text, "??" | "&&" | "||" | "=>"),
    });
    let own = own.count();
    let mut inner = line.interpolations.iter();
    let nested = own > 0 && inner.any(|inner| !inner.text.chars().all(is_word));
    own + usize::from(nested) + line.interpolations.iter().map(decisions).sum::<usize>()
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    for (row, line) in lines.iter().enumerate() {
        reporter.report(
            "logic-in-string",
            line.interpolations.iter().map(decisions).max().unwrap_or(0),
            (row, row),
            "A string hides decisions that look like plain text",
            "Compute the value above the string and insert it by name.",
        );
    }
}
