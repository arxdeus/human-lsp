//! Echoing comments, recurring literals and repeated constructor types.

use std::collections::HashMap;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_space, trim};

/// Split camelCase and snake_case into words separated by spaces.
fn spoken(name: &str) -> String {
    let mut words = String::with_capacity(name.len() + 4);
    let mut previous = ' ';
    for ch in name.chars() {
        let boundary =
            ch.is_ascii_uppercase() && (previous.is_ascii_lowercase() || previous.is_ascii_digit());
        if boundary || (ch == '_' && previous != '_') {
            words.push(' ');
        }
        if ch != '_' {
            words.push(ch);
        }
        previous = ch;
    }
    words
}

/// Match only comments that reproduce the following call's name verbatim.
/// Never suggest removing documentation.
fn check_echo(lines: &[Line], row: usize, reporter: &mut Reporter) {
    let line = &lines[row];
    if !line.comment || !trim(&line.code).is_empty() {
        return;
    }
    let comment = pattern!(r"^\s*(?://|#|--)\s+([\p{L}\d_ ]+)\.?\s*$").captures(line.text);
    let Some(words) = comment.as_ref().and_then(|found| found.get(1)) else {
        return;
    };
    let words = trim(words.as_str());
    let Some(next) = lines.get(row + 1).filter(|_| words.contains(' ')) else {
        return;
    };
    let call =
        pattern!(r"^(?:(?:final|const|var|let)\s+\w+\s*=\s*)?(?:await\s+)?(?:\w+\.)*(\w+)\s*\(")
            .captures(trim(&next.code));
    let Some(name) = call.as_ref().and_then(|found| found.get(1)) else {
        return;
    };
    let name = name.as_str();
    if spoken(name).to_lowercase() != words.to_lowercase() {
        return;
    }
    reporter.report_at(
        "echo-comment",
        1,
        (row, row),
        "Comment repeats the following call name",
        "Omit the repetition or explain why this step is necessary.",
        Some(format!("call:{name}")),
    );
}

/// The content of a short quoted key at the start of `text`.
fn short_string(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|ch| matches!(ch, '\'' | '"'))?;
    let content = &text[1..];
    let length = content.find(|ch: char| !ch.is_ascii_alphanumeric() && !"_./:-".contains(ch))?;
    let closed = content[length..].starts_with(quote);
    (closed && (3..=64).contains(&length)).then(|| &content[..length])
}

/// A narrow signal: repeated constants in comparisons and arithmetic, not
/// sample data, messages, widget sizes, or literals in a named constant.
fn literals(line: &Line) -> Vec<String> {
    let mut values = Vec::new();
    if !line.code.contains(['=', '<', '>', '*', '/', '%']) {
        return values;
    }
    let operand = pattern!(r"(?:[!=]==?|[<>]=?|[*/%])\s*(@|\d[\d_]*(?:\.\d+)?)");
    for found in operand.captures_iter(&line.code) {
        let Some(token) = found.get(1) else {
            continue;
        };
        let value = if token.as_str() == "@" {
            short_string(line.text_from(token.start())).map(|text| format!("string:{text}"))
        } else {
            let next = line.code[token.end()..].chars().next();
            let whole =
                !next.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.');
            let number: Option<f64> = token.as_str().replace('_', "").parse().ok();
            number
                .filter(|number| whole && *number > 1.0)
                .map(|number| format!("number:{number}"))
        };
        if let Some(value) = value.filter(|value| !values.contains(value)) {
            values.push(value);
        }
    }
    values
}

struct Literal {
    /// Keeps reports in the order the groups were opened.
    order: usize,
    count: usize,
    first: usize,
    last: usize,
}

fn finish_literal(key: String, group: &Literal, reporter: &mut Reporter) {
    reporter.report_at(
        "magic-literal",
        group.count,
        (group.first, group.last),
        "The same literal recurs in comparisons or calculations nearby",
        "If the values represent one policy, give it a descriptive constant. Do not merge unrelated values.",
        Some(key),
    );
}

struct Types<'a> {
    indent: &'a str,
    count: usize,
    first: usize,
    last: usize,
}

fn finish_types(types: &mut Option<Types>, reporter: &mut Reporter) {
    if let Some(types) = types.take() {
        reporter.report(
            "redundant-type",
            types.count,
            (types.first, types.last),
            "A series of declarations repeats the constructor type on each row",
            "Consider inferred local types only if inference and the project lint policy permit it.",
        );
    }
}

/// The indentation of a row like `final User user = User(...)`.
fn repeated_type(code: &str) -> Option<&str> {
    if !code.starts_with(is_space) || !code.contains('=') {
        return None;
    }
    let found = pattern!(
        r"^(\s+)(?:final|const)\s+([A-Z]\w*)\s+\w+\s*=\s*(?:new\s+|const\s+)?([A-Z]\w*)\s*\("
    )
    .captures(code)?;
    let same = found.get(2)?.as_str() == found.get(3)?.as_str();
    found.get(1).filter(|_| same).map(|indent| indent.as_str())
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut groups: HashMap<String, Literal> = HashMap::new();
    let mut opened = 0;
    let mut types: Option<Types> = None;
    for (row, line) in lines.iter().enumerate() {
        check_echo(lines, row, reporter);
        let indent = repeated_type(&line.code);
        if indent.is_none() || indent != types.as_ref().map(|types| types.indent) {
            finish_types(&mut types, reporter);
        }
        if let Some(indent) = indent {
            let types = types.get_or_insert(Types {
                indent,
                count: 0,
                first: row,
                last: row,
            });
            types.count += 1;
            types.last = row;
        }
        for key in literals(line) {
            if groups.get(&key).is_some_and(|group| row - group.first > 20)
                && let Some(group) = groups.remove(&key)
            {
                finish_literal(key.clone(), &group, reporter);
            }
            let group = groups.entry(key).or_insert_with(|| {
                opened += 1;
                Literal {
                    order: opened,
                    count: 0,
                    first: row,
                    last: row,
                }
            });
            group.count += 1;
            group.last = row;
        }
    }
    finish_types(&mut types, reporter);
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, group)| group.order);
    for (key, group) in groups {
        finish_literal(key, &group, reporter);
    }
}
