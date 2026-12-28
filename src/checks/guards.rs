//! Runs of consecutive early exits before the main path.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::trim;

/// Returns the last row of a guard that starts at `start`.
fn guard_end(rows: &[&str], start: usize) -> Option<usize> {
    let header = trim(rows[start].strip_prefix("if")?);
    let mut rest = header.strip_prefix('(')?;
    let mut row = start;
    let mut depth = 1;
    let after_condition = loop {
        let end = rest.char_indices().find_map(|(index, ch)| {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index + 1)
        });
        if let Some(end) = end {
            break trim(&rest[end..]);
        }
        row += 1;
        rest = rows.get(row)?;
    };

    let next_row = |row: &mut usize| {
        *row += 1;
        rows.get(*row).copied().unwrap_or_default()
    };
    rest = after_condition;
    if rest.is_empty() {
        rest = next_row(&mut row);
    }
    let braced = rest.starts_with('{');
    if braced {
        rest = trim(&rest[1..]);
        if rest.is_empty() {
            rest = next_row(&mut row);
        }
    }
    if !pattern!(r"^(?:return|throw|continue|break)\b").is_match(rest) {
        return None;
    }

    // Allow a wrapped result call, but not additional statements in the body.
    let mut depth = 0i32;
    loop {
        depth += rest.matches('(').count() as i32 - rest.matches(')').count() as i32;
        if depth <= 0 {
            break;
        }
        row += 1;
        rest = rows.get(row)?;
    }
    if depth != 0 || !pattern!(r"^[^;{}]*;?\s*\}?$").is_match(rest) {
        return None;
    }
    if braced && !rest.ends_with('}') {
        return (rows.get(row + 1) == Some(&"}")).then_some(row + 1);
    }
    (braced == rest.ends_with('}')).then_some(row)
}

struct Run {
    rule: &'static str,
    count: usize,
    first: usize,
    last: usize,
}

fn flush(run: &mut Option<Run>, reporter: &mut Reporter) {
    let Some(run) = run.take() else {
        return;
    };
    let (message, suggestion) = if run.rule == "guard-wall" {
        (
            "Consecutive multiline guards delay the main path",
            "Keep simple exits compact or extract related checks into a named validator.",
        )
    } else {
        (
            "Consecutive one-line guards delay the main path",
            "Group related checks by purpose in a named validator.",
        )
    };
    reporter.report(
        run.rule,
        run.count,
        (run.first, run.last),
        message,
        suggestion,
    );
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let rows: Vec<&str> = lines.iter().map(|line| trim(&line.code)).collect();
    let mut run: Option<Run> = None;
    let mut row = 0;
    while row < rows.len() {
        let Some(end) = guard_end(&rows, row) else {
            flush(&mut run, reporter);
            row += 1;
            continue;
        };
        let rule = if end == row {
            "guard-run"
        } else {
            "guard-wall"
        };
        if run.as_ref().is_some_and(|run| run.rule != rule) {
            flush(&mut run, reporter);
        }
        let current = run.get_or_insert(Run {
            rule,
            count: 0,
            first: row,
            last: end,
        });
        current.count += 1;
        current.last = end;
        row = end + 1;
    }
    flush(&mut run, reporter);
}
