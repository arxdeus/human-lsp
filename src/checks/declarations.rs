//! Declarations sharing a row or scattered across one indentation region.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{display_width, indentation, is_space, trim_start};

#[derive(Default)]
struct State {
    stack: Vec<char>,
    declaration: bool,
    in_type: bool,
    more: bool,
}

#[derive(Default)]
struct Region {
    indent: usize,
    runs: usize,
    in_run: bool,
    first: Option<usize>,
    last: usize,
}

fn closing(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        _ => None,
    }
}

fn is_plain_binding(code: &str) -> bool {
    pattern!(r"^[A-Za-z_$][\w$]*(?=\s*(?:[=,:;!?}]|$))").is_match(code)
}

/// Offset of a name that follows a type, as in `Map<String, int> totals =`.
fn typed_name(code: &str) -> Option<usize> {
    pattern!(concat!(
        r"^(?:(?:late|static)\s+)*",
        r"(?!return\b|throw\b|yield\b|await\b|new\b|case\b|else\b|break\b|continue\b|in\b|of\b|type\b|import\b|export\b)",
        r"(?:[A-Za-z_$][\w$]*\.)*[A-Za-z_$][\w$]*(?:\s*<[\w$.,?<>\s]+>)?\??\s+",
        r"([A-Za-z_$][\w$]*)(?=\s*(?:=(?!=|>)|[,;}]|$))",
    ))
    .captures(code)
    .and_then(|found| found.get(1))
    .map(|name| name.start())
}

/// Offset of the first binding if a declaration starts here.
fn declaration_start(code: &str) -> Option<usize> {
    if !code.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_' || ch == '$') {
        return None;
    }
    let keyword =
        pattern!(r"^((?:(?:export|declare|late|static)\s+)*(?:let|const|var|final)\s+)[\w$\[({]");
    if let Some(prefix) = keyword.captures(code).and_then(|found| found.get(1)) {
        // Dart final/const can include a type before the binding name.
        let rest = &code[prefix.end()..];
        let typed = typed_name(rest);
        if typed.is_none() && !is_plain_binding(rest) && !rest.starts_with(['[', '{', '(']) {
            return None;
        }
        return Some(prefix.end() + typed.unwrap_or(0));
    }
    typed_name(code)
}

fn opens_type_arguments(code: &str, index: usize, in_type: bool) -> bool {
    let rest = trim_start(&code[index + 1..]);
    if !rest.starts_with(|ch: char| ch.is_ascii_alphanumeric() || "_$({".contains(ch)) {
        return false;
    }
    if in_type {
        return true;
    }
    // In an initializer, require a visible type-argument use, such as a call
    // or Dart collection literal. A comparison like x < y must not eat commas.
    if !pattern!(r"[\w$.)\]>]$|(?:=|\bconst)\s*$").is_match(&code[..index]) {
        return false;
    }
    let mut depth = 1;
    for (offset, ch) in code[index + 1..].char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    let after = trim_start(&code[index + offset + 2..]);
                    return after.starts_with(['(', '[', '{', '.']) || after.starts_with("?.");
                }
            }
            _ if ch.is_ascii_alphanumeric() || is_space(ch) || "_$.,?{}[]():|&".contains(ch) => {}
            _ => return false,
        }
    }
    false
}

/// Count bindings on a row. Also tells whether the row continues a statement.
fn scan_row(code: &str, state: &mut State) -> (usize, bool) {
    let continued = !state.stack.is_empty() || state.more;
    let mut count = 0;
    let mut boundary = !continued;
    let mut next_binding = std::mem::take(&mut state.more);
    let mut at = 0;
    while let Some(ch) = code[at..].chars().next() {
        let index = at;
        at += ch.len_utf8();
        if is_space(ch) {
            continue;
        }
        if let Some(top) = state.stack.last().copied() {
            if ch == top {
                state.stack.pop();
            } else if let Some(close) = closing(ch) {
                state.stack.push(close);
            } else if ch == '<' && (top == '>' || opens_type_arguments(code, index, state.in_type))
            {
                state.stack.push('>');
            }
            continue;
        }
        if boundary {
            boundary = false;
            if let Some(start) = declaration_start(&code[index..]) {
                state.declaration = true;
                state.in_type = false;
                next_binding = true;
                at = index + start;
                continue;
            }
        }
        if next_binding {
            if "[{(".contains(ch) || is_plain_binding(&code[index..]) {
                count += 1;
            }
            next_binding = false;
        }
        if ch == ';' || ch == '}' || (ch == '{' && !state.declaration) {
            boundary = true;
            state.declaration = false;
        } else if let Some(close) = closing(ch) {
            state.stack.push(close);
        } else if state.declaration {
            match ch {
                ':' => state.in_type = true,
                '=' => state.in_type = false,
                '<' if opens_type_arguments(code, index, state.in_type) => state.stack.push('>'),
                ',' => {
                    next_binding = true;
                    state.in_type = false;
                }
                _ => {}
            }
        }
    }
    state.more = next_binding && state.declaration;
    if !state.more && state.stack.is_empty() {
        state.declaration = false;
        state.in_type = false;
    }
    (count, continued)
}

fn finish(region: Region, reporter: &mut Reporter) {
    if let Some(first) = region.first.filter(|_| region.indent > 0) {
        reporter.report(
            "scattered-declarations",
            region.runs,
            (first, region.last),
            "Local declarations are scattered across this indentation region",
            "Keep related declarations together when that preserves scope, control flow, and initialization order.",
        );
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut regions: Vec<Region> = Vec::new();
    let mut state = State::default();
    for (row, line) in lines.iter().enumerate() {
        if line.code.chars().all(|ch| is_space(ch) || ch == ';') {
            continue;
        }
        let (count, continued) = scan_row(&line.code, &mut state);
        reporter.report(
            "mixed-declarations",
            if count > 1 { count } else { 0 },
            (row, row),
            "Several declarations share one physical line",
            "Put one declaration on each line while preserving scope, control flow, and initialization order.",
        );
        if continued {
            continue;
        }
        let indent = display_width(indentation(line.text));
        while let Some(region) = regions.pop_if(|region| region.indent > indent) {
            finish(region, reporter);
        }
        if regions.last().is_none_or(|region| region.indent < indent) {
            regions.push(Region {
                indent,
                ..Region::default()
            });
        }
        if let Some(region) = regions.last_mut() {
            if count > 0 {
                region.runs += usize::from(!region.in_run);
                region.first.get_or_insert(row);
                region.last = row;
            }
            region.in_run = count > 0;
        }
    }
    while let Some(region) = regions.pop() {
        finish(region, reporter);
    }
}
