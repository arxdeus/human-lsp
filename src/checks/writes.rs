//! Values that change in the middle of a statement about something else.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{closing_of, is_closing, is_word, starts_with_any, tokens};

/// A plain variable, field or element. A cascade such as `paint..color` is not one.
macro_rules! target {
    () => {
        r"(?![\w$.]*\.\.)(?:[\w$.!]|->|\[[^\[\]=]*\])+"
    };
}

macro_rules! write {
    () => {
        r" (?:[-+*/%&|^]|~/|<<|>>)?= (?=\S)"
    };
}

const OPERATORS: [&str; 26] = [
    "++", "--", "===", "!==", "==", "!=", "<<=", ">>=", "<=", ">=", "=>", "->", "..=", "??=",
    "&&=", "||=", ":=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "::",
];

/// `final next = _value = value` and `return _value = value`.
fn hidden_in_statement(code: &str) -> usize {
    let declared = code.matches("= ").nth(1).is_some()
        && pattern!(concat!(
            r"^\s*(?!(?:else|return|yield|await|type|case|if)\b)",
            r"[A-Za-z_$@][\w$.<>?,\[\] ]*\s[\w$]+(?:: [^=]*)? = ",
            target!(),
            write!()
        ))
        .is_match(code);
    let returned = code.contains("return ")
        && pattern!(concat!(r"\breturn\s+", target!(), write!())).is_match(code);
    usize::from(declared) + usize::from(returned)
}

struct Frame {
    /// Whether code here still decides the condition. Closure bodies do not.
    condition: bool,
    /// Call arguments, where `name = value` can name a parameter.
    call: bool,
}

/// Tracks parentheses of an `if` condition across rows.
#[derive(Default)]
struct Conditions(Vec<Frame>);

impl Conditions {
    fn count(&mut self, code: &str) -> usize {
        if self.0.is_empty() && !code.contains("if") {
            return 0;
        }
        let mut count = 0;
        let mut previous = "";
        let mut before_previous = "";
        for token in tokens(code, is_word, |rest| starts_with_any(rest, &OPERATORS)) {
            let token = token.text;
            let starts = token == "(" && matches!(previous, "if" | "elif");
            if closing_of(token).is_some() && (starts || !self.0.is_empty()) {
                let value = previous.starts_with(is_word) || matches!(previous, ")" | "]" | ">");
                self.0.push(Frame {
                    condition: starts
                        || (token != "{" && self.0.last().is_some_and(|frame| frame.condition)),
                    call: token == "(" && !starts && value,
                });
            } else if is_closing(token) {
                self.0.pop();
            } else if let Some(frame) = self.0.last_mut().filter(|frame| frame.condition) {
                match token {
                    "=>" | "->" | "let" | "var" | "val" | "final" | "const" | "case" => {
                        frame.condition = false;
                    }
                    "++" | "--" => count += 1,
                    "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "|=" | "&=" | "^=" | "<<=" | ">>=" => {
                        // if (Item item = next()) declares a name in the open.
                        let declares = before_previous.starts_with(is_word)
                            || matches!(before_previous, "*" | "&" | ">");
                        count += usize::from(!frame.call && !declares);
                    }
                    _ => {}
                }
            }
            before_previous = previous;
            previous = token;
        }
        // A condition continues after an operator or an opening delimiter. Recover
        // here from a delimiter that never closes, such as one in a regex literal.
        if previous.starts_with(is_word) || previous == "@" || is_closing(previous) {
            self.0.clear();
        }
        count
    }
}

/// `conditions` is off where an assignment in a condition declares a name.
pub fn check(lines: &[Line], reporter: &mut Reporter, conditions: bool) {
    let mut open = Conditions::default();
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        let in_condition = if conditions { open.count(code) } else { 0 };
        reporter.report(
            "hidden-write",
            hidden_in_statement(code) + in_condition,
            (row, row),
            "A value changes in the middle of a statement about something else",
            "Move the write to its own row and keep the evaluation order.",
        );
    }
}
