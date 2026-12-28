//! Awaits hidden inside arguments, sibling waits and mixed async styles.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_ascii_word, is_closing, is_opening, trim, trim_start};

/// An awaited expression together with the awaits in its arguments.
struct Sequence {
    first: usize,
    last: usize,
    depth: usize,
    siblings: bool,
}

struct Call {
    start: usize,
    count: usize,
}

#[derive(Default)]
struct Frame {
    /// The await being read in this frame and the row where it starts.
    sequence: Option<(usize, usize)>,
    /// The enclosing await whose arguments contain this frame.
    owner: Option<usize>,
    outer_depth: usize,
    then: Option<usize>,
    call: Option<Call>,
    awaited: bool,
    /// The frame to restore after an arrow body.
    resume: Option<Box<Frame>>,
}

struct Awaits<'r, 'l> {
    sequences: Vec<Sequence>,
    frame: Frame,
    reporter: &'r mut Reporter<'l>,
}

impl Awaits<'_, '_> {
    fn finish(&mut self) {
        let then = self.frame.then.take();
        let Some((id, start)) = self.frame.sequence.take() else {
            return;
        };
        let sequence = &self.sequences[id];
        let explained = sequence.siblings && sequence.depth == 2;
        if self.frame.owner.is_none() && sequence.depth > 1 && !explained {
            self.reporter.report(
                "nested-await",
                sequence.depth,
                (sequence.first, sequence.last),
                "An awaited call hides another await in its arguments",
                "Name the awaited input before the outer call. Preserve evaluation order and error handling.",
            );
        }
        if let Some(then) = then {
            self.reporter.report(
                "mixed-async-style",
                1,
                (start, then),
                "The same step combines await and a then callback",
                "Consider naming the awaited result and the following step. Keep error handling and cleanup in the same scope.",
            );
        }
    }

    fn start(&mut self, row: usize) {
        self.finish();
        if let Some(call) = self.frame.call.as_mut().filter(|_| !self.frame.awaited) {
            call.count += 1;
            self.frame.awaited = true;
        }
        let id = self.frame.owner.unwrap_or_else(|| {
            self.sequences.push(Sequence {
                first: row,
                last: row,
                depth: 1,
                siblings: false,
            });
            self.sequences.len() - 1
        });
        self.frame.sequence = Some((id, row));
        let sequence = &mut self.sequences[id];
        if self.frame.outer_depth + 1 > sequence.depth {
            sequence.depth = self.frame.outer_depth + 1;
            sequence.last = row;
        }
    }

    fn enter(&mut self, token: &str, previous: &str, row: usize) -> Frame {
        // The batch rule explains these cases more accurately.
        let batch = ["Future", "Promise"].iter().any(|name| {
            previous
                .strip_prefix(name)
                .is_some_and(|rest| trim_start(rest).starts_with('.'))
        });
        let inner = if token == "{" || batch {
            Frame::default()
        } else {
            let sequence = self.frame.sequence.map(|(id, _)| id);
            Frame {
                owner: sequence.or(self.frame.owner),
                outer_depth: self.frame.outer_depth + usize::from(sequence.is_some()),
                call: (token == "(" && is_call_head(previous)).then_some(Call {
                    start: row,
                    count: 0,
                }),
                ..Frame::default()
            }
        };
        std::mem::replace(&mut self.frame, inner)
    }

    /// Leave an arrow body and return to the arguments around it.
    fn resume(&mut self) {
        if let Some(frame) = self.frame.resume.take() {
            self.frame = *frame;
        }
    }

    fn finish_call(&mut self, row: usize) {
        let Some(call) = &self.frame.call else {
            return;
        };
        let reported = self.reporter.report(
            "async-argument-soup",
            call.count,
            (call.start, row),
            "Several arguments hide separate waits inside one call",
            "Name the awaited inputs in evaluation order. Keep side effects, error handling and lazy branches intact.",
        );
        // At depth two the same input waits would also trigger nested-await.
        if let Some(owner) = self.frame.owner.filter(|_| reported) {
            self.sequences[owner].siblings = true;
        }
    }
}

fn is_call_head(token: &str) -> bool {
    token.ends_with(|ch: char| is_ascii_word(ch) || matches!(ch, '>' | ']' | ')'))
        && !matches!(
            token,
            "await"
                | "return"
                | "yield"
                | "case"
                | "if"
                | "for"
                | "while"
                | "switch"
                | "catch"
                | "throw"
                | "assert"
        )
}

/// Whether a statement can end after `token` without a semicolon.
fn can_end_statement(token: &str) -> bool {
    token != "await"
        && (token == ")" || token == "]" || token.starts_with(is_ascii_word))
        && token.chars().skip(1).all(is_ascii_word)
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    // Delimiters preserve the outer call while reading its arguments. A callback
    // starts its own sequence: its await is not an input to the enclosing call.
    let words = pattern!(concat!(
        r"\b(?:Future\s*\.\s*wait|Promise\s*\.\s*all)\b(?:\s*<[^;()]*>)?",
        r"|\??\.\s*then\s*(?:<[^;()]*>)?\s*(?=\()|=>|\?\?|&&|\|\||[\w$]+|\S",
    ));
    let mut awaits = Awaits {
        sequences: Vec::new(),
        frame: Frame::default(),
        reporter,
    };
    let mut stack: Vec<Frame> = Vec::new();
    let mut previous = "";
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        if trim(code).is_empty() {
            continue;
        }
        // JS and other languages can terminate a statement without a semicolon.
        if can_end_statement(previous) && trim_start(code).starts_with(is_ascii_word) {
            awaits.finish();
        }
        for token in words.find_iter(code) {
            if token == "await" && previous != "." && previous != "for" {
                awaits.start(row);
            } else if token.starts_with(['.', '?']) && token.contains("then") {
                if awaits.frame.sequence.is_some() {
                    awaits.frame.then.get_or_insert(row);
                }
            } else if is_opening(token) {
                stack.push(awaits.enter(token, previous, row));
            } else if is_closing(token) {
                awaits.finish();
                awaits.resume();
                if token == ")" {
                    awaits.finish_call(row);
                }
                awaits.frame = stack.pop().unwrap_or_default();
            } else if token == "=>" {
                awaits.finish();
                let frame = std::mem::take(&mut awaits.frame);
                awaits.frame.resume = match frame.resume {
                    Some(outer) => Some(outer),
                    None => Some(Box::new(frame)),
                };
            } else if token == "," {
                awaits.finish();
                // An arrow body ends at the next sibling. Restore the surrounding await.
                awaits.resume();
                awaits.frame.awaited = false;
            } else if token == ";" {
                awaits.finish();
                awaits.frame = Frame::default();
            } else if matches!(
                token,
                "for" | "=" | "?" | ":" | "&&" | "||" | "??" | "+" | "-" | "*" | "/"
            ) {
                awaits.finish();
            }
            previous = token;
        }
    }
    awaits.finish();
}
