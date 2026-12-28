//! Local flags flipped by separate checks before they control a branch.

use std::collections::{HashMap, HashSet};

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_ascii_word, starts_with_any, tokens};

struct Flag<'a> {
    row: usize,
    initial: &'a str,
    /// Conditions that flip the flag, identified by their token index.
    checks: HashSet<usize>,
}

#[derive(Default)]
struct Scope<'a> {
    /// Known local names. A name without a flag is not a candidate.
    flags: HashMap<&'a str, Option<Flag<'a>>>,
    conditional: bool,
    start: usize,
}

struct Tokens<'a>(Vec<(&'a str, usize)>);

impl<'a> Tokens<'a> {
    fn new(lines: &'a [Line]) -> Self {
        let operators = |rest: &str| starts_with_any(rest, &["===", "==", "!==", "!=", "=>"]);
        let mut all = Vec::new();
        // Keep physical row numbers even when several statements share a line.
        for (row, Line { code, .. }) in lines.iter().enumerate() {
            all.extend(tokens(code, is_ascii_word, operators).map(|token| (token.text, row)));
        }
        Self(all)
    }

    fn at(&self, index: usize) -> &'a str {
        self.0.get(index).map_or("", |token| token.0)
    }

    fn before(&self, index: usize) -> &'a str {
        index.checked_sub(1).map_or("", |index| self.at(index))
    }

    /// Whether a complete `true` or `false` value stands at `index`.
    fn is_literal(&self, index: usize) -> bool {
        matches!(self.at(index), "true" | "false")
            && self
                .0
                .get(index + 1)
                .is_none_or(|(next, row)| matches!(*next, ";" | "}") || *row > self.0[index].1)
    }

    /// The closing parenthesis of an `if` at `start`.
    fn condition_end(&self, start: usize) -> Option<usize> {
        let mut depth = 1;
        for (index, (text, _)) in self.0.iter().enumerate().skip(start + 2) {
            match *text {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(index);
                    }
                }
                ";" | "}" => return None,
                _ => {}
            }
        }
        None
    }
}

fn is_marker(text: &str) -> bool {
    matches!(text, "var" | "let" | "bool" | "boolean" | "const" | "final")
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    if !lines.iter().any(|line| {
        ["var", "let", "bool"]
            .iter()
            .any(|word| line.code.contains(word))
    }) {
        return;
    }
    let tokens = Tokens::new(lines);
    // Only connect sibling checks. A nested function or unrelated block gets
    // its own candidates, never the enclosing function's conditional writes.
    let mut outer: Vec<Scope> = Vec::new();
    let mut scope = Scope::default();
    let mut body = None;
    let mut next = 0;
    while next < tokens.0.len() {
        let index = next;
        next += 1;
        let (text, row) = tokens.0[index];
        if text == "{" {
            let inner = Scope {
                conditional: body == Some(index),
                start: index,
                ..Scope::default()
            };
            outer.push(std::mem::replace(&mut scope, inner));
        } else if text == "}" {
            if let Some(enclosing) = outer.pop() {
                scope = enclosing;
            }
        } else if is_marker(text) {
            let typed =
                tokens.at(index + 2) == ":" && matches!(tokens.at(index + 3), "boolean" | "bool");
            let value = index + if typed { 5 } else { 3 };
            let candidate = !matches!(text, "const" | "final")
                && tokens.at(value - 1) == "="
                && tokens.is_literal(value);
            let flag = candidate.then(|| Flag {
                row,
                initial: tokens.at(value),
                checks: HashSet::new(),
            });
            scope.flags.insert(tokens.at(index + 1), flag);
            next += 1;
        } else if text == "if" && tokens.at(index + 1) == "(" && tokens.before(index) != "." {
            let Some(end) = tokens.condition_end(index) else {
                continue;
            };
            let subject = index + if tokens.at(index + 2) == "!" { 3 } else { 2 };
            let name = tokens.at(subject);
            if subject + 1 == end
                && let Some(known) = scope.flags.get_mut(name)
                && let Some(flag) = known.take_if(|flag| !flag.checks.is_empty())
            {
                reporter.report(
                    "flag-driven-flow",
                    flag.checks.len(),
                    (flag.row, tokens.0[end].1),
                    format!("Separate checks change {name} before it controls a branch"),
                    "Extract a named decision, preserving check order and side effects. Only short-circuit independent, pure checks.",
                );
            }
            body = Some(end + 1);
            next = end + 1;
        } else if tokens.at(index + 1) == "=" && tokens.before(index) != "." {
            let enclosing = scope.conditional && !scope.flags.contains_key(text);
            let check = if enclosing {
                Some(scope.start)
            } else {
                (body == Some(index)).then_some(index)
            };
            let owner = if enclosing {
                outer.last_mut()
            } else {
                Some(&mut scope)
            };
            let Some(known) = owner.and_then(|owner| owner.flags.get_mut(text)) else {
                continue;
            };
            let flips =
                |flag: &Flag| tokens.is_literal(index + 2) && tokens.at(index + 2) != flag.initial;
            match (known.as_mut().filter(|flag| flips(flag)), check) {
                (Some(flag), Some(check)) => {
                    flag.checks.insert(check);
                }
                _ => *known = None,
            }
        }
    }
}
