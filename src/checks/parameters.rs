//! Neighboring parameters of one type that a call can silently swap.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{closing_of, is_closing, is_word, starts_with_any, tokens};

/// Where a language writes the type of a parameter.
#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    /// `String name`, with named parameters inside braces.
    Dart,
    /// `String name`
    Java,
    /// `name: String`
    TypeScript,
    /// `name: String` after a keyword such as `def`. Without the keyword the
    /// same text can be a call: `run(lambda: value)`.
    Announced,
}

impl Style {
    fn name_first(self) -> bool {
        matches!(self, Self::TypeScript | Self::Announced)
    }
}

/// Orders that readers already know, so the names do not have to be checked.
const KNOWN_ORDERS: [&[&str]; 6] = [
    &[
        "year",
        "month",
        "day",
        "hour",
        "minute",
        "second",
        "millisecond",
        "microsecond",
    ],
    &["left", "top", "right", "bottom"],
    &["r", "g", "b", "a"],
    &["red", "green", "blue", "alpha"],
    &["i", "j", "k"],
    &["a", "b", "c", "d", "t"],
];

/// Words that can stand before a value in a call, unlike a type.
const NOT_TYPES: [&str; 17] = [
    "await", "new", "return", "throw", "yield", "not", "in", "is", "as", "case", "async", "else",
    "typeof", "void", "if", "for", "switch",
];

const MODIFIERS: [&str; 9] = [
    "final",
    "covariant",
    "const",
    "var",
    "mut",
    "readonly",
    "private",
    "protected",
    "public",
];

/// Words before parentheses that do not name a function. After words such as
/// `final` or `static` the parentheses hold a record.
const NOT_NAMES: [&str; 28] = [
    "if",
    "for",
    "while",
    "switch",
    "catch",
    "Function",
    "return",
    "assert",
    "when",
    "on",
    "await",
    "final",
    "var",
    "const",
    "late",
    "static",
    "external",
    "required",
    "covariant",
    "case",
    "in",
    "is",
    "as",
    "else",
    "yield",
    "throw",
    "typedef",
    "async",
];

struct Parameter {
    kind: String,
    name: String,
    row: usize,
}

/// One pair of delimiters. Only a signature collects parameters.
#[derive(Default)]
struct Frame<'a> {
    signature: bool,
    /// Optional positional parameters in Dart: `[int a, int b]`.
    transparent: bool,
    /// The remaining parameters are passed by name.
    named: bool,
    row: usize,
    angles: usize,
    parts: Vec<&'a str>,
    last_row: usize,
    parameters: Vec<Option<Parameter>>,
}

fn is_name(token: &str) -> bool {
    token.starts_with(|ch: char| is_word(ch) && !ch.is_numeric())
}

/// Join tokens the way a type is written: `Map<String, int>` or `&mut str`.
fn written(tokens: &[&str]) -> String {
    let mut text = String::new();
    for token in tokens {
        let apart = text.ends_with(is_word) && token.starts_with(is_word);
        if apart || text.ends_with(',') {
            text.push(' ');
        }
        text.push_str(token);
    }
    text
}

/// Read `final String name = value` or `name: String = value`. Anything less
/// plain, such as a function type or a field like `this.name`, is not compared.
fn parameter(parts: &[&str], row: usize, style: Style) -> Option<Parameter> {
    let end = parts
        .iter()
        .position(|part| *part == "=")
        .unwrap_or(parts.len());
    let mut parts = &parts[..end];
    while let ["@", _, rest @ ..] = parts {
        parts = rest.strip_prefix(&["()"]).unwrap_or(rest);
    }
    while let [first, rest @ ..] = parts
        && MODIFIERS.contains(first)
    {
        parts = rest;
    }
    let (kind, name) = if style.name_first() {
        let (name, rest) = parts.split_first()?;
        let rest = rest.strip_prefix(&["?"]).unwrap_or(rest);
        (rest.strip_prefix(&[":"])?, name)
    } else {
        let (name, kind) = parts.split_last()?;
        (kind, name)
    };
    let first = kind.first().filter(|word| !NOT_TYPES.contains(word));
    let simple = first.is_some() && !kind.iter().any(|part| matches!(*part, "()" | "{}"));
    let kind = written(kind);
    // In a call, total + first is not a type and a name.
    let typed = style.name_first()
        || pattern!(r"^[A-Za-z_$][\w$]*(?:\.[\w$]+)*(?:<[\w$.,<>?\[\] ]*>)?\??(?:\[\])*$")
            .is_match(&kind);
    (simple && typed && is_name(name)).then(|| Parameter {
        kind,
        name: name.to_string(),
        row,
    })
}

/// `x`, `dy` or `startX`.
fn is_coordinate(name: &str) -> bool {
    name.ends_with(['X', 'Y', 'Z', 'W'])
        || (name.len() <= 2 && name.ends_with(['x', 'y', 'z', 'w']))
}

