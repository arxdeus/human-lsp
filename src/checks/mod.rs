//! Every check reads masked rows and reports through a shared `Reporter`.

mod async_groups;
mod awaits;
mod calls;
mod chains;
mod context;
mod continuations;
mod declarations;
mod docs;
mod flags;
mod guards;
mod layout;
mod names;
mod negated;
mod negative;
mod nulls;
mod parameters;
mod precedence;
mod repetition;
mod siblings;
mod stages;
mod strings;
mod switches;
mod writes;

use std::collections::HashSet;

use serde_json::{Map, Value};

use crate::languages::is_written_in;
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
    let filename = options.filename.unwrap_or_default();
    let language = options.language.unwrap_or_default();
    let lines = scan_lines(source, filename, language);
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
    let is = |extensions: &[&str], languages: &[&str]| {
        is_written_in(filename, language, extensions, languages)
    };
    if report.active("unclear-precedence") {
        let order = if is(&[".py"], &["python"]) {
            precedence::Order::Python
        } else if is(&[".swift"], &["swift"]) {
            precedence::Order::Swift
        } else {
            precedence::Order::Usual
        };
        precedence::check(&lines, report, order);
    }
    // SQL compares with a single equals sign.
    if report.active("hidden-write") && !is(&[".sql"], &["sql"]) {
        let declares = is(&[".rb", ".php"], &["ruby", "php"]);
        writes::check(&lines, report, !declares);
    }
    if report.active("echo-doc") && (source.contains("///") || source.contains("/**")) {
        docs::check(&lines, report);
    }
    // Swift shows the names in every call, so its parameters cannot be swapped.
    let style = if is(&[".dart"], &["dart"]) {
        Some(parameters::Style::Dart)
    } else if is(&[".java"], &["java"]) {
        Some(parameters::Style::Java)
    } else if is(
        &[".ts", ".tsx", ".cts", ".mts"],
        &["typescript", "typescriptreact"],
    ) {
        Some(parameters::Style::TypeScript)
    } else if is(
        &[".py", ".rs", ".kt", ".kts"],
        &["python", "rust", "kotlin"],
    ) {
        Some(parameters::Style::Announced)
    } else {
        None
    };
    if let Some(style) = style.filter(|_| report.active("swappable-parameters")) {
        parameters::check(&lines, report, style);
    }
    if report.active("logic-in-string") && source.contains("${") {
        strings::check(&lines, report);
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
