//! `report.json` (SPEC.md §7, §13.3; STORIES.md US-136): every finding of a run, the
//! inferred signature of each export, the globals each module touches, and the
//! modules that do something when they are evaluated, in the order they are.
//! [`ReportDocument::to_json`] writes it and [`ReportDocument::from_json`] reads it
//! back; `schema/report.schema.json` documents it for other readers. The keys are
//! written in one order, so two runs over one program write the same bytes.

use crate::json::Json;
use crate::{Code, Diagnostic, Position, Related, Severity, Span};

/// The version of the document's form.
pub const REPORT_VERSION: i64 = 1;

/// One export of a module, with its inferred signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportExport {
    /// The name it is exported by.
    pub name: String,
    /// Its signature in the notation of SPEC.md §13.7.
    pub signature: String,
}

/// What the report says of one module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportModule {
    /// The module, as diagnostics name it.
    pub path: String,
    /// Its exports, by name.
    pub exports: Vec<ReportExport>,
    /// The ambient globals it touches, by name.
    pub globals: Vec<String>,
}

/// The whole document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReportDocument {
    /// The findings, in reporting order.
    pub diagnostics: Vec<Diagnostic>,
    /// The modules, by path.
    pub modules: Vec<ReportModule>,
    /// The modules that do something when they are evaluated, in evaluation order:
    /// each with where it first does.
    pub impure: Vec<(String, Span)>,
}

/// A place: its line and column, 1-based, and its byte offset in the UTF-8 text.
fn place(position: Position, byte: usize) -> Json {
    Json::map(vec![
        ("line", Json::Int(i64::from(position.line))),
        ("column", Json::Int(i64::from(position.column))),
        ("byte", Json::Int(i64::try_from(byte).unwrap_or(i64::MAX))),
    ])
}

fn span(span: &Span) -> Json {
    Json::map(vec![
        ("start", place(span.start, span.byte_start)),
        ("end", place(span.end, span.byte_end)),
    ])
}

/// A text, or `null` where there is none.
fn optional(text: Option<&String>) -> Json {
    text.map_or(Json::Null, |text| Json::text(text))
}

fn missing(what: &str) -> String {
    format!("`{what}` is missing or of another kind")
}

fn list(of: &Json, key: &str) -> Result<Vec<Json>, String> {
    let list = of.get(key).and_then(Json::as_list);
    list.map(<[Json]>::to_vec).ok_or_else(|| missing(key))
}

fn text(of: &Json, key: &str) -> Result<String, String> {
    let text = of.get(key).and_then(Json::as_text);
    text.map(str::to_owned).ok_or_else(|| missing(key))
}

fn number<T: TryFrom<i64>>(of: &Json, key: &str) -> Result<T, String> {
    let number = match of.get(key) {
        Some(Json::Int(number)) => T::try_from(*number).ok(),
        _ => None,
    };
    number.ok_or_else(|| missing(key))
}

fn read_span(of: &Json, key: &str) -> Result<Span, String> {
    let span = of.get(key).ok_or_else(|| missing(key))?;
    let end_of = |which: &str| -> Result<(Position, usize), String> {
        let place = span.get(which).ok_or_else(|| missing(which))?;
        let position = Position::new(number(place, "line")?, number(place, "column")?);
        Ok((position, number(place, "byte")?))
    };
    let (start, byte_start) = end_of("start")?;
    let (end, byte_end) = end_of("end")?;
    Ok(Span::new(start, end, byte_start, byte_end))
}

/// A text or `null`: `None` for `null`.
fn read_optional(of: &Json, key: &str) -> Result<Option<String>, String> {
    match of.get(key) {
        Some(Json::Null) => Ok(None),
        _ => text(of, key).map(Some),
    }
}

