//! What a certification must meet beyond its structure.

pub use labs::providers;
#[cfg(test)]
pub(crate) use questions::choices;

mod exams;
mod labs;
mod order;
mod practice;
mod questions;
mod translations;
mod values;
mod variables;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use self::values::{Expressions, Values};
use crate::certification::{Certification, are_enough, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::{Document, Lines, join};
use crate::folder::{self, Asset, Kind, Role};
use crate::structure;
use crate::text::{self, Placeholder, TextProblem};

pub fn check(certification: &Certification) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut used = BTreeSet::new();
    let mut expressions = Expressions::default();
    let manifest = &certification.manifest.value;
    let [blocks, syllabus_] = ["blocks", "syllabus"].map(|name| ids(&manifest[name]));
    let known = Known {
        certification,
        blocks,
        syllabus: syllabus_,
        headings: Headings::new(certification),
    };
    for (name, _, document) in certification.documents() {
        if are_enough(&diagnostics) {
            return diagnostics;
        }
        document_rules(
            &known,
            name,
            document,
            &mut used,
            &mut expressions,
            &mut diagnostics,
        );
    }
    texts(certification, &known.headings, &mut used, &mut diagnostics);
    // The rest follows references, so it needs all of them to lead somewhere.
    if !diagnostics
        .iter()
        .any(|found| found.code == Code::UnknownReference)
    {
        let lengths = variables::lengths(certification);
        for questions in certification.data[&Kind::Questions].values() {
            let values = variables::values(certification, &lengths, questions);
            questions::check(&values, questions, &mut diagnostics);
        }
        variables::check(certification, &lengths, &mut expressions, &mut diagnostics);
        labs::check(certification, &lengths, &mut diagnostics);
        practice::check(certification, &lengths, &mut expressions, &mut diagnostics);
        let ladder = order::ladder(certification);
        let has_order = order::check(certification, &ladder, &mut diagnostics);
        let ladder = has_order.then_some(&ladder);
        exams::check(certification, ladder, &mut diagnostics);
    }
    translations::check(certification, &known.headings, &mut used, &mut diagnostics);
    content(certification, &used, &mut diagnostics);
    syllabus(certification, &mut diagnostics);
    diagnostics
}

/// Identifiers of the tables of a list.
fn ids(value: &Value) -> BTreeSet<&str> {
    list(value)
        .iter()
        .filter_map(|item| item["id"].as_str())
        .collect()
}

/// What the references can lead to.
struct Known<'a> {
    certification: &'a Certification,
    blocks: BTreeSet<&'a str>,
    syllabus: BTreeSet<&'a str>,
    headings: Headings,
}

/// The headings of each Markdown file, also of the translated ones, by its path.
struct Headings(BTreeMap<String, BTreeSet<String>>);

impl Headings {
    fn new(certification: &Certification) -> Self {
        let texts = all_texts(certification);
        Headings(
            texts
                .map(|(path, text)| (path, text::headings(text)))
                .collect(),
        )
    }

    /// Whether a page has a heading. In a translation, the page that the learner sees is the translated
    /// one if there is one.
    fn has(&self, language: Option<&str>, page: &str, heading: &str) -> bool {
        let translated = language.map(|language| format!("translations/{language}/{page}"));
        let translated = translated.and_then(|path| self.0.get(&path));
        let headings = translated.or_else(|| self.0.get(page));
        headings.is_none_or(|headings| headings.contains(heading))
    }
}

/// Every Markdown file with its path, also the translated ones.
fn all_texts(certification: &Certification) -> impl Iterator<Item = (String, &String)> {
    let original = certification.texts.iter();
    let original = original.map(|(path, text)| (path.clone(), text));
    let translations = certification.translations.iter();
    original.chain(translations.flat_map(|(language, translation)| {
        let texts = translation.texts.iter();
        texts.map(move |(path, text)| (format!("translations/{language}/{path}"), text))
    }))
}

/// Where a Markdown text is, to know to which headings its links lead.
#[derive(Clone, Copy)]
struct Place<'a> {
    headings: &'a Headings,
    language: Option<&'a str>,
    /// Path of the original, when the text is a whole file.
    file: Option<&'a str>,
}

