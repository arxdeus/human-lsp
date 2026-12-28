//! Fragmented helpers and transport details between application calls.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{trim, trim_start};

struct Chain {
    name: String,
    indent: usize,
    count: usize,
    start: usize,
    end: usize,
}

struct Phase {
    start: usize,
    indent: usize,
    steps: usize,
}

fn finish(chain: &mut Option<Chain>, reporter: &mut Reporter) {
    if let Some(chain) = chain.take().filter(|chain| chain.count > 1) {
        reporter.report(
            "fragmented-helpers",
            chain.count,
            (chain.start, chain.end),
            "A sequence of tiny helpers splits one transformation across several names",
            "Keep the transformation together unless an intermediate step has independent callers.",
        );
    }
}

/// The name of a one-expression function and the function it calls first.
/// The expression must start with that call, not just mention it.
fn tiny_helper(row: &str) -> Option<(String, Option<String>)> {
    if !row.ends_with([';', '}']) || !(row.contains("=>") || row.contains("return")) {
        return None;
    }
    let helper = pattern!(concat!(
        r"^(?:static\s+)?(?:[\w$.<>?,]+\s+)?([a-zA-Z_$][\w$]*)\s*\([^()]*\)\s*(?:async\s*)?",
        r"(?:=>\s*([^;{}]+);|\{\s*return\s+([^;{}]+);\s*\})$",
    ))
    .captures(row)?;
    let body = helper.get(2).or(helper.get(3))?.as_str();
    let callee = pattern!(r"^(?:await\s+)?([\w$]+)\s*\(")
        .captures(body)
        .and_then(|found| found.get(1))
        .map(|name| name.as_str().to_string());
    Some((helper.get(1)?.as_str().to_string(), callee))
}

fn is_plumbing(row: &str) -> bool {
    pattern!(concat!(
        r"(?i)\b(?:jsonEncode|jsonDecode|json\.(?:encode|decode)|utf8\.(?:encode|decode)",
        r"|(?:http|client|httpClient|dio)\.(?:post|get|put|patch|delete|send)|Uri\.(?:parse|http|https))\s*\(",
    ))
    .is_match(row)
}

/// Whether the row awaits a call or runs a recognizable application step.
fn is_operation(row: &str) -> bool {
    let operation = pattern!(
        r"^(?:[\w$.,<>? ]+=\s*)?(?:return\s+)?(?:await\s+)?(?:[\w$]+\.)*([a-z_$][\w$]*)\s*\("
    )
    .captures(row);
    let Some(call) = operation.as_ref().and_then(|found| found.get(1)) else {
        return false;
    };
    pattern!(r"\bawait\b").is_match(row)
        || pattern!(concat!(
            r"^(?:validate|notify|confirm|save|update|create|check",
            r"|process|publish|record|reserve|complete)[A-Z_]",
        ))
        .is_match(call.as_str())
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let mut chain: Option<Chain> = None;
    let mut phase: Option<Phase> = None;
    for (index, line) in lines.iter().enumerate() {
        let row = trim(&line.code);
        if row.is_empty() {
            continue;
        }
        let indent = line.code.len() - trim_start(&line.code).len();
        let helper = tiny_helper(row);
        let is_helper = helper.is_some();
        match helper {
            Some((name, callee)) => {
                let continues = chain.as_ref().is_some_and(|chain| {
                    chain.indent == indent
                        && callee.as_ref() == Some(&chain.name)
                        && callee.as_ref() != Some(&name)
                });
                if !continues {
                    finish(&mut chain, reporter);
                }
                let current = chain.get_or_insert_with(|| Chain {
                    name: String::new(),
                    indent,
                    count: 0,
                    start: index,
                    end: index,
                });
                current.name = name;
                current.count += 1;
                current.end = index;
            }
            None => finish(&mut chain, reporter),
        }

        // Count physical steps only when bracketed by application calls in one block.
        phase = phase.filter(|phase| phase.indent == indent);
        if is_helper || !row.ends_with(';') || row.contains(['{', '}']) {
            phase = None;
        } else if is_plumbing(row) {
            if let Some(phase) = &mut phase {
                phase.steps += 1;
            }
        } else if is_operation(row) {
            if let Some(phase) = phase {
                reporter.report(
                    "mixed-abstraction",
                    phase.steps,
                    (phase.start, index),
                    "Transport and serialization details interrupt higher-level operations",
                    "Move the request and its encoding into a named API helper.",
                );
            }
            phase = Some(Phase {
                start: index,
                indent,
                steps: 0,
            });
        }
    }
    finish(&mut chain, reporter);
}
