//! Every check reads masked rows and reports through a shared `Reporter`.

mod async_groups;
mod awaits;
mod calls;
mod chains;
mod context;
mod continuations;
mod declarations;
mod flags;
mod guards;
mod layout;
mod names;
mod negated;
mod negative;
mod nulls;
mod repetition;
mod siblings;
mod stages;
mod switches;

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::lines::scan_lines;
use crate::report::{Diagnostic, Reporter};
use crate::rules::Limits;

#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    pub filename: Option<&'a str>,
    /// The LSP language identifier, used when the file name is not enough.
    pub language: Option<&'a str>,
    pub rules: Option<&'a Map<String, Value>>,
}

pub fn analyze(source: &str, options: Options) -> Vec<Diagnostic> {
    let lines = scan_lines(
        source,
        options.filename.unwrap_or_default(),
        options.language.unwrap_or_default(),
    );
    let limits = Limits::new(options.rules.unwrap_or(&Map::new()));
    let mut reporter = Reporter::new(&lines, limits);
    let report = &mut reporter;

    let null_rows = if report.active("null-safety-noise") && source.contains(['?', '!']) {
        nulls::check(&lines, report)
    } else {
        HashSet::new()
    };
    layout::check(&lines, report, &null_rows);
    declarations::check(&lines, report);
    calls::check(&lines, report);
    switches::check(&lines, report);
    guards::check(&lines, report);
    repetition::check(&lines, report);
    context::check(&lines, report);
    chains::check(&lines, report);
    stages::check(&lines, report);
    names::check(&lines, report);
    if report.active("flag-driven-flow") && source.contains("if") {
        flags::check(&lines, report);
    }
    if report.active("negative-first-branch") && source.contains("else") {
        negative::check(&lines, report);
    }
    if report.active("negated-group") && (source.contains('!') || source.contains("not")) {
        negated::check(&lines, report);
    }
    if report.active("broken-pattern") {
        siblings::check(&lines, report);
    }
    if source.contains("await") {
        awaits::check(&lines, report);
    }
    if report.active("async-chain") && continuations::mentioned(source) {
        continuations::check(&lines, report);
    }
    if source.contains("forEach") || source.contains("Future") || source.contains("Promise") {
        async_groups::check(&lines, report);
    }
    reporter.finish()
}
