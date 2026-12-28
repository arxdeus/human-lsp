//! Entries that use a sibling's field while similar entries use their own.

use std::collections::HashSet;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_word, matching_ends, starts_with_any, tokens, trim};

const LONGEST_ENTRY: usize = 24;
/// Stands for an entry's own name in the shape of its value.
const HOLE: &str = "\0";

struct Token<'a> {
    word: &'a str,
    row: usize,
    /// An identifier or the content of a short quoted key.
    name: Option<&'a str>,
    quoted: bool,
    /// The name without case and separators.
    id: Option<String>,
}

struct Entry<'t, 'a> {
    key: &'t Token<'a>,
    prefix: String,
    value: &'t [Token<'a>],
    first: usize,
    last: usize,
}

fn operators(rest: &str) -> usize {
    let mut chars = rest.chars();
    match (chars.next(), chars.next(), chars.next()) {
        (Some('=' | '!' | '<' | '>'), Some('='), Some('=')) => 3,
        (Some('=' | '!' | '<' | '>' | '+' | '-' | '*' | '/' | '%'), Some('='), _) => 2,
        _ => starts_with_any(rest, &["=>", "??=", "??", "?."]),
    }
}

fn is_identifier(word: &str) -> bool {
    word.starts_with(|ch: char| ch.is_alphabetic() || ch == '_' || ch == '$')
        && !matches!(word, "null" | "true" | "false" | "undefined" | "None")
}

/// Masked strings keep their first column, so a short key such as 'left' can be
/// read back from the original row. Longer text stays opaque.
fn quoted_name(text: &str) -> Option<&str> {
    let text = text.strip_prefix('r').unwrap_or(text);
    let quote = text.chars().next().filter(|ch| "'\"`".contains(*ch))?;
    let (name, _) = text[1..].split_once(quote)?;
    let valid = name.starts_with(|ch: char| ch.is_alphabetic() || ch == '_')
        && name
            .chars()
            .skip(1)
            .all(|ch| ch.is_ascii_alphanumeric() || "_$-".contains(ch));
    valid.then_some(name)
}

fn normalize(name: &str) -> String {
    name.replace(['_', '-'], "").to_lowercase()
}

fn read_tokens<'a>(lines: &'a [Line]) -> Vec<Token<'a>> {
    let mut all = Vec::new();
    for (row, line) in lines.iter().enumerate() {
        for token in tokens(&line.code, is_word, operators) {
            let word = token.text;
            let key = (word == "@")
                .then(|| quoted_name(line.text_from(token.at)))
                .flatten();
            let name = key.or(Some(word).filter(|word| is_identifier(word)));
            all.push(Token {
                word,
                row,
                name,
                quoted: key.is_some(),
                id: name.map(normalize),
            });
        }
    }
    all
}

/// Read `key: value` or `[Type] [object.]key = value`.
fn read_entry<'t, 'a>(tokens: &'t [Token<'a>]) -> Option<Entry<'t, 'a>> {
    if !(3..=LONGEST_ENTRY).contains(&tokens.len()) {
        return None;
    }
    let (first, last) = (tokens[0].row, tokens[tokens.len() - 1].row);
    if tokens[0].name.is_some() && tokens[1].word == ":" {
        return Some(Entry {
            key: &tokens[0],
            prefix: String::new(),
            value: &tokens[2..],
            first,
            last,
        });
    }
    let equals = 1 + tokens[1..].iter().position(|token| token.word == "=")?;
    let plain = |word: &str| word.chars().all(|ch| is_word(ch) || ".<>?".contains(ch));
    let key = &tokens[equals - 1];
    if equals + 1 == tokens.len()
        || key.name.is_none()
        || key.quoted
        || !tokens[1..equals].iter().all(|token| plain(token.word))
    {
        return None;
    }
    // Declared types may differ. The object receiving the assignments may not.
    let path: Vec<&str> = tokens[..equals - 1]
        .iter()
        .map(|token| token.word)
        .collect();
    let prefix = if path.last() == Some(&".") {
        path.join(" ")
    } else {
        String::new()
    };
    Some(Entry {
        key,
        prefix,
        value: &tokens[equals + 1..],
        first,
        last,
    })
}

impl Entry<'_, '_> {
    fn id(&self) -> &str {
        self.key.id.as_deref().unwrap_or_default()
    }

    /// Replace the given names with holes. Casts may differ between siblings.
    fn shape(&self, ids: &[&str]) -> String {
        let mut parts = vec![self.prefix.clone()];
        let mut index = 0;
        while let Some(token) = self.value.get(index) {
            index += 1;
            let known = token
                .id
                .as_deref()
                .is_some_and(|id| !id.is_empty() && ids.contains(&id));
            let text = if known {
                HOLE
            } else {
                token.name.unwrap_or(token.word)
            };
            parts.push(if token.quoted {
                format!("'{text}'")
            } else {
                text.to_string()
            });
            if token.word != "as" {
                continue;
            }
            let mut depth = 0;
            while let Some(next) = self.value.get(index) {
                match next.word {
                    "<" => depth += 1,
                    ">" => depth -= 1,
                    word if depth == 0
                        && !word.chars().all(|ch| is_word(ch) || ".?".contains(ch)) =>
                    {
                        break;
                    }
                    _ => {}
                }
                index += 1;
            }
        }
        trim(&parts.join(" ")).to_string()
    }

    /// The shape of a value that uses the entry's own name.
    fn own_shape(&self) -> Option<String> {
        let own = self.value.iter().any(|token| token.id == self.key.id);
        own.then(|| self.shape(&[self.id()]))
    }

