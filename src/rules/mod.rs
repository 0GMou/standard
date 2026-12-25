//! What a certification must meet beyond its structure.

pub use labs::providers;

mod exams;
mod labs;
mod practice;
mod questions;
mod translations;
mod variables;

use std::collections::BTreeSet;

use regex::Regex;
use serde_json::Value;

use crate::certification::{Certification, list, newer, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::{Document, Lines, join};
use crate::folder::{self, Asset, Kind, Role};
use crate::schema::{self, Node};
use crate::text::{self, Placeholder, TextProblem};

pub fn check(certification: &Certification) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut used = BTreeSet::new();
    for (name, _, document) in certification.documents() {
        document_rules(certification, name, document, &mut used, &mut diagnostics);
    }
    texts(certification, &mut used, &mut diagnostics);
    // The rest follows references, so it needs all of them to lead somewhere.
    if !diagnostics
        .iter()
        .any(|found| found.code == Code::UnknownReference)
    {
        for questions in certification.data[&Kind::Questions].values() {
            questions::check(certification, questions, &mut diagnostics);
        }
        variables::check(certification, &mut diagnostics);
        labs::check(certification, &mut diagnostics);
        practice::check(certification, &mut diagnostics);
        exams::check(certification, &mut diagnostics);
    }
    translations::check(certification, &mut used, &mut diagnostics);
    content(certification, &used, &mut diagnostics);
    syllabus(certification, &mut diagnostics);
    diagnostics
}

/// Rules that the schemas express with their own keywords: references, texts, identifiers and
/// regular expressions.
fn document_rules(
    certification: &Certification,
    name: &str,
    document: &Document,
    used: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let manifest = &certification.manifest.value;
    schema::visit(
        Node::root(name),
        &document.value,
        &mut |pointer, value, nodes| {
            if let Value::Array(items) = value {
                duplicate_ids(document, pointer, items, diagnostics);
            }
            if schema::keyword(nodes, "x-text").is_some_and(|kind| kind == "markdown") {
                let texts = match value {
                    Value::Array(items) => items.iter().enumerate().collect(),
                    single => vec![(usize::MAX, single)],
                };
                for (index, text) in texts {
                    let text = text.as_str().unwrap_or_default();
                    let pointer = match index {
                        usize::MAX => pointer.to_string(),
                        index => join(pointer, &index.to_string()),
                    };
                    for problem in markdown(certification, text, used) {
                        diagnostics.push(document.diagnostic(
                            problem.code,
                            &pointer,
                            &problem.arguments(),
                        ));
                    }
                }
            }
            let Some(text) = value.as_str() else {
                return;
            };
            if schema::keyword(nodes, "x-regex").is_some()
                && Regex::new(&text::replace(text, |_| Some("x".into()))).is_err()
            {
                diagnostics.push(document.diagnostic(Code::InvalidRegex, pointer, &[]));
            }
            let Some(target) = schema::keyword(nodes, "x-ref").and_then(Value::as_str) else {
                return;
            };
            let in_manifest = match target {
                "block" => Some("blocks"),
                "syllabus" => Some("syllabus"),
                _ => None,
            };
            let (found, expected) = if let Some(name) = in_manifest {
                let found = list(&manifest[name]).iter().any(|item| item["id"] == text);
                (found, format!("[[{name}]]"))
            } else if let Some(kind) = Kind::from_schema(target) {
                let path = kind.path(text);
                let found = certification.has(&path);
                used.insert(path.clone());
                (found, path)
            } else {
                let (folder, ..) = folder::LOOSE
                    .iter()
                    .find(|(_, name, _)| *name == target)
                    .expect("known kind of reference");
                used.insert(text.to_string());
                let inside = text.starts_with(&format!("{folder}/"));
                let is_right = target != "asset" || folder::asset(text) == Asset::Image;
                let found = inside && is_right && certification.has(text);
                (found, format!("{folder}/…"))
            };
            if !found {
                let arguments = [text, expected.as_str()];
                diagnostics.push(document.diagnostic(Code::UnknownReference, pointer, &arguments));
            }
        },
    );
}

fn duplicate_ids(
    document: &Document,
    pointer: &str,
    items: &[Value],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(id) = item.get("id").and_then(Value::as_str)
            && !seen.insert(id)
        {
            let pointer = format!("{pointer}/{index}/id");
            diagnostics.push(document.diagnostic(Code::DuplicateId, &pointer, &[id]));
        }
    }
}

/// Problems of a Markdown text, and the files that it uses.
fn markdown(
    certification: &Certification,
    text: &str,
    used: &mut BTreeSet<String>,
) -> Vec<TextProblem> {
    let mut problems = text::check_markdown(text, |path| certification.has(path));
    let standard = certification.manifest.value["standard"].as_str();
    for mention in text::mentions(text) {
        used.extend(mention.files().map(str::to_string));
        let since = newer(text::since(&mention.target), standard);
        if let (Some(since), false) = (since, mention.is_shown) {
            problems.push(mention.newer(since));
        }
    }
    problems
}

