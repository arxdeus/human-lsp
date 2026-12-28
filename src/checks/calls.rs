//! Repeated result wrappers and unlabeled boolean arguments.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_ascii_word, is_space, trim, trim_end};

struct Wrapper<'a> {
    wrapper: &'a str,
    kind: &'a str,
    count: usize,
    first: usize,
    last: usize,
}

fn flush(groups: &mut Vec<Wrapper>, reporter: &mut Reporter) {
    for group in groups.drain(..) {
        reporter.report(
            "repeated-wrapper",
            group.count,
            (group.first, group.last),
            format!(
                "Repeated {} calls obscure the distinct {} values",
                group.wrapper, group.kind
            ),
            "Consider a named result constant or return the value directly if the API allows it. Keep any meaningful payload.",
        );
    }
}

fn check_wrappers(lines: &[Line], reporter: &mut Reporter) {
    let mut groups: Vec<Wrapper> = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        let code = trim(&line.code);
        if code.is_empty() {
            continue;
        }
        // A new method starts a new group. Sibling if bodies stay together.
        if code.ends_with('{')
            && !pattern!(r"^(?:if|else|for|while|switch|catch)\b").is_match(code)
            && pattern!(r"\)\s*(?:async\s*)?\{$").is_match(code)
        {
            flush(&mut groups, reporter);
        }
        // Match only a complete return of a wrapper around a qualified constant.
        // Avoid treating arbitrary nested arithmetic or a receipt with data as noise.
        if !code.contains("return") {
            continue;
        }
        let Some(found) = pattern!(
            r"\breturn\s+(?:const\s+|new\s+)?([A-Z]\w*)\s*\(\s*([A-Z]\w*)\.([a-zA-Z_]\w*)\s*,?\s*\)\s*;?\s*$"
        )
        .captures(code) else {
            continue;
        };
        let (Some(wrapper), Some(kind)) = (found.get(1), found.get(2)) else {
            continue;
        };
        let (wrapper, kind) = (wrapper.as_str(), kind.as_str());
        let same = |group: &Wrapper| group.wrapper == wrapper && group.kind == kind;
        if groups
            .iter()
            .any(|group| same(group) && row - group.last > 8)
        {
            flush(&mut groups, reporter);
        }
        if let Some(group) = groups.iter_mut().find(|group| same(group)) {
            group.count += 1;
            group.last = row;
        } else {
            groups.push(Wrapper {
                wrapper,
                kind,
                count: 1,
                first: row,
                last: row,
            });
        }
    }
    flush(&mut groups, reporter);
}

struct Frame {
    call: bool,
    start: usize,
    count: usize,
    token: String,
}

impl Frame {
    fn end_argument(&mut self) {
        self.count += usize::from(self.token == "true" || self.token == "false");
        self.token.clear();
    }
}

/// Whether an opening parenthesis after `before` belongs to a call.
fn follows_callee(before: &str) -> bool {
    let before = trim_end(before);
    if before.ends_with('>') {
        return true;
    }
    let name = &before[before.trim_end_matches(is_ascii_word).len()..];
    !name.is_empty()
        && !matches!(
            name,
            "return" | "yield" | "case" | "if" | "for" | "while" | "switch" | "catch"
        )
}

/// An argument counts only if its entire visible text is true or false.
/// Separate calls, named arguments and collection elements are not positional flags.
fn check_flags(lines: &[Line], reporter: &mut Reporter) {
    let mut stack: Vec<Frame> = Vec::new();
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        for (index, ch) in code.char_indices() {
            match ch {
                '(' | '[' | '{' => {
                    if let Some(top) = stack.last_mut() {
                        top.token = "*".to_string();
                    }
                    stack.push(Frame {
                        call: ch == '(' && follows_callee(&code[..index]),
                        start: row,
                        count: 0,
                        token: String::new(),
                    });
                }
                ')' | ']' | '}' => {
                    let Some(mut frame) = stack.pop() else {
                        continue;
                    };
                    if !frame.call || ch != ')' {
                        continue;
                    }
                    frame.end_argument();
                    reporter.report(
                        "positional-flags",
                        frame.count,
                        (frame.start, row),
                        "Multiple boolean arguments hide which options are enabled",
                        "Use named options where supported, or name the values locally without changing argument order.",
                    );
                }
                _ => {
                    let Some(top) = stack.last_mut().filter(|top| top.call) else {
                        continue;
                    };
                    if ch == ',' {
                        top.end_argument();
                    } else if !is_space(ch) && top.token.len() <= 5 {
                        top.token.push(ch);
                    }
                }
            }
        }
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    check_wrappers(lines, reporter);
    check_flags(lines, reporter);
}
