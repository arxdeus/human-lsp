//! Interleaved receivers and spacing between related declarations.

use std::collections::HashSet;

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{display_width, trim, trim_end, trim_start};

struct Context {
    index: usize,
    end: usize,
    receiver: Option<String>,
    declaration: bool,
    /// What the declaration is about: its receiver or its name prefix.
    family: String,
    indent: usize,
}

/// The lowercase prefix of a camelCase or snake_case name.
fn name_prefix(name: &str) -> Option<&str> {
    let length = name.find(|ch: char| !ch.is_ascii_lowercase())?;
    let bounded = name[length..].starts_with(|ch: char| ch.is_ascii_uppercase() || ch == '_');
    (length >= 2 && bounded).then(|| &name[..length])
}

/// Only consider simple, complete rows. Ambiguous expressions break a run.
fn context(line: &Line, index: usize) -> Option<Context> {
    let row = trim(&line.code);
    let row = trim_end(row.strip_suffix(';').unwrap_or(row));
    if row.is_empty()
        || row.contains([';', '{', '}'])
        || row.ends_with([',', '(', '.', '=', '+', '*', '/', '-'])
    {
        return None;
    }
    let binding = if row.contains('=') {
        pattern!(concat!(
            r"^(?:(?:export|static|late)\s+)*",
            r"(?!(?:return|throw|yield|case|if|while|for|else|await)\b)",
            r"(?:(?:final|const|let|var|val)\s+)?(?:[\w$.]+(?:<[^;=]+>)?\??\s+)?",
            r"([a-zA-Z_$][\w$]*)\s*(?::\s*[\w$.?<>]+\s*)?=\s*(?!=|>)(.+)$",
        ))
        .captures(row)
    } else {
        None
    };
    let binding = binding
        .as_ref()
        .and_then(|found| found.get(1).zip(found.get(2)));
    let expression = binding.map_or(row, |(_, value)| value.as_str());
    let expression = pattern!(r"^await\s+(.*)$")
        .captures(expression)
        .and_then(|found| found.get(1))
        .map_or(expression, |rest| trim_start(rest.as_str()));
    let receiver = pattern!(r"^([a-zA-Z_$][\w$]*)\s*(?:\?\.|\.|->)[a-zA-Z_$]")
        .captures(expression)
        .and_then(|found| found.get(1))
        .map(|name| name.as_str().to_string());
    let complete = binding.is_some()
        || (receiver.is_some() && pattern!(r"(?:\)|\s=\s*.+)$").is_match(expression));
    if !complete {
        return None;
    }
    let family = match &receiver {
        Some(receiver) => format!("receiver:{receiver}"),
        None => format!("name:{}", name_prefix(binding?.0.as_str())?),
    };
    let indent = &line.text[..line.text.len() - trim_start(line.text).len()];
    Some(Context {
        index,
        end: index,
        receiver,
        declaration: binding.is_some(),
        family,
        indent: display_width(indent),
    })
}

fn finish_groups(groups: &mut Vec<Context>, reporter: &mut Reporter) {
    let (Some(first), Some(last)) = (groups.first(), groups.last()) else {
        return;
    };
    let seen: HashSet<_> = groups.iter().map(|group| &group.receiver).collect();
    if seen.len() > 1 && seen.len() < groups.len() {
        reporter.report(
            "mixed-contexts",
            groups.len() - 1,
            (first.index, last.end),
            "Repeated receiver switches interrupt this sequence",
            "Mark the phases with spacing or comments. Preserve execution order.",
        );
    }
    let mut start = 0;
    for index in 0..=groups.len() {
        if groups
            .get(index)
            .is_some_and(|group| group.declaration && group.end > group.index)
        {
            continue;
        }
        if index - start > 1 {
            reporter.report(
                "missing-group-gap",
                index - start,
                (groups[start].index, groups[index - 1].end),
                "Distinct declaration groups run together",
                "Add a blank line between receiver groups without changing declaration order.",
            );
        }
        start = index + 1;
    }
    groups.clear();
}

fn finish_sparse(sparse: &mut Vec<(usize, usize, String)>, reporter: &mut Reporter) {
    if sparse.len() > 1 {
        reporter.report(
            "sparse-declarations",
            sparse.len(),
            (sparse[0].0, sparse[sparse.len() - 1].0),
            "Single blank lines separate related declarations",
            "Remove the intervening blank lines and keep initialization order.",
        );
    }
    sparse.clear();
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    // Run-length encode adjacent receivers. A transition to a new receiver
    // isn't interleaving unless a previous receiver comes back.
    let mut groups: Vec<Context> = Vec::new();
    // Index, indentation and family of declarations separated by one blank row.
    let mut sparse: Vec<(usize, usize, String)> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let current = context(line, index);
        let related = current.as_ref().is_some_and(|current| {
            current.receiver.is_some()
                && groups.last().is_none_or(|last| {
                    last.indent == current.indent && last.declaration == current.declaration
                })
        });
        if !related {
            finish_groups(&mut groups, reporter);
        }
        let declared = current
            .as_ref()
            .filter(|current| current.declaration)
            .map(|current| (index, current.indent, current.family.clone()));
        if let Some(current) = current.filter(|current| current.receiver.is_some()) {
            match groups.last_mut() {
                Some(last) if last.receiver == current.receiver => last.end = index,
                _ => groups.push(current),
            }
        }
        if trim(line.text).is_empty() {
            continue;
        }
        let continues = declared.as_ref().is_some_and(|(index, indent, family)| {
            sparse
                .last()
                .is_none_or(|last| last.0 + 2 == *index && last.1 == *indent && last.2 == *family)
        });
        if !continues {
            finish_sparse(&mut sparse, reporter);
        }
        sparse.extend(declared);
    }
    finish_groups(&mut groups, reporter);
    finish_sparse(&mut sparse, reporter);
}