/// Lessons and reference documents.
fn texts(
    certification: &Certification,
    used: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let translated = certification
        .translations
        .iter()
        .flat_map(|(language, translation)| {
            translation
                .texts
                .iter()
                .map(move |(path, text)| (format!("translations/{language}/{path}"), text))
        });
    let original = certification
        .texts
        .iter()
        .map(|(path, text)| (path.clone(), text));
    for (path, text) in original.chain(translated) {
        let lines = Lines::new(text);
        let mut report = |code, offset, arguments: &[&str]| {
            let (line, column) = lines.position(offset);
            diagnostics.push(Diagnostic {
                line,
                column,
                ..Diagnostic::of_file(code, path.clone(), arguments)
            });
        };
        for problem in markdown(certification, text, used) {
            report(problem.code, problem.offset, &problem.arguments());
        }
        for (_, written) in text::placeholders(text) {
            let offset = written.as_ptr() as usize - text.as_ptr() as usize;
            report(Code::MisplacedVariable, offset, &[written]);
        }
    }
}

/// Files that nothing uses and certifications or blocks that offer nothing.
fn content(
    certification: &Certification,
    used: &BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for path in &certification.files {
        let needs_use = match folder::role(path) {
            Role::Data(kind, _) => !kind.is_content() && kind != Kind::Exam,
            Role::Loose | Role::Reference => true,
            _ => false,
        };
        if needs_use && !used.contains(path) {
            diagnostics.push(Diagnostic::of_file(Code::UnusedFile, path, &[]));
        }
    }
    let manifest = &certification.manifest;
    let items: Vec<_> = Kind::ALL
        .into_iter()
        .filter(|kind| kind.is_content())
        .flat_map(|kind| certification.data[&kind].values())
        .collect();
    if items.is_empty() {
        diagnostics.push(manifest.diagnostic(Code::EmptyCertification, "", &[]));
        return;
    }
    for (index, block) in list(&manifest.value["blocks"]).iter().enumerate() {
        let id = block["id"].as_str().unwrap_or_default();
        if !items.iter().any(|item| item.value["block"] == id) {
            let pointer = format!("/blocks/{index}");
            diagnostics.push(manifest.diagnostic(Code::EmptyBlock, &pointer, &[id]));
        }
    }
}

/// Points of the syllabus on which nothing works.
fn syllabus(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    let mut covered = BTreeSet::new();
    for kind in Kind::ALL.into_iter().filter(|kind| kind.is_content()) {
        for document in certification.data[&kind].values() {
            let questions = list(&document.value["questions"]).iter();
            let all = questions.chain([&document.value]);
            covered.extend(all.flat_map(|item| strings(&item["covers"])));
        }
    }
    let manifest = &certification.manifest;
    for (index, point) in list(&manifest.value["syllabus"]).iter().enumerate() {
        let id = point["id"].as_str().unwrap_or_default();
        if !covered.contains(id) {
            let pointer = format!("/syllabus/{index}");
            diagnostics.push(manifest.diagnostic(Code::UncoveredPoint, &pointer, &[id]));
        }
    }
}

/// Whether something is the command of a step. Those of the checks do not say what is in the cloud.
fn is_command(pointer: &str) -> bool {
    let parts: Vec<_> = pointer.split('/').collect();
    matches!(parts[..], ["", "prepare" | "solve", _, "run"])
}

/// What the texts of a document may refer to.
#[derive(Clone, Default)]
struct Scope<'a> {
    variables: BTreeSet<&'a str>,
    parameters: BTreeSet<&'a str>,
    machines: BTreeSet<&'a str>,
    resources: BTreeSet<&'a str>,
}

impl Scope<'_> {
    /// Problem of a placeholder, if it has one.
    fn problem(&self, placeholder: Placeholder) -> Option<Code> {
        let (known, any) = match placeholder {
            Placeholder::Malformed => return Some(Code::MalformedVariable),
            Placeholder::Variable(name) => {
                (self.variables.contains(name), !self.variables.is_empty())
            }
            Placeholder::Parameter(name) => {
                (self.parameters.contains(name), !self.parameters.is_empty())
            }
            Placeholder::MachineAddress(name) | Placeholder::MachineHardware(name) => {
                (self.machines.contains(name), !self.machines.is_empty())
            }
            Placeholder::Resource(name) => {
                (self.resources.contains(name), !self.resources.is_empty())
            }
        };
        match (known, any) {
            (true, _) => None,
            (false, true) => Some(Code::UnknownVariable),
            (false, false) => Some(Code::MisplacedVariable),
        }
    }

    /// Checks every text of a document. The title is shown before the values exist.
    fn check(&self, name: &str, document: &Document, diagnostics: &mut Vec<Diagnostic>) {
        let nothing = Scope::default();
        // What is in the cloud is only known there.
        let without_resources = Scope {
            resources: BTreeSet::new(),
            ..self.clone()
        };
        schema::visit(
            Node::root(name),
            &document.value,
            &mut |pointer, value, _| {
                let scope = match pointer {
                    "/title" => &nothing,
                    pointer if pointer.contains("/properties/") || is_command(pointer) => self,
                    _ => &without_resources,
                };
                for (placeholder, written) in
                    value.as_str().into_iter().flat_map(text::placeholders)
                {
                    if let Some(code) = scope.problem(placeholder) {
                        diagnostics.push(document.diagnostic(code, pointer, &[written]));
                    }
                }
            },
        );
    }
}
