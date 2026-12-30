//! Documentation that only repeats the declaration below it.

use std::collections::HashSet;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::trim;

/// Words that add nothing on their own. Words like "or", "if", "by" and "from"
/// can change the meaning, so they count as information.
const FILLERS: [&str; 28] = [
    "a", "an", "the", "of", "for", "to", "is", "are", "this", "that", "it", "its", "in", "on",
    "and", "with", "whether", "get", "gets", "set", "sets", "return", "returns", "current",
    "given", "value", "s", "be",
];

/// Lowercase words without a plural "s". Splits camelCase, snake_case and
/// acronyms, so "HTTPServer" gives "http" and "server".
fn words(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut words = vec![String::new()];
    for (index, &ch) in chars.iter().enumerate() {
        let previous = index.checked_sub(1).map_or(' ', |before| chars[before]);
        let next = chars.get(index + 1).copied().unwrap_or(' ');
        let starts = ch.is_uppercase()
            && (previous.is_lowercase()
                || previous.is_numeric()
                || (previous.is_uppercase() && next.is_lowercase()));
        if starts || !ch.is_alphanumeric() {
            words.push(String::new());
        }
        if ch.is_alphanumeric()
            && let Some(word) = words.last_mut()
        {
            word.extend(ch.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    for word in &mut words {
        if word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") {
            word.pop();
        }
    }
    words
}

/// The text of a documentation comment that fits on one row.
fn doc_text<'a>(line: &Line<'a>) -> Option<&'a str> {
    if !line.comment || !trim(&line.code).is_empty() {
        return None;
    }
    let text = trim(line.text);
    match text.strip_prefix("///") {
        Some(doc) => (!doc.starts_with('/')).then_some(doc),
        None => text.strip_prefix("/**")?.strip_suffix("*/"),
    }
}

/// The declaration on this row without its value or body.
fn declared(code: &str) -> &str {
    let end = code.find(['=', '{', ';']).unwrap_or(code.len());
    trim(&code[..end])
}

fn is_annotation(code: &str) -> bool {
    code.starts_with('@') || code.starts_with("#[")
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    for (row, line) in lines.iter().enumerate() {
        let Some(doc) = doc_text(line) else {
            continue;
        };
        // One row of a longer description is not the whole documentation.
        if row > 0 && doc_text(&lines[row - 1]).is_some() {
            continue;
        }
        let mut below = lines[row + 1..].iter();
        let Some(next) = below.find(|line| !is_annotation(trim(&line.code))) else {
            continue;
        };
        let declaration = declared(&next.code);
        if declaration.is_empty() {
            continue;
        }
        let known: HashSet<String> = words(declaration).into_iter().collect();
        let mut said = words(doc);
        said.retain(|word| !FILLERS.contains(&word.as_str()));
        if said.is_empty() || !said.iter().all(|word| known.contains(word)) {
            continue;
        }
        reporter.report_at(
            "echo-doc",
            1,
            (row, row),
            "Documentation repeats the declaration below it",
            "Say what the name does not, such as units, allowed values or the meaning of null, or omit the comment.",
            Some(format!("doc:{declaration}")),
        );
    }
}
