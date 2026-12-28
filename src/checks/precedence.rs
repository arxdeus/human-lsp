//! Operators that run in a different order than a quick read suggests.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{Token, is_closing, is_opening, is_word, starts_with_any, tokens};

const OPERATORS: [&str; 23] = [
    "??=", "??", "!==", "!=", "===", "==", "=>", "->", "<=", ">=", "&&", "||", "+=", "-=", "*=",
    "/=", "%=", "~/", "?.", "::", "|=", "&=", "^=",
];

/// Operators between two separators at one nesting depth of a row.
#[derive(Default)]
struct Segment {
    operand: bool,
    fallback: bool,
    /// An operator that runs before `??`.
    tighter: bool,
    or: bool,
    and_after_or: bool,
}

impl Segment {
    // a && b || c runs from left to right, just as it reads. In a || b && c
    // the right side runs first.
    fn unclear(&self) -> usize {
        usize::from(self.fallback && self.tighter) + usize::from(self.and_after_or)
    }

    fn read(&mut self, token: &str, spaced: bool, python: bool) {
        match token {
            "??" => self.fallback = true,
            "||" => {
                self.or = true;
                self.tighter = true;
            }
            "or" if python => self.or = true,
            "and" if python => self.and_after_or |= self.or,
            "&&" => {
                self.and_after_or |= self.or;
                self.tighter = true;
            }
            "==" | "!=" | "===" | "!==" => self.tighter = true,
            // Without spaces these can be generics, signs or a spread.
            "<" | ">" | "<=" | ">=" | "+" | "-" | "*" | "/" | "~/" | "%" => self.tighter |= spaced,
            _ => {}
        }
    }
}

fn separates(token: &str, spaced: bool) -> bool {
    match token {
        "?" => spaced,
        "," | ";" | ":" | "=" | "=>" | "->" | "return" | "case" | "when" | "move" => true,
        _ => {
            token.len() > 1
                && token.ends_with('=')
                && !matches!(token, "==" | "===" | "!=" | "!==" | "<=" | ">=")
        }
    }
}

fn unclear(code: &str, python: bool) -> usize {
    let words: Vec<Token> =
        tokens(code, is_word, |rest| starts_with_any(rest, &OPERATORS)).collect();
    let mut stack = vec![Segment::default()];
    let mut count = 0;
    for (index, Token { text, at }) in words.iter().enumerate() {
        let spaced = code[..*at].ends_with(' ') && code[at + text.len()..].starts_with(' ');
        if is_closing(text) {
            count += stack.pop().map_or(0, |segment| segment.unclear());
        }
        if stack.is_empty() {
            stack.push(Segment::default());
        }
        let segment = stack.last_mut().expect("the stack has a segment");
        if separates(text, spaced) {
            count += segment.unclear();
            *segment = Segment::default();
            continue;
        }
        // A line break next to an operator already shows the groups.
        if segment.operand && index + 1 < words.len() {
            segment.read(text, spaced, python);
        }
        segment.operand = true;
        if is_opening(text) {
            stack.push(Segment::default());
        }
    }
    count + stack.iter().map(Segment::unclear).sum::<usize>()
}

/// `python` turns on the word operators, which are plain text in other files.
pub fn check(lines: &[Line], reporter: &mut Reporter, python: bool) {
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        if code.contains("??") || code.contains("||") || (python && code.contains(" or ")) {
            reporter.report(
                "unclear-precedence",
                unclear(code, python),
                (row, row),
                "Operators without parentheses run in an order that is easy to misread",
                "Add parentheses around the part that runs first or name it. Check that this order is intended.",
            );
        }
    }
}