    /// A note next to the exception already tells the reader it is deliberate.
    fn is_explained(&self, lines: &[Line]) -> bool {
        let above = self.first.checked_sub(1).map(|row| &lines[row]);
        lines[self.first..=self.last]
            .iter()
            .any(|line| line.comment)
            || above.is_some_and(|line| line.comment && trim(&line.code).is_empty())
    }
}

/// Several strings often map to one constant: 'vscode' and 'vs-code'.
fn is_lookup(shape: &str) -> bool {
    let Some(receiver) = shape.strip_suffix(". \0") else {
        return false;
    };
    receiver.is_empty()
        || receiver
            .strip_suffix(' ')
            .is_some_and(|name| name.starts_with(char::is_uppercase) && name.chars().all(is_word))
}

fn spoken_words(name: &str) -> Vec<String> {
    let mut separated = String::with_capacity(name.len() + 4);
    let mut previous = ' ';
    for ch in name.chars() {
        if ch.is_uppercase() && (previous.is_lowercase() || previous.is_ascii_digit()) {
            separated.push('_');
        }
        separated.push(ch);
        previous = ch;
    }
    separated
        .to_lowercase()
        .split(['_', '-'])
        .filter(|word| !word.is_empty())
        .map(String::from)
        .collect()
}

/// Whether one name only adds words to the other.
fn related(left: &str, right: &str) -> bool {
    let (left, right) = (spoken_words(left), spoken_words(right));
    left.iter().all(|word| right.contains(word)) || right.iter().all(|word| left.contains(word))
}

fn check_run(entries: &[Entry], lines: &[Line], reporter: &mut Reporter) {
    if entries.len() < 3 {
        return;
    }
    let shapes: Vec<Option<String>> = entries.iter().map(Entry::own_shape).collect();
    let mut patterns: Vec<(&str, HashSet<&str>)> = Vec::new();
    for (entry, shape) in entries.iter().zip(&shapes) {
        let Some(shape) = shape.as_deref() else {
            continue;
        };
        // Passing one variable to two parameters is normal. In a serialized map or
        // a member assignment the same repetition is much more surprising.
        if (shape == HOLE && !entry.key.quoted)
            || shape == "'\0'"
            || (entry.key.quoted && is_lookup(shape))
        {
            continue;
        }
        match patterns.iter_mut().find(|(known, _)| *known == shape) {
            Some((_, matched)) => {
                matched.insert(entry.id());
            }
            None => patterns.push((shape, HashSet::from([entry.id()]))),
        }
    }
    let keys: HashSet<&str> = entries.iter().map(Entry::id).collect();
    for (shape, matched) in patterns.iter().filter(|(_, matched)| matched.len() > 1) {
        let mut odd = Vec::new();
        for (entry, own) in entries.iter().zip(&shapes) {
            if own.as_deref() == Some(*shape) {
                continue;
            }
            let other = entry.value.iter().find(|token| {
                token.id.as_deref().is_some_and(|id| {
                    !id.is_empty()
                        && id != entry.id()
                        && keys.contains(id)
                        && entry.shape(&[entry.id(), id]) == *shape
                })
            });
            let names = entry.key.name.zip(other.and_then(|other| other.name));
            if let Some((name, other)) = names.filter(|(name, other)| !related(name, other)) {
                odd.push((entry, name, other));
            }
        }
        // Without a clear majority there is no pattern to break.
        if odd.len() >= matched.len() {
            continue;
        }
        for (entry, name, other) in odd {
            if entry.is_explained(lines) {
                continue;
            }
            reporter.report(
                "broken-pattern",
                1,
                (entry.first, entry.last),
                format!("{name} uses {other} while similar entries use their own name"),
                "Check for a copy mistake. If the difference is intended, set it apart or explain it in a short comment.",
            );
        }
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let tokens = read_tokens(lines);
    let ends = matching_ends(tokens.iter().map(|token| token.word));
    let mut frames = vec![(0, tokens.len())];
    while let Some((start, end)) = frames.pop() {
        let mut run: Vec<Entry> = Vec::new();
        let mut from = start;
        let mut finish = |from: usize, to: usize, statement: bool, run: &mut Vec<Entry<'_, '_>>| {
            if to > from && statement && read_entry(&tokens[from..to]).is_none() {
                // Other arguments may sit between entries. Another statement ends the run.
                check_run(run, lines, reporter);
                run.clear();
            }
        };
        let mut index = start;
        while index < end {
            let token = &tokens[index];
            if token.word == "," || token.word == ";" {
                run.extend(read_entry(&tokens[from..index]));
                finish(from, index, token.word == ";", &mut run);
                index += 1;
                from = index;
                continue;
            }
            // Some languages end a statement at the end of the row.
            if index > from && token.name.is_some() && ends_row(&tokens[index - 1], token.row) {
                run.extend(read_entry(&tokens[from..index]));
                finish(from, index, true, &mut run);
                from = index;
            }
            if let Some(close) = ends[index] {
                frames.push((index + 1, close));
                index = close;
            }
            index += 1;
        }
        run.extend(read_entry(&tokens[from.min(end)..end]));
        check_run(&run, lines, reporter);
    }
}

/// Whether a statement can end at `token`, the last one before `next_row`.
fn ends_row(token: &Token, next_row: usize) -> bool {
    next_row > token.row
        && (token.name.is_some()
            || token
                .word
                .starts_with(|ch: char| ")]}@".contains(ch) || ch.is_ascii_digit()))
}
