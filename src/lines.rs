//! Physical rows with comments and strings masked, without a syntax tree.

use crate::text::{is_word, utf16_len};

pub struct Line<'a> {
    /// The row exactly as written.
    pub text: &'a str,
    /// The row with comments and strings replaced by spaces. A string leaves a
    /// single `@` at its first column. UTF-16 columns match `text`.
    pub code: String,
    pub comment: bool,
}

impl Line<'_> {
    /// The original text starting at a byte offset of the masked code.
    pub fn text_from(&self, offset: usize) -> &str {
        if self.text.is_ascii() {
            return &self.text[offset..];
        }
        let column = utf16_len(&self.code[..offset]);
        let mut seen = 0;
        for (index, ch) in self.text.char_indices() {
            if seen >= column {
                return &self.text[index..];
            }
            seen += ch.len_utf16();
        }
        ""
    }
}

struct Syntax {
    dart: bool,
    triple_quotes: bool,
    hash_comments: bool,
    dash_comments: bool,
    slash_comments: bool,
    block_comments: bool,
}

impl Syntax {
    fn new(filename: &str, language: &str) -> Self {
        let filename = filename.to_lowercase();
        let has = |extensions: &[&str], languages: &[&str]| {
            extensions
                .iter()
                .any(|extension| filename.ends_with(extension))
                || languages.contains(&language)
        };
        let dart = has(&[".dart"], &["dart"]);
        let python = has(&[".py"], &["python"]);
        let php = has(&[".php"], &["php"]);
        let shell = has(&[".rb", ".sh", ".bash", ".zsh"], &["ruby", "shellscript"]);
        let sql = has(&[".sql"], &["sql"]);
        let hash_comments = python || php || shell;
        let dash_comments = sql || has(&[".lua"], &["lua"]);
        let slash_comments = php || (!hash_comments && !dash_comments);
        Self {
            dart,
            triple_quotes: dart || python,
            hash_comments,
            dash_comments,
            slash_comments,
            block_comments: slash_comments || sql,
        }
    }
}

fn mask(code: &mut String, ch: char) {
    for _ in 0..ch.len_utf16() {
        code.push(' ');
    }
}

fn split_rows(source: &str) -> Vec<&str> {
    let mut rows = Vec::new();
    let mut start = 0;
    while let Some(length) = source[start..].find(['\n', '\r']) {
        let end = start + length;
        rows.push(&source[start..end]);
        start = end
            + if source[end..].starts_with("\r\n") {
                2
            } else {
                1
            };
    }
    rows.push(&source[start..]);
    rows
}

/// State carried from one row to the next.
#[derive(Default)]
struct Scanner {
    block_depth: usize,
    delimiter: String,
    raw: bool,
}

impl Scanner {
    fn scan<'a>(&mut self, text: &'a str, syntax: &Syntax) -> Line<'a> {
        let mut code = String::with_capacity(text.len());
        let mut comment = self.block_depth > 0;
        let mut continued = false;
        let mut previous = None;
        let mut at = 0;
        while let Some(ch) = text[at..].chars().next() {
            let rest = &text[at..];
            let start = at;
            if self.block_depth > 0 {
                let closing = rest.starts_with("*/");
                let opening = syntax.dart && rest.starts_with("/*");
                if closing || opening {
                    self.block_depth = if closing {
                        self.block_depth - 1
                    } else {
                        self.block_depth + 1
                    };
                    code.push_str("  ");
                    at += 2;
                } else {
                    mask(&mut code, ch);
                    at += ch.len_utf8();
                }
            } else if !self.delimiter.is_empty() {
                if rest.starts_with(&self.delimiter) {
                    code.extend(std::iter::repeat_n(' ', self.delimiter.len()));
                    at += self.delimiter.len();
                    self.delimiter.clear();
                    self.raw = false;
                } else {
                    mask(&mut code, ch);
                    at += ch.len_utf8();
                    if !self.raw && ch == '\\' {
                        let escaped = text[at..].chars().next();
                        continued = escaped.is_none();
                        if let Some(escaped) = escaped {
                            mask(&mut code, escaped);
                            at += escaped.len_utf8();
                        }
                    }
                }
            } else if (syntax.slash_comments && rest.starts_with("//"))
                || (syntax.hash_comments && ch == '#')
                || (syntax.dash_comments && rest.starts_with("--"))
            {
                comment = true;
                rest.chars().for_each(|ch| mask(&mut code, ch));
                break;
            } else if syntax.block_comments && rest.starts_with("/*") {
                comment = true;
                self.block_depth = 1;
                code.push_str("  ");
                at += 2;
            } else {
                let raw = syntax.dart
                    && ch == 'r'
                    && rest[1..].starts_with(['\'', '"'])
                    && !previous.is_some_and(is_word);
                let quoted = &rest[usize::from(raw)..];
                match quoted.chars().next() {
                    Some(quote @ ('"' | '\'' | '`')) if quote != '`' || !syntax.dart => {
                        let triple = quote.to_string().repeat(3);
                        self.delimiter = if syntax.triple_quotes && quoted.starts_with(&triple) {
                            triple
                        } else {
                            quote.to_string()
                        };
                        self.raw = raw;
                        let width = usize::from(raw) + self.delimiter.len();
                        code.push('@');
                        code.extend(std::iter::repeat_n(' ', width - 1));
                        at += width;
                    }
                    _ => {
                        code.push(ch);
                        at += ch.len_utf8();
                    }
                }
            }
            previous = text[start..at].chars().next_back();
        }

        // Ordinary quotes cannot span an unescaped newline. Recover locally while editing.
        if self.delimiter.len() == 1 && self.delimiter != "`" && (syntax.dart || !continued) {
            self.delimiter.clear();
            self.raw = false;
        }
        Line {
            text,
            code,
            comment,
        }
    }
}

