//! Async `forEach` callbacks and awaits inside `Future.wait` or `Promise.all`.

use crate::lines::Line;
use crate::report::Reporter;
use crate::text::{is_ascii_word, matching_ends, starts_with_any, tokens};

/// All words of a file. Delimiters are paired once so nested calls and callback
/// bodies can be skipped whole.
struct Words<'a> {
    words: Vec<&'a str>,
    rows: Vec<usize>,
    ends: Vec<Option<usize>>,
}

impl<'a> Words<'a> {
    fn new(lines: &'a [Line]) -> Self {
        let mut words = Vec::new();
        let mut rows = Vec::new();
        for (row, Line { code, .. }) in lines.iter().enumerate() {
            for token in tokens(code, is_ascii_word, |rest| starts_with_any(rest, &["=>"])) {
                words.push(token.text);
                rows.push(row);
            }
        }
        let ends = matching_ends(words.iter().copied());
        Self { words, rows, ends }
    }

    fn at(&self, index: usize) -> &'a str {
        self.words.get(index).copied().unwrap_or_default()
    }

    fn end(&self, index: usize) -> Option<usize> {
        self.ends.get(index).copied().flatten()
    }

    fn is_async_callback(&self, first: usize) -> bool {
        if self.at(first) == "(" {
            return self.end(first).is_some_and(|end| {
                self.at(end + 1) == "async" && matches!(self.at(end + 2), "{" | "=>")
            });
        }
        if self.at(first) != "async" {
            return false;
        }
        let parameter = first + 1;
        match self.at(parameter) {
            "function" => true,
            "(" => self
                .end(parameter)
                .is_some_and(|end| self.at(end + 1) == "=>"),
            name => name.starts_with(is_ascii_word) && self.at(parameter + 1) == "=>",
        }
    }

    /// The index after optional type arguments.
    fn skip_type(&self, start: usize) -> Option<usize> {
        if self.at(start) != "<" {
            return Some(start);
        }
        let mut depth = 1;
        for (index, word) in self.words.iter().enumerate().skip(start + 1) {
            match *word {
                ";" => return None,
                "<" => depth += 1,
                ">" => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Only count awaits leading an element, not those inside a deferred callback.
    fn awaited_elements(&self, list: usize) -> usize {
        let Some(end) = self.end(list) else {
            return 0;
        };
        let mut count = 0;
        let mut index = list + 1;
        while index < end {
            let leads = index == list + 1 || self.words[index - 1] == ",";
            count += usize::from(leads && self.words[index] == "await");
            index = self.end(index).unwrap_or(index) + 1;
        }
        count
    }
}

pub fn check(lines: &[Line], reporter: &mut Reporter) {
    let words = Words::new(lines);
    for index in 1..words.words.len() {
        if words.words[index] != "." {
            continue;
        }
        let receiver = words.at(index - 1);
        let method = words.at(index + 1);
        if method == "forEach"
            && receiver != "Future"
            && words.at(index + 2) == "("
            && let Some(end) = words.end(index + 2)
            && words.is_async_callback(index + 3)
        {
            reporter.report(
                "async-for-each",
                1,
                (words.rows[index], words.rows[end]),
                "An async forEach callback makes it unclear whether the caller waits for completion",
                "Check this API’s callback contract. Make completion explicit while preserving order, timing and error handling.",
            );
        }
        if !matches!((receiver, method), ("Future", "wait") | ("Promise", "all")) {
            continue;
        }
        let call = words
            .skip_type(index + 2)
            .filter(|call| words.at(*call) == "(");
        let Some((call, end)) = call.and_then(|call| Some((call, words.end(call)?))) else {
            continue;
        };
        let list = words
            .skip_type(call + 1)
            .filter(|list| words.at(*list) == "[");
        if let Some(list) = list {
            reporter.report(
                "await-in-batch",
                words.awaited_elements(list),
                (words.rows[index - 1], words.rows[end]),
                format!("Awaiting entries before {receiver}.{method} runs can obscure the intended sequence"),
                "Make required sequencing explicit. Preserve order, timing and error handling before considering concurrent work.",
            );
        }
    }
}