/// Whether the names show their order: points, numbered values or a sequence
/// like year, month, day.
fn is_known_order(run: &[Parameter]) -> bool {
    let names: Vec<&str> = run
        .iter()
        .map(|parameter| {
            let name = parameter.name.trim_start_matches('_');
            name.trim_end_matches(|ch: char| ch.is_ascii_digit())
        })
        .collect();
    let numbered = names.iter().all(|name| *name == names[0]);
    if numbered || names.iter().all(|name| is_coordinate(name)) {
        return true;
    }
    KNOWN_ORDERS.iter().any(|order| {
        let place = |name: &&str| order.iter().position(|known| *known == name.to_lowercase());
        let places: Option<Vec<usize>> = names.iter().map(place).collect();
        places.is_some_and(|places| places.is_sorted_by(|a, b| a < b))
    })
}

impl Frame<'_> {
    fn finish_parameter(&mut self, style: Style) {
        if self.parts.is_empty() {
            return;
        }
        if !self.named {
            let found = parameter(&self.parts, self.last_row, style);
            self.parameters.push(found);
        }
        self.parts.clear();
    }

    fn report(&mut self, reporter: &mut Reporter) {
        let mut longest: Vec<Parameter> = Vec::new();
        let mut run: Vec<Parameter> = Vec::new();
        for parameter in self.parameters.drain(..).map(Some).chain([None]) {
            let parameter = parameter.flatten();
            let continues = parameter
                .as_ref()
                .zip(run.last())
                .is_some_and(|(next, last)| next.kind == last.kind);
            if !continues {
                if run.len() > longest.len() && !is_known_order(&run) {
                    longest = std::mem::take(&mut run);
                }
                run.clear();
            }
            run.extend(parameter);
        }
        let Some(last) = longest.last() else {
            return;
        };
        reporter.report(
            "swappable-parameters",
            longest.len(),
            (self.row, last.row),
            format!(
                "Calls can swap neighboring {} parameters without an error",
                last.kind
            ),
            "Use named parameters or group related values in one type. Check the argument order of every call.",
        );
    }
}

struct Signatures<'a> {
    style: Style,
    stack: Vec<Frame<'a>>,
    /// An override cannot choose its own parameters.
    overrides: bool,
    /// A keyword such as `def` announced the next name.
    announced: bool,
    previous: &'a str,
    before_previous: &'a str,
}

impl<'a> Signatures<'a> {
    fn opens_signature(&self, token: &str) -> bool {
        let named = is_name(self.previous) || self.previous == ">";
        // @Deprecated('...') between @override and the method is not a signature.
        let excluded = NOT_NAMES.contains(&self.previous) || self.before_previous == "@";
        let expected = self.style != Style::Announced || self.announced;
        token == "(" && named && !excluded && expected
    }

    fn open(&mut self, token: &'a str, row: usize) {
        let signature = self.opens_signature(token);
        let mut transparent = false;
        if let Some(frame) = self.stack.last_mut().filter(|frame| frame.signature) {
            let starts = self.style == Style::Dart && frame.parts.is_empty();
            transparent = starts && token != "(";
            frame.named |= starts && token == "{";
        }
        self.stack.push(Frame {
            signature: signature && !self.overrides,
            transparent,
            row,
            ..Frame::default()
        });
        if signature {
            self.overrides = false;
            self.announced = false;
        }
    }

    fn close(&mut self, token: &str, reporter: &mut Reporter) {
        let Some(mut frame) = self.stack.pop() else {
            return;
        };
        if frame.signature {
            frame.finish_parameter(self.style);
            frame.report(reporter);
        }
        let transparent = frame.transparent;
        if let Some(outer) = self.current().filter(|_| !transparent) {
            outer.parts.push(match token {
                ")" => "()",
                "]" => "[]",
                _ => "{}",
            });
        }
    }

    /// The signature that collects the current token, if any.
    fn current(&mut self) -> Option<&mut Frame<'a>> {
        let depth = self.stack.len();
        let transparent = self.stack.last()?.transparent;
        let frame = &mut self.stack[depth.checked_sub(1 + usize::from(transparent))?];
        frame.signature.then_some(frame)
    }

    fn read(&mut self, token: &'a str, row: usize, reporter: &mut Reporter) {
        match token {
            "override" | "Override" => self.overrides = true,
            ";" => (self.overrides, self.announced) = (false, false),
            "def" | "fn" | "fun" | "function" => self.announced = true,
            _ => {}
        }
        let style = self.style;
        if closing_of(token).is_some() {
            self.open(token, row);
        } else if is_closing(token) {
            self.close(token, reporter);
        } else if let Some(frame) = self.current() {
            match token {
                "," if frame.angles == 0 => frame.finish_parameter(style),
                // Python passes everything after a bare star by name.
                "*" if frame.parts.is_empty() => frame.named = true,
                _ => {
                    match token {
                        "<" => frame.angles += 1,
                        ">" => frame.angles = frame.angles.saturating_sub(1),
                        _ => {}
                    }
                    frame.parts.push(token);
                    frame.last_row = row;
                }
            }
        }
        self.before_previous = self.previous;
        self.previous = token;
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter, style: Style) {
    let mut signatures = Signatures {
        style,
        stack: Vec::new(),
        overrides: false,
        announced: false,
        previous: "",
        before_previous: "",
    };
    let operators = |rest: &str| starts_with_any(rest, &["=>", "->", "==", ">=", "<=", "..."]);
    for (row, Line { code, .. }) in lines.iter().enumerate() {
        for token in tokens(code, is_word, operators) {
            signatures.read(token.text, row, reporter);
        }
    }
}
