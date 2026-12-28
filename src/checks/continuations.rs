//! Long chains of `then`, `catch` and similar continuations.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_word, tokens};

struct Chain {
    start: usize,
    end: usize,
    count: usize,
}

/// The part of a continuation call read so far.
#[derive(Default)]
struct Head {
    dot: Option<usize>,
    method: bool,
    angles: usize,
}

fn is_continuation(token: &str) -> bool {
    matches!(
        token,
        "then" | "catchError" | "whenComplete" | "catch" | "finally"
    )
}

/// A cascade or spread such as `..` and `?...`, or the null-aware access `?.`.
fn dots(rest: &str) -> usize {
    let access = rest.strip_prefix('?').unwrap_or(rest);
    let count = access.len() - access.trim_start_matches('.').len();
    if count > 1 || (count == 1 && access.len() < rest.len()) {
        rest.len() - access.len() + count
    } else {
        0
    }
}

pub fn mentioned(source: &str) -> bool {
    pattern!(r"\b(?:then|catchError|whenComplete|catch|finally)\b").is_match(source)
}

fn finish(chain: &mut Option<Chain>, reporter: &mut Reporter) {
    if let Some(chain) = chain.take() {
        reporter.report(
            "async-chain",
            chain.count,
            (chain.start, chain.end),
            "Many async continuations make error handling and cleanup hard to follow",
            "Name the stages or use await with matching error and finalization scopes. Preserve concurrency.",
        );
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut stack: Vec<Option<Chain>> = Vec::new();
    let mut chain: Option<Chain> = None;
    let mut head = Head::default();
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        for token in tokens(code, is_word, dots) {
            let token = token.text;
            // Keep a pending call head across rows, including nested Dart type arguments.
            if head.method && token == "<" {
                head.angles += 1;
                continue;
            }
            if head.angles > 0 {
                if token == ">" {
                    head.angles -= 1;
                    continue;
                }
                if token.chars().all(|ch| is_word(ch) || ".,?".contains(ch)) {
                    continue;
                }
            }
            if let Some(dot) = head.dot {
                if !head.method && is_continuation(token) {
                    head.method = true;
                    continue;
                }
                if head.method && head.angles == 0 && token == "(" {
                    // Suspend the receiver until its matching close. Callback chains are independent.
                    stack.push(Some(chain.take().unwrap_or(Chain {
                        start: dot,
                        end: row,
                        count: 0,
                    })));
                    head = Head::default();
                    continue;
                }
            } else if token == "." || token == "?." {
                head.dot = Some(row);
                continue;
            }
            finish(&mut chain, reporter);
            head = Head::default();
            if token == "(" {
                stack.push(None);
            } else if token == ")" {
                chain = stack.pop().flatten();
                if let Some(chain) = &mut chain {
                    chain.count += 1;
                    chain.end = row;
                }
            }
        }
    }
    finish(&mut chain, reporter);
}
