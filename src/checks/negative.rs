//! Short negated branches that push the main path into `else`.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::trim;

#[derive(Default)]
struct Block {
    /// The row of a negated condition that opened this block.
    start: Option<usize>,
    /// The row of the negated condition this `else` belongs to.
    main: Option<usize>,
    first_row: Option<usize>,
}

/// Restrict negation to a single flag, member or predicate call.
fn is_negated_condition(code: &str) -> bool {
    code.starts_with("if")
        && pattern!(r"^if\s*\(\s*!\s*[\w$]+(?:\s*\??\.\s*[\w$]+)*(?:\s*\([^()]*\))?\s*\)$")
            .is_match(code)
}

/// Split around braces so inline bodies count, but delimiter rows don't.
fn parts(code: &str) -> impl Iterator<Item = &str> {
    code.split_inclusive(['{', '}'])
        .flat_map(|part| {
            let brace = part.len() - usize::from(part.ends_with(['{', '}']));
            [&part[..brace], &part[brace..]]
        })
        .map(trim)
        .filter(|part| !part.is_empty())
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut stack: Vec<Block> = Vec::new();
    let mut previous = "";
    let mut previous_line = None;
    let mut candidate = None;
    let mut after_else = false;
    let mut row = 0;
    for (index, Line { code, .. }) in lines.iter().enumerate() {
        if trim(code).is_empty() {
            continue;
        }
        row += 1;
        for token in parts(code) {
            if token != "}"
                && let Some(parent) = stack.last_mut()
            {
                parent.first_row.get_or_insert(row);
            }
            if token == "{" {
                let negated = !after_else && is_negated_condition(previous);
                stack.push(Block {
                    start: previous_line.filter(|_| negated),
                    main: candidate.filter(|_| previous == "else"),
                    first_row: None,
                });
            } else if token == "}" {
                let block = stack.pop().unwrap_or_default();
                candidate = None;
                if let Some(first_row) = block.first_row {
                    let size = row - first_row + usize::from(previous_line == Some(index));
                    candidate = block.start.filter(|_| (1..=2).contains(&size));
                    if let Some(main) = block.main {
                        reporter.report(
                            "negative-first-branch",
                            size,
                            (main, index),
                            "A short negated branch puts the longer main path in else",
                            "Consider putting the positive case first and swapping the branches. Preserve both outcomes and avoid double negatives.",
                        );
                    }
                }
            } else if token != "else" || previous != "}" {
                candidate = None;
            }
            after_else = previous == "else";
            previous = token;
            previous_line = Some(index);
        }
    }
}
