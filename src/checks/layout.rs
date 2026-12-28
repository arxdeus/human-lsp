//! Indentation, density and spacing of physical rows.

use std::collections::{BTreeMap, HashSet};

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{display_width, indentation, is_space, trim, trim_end};

struct Frame {
    indent: usize,
    call: bool,
    callback: bool,
}

struct Band {
    indent: usize,
    count: usize,
    first: usize,
    last: usize,
}

impl Band {
    fn report(self, reporter: &mut Reporter) {
        reporter.report(
            "statement-load",
            self.count,
            (self.first, self.last),
            "Many rows compete for attention at this indentation level",
            "Extract a coherent phase, or give related operations a visual grouping. Preserve order and scope.",
        );
    }
}

struct Peak {
    measure: usize,
    row: usize,
    message: &'static str,
    suggestion: &'static str,
}

/// Adjacent rows above a limit form one episode, reported at its peak.
#[derive(Default)]
struct Episodes(BTreeMap<&'static str, Peak>);

impl Episodes {
    fn track(
        &mut self,
        rule: &'static str,
        peak: Peak,
        limit_exceeded: bool,
        reporter: &mut Reporter,
    ) {
        if !limit_exceeded {
            if let Some(peak) = self.0.remove(rule) {
                Self::report(rule, peak, reporter);
            }
        } else if self
            .0
            .get(rule)
            .is_none_or(|known| peak.measure > known.measure)
        {
            self.0.insert(rule, peak);
        }
    }

    fn report(rule: &'static str, peak: Peak, reporter: &mut Reporter) {
        reporter.report(
            rule,
            peak.measure,
            (peak.row, peak.row),
            peak.message,
            peak.suggestion,
        );
    }

    fn finish(self, reporter: &mut Reporter) {
        for (rule, peak) in self.0 {
            Self::report(rule, peak, reporter);
        }
    }
}

fn is_call(code: &str) -> bool {
    code.contains('(')
        && pattern!(
            r"\b(?!(?:if|for|while|switch|catch|with|return)\b)[A-Za-z_$][\w$]*(?:\s*<[^>]+>)?\s*\("
        )
        .is_match(code)
}

fn opens_callback(code: &str) -> bool {
    code.ends_with('{')
        && pattern!(r"(?:\(|,)\s*(?:\([^()]*\)|[\w$]+)\s*(?:async\s*)?(?:=>\s*)?\{\s*$")
            .is_match(code)
}

/// Count `&&`, `||` and `??`, but not the assignment `??=`.
fn count_decisions(code: &str) -> usize {
    let bytes = code.as_bytes();
    let mut count = 0;
    let mut at = 0;
    while at + 1 < bytes.len() {
        let found = match &bytes[at..at + 2] {
            b"&&" | b"||" => true,
            b"??" => bytes.get(at + 2) != Some(&b'='),
            _ => false,
        };
        count += usize::from(found);
        at += if found { 2 } else { 1 };
    }
    count
}

pub fn check(lines: &[Line], reporter: &mut Reporter, null_rows: &HashSet<usize>) {
    let mut tiers: Vec<usize> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut bands: Vec<Band> = Vec::new();
    let mut episodes = Episodes::default();
    let mut previous_content: Option<usize> = None;

    for (row, line) in lines.iter().enumerate() {
        if trim(line.text).is_empty() {
            continue;
        }
        let code = trim(&line.code);
        let gap = previous_content.filter(|previous| row - previous > 1);
        if let Some(previous) = gap {
            reporter.report_at(
                "visual-gap",
                row - previous - 1,
                (previous + 1, row - 1),
                "A tall blank gap interrupts the visual flow",
                "Keep only the spacing that explains the section break.",
                Some(format!("{}\n{code}", trim(&lines[previous].code))),
            );
        }
        previous_content = Some(row);
        if code.chars().all(|ch| is_space(ch) || ")}],;".contains(ch)) {
            continue;
        }

        let indent = display_width(indentation(line.text));
        while tiers.last().is_some_and(|tier| *tier > indent) {
            tiers.pop();
        }
        if tiers.last().is_none_or(|tier| *tier < indent) {
            tiers.push(indent);
        }
        while frames.last().is_some_and(|frame| frame.indent >= indent) {
            frames.pop();
        }
        while let Some(band) = bands.pop_if(|band| band.indent > indent) {
            band.report(reporter);
        }
        if gap.is_some()
            && let Some(band) = bands.pop_if(|band| band.indent == indent)
        {
            band.report(reporter);
        }
        match bands.last_mut() {
            Some(band) if band.indent == indent => {
                band.count += 1;
                band.last = row;
            }
            _ => bands.push(Band {
                indent,
                count: 1,
                first: row,
                last: row,
            }),
        }

        let call = is_call(code);
        let callback = opens_callback(code);
        let calls = usize::from(call) + frames.iter().filter(|frame| frame.call).count();
        let callbacks =
            usize::from(callback) + frames.iter().filter(|frame| frame.callback).count();
        for (rule, measure, message, suggestion) in [
            (
                "nesting",
                tiers.len() - 1,
                "Code is arranged in deeply indented visual tiers",
                "Flatten the visual path with guard clauses, named helpers or extracted components.",
            ),
            (
                "visual-indent",
                indent,
                "Code begins far from the left margin",
                "Reduce nesting or replace a deep hanging alignment with a named intermediate value.",
            ),
            (
                "nested-calls",
                calls,
                "Visually nested call arguments form a deep reading path",
                "Extract a named intermediate value or widget subtree.",
            ),
            (
                "callback-nesting",
                callbacks,
                "Inline callback bodies are visually nested",
                "Extract named handlers or use sequential async/await where behavior permits.",
            ),
        ] {
            let peak = Peak {
                measure,
                row,
                message,
                suggestion,
            };
            let exceeded = reporter.exceeds(rule, measure);
            episodes.track(rule, peak, exceeded, reporter);
        }

        if !null_rows.contains(&row) || code.contains("&&") || code.contains("||") {
            reporter.report(
                "dense-condition",
                count_decisions(code),
                (row, row),
                "Several decisions are packed into the same row",
                "Name the predicates or arrange the terms on separate readable rows.",
            );
        }
        let ternaries = if code.contains('?') {
            pattern!(r"\s\?\s").find_iter(code).count()
        } else {
            0
        };
        reporter.report(
            "nested-ternary",
            ternaries,
            (row, row),
            "Several ternary branches share one row",
            "Use named values, an if/else or a clearer multi-line layout.",
        );
        reporter.report(
            "line-width",
            display_width(trim_end(line.text)),
            (row, row),
            "A long row is hard to scan",
            if line.comment {
                "Separate the trailing explanation or split the expression where appropriate."
            } else {
                "Wrap at a meaningful boundary or extract a named part."
            },
        );

        let open_call = call && code.matches('(').count() > code.matches(')').count();
        if callback || open_call {
            frames.push(Frame {
                indent,
                call: open_call,
                callback,
            });
        }
    }

    episodes.finish(reporter);
    while let Some(band) = bands.pop() {
        band.report(reporter);
    }
}
