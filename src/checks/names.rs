//! Distant first uses, negated negative names and lookalike locals.

use std::collections::HashMap;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_word, tokens, trim, trim_end, trim_start};

/// The name and end offset of a local declaration. Require a declaration marker,
/// recognizable type or short declaration. A plain assignment is too ambiguous
/// to establish a new local binding.
fn declaration(code: &str) -> Option<(&str, usize)> {
    let found = pattern!(concat!(
        r"^\s*(?:late\s+)?(?:(?:final|const|let|var|val|local)\s+(?:(?:mut|[\w$.]+(?:<[^;=]+>)?\??)\s+)?",
        r"|(?:int|double|float|num|bool|long|string|auto|dynamic|[A-Z][\w$.]*)(?:<[^;=]+>)?\??\s+",
        r"|(?=[\w$]+\s*:=))",
        r"([A-Za-z_$][\w$]*)\s*(?::\s*[\w$.?<>]+\s*)?(?::?=(?!=|>)|$)",
    ))
    .captures(code)?;
    Some((found.get(1)?.as_str(), found.get(0)?.end()))
}

fn is_negative(name: &str) -> bool {
    let mut spoken = String::with_capacity(name.len() + 4);
    let mut previous = ' ';
    for ch in name.chars() {
        if ch.is_ascii_uppercase() && previous.is_ascii_lowercase() {
            spoken.push('_');
        }
        spoken.push(ch.to_ascii_lowercase());
        previous = ch;
    }
    let mut words = spoken.split('_');
    let mut word = words.next();
    if matches!(word, Some("is" | "has" | "can" | "should" | "was" | "did")) {
        word = words.next();
    }
    matches!(
        word,
        Some(
            "not"
                | "no"
                | "never"
                | "disabled"
                | "inactive"
                | "invalid"
                | "unavailable"
                | "missing"
                | "denied"
                | "forbidden"
                | "hidden"
                | "blocked"
                | "unverified"
                | "unauthorized"
        )
    )
}

fn check_negations(code: &str, row: usize, reporter: &mut Reporter) {
    if !code.contains('!') && !code.contains("not") {
        return;
    }
    let negation = pattern!(
        r"(?:^|[\s(=,:?&|>])(?:!\s*|\bnot\s+)([A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*)"
    );
    for found in negation.captures_iter(code) {
        let (Some(whole), Some(path)) = (found.get(0), found.get(1)) else {
            continue;
        };
        if trim_start(whole.as_str()).starts_with("not")
            && pattern!(r"\bis$").is_match(trim_end(&code[..whole.start()]))
        {
            continue;
        }
        let name = path.as_str().rsplit('.').next().unwrap_or_default();
        if is_negative(name) {
            reporter.report(
                "double-negative",
                1,
                (row, row),
                format!("Negating {name} makes the condition harder to read"),
                "Express the condition positively while preserving its truth table.",
            );
        }
    }
}

#[derive(Clone, Copy)]
struct Binding {
    row: usize,
    used: bool,
}

#[derive(Default)]
struct Scope {
    fields: bool,
    /// Outer bindings to restore when this scope ends.
    previous: HashMap<String, Option<Binding>>,
    /// Names that share one shape, in declaration order.
    lookalikes: Vec<Vec<(String, usize)>>,
    shapes: HashMap<String, usize>,
}

/// What precedes each row: closing rows of initializers and the last row with
/// a declaration or with other work.
#[derive(Default)]
struct Rows {
    ends: HashMap<usize, usize>,
    last_work: Vec<Option<usize>>,
    last_declaration: Vec<Option<usize>>,
}

impl Rows {
    // A seven-line initializer followed by an immediate use has no intervening
    // work. Track its closing row rather than counting its own rows as distance.
    fn new(lines: &[Line]) -> Self {
        let mut rows = Self::default();
        let mut openings = Vec::new();
        for (row, Line { code, .. }) in lines.iter().enumerate() {
            let mut work = rows.last_work.last().copied().flatten();
            let mut declared = rows.last_declaration.last().copied().flatten();
            if !trim(code).is_empty() {
                if declaration(code).is_some() {
                    declared = Some(row);
                } else {
                    work = Some(row);
                }
            }
            rows.last_work.push(work);
            rows.last_declaration.push(declared);
            for ch in code.chars() {
                if matches!(ch, '(' | '[' | '{') {
                    openings.push(row);
                } else if matches!(ch, ')' | ']' | '}')
                    && let Some(opening) = openings.pop()
                {
                    rows.ends.insert(opening, row);
                }
            }
        }
        rows
    }