pub fn scan_lines<'a>(source: &'a str, filename: &str, language: &str) -> Vec<Line<'a>> {
    let syntax = Syntax::new(filename, language);
    let mut scanner = Scanner::default();
    split_rows(source)
        .into_iter()
        .map(|text| scanner.scan(text, &syntax))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(source: &str, filename: &str) -> Vec<String> {
        scan_lines(source, filename, "")
            .into_iter()
            .map(|line| line.code)
            .collect()
    }

    #[test]
    fn keeps_physical_rows_and_utf16_columns() {
        let lines = scan_lines("\tfoo('😀'); // é\r\n\r\n  bar()\rbaz", "a.js", "");
        assert_eq!(lines.len(), 4);
        assert_eq!(utf16_len(&lines[0].code), utf16_len(lines[0].text));
        assert_eq!(lines[0].code.trim_end(), "\tfoo(@   );");
        assert!(lines[0].comment);
        assert_eq!(lines[1].text, "");
        assert_eq!(lines[2].code, "  bar()");
        assert_eq!(lines[3].code, "baz");
    }

    #[test]
    fn text_from_maps_masked_columns_back_to_the_original_row() {
        let lines = scan_lines("f('é😀', 'left')", "a.js", "");
        let at = lines[0].code.rfind('@').unwrap();
        assert_eq!(lines[0].text_from(at), "'left')");
    }

    #[test]
    fn block_comments_nest_only_in_dart() {
        let source = "/* a /* b */ c */ d";
        assert_eq!(codes(source, "a.dart")[0].trim(), "d");
        assert_eq!(codes(source, "a.js")[0].trim(), "c */ d");
    }

    #[test]
    fn masks_raw_and_triple_quoted_dart_strings() {
        assert_eq!(codes(r"x = r'\'; y", "a.dart")[0], "x = @   ; y");
        assert_eq!(codes("'''\nif (a) {\n''' + b", "a.dart")[1].trim(), "");
        assert_eq!(codes("\"\"\"\n' {\n\"\"\"; c", "a.dart")[2].trim(), "; c");
        assert_eq!(codes("bar'x'", "a.dart")[0], "bar@  ");
    }

    #[test]
    fn strings_continue_only_after_an_escape_or_backtick() {
        assert_eq!(codes("a = 'x\nb()", "a.js")[1], "b()");
        assert_eq!(codes("a = 'x\\\nb()'; c", "a.js")[1].trim(), "; c");
        assert_eq!(codes("a = `x\nb()`; c", "a.js")[1].trim(), "; c");
    }

    #[test]
    fn comment_markers_follow_the_language() {
        assert_eq!(codes("a // b", "a.py")[0], "a // b");
        assert_eq!(codes("a # b", "a.py")[0].trim(), "a");
        assert_eq!(codes("a -- b", "a.sql")[0].trim(), "a");
        assert_eq!(codes("a -- b", "a.js")[0], "a -- b");
        assert_eq!(codes("a # b // c", "a.php")[0].trim(), "a");
    }
}
