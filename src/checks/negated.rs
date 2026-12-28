//! Negated condition groups that must be inverted mentally.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_closing, is_word, starts_with_any, tokens};

struct Group {
    /// The negation in front of the group: `!` or `not`.
    mark: &'static str,
    row: usize,
    negations: usize,
    and: bool,
    or: bool,
}

#[derive(Default)]
struct Frame {
    /// Whether this parenthesis is the negated one, not a nested one.
    owner: bool,
    group: Option<usize>,
}

/// Whether a value ends with `token`, so that a following `(` is a call.
fn ends_value(token: &str) -> bool {
    let operand = token.starts_with(is_word) || is_closing(token) || matches!(token, "@" | ">");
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
                | "in"
                | "is"
                | "as"
                | "if"
                | "elif"
                | "while"
                | "assert"
                | "and"
                | "or"
                | "not"
                | "when"
                | "else"
                | "do"
        )
}

fn is_empty_value(token: &str) -> bool {
    matches!(token, "null" | "undefined" | "None" | "nil")
}

impl Group {
    fn read(&mut self, token: &str, previous: &str, before_previous: &str) {
        let (and, or) = if self.mark == "!" {
            ("&&", "||")
        } else {
            ("and", "or")
        };
        self.and |= token == and;
        self.or |= token == or;
        // "x != null" reads as "x is set", so it is not another inversion.
        let compared =
            matches!(previous, "!=" | "!==") || (previous == "not" && before_previous == "is");
        self.negations += usize::from(compared && !is_empty_value(token));
        let asserted = token == "!" && ends_value(previous);
        self.negations += usize::from(token == self.mark && previous != "is" && !asserted);
    }

    // !(a && b) reads as "not all" and !(a || b) as "none". Only report groups
    // where another negation or mixed operators must be inverted in the head.
    fn report(&self, end: usize, reporter: &mut Reporter) {
        if !self.and && !self.or {
            return;
        }
        reporter.report(
            "negated-group",
            self.negations + usize::from(self.and && self.or),
            (self.row, end),
            "A negated group must be inverted mentally before it can be understood",
            "State the condition directly or name the positive case. Check every combination and keep short-circuit order.",
        );
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let operators = |rest: &str| starts_with_any(rest, &["!==", "!=", "===", "==", "&&", "||"]);
    let mut groups: Vec<Group> = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut previous = "";
    let mut before_previous = "";
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        for token in tokens(code, is_word, operators) {
            let token = token.text;
            let group = stack.last().and_then(|frame| frame.group);
            if token == "(" {
                // In callback!(value) the mark asserts non-null instead of negating.
                let asserted = previous == "!" && ends_value(before_previous);
                let mark = match previous {
                    "!" if !asserted => Some("!"),
                    "not" => Some("not"),
                    _ => None,
                };
                if let Some(mark) = mark.filter(|_| group.is_none()) {
                    groups.push(Group {
                        mark,
                        row,
                        negations: 0,
                        and: false,
                        or: false,
                    });
                    stack.push(Frame {
                        owner: true,
                        group: Some(groups.len() - 1),
                    });
                } else {
                    // Plain parentheses belong to the group. Call arguments do not.
                    stack.push(Frame {
                        owner: false,
                        group: group.filter(|_| !ends_value(previous) && !asserted),
                    });
                }
            } else if token == "[" || token == "{" {
                stack.push(Frame::default());
            } else if is_closing(token) {
                let closed = stack.pop().filter(|frame| frame.owner);
                if let Some(group) = closed.and_then(|frame| frame.group) {
                    groups[group].report(row, reporter);
                }
            } else if let Some(group) = group {
                groups[group].read(token, previous, before_previous);
            }
            before_previous = previous;
            previous = token;
        }
    }
}
