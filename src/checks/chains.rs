//! Calls nested on one row and long fluent chains.

use crate::lines::Line;
use crate::report::Reporter;

struct Chain {
    start: usize,
    end: usize,
    count: usize,
}

struct Frame {
    row: usize,
    call: bool,
    method: bool,
    receiver: Option<Chain>,
}

fn finish(chain: &mut Option<Chain>, reporter: &mut Reporter) {
    if let Some(chain) = chain.take() {
        reporter.report(
            "long-chain",
            chain.count,
            (chain.start, chain.end),
            "Many chained calls make intermediate results hard to track",
            "Name an intermediate result at a meaningful boundary, preserving evaluation order.",
        );
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    // Consume a call head as one token. Keep cascades and spreads distinct from
    // ordinary member access, and accept common generic methods like map<T>().
    let heads = pattern!(concat!(
        r"\??\.{2,}",
        r"|(?:\??\.\s*)?[\p{ID_Start}_$][\p{ID_Continue}$]*(?:<[\p{ID_Continue}$.,?<>\s]+>)?\s*\(",
        r"|[\p{ID_Continue}$]+|\S",
    ));
    let group = pattern!(
        r"^(?:if|while|for|switch|with|catch|return|throw|yield|case|await|assert|in|not|and|or)\s*\($"
    );
    let mut stack: Vec<Frame> = Vec::new();
    let mut chain: Option<Chain> = None;
    for (row, line) in lines.iter().enumerate() {
        let mut depth = 0i32;
        let mut peak = 0;
        for token in heads.find_iter(&line.code) {
            if token.ends_with('(') {
                let call = token != "(" && !group.is_match(token);
                let method = token.starts_with('.') || token.starts_with("?.");
                if !method {
                    finish(&mut chain, reporter);
                }
                // Suspend the receiver while reading arguments. A callback can have
                // its own chain, but its calls never extend the enclosing one.
                stack.push(Frame {
                    row,
                    call,
                    method,
                    receiver: chain.take(),
                });
                if call {
                    depth += 1;
                    peak = peak.max(depth);
                }
                continue;
            }
            finish(&mut chain, reporter);
            if token != ")" {
                continue;
            }
            let Some(frame) = stack.pop() else {
                continue;
            };
            if frame.call && frame.row == row {
                depth -= 1;
            }
            if frame.method {
                let mut receiver = frame.receiver.unwrap_or(Chain {
                    start: frame.row,
                    end: row,
                    count: 0,
                });
                receiver.count += 1;
                receiver.end = row;
                chain = Some(receiver);
            }
        }
        reporter.report(
            "horizontal-nesting",
            peak as usize,
            (row, row),
            "Nested calls on one row bury the innermost operation",
            "Split nested arguments across rows or name an intermediate value.",
        );
    }
    finish(&mut chain, reporter);
}
