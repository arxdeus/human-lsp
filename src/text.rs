//! Small text helpers shared by the checks.

use fancy_regex::{Captures, Regex};

/// A built-in regular expression with ASCII `\w` and `\d`.
pub struct Pattern(Regex);

impl Pattern {
    pub fn new(source: &str) -> Self {
        let source = source
            .replace(r"\w", "[0-9A-Za-z_]")
            .replace(r"\d", "[0-9]");
        Self(Regex::new(&source).expect("built-in pattern must compile"))
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.0.is_match(text).unwrap_or(false)
    }

    pub fn captures<'t>(&self, text: &'t str) -> Option<Captures<'t, str>> {
        self.0.captures(text).ok().flatten()
    }

    pub fn captures_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = Captures<'t, str>> {
        self.0.captures_iter(text).map_while(Result::ok)
    }

    pub fn find_iter<'t>(&self, text: &'t str) -> impl Iterator<Item = &'t str> {
        self.0
            .find_iter(text)
            .map_while(Result::ok)
            .map(|found| found.as_str())
    }
}

macro_rules! pattern {
    ($source:expr) => {{
        static PATTERN: std::sync::LazyLock<$crate::text::Pattern> =
            std::sync::LazyLock::new(|| $crate::text::Pattern::new($source));
        &*PATTERN
    }};
}

pub fn is_space(ch: char) -> bool {
    ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}')
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn trim_start(text: &str) -> &str {
    text.trim_start_matches(is_space)
}

pub fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

pub fn utf16_len(text: &str) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    text.chars().map(char::len_utf16).sum()
}

/// Visible width with tab stops every four columns.
pub fn display_width(text: &str) -> usize {
    text.chars().fold(0, |column, ch| {
        column + if ch == '\t' { 4 - column % 4 } else { 1 }
    })
}

/// Leading tabs and spaces.
pub fn indentation(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches([' ', '\t']).len()]
}

pub fn is_ascii_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'
}

pub fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

pub fn is_opening(token: &str) -> bool {
    matches!(token, "(" | "[" | "{")
}

pub fn is_closing(token: &str) -> bool {
    matches!(token, ")" | "]" | "}")
}

/// The delimiter that closes `opening`, if it opens a group.
pub fn closing_of(opening: &str) -> Option<&'static str> {
    match opening {
        "(" => Some(")"),
        "[" => Some("]"),
        "{" => Some("}"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct Token<'a> {
    pub text: &'a str,
    /// Byte offset in the scanned code.
    pub at: usize,
}

/// Split code into operators, words and single characters. `operator` returns
/// the byte length of a longer token at the start of its argument, or zero.
pub fn tokens<'a>(
    code: &'a str,
    word: fn(char) -> bool,
    operator: fn(&str) -> usize,
) -> impl Iterator<Item = Token<'a>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let rest = &code[at..];
        let start = at + (rest.len() - trim_start(rest).len());
        let rest = &code[start..];
        let first = rest.chars().next()?;
        let length = match operator(rest) {
            0 if word(first) => rest.find(|ch| !word(ch)).unwrap_or(rest.len()),
            0 => first.len_utf8(),
            length => length,
        };
        at = start + length;
        Some(Token {
            text: &rest[..length],
            at: start,
        })
    })
}

/// The length of the first listed operator that starts `rest`, or zero.
pub fn starts_with_any(rest: &str, operators: &[&str]) -> usize {
    operators
        .iter()
        .find(|operator| rest.starts_with(**operator))
        .map_or(0, |operator| operator.len())
}

/// For every opening delimiter, the index of the word that closes it.
pub fn matching_ends<'a>(words: impl Iterator<Item = &'a str>) -> Vec<Option<usize>> {
    let mut ends = Vec::new();
    let mut open: Vec<(usize, &str)> = Vec::new();
    for (index, word) in words.enumerate() {
        ends.push(None);
        if let Some(close) = closing_of(word) {
            open.push((index, close));
        } else if let Some((start, _)) = open.pop_if(|(_, close)| *close == word) {
            ends[start] = Some(index);
        }
    }
    ends
}