    /// Whether only other declarations stand between `end` and `row`.
    fn only_declarations_between(&self, end: usize, row: usize) -> bool {
        let Some(before) = row.checked_sub(1) else {
            return false;
        };
        self.last_declaration[before].is_some_and(|declared| declared > end)
            && self.last_work[before].is_none_or(|work| work <= end)
    }
}

struct Names {
    rows: Rows,
    active: HashMap<String, Binding>,
    scopes: Vec<Scope>,
}

impl Names {
    fn enter(&mut self, fields: bool) {
        self.scopes.push(Scope {
            fields,
            ..Scope::default()
        });
    }

    fn leave(&mut self, reporter: &mut Reporter) {
        let Some(scope) = self.scopes.pop() else {
            return;
        };
        for (name, binding) in scope.previous {
            match binding {
                Some(binding) => self.active.insert(name, binding),
                None => self.active.remove(&name),
            };
        }
        for group in scope.lookalikes.iter().filter(|group| group.len() > 1) {
            let names: Vec<&str> = group.iter().map(|(name, _)| name.as_str()).collect();
            reporter.report(
                "lookalike-names",
                group.len(),
                (group[0].1, group[group.len() - 1].1),
                format!("Local names {} look alike", names.join(", ")),
                "Choose distinct names describing the roles of these values.",
            );
        }
    }

    fn declare(&mut self, name: &str, row: usize) {
        let Some(scope) = self.scopes.last_mut().filter(|scope| !scope.fields) else {
            return;
        };
        let binding = Binding { row, used: false };
        let outer = self.active.insert(name.to_string(), binding);
        scope.previous.entry(name.to_string()).or_insert(outer);
        // Preserve case everywhere except for narrow strokes and round glyphs.
        let shape = name.replace(['I', 'l', '1'], "I").replace('0', "O");
        let next = scope.lookalikes.len();
        let index = *scope.shapes.entry(shape).or_insert(next);
        if index == next {
            scope.lookalikes.push(Vec::new());
        }
        let group = &mut scope.lookalikes[index];
        if group.iter().all(|(known, _)| known != name) {
            group.push((name.to_string(), row));
        }
    }

    fn statement(&mut self, code: &str, row: usize, reporter: &mut Reporter) {
        if trim(code).is_empty() {
            return;
        }
        let declared = declaration(code);
        if let Some((name, _)) = declared {
            self.declare(name, row);
        }
        if self.active.is_empty() {
            return;
        }
        let expression = declared.map_or(code, |(_, end)| &code[end..]);
        self.read(expression, row, reporter);
    }

    /// Code inside strings uses names too.
    fn read_strings(&mut self, strings: &[Line], row: usize, reporter: &mut Reporter) {
        for inside in strings {
            self.read(&inside.code, row, reporter);
            self.read_strings(&inside.interpolations, row, reporter);
        }
    }

    fn read(&mut self, expression: &str, row: usize, reporter: &mut Reporter) {
        for token in tokens(expression, is_word, |_| 0) {
            let name = token.text;
            let Some(binding) = self.active.get_mut(name).filter(|binding| !binding.used) else {
                continue;
            };
            let before = trim_end(&expression[..token.at]);
            let after = trim_start(&expression[token.at + name.len()..]);
            let member = [".", "->", "::"].iter().any(|link| before.ends_with(link));
            if member || (after.starts_with(':') && !after.starts_with("::")) {
                continue;
            }
            binding.used = true;
            let start = binding.row;
            let end = self.rows.ends.get(&start).copied().unwrap_or(start);
            // Do not undo useful grouping when only other declarations intervene.
            if end > row || self.rows.only_declarations_between(end, row) {
                continue;
            }
            reporter.report(
                "distant-use",
                row - end,
                (start, row),
                format!("First visible use of {name} is far from its declaration"),
                "Clarify the connection with a descriptive name or comment. Preserve evaluation order.",
            );
        }
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut names = Names {
        rows: Rows::new(lines),
        active: HashMap::new(),
        scopes: Vec::new(),
    };
    names.enter(false);
    for (row, line) in lines.iter().enumerate() {
        let code = line.code.as_str();
        check_negations(code, row, reporter);
        let mut start = 0;
        for (index, delimiter) in code.match_indices(['{', '}', ';']) {
            let part = &code[start..index];
            names.statement(part, row, reporter);
            if delimiter == "{" {
                names.enter(
                    pattern!(r"\b(?:class|struct|interface|enum|mixin)\s+\w+").is_match(part),
                );
            } else if delimiter == "}" && names.scopes.len() > 1 {
                names.leave(reporter);
            }
            start = index + 1;
        }
        names.statement(&code[start..], row, reporter);
        names.read_strings(&line.interpolations, row, reporter);
    }
    while !names.scopes.is_empty() {
        names.leave(reporter);
    }
}