/// Rules that the schemas express with their own keywords: references, texts, identifiers and
/// regular expressions.
fn document_rules(
    known: &Known,
    name: &str,
    document: &Document,
    used: &mut BTreeSet<String>,
    expressions: &mut Expressions,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let certification = known.certification;
    let place = Place {
        headings: &known.headings,
        language: None,
        file: None,
    };
    structure::visit(
        structure::root(name),
        &document.value,
        &mut |pointer, value, nodes| {
            if let Value::Array(items) = value {
                duplicate_ids(document, pointer, items, diagnostics);
            }
            if structure::keyword(nodes, "x-text").is_some_and(|kind| kind == "markdown") {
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
                    for problem in markdown(certification, text, place, used) {
                        let detail = [problem.detail.as_str()];
                        diagnostics.push(document.diagnostic(problem.code, &pointer, &detail));
                    }
                }
            }
            let Some(text) = value.as_str() else {
                return;
            };
            if structure::keyword(nodes, "x-regex").is_some() {
                // A variable can be in the place of a letter or in that of a number. Where its values are
                // known, all of them are tried.
                let mut problem =
                    |value: &str| expressions.problem(&text::replace(text, |_| Some(value.into())));
                if let Some((code, limit)) = problem("x").and_then(|_| problem("1")) {
                    diagnostics.push(document.diagnostic(code, pointer, &[&limit]));
                }
            }
            let Some(target) = structure::keyword(nodes, "x-ref").and_then(Value::as_str) else {
                return;
            };
            let in_manifest = match target {
                "block" => Some(("blocks", &known.blocks)),
                "syllabus" => Some(("syllabus", &known.syllabus)),
                _ => None,
            };
            let (found, expected) = if let Some((name, ids)) = in_manifest {
                (ids.contains(text), format!("[[{name}]]"))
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
    place: Place,
    used: &mut BTreeSet<String>,
) -> Vec<TextProblem> {
    for mention in text::mentions(text) {
        used.extend(mention.files().map(str::to_string));
    }
    let has_heading = |page: &str, heading: &str| {
        let page = if page.is_empty() {
            place.file
        } else {
            Some(page)
        };
        // One in a file of data leads to somewhere of the page in which the application shows it.
        page.is_none_or(|page| place.headings.has(place.language, page, heading))
    };
    let mut problems = text::check_markdown(text, |path| certification.has(path), has_heading);
    // A whole file can still be without content. Any other text is there to be read.
    if place.file.is_none() && problems.is_empty() && text::readable(text).is_empty() {
        problems.push(TextProblem {
            code: Code::NothingShown,
            offset: 0,
            detail: String::new(),
        });
    }
    problems
}

/// Lessons and reference documents.
fn texts(
    certification: &Certification,
    headings: &Headings,
    used: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (path, text) in all_texts(certification) {
        if are_enough(diagnostics) {
            return;
        }
        let (language, file) = match folder::role(&path) {
            Role::Translation(language, original) => (Some(language), original),
            _ => (None, path.clone()),
        };
        let place = Place {
            headings,
            language: language.as_deref(),
            file: Some(&file),
        };
        let lines = Lines::new(text);
        let mut report = |code, offset, arguments: &[&str]| {
            let (line, column) = lines.position(offset);
            diagnostics.push(Diagnostic {
                line,
                column,
                ..Diagnostic::of_file(code, path.clone(), arguments)
            });
        };
        for problem in markdown(certification, text, place, used) {
            report(problem.code, problem.offset, &[&problem.detail]);
        }
        if let Some(offset) = text.find('\0') {
            report(Code::NullCharacter, offset, &[]);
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
    let filled = items.iter().filter_map(|item| item.value["block"].as_str());
    let filled: BTreeSet<_> = filled.collect();
    for (index, block) in list(&manifest.value["blocks"]).iter().enumerate() {
        let id = block["id"].as_str().unwrap_or_default();
        if !filled.contains(id) {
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

/// The limit that a text passes once its variables are replaced, if it does.
fn too_long(size: usize) -> Option<String> {
    let largest = folder::largest(folder::MANIFEST);
    (size > 2 * largest).then(|| format!("text <= {} MiB", (2 * largest) >> 20))
}

/// Whether something is the command of a step. Those of the checks do not say what is in the cloud.
fn is_command(pointer: &str) -> bool {
    let parts: Vec<_> = pointer.split('/').collect();
    matches!(parts[..], ["", "prepare" | "solve", _, "run"])
}

/// What the texts of a document may refer to.
#[derive(Default)]
struct Scope<'a> {
    values: Values<'a>,
    parameters: BTreeSet<&'a str>,
    machines: BTreeSet<&'a str>,
    resources: BTreeSet<&'a str>,
}

impl Scope<'_> {
    /// Problem of a placeholder, if it has one.
    fn problem(&self, placeholder: Placeholder) -> Option<Code> {
        self.problem_with(placeholder, &self.resources)
    }

    fn problem_with(&self, placeholder: Placeholder, resources: &BTreeSet<&str>) -> Option<Code> {
        let (known, any) = match placeholder {
            Placeholder::Malformed => return Some(Code::MalformedVariable),
            Placeholder::Variable(name) => {
                let mut names = self.values.names();
                (self.values.get(name).is_some(), names.next().is_some())
            }
            Placeholder::Parameter(name) => {
                (self.parameters.contains(name), !self.parameters.is_empty())
            }
            Placeholder::MachineAddress(name) | Placeholder::MachineHardware(name) => {
                (self.machines.contains(name), !self.machines.is_empty())
            }
            Placeholder::Resource(name) => (resources.contains(name), !resources.is_empty()),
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
        structure::visit(
            structure::root(name),
            &document.value,
            &mut |pointer, value, _| {
                let Some(text) = value.as_str() else {
                    return;
                };
                // What is in the cloud is only known there.
                let has_resources = pointer.contains("/properties/") || is_command(pointer);
                let (scope, resources) = match pointer {
                    "/title" => (&nothing, &nothing.resources),
                    _ if has_resources => (self, &self.resources),
                    _ => (self, &nothing.resources),
                };
                for (placeholder, written) in text::placeholders(text) {
                    if let Some(code) = scope.problem_with(placeholder, resources) {
                        diagnostics.push(document.diagnostic(code, pointer, &[written]));
                    }
                }
                if let Some(limit) = too_long(scope.values.longest(text)) {
                    diagnostics.push(document.diagnostic(Code::TooComplex, pointer, &[&limit]));
                }
            },
        );
    }
}