impl ReportDocument {
    /// The document as JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let errors = self.diagnostics.iter();
        let errors = errors
            .filter(|found| found.severity() == Severity::Error)
            .count();
        let styles = self.diagnostics.len() - errors;
        let count = |count: usize| Json::Int(i64::try_from(count).unwrap_or(i64::MAX));
        let diagnostics = self.diagnostics.iter().map(|found| {
            let severity = match found.severity() {
                Severity::Error => "error",
                Severity::Style => "style",
            };
            let related = found.related.iter().map(|related| {
                Json::map(vec![
                    ("path", Json::text(&related.path)),
                    ("span", span(&related.span)),
                    ("note", Json::text(&related.note)),
                ])
            });
            Json::map(vec![
                ("path", Json::text(&found.path)),
                ("span", span(&found.span)),
                ("code", Json::text(found.code.as_str())),
                ("name", Json::text(found.code.name())),
                ("severity", Json::text(severity)),
                ("message", Json::text(&found.message)),
                ("current", optional(found.current.as_ref())),
                ("replacement", optional(found.replacement.as_ref())),
                ("handEdit", Json::Bool(found.is_hand_edit())),
                ("related", Json::List(related.collect())),
            ])
        });
        let modules = self.modules.iter().map(|module| {
            let exports = module.exports.iter().map(|export| {
                Json::map(vec![
                    ("name", Json::text(&export.name)),
                    ("signature", Json::text(&export.signature)),
                ])
            });
            let globals = module.globals.iter().map(|global| Json::text(global));
            Json::map(vec![
                ("path", Json::text(&module.path)),
                ("exports", Json::List(exports.collect())),
                ("globals", Json::List(globals.collect())),
            ])
        });
        let impure = self.impure.iter().map(|(path, first)| {
            Json::map(vec![("path", Json::text(path)), ("span", span(first))])
        });
        let document = Json::map(vec![
            ("version", Json::Int(REPORT_VERSION)),
            ("errors", count(errors)),
            ("styleFindings", count(styles)),
            ("diagnostics", Json::List(diagnostics.collect())),
            ("modules", Json::List(modules.collect())),
            ("impure", Json::List(impure.collect())),
        ]);
        document.write()
    }

    /// Reads a document written by [`ReportDocument::to_json`].
    ///
    /// # Errors
    ///
    /// What is wrong: text that is no JSON, another version, a code the compiler
    /// does not have, or a member that is missing or of another kind.
    pub fn from_json(written: &str) -> Result<Self, String> {
        let document = Json::read(written)?;
        if document.get("version") != Some(&Json::Int(REPORT_VERSION)) {
            return Err(format!("not version {REPORT_VERSION} of `report.json`"));
        }
        let mut read = Self::default();
        for found in list(&document, "diagnostics")? {
            let code = text(&found, "code")?;
            let code: Code = code.parse().map_err(|_| format!("`{code}` is no code"))?;
            let mut related = Vec::new();
            for other in list(&found, "related")? {
                related.push(Related {
                    path: text(&other, "path")?,
                    span: read_span(&other, "span")?,
                    note: text(&other, "note")?,
                });
            }
            read.diagnostics.push(Diagnostic {
                path: text(&found, "path")?,
                span: read_span(&found, "span")?,
                code,
                message: text(&found, "message")?,
                current: read_optional(&found, "current")?,
                replacement: read_optional(&found, "replacement")?,
                related,
            });
        }
        for module in list(&document, "modules")? {
            let mut exports = Vec::new();
            for export in list(&module, "exports")? {
                exports.push(ReportExport {
                    name: text(&export, "name")?,
                    signature: text(&export, "signature")?,
                });
            }
            let mut globals = Vec::new();
            for global in list(&module, "globals")? {
                globals.push(
                    global
                        .as_text()
                        .map(str::to_owned)
                        .ok_or_else(|| missing("globals"))?,
                );
            }
            read.modules.push(ReportModule {
                path: text(&module, "path")?,
                exports,
                globals,
            });
        }
        for module in list(&document, "impure")? {
            read.impure
                .push((text(&module, "path")?, read_span(&module, "span")?));
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::{ReportDocument, ReportExport, ReportModule};
    use crate::{Code, Diagnostic, Position, Span};

    fn at(line: u32, column: u32, byte: usize) -> Span {
        Span::new(
            Position::new(line, column),
            Position::new(line, column + 2),
            byte,
            byte + 2,
        )
    }

    fn sample() -> ReportDocument {
        let fixed = Diagnostic::new(Code::S002, "src/a.js", at(1, 12, 11), "a \"semicolon\"\n")
            .with_fix(";", "")
            .expect("a fix");
        let plain = Diagnostic::new(Code::E138, "src/a.js", at(2, 3, 20), "wrong")
            .with_related("src/b.js", at(4, 1, 30), "passed here")
            .with_related("src/a.js", at(9, 9, 99), "and here");
        ReportDocument {
            diagnostics: vec![
                fixed,
                plain,
                Diagnostic::new(Code::S021, "src/b.js", at(1, 1, 0), "wide"),
            ],
            modules: vec![
                ReportModule {
                    path: "src/a.js".to_owned(),
                    exports: vec![
                        ReportExport {
                            name: "f".to_owned(),
                            signature: "f(a: string): int32".to_owned(),
                        },
                        ReportExport {
                            name: "N".to_owned(),
                            signature: "N: 1".to_owned(),
                        },
                    ],
                    globals: vec!["console".to_owned(), "fetch".to_owned()],
                },
                ReportModule {
                    path: "src/b.js".to_owned(),
                    exports: Vec::new(),
                    globals: Vec::new(),
                },
            ],
            impure: vec![("src/b.js".to_owned(), at(3, 1, 40))],
        }
    }

    #[test]
    fn a_document_is_read_back_as_it_was_written() {
        let document = sample();
        let written = document.to_json();
        assert_eq!(ReportDocument::from_json(&written), Ok(document.clone()));
        assert_eq!(document.to_json(), written, "written the same way twice");
        let empty = ReportDocument::default();
        assert_eq!(
            empty.to_json(),
            "{\n  \"version\": 1,\n  \"errors\": 0,\n  \"styleFindings\": 0,\n  \"diagnostics\": [],\n  \"modules\": [],\n  \"impure\": []\n}\n"
        );
        assert_eq!(ReportDocument::from_json(&empty.to_json()), Ok(empty));
    }

    #[test]
    fn the_keys_are_written_in_one_order_with_the_counts_first() {
        let written = sample().to_json();
        assert!(written.starts_with("{\n  \"version\": 1,\n  \"errors\": 1,\n  \"styleFindings\": 2,\n  \"diagnostics\": [\n"));
        let keys = [
            "\"path\": \"src/a.js\"",
            "\"span\": {",
            "\"start\": {",
            "\"line\": 1",
            "\"column\": 12",
            "\"byte\": 11",
            "\"end\": {",
            "\"column\": 14",
            "\"byte\": 13",
            "\"code\": \"S002\"",
            "\"name\": \"semicolon\"",
            "\"severity\": \"style\"",
            "\"message\": \"a \\\"semicolon\\\"\\n\"",
            "\"current\": \";\"",
            "\"replacement\": \"\"",
            "\"handEdit\": false",
            "\"related\": []",
            "\"code\": \"E138\"",
            "\"severity\": \"error\"",
            "\"current\": null",
            "\"replacement\": null",
            "\"note\": \"passed here\"",
            "\"code\": \"S021\"",
            "\"handEdit\": true",
            "\"modules\": [",
            "\"exports\": [",
            "\"name\": \"f\"",
            "\"signature\": \"f(a: string): int32\"",
            "\"globals\": [",
            "\"fetch\"",
            "\"impure\": [",
            "\"line\": 3",
        ];
        let mut from = 0;
        for key in keys {
            let found = written[from..].find(key);
            assert!(found.is_some(), "{key} after byte {from} of\n{written}");
            from += found.unwrap_or(0) + key.len();
        }
    }

    #[test]
    fn what_is_no_report_is_refused_with_what_is_wrong() {
        let written = sample().to_json();
        assert!(
            ReportDocument::from_json("{").is_err(),
            "what the reader of JSON says"
        );
        assert_eq!(
            ReportDocument::from_json(&written.replacen("\"version\": 1", "\"version\": 2", 1)),
            Err("not version 1 of `report.json`".to_owned())
        );
        assert_eq!(
            ReportDocument::from_json(&written.replacen("\"S002\"", "\"S999\"", 1)),
            Err("`S999` is no code".to_owned())
        );
        for key in [
            "diagnostics",
            "path",
            "span",
            "start",
            "end",
            "line",
            "column",
            "byte",
            "code",
            "message",
            "current",
            "replacement",
            "related",
            "note",
            "modules",
            "exports",
            "name",
            "signature",
            "globals",
            "impure",
        ] {
            // Each place the key is written, renamed in turn: the member is then missing.
            let wanted = format!("\"{key}\": ");
            let places: Vec<usize> = written.match_indices(&wanted).map(|(at, _)| at).collect();
            assert!(!places.is_empty(), "{key}");
            for place in places {
                let mut broken = written.clone();
                broken.replace_range(place..place + wanted.len(), &format!("\"x{key}\": "));
                let refused = ReportDocument::from_json(&broken);
                // `name` is written for a finding too, where the code says it.
                let read = key == "name" && place < written.find("\"modules\"").unwrap_or(0);
                if !read {
                    assert_eq!(
                        refused,
                        Err(format!("`{key}` is missing or of another kind")),
                        "{key} at {place}"
                    );
                }
            }
        }
        for (from, to, key) in [
            ("\"line\": 1,", "\"line\": \"1\",", "line"),
            ("\"line\": 1,", "\"line\": -1,", "line"),
            ("\"byte\": 11", "\"byte\": -11", "byte"),
            ("\"current\": \";\"", "\"current\": 1", "current"),
            ("\"console\"", "1", "globals"),
        ] {
            assert_eq!(
                ReportDocument::from_json(&written.replacen(from, to, 1)),
                Err(format!("`{key}` is missing or of another kind")),
                "{to}"
            );
        }
    }
}
