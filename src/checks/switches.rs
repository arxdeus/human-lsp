//! Switches whose arms need several complex patterns or guards.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_ascii_word, is_closing, is_opening, starts_with_any, tokens};

#[derive(Default)]
struct Arm {
    start: Option<usize>,
    complex: bool,
}

struct Body {
    start: usize,
    count: usize,
    statement: bool,
    arm: Option<Arm>,
}

impl Body {
    /// Only separators at the switch body's own depth delimit arms. In particular,
    /// commas in records and arrows in callbacks belong to their enclosing group.
    fn scan(&mut self, token: &str, row: usize) {
        if token == "case" || token == "default" {
            self.statement = true;
            self.arm = Some(Arm {
                start: Some(row),
                complex: false,
            });
            return;
        }
        if !self.statement && token == "," {
            self.arm = Some(Arm::default());
            return;
        }
        let Some(arm) = &mut self.arm else {
            return;
        };
        if token == "=>" || (self.statement && token == ":") {
            if arm.complex || arm.start.is_some_and(|start| start < row) {
                self.count += 1;
            }
            self.arm = None;
            return;
        }
        arm.start.get_or_insert(row);
        if token == "when" || is_opening(token) {
            arm.complex = true;
        }
    }
}

#[derive(Default)]
struct Frame {
    /// The row of a `switch` keyword directly before this parenthesis.
    subject: Option<usize>,
    body: Option<Body>,
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut stack: Vec<Frame> = Vec::new();
    let mut keyword = None;
    let mut header = None;
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        if stack.is_empty() && keyword.is_none() && header.is_none() && !code.contains("switch") {
            continue;
        }
        for token in tokens(code, is_ascii_word, |rest| starts_with_any(rest, &["=>"])) {
            let token = token.text;
            if token != "}"
                && let Some(body) = stack.last_mut().and_then(|frame| frame.body.as_mut())
            {
                body.scan(token, row);
            }
            let start: Option<usize> = header.take();
            if is_opening(token) {
                stack.push(Frame {
                    subject: keyword.filter(|_| token == "("),
                    body: start.filter(|_| token == "{").map(|start| Body {
                        start,
                        count: 0,
                        statement: false,
                        arm: Some(Arm::default()),
                    }),
                });
            } else if is_closing(token)
                && let Some(frame) = stack.pop()
            {
                if token == ")" {
                    header = frame.subject;
                }
                if let Some(body) = frame.body {
                    reporter.report(
                        "busy-switch",
                        body.count,
                        (body.start, row),
                        "Several switch arms use complex patterns or guards",
                        "Move related checks into a named helper or simplify the patterns. Preserve arm order.",
                    );
                }
            }
            keyword = (token == "switch").then_some(row);
        }
    }
}
