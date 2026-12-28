//! Reads a certification from its folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::diagnostic::{Code, Diagnostic, has_errors, sort};
use crate::document::Document;
use crate::folder::{self, Kind, MANIFEST, Role};
use crate::rules;
use crate::structure;
use crate::{SUPPORTED_STANDARD, Support, support, version};

#[derive(Debug)]
pub struct Certification {
    pub root: PathBuf,
    pub files: BTreeSet<String>,
    pub manifest: Document,
    pub data: BTreeMap<Kind, BTreeMap<String, Document>>,
    /// Markdown files, by path.
    pub texts: BTreeMap<String, String>,
    /// Translations, by language and path of the original.
    pub translations: BTreeMap<String, Translation>,
}

#[derive(Debug, Default)]
pub struct Translation {
    pub documents: BTreeMap<String, Document>,
    pub texts: BTreeMap<String, String>,
}

/// Result of reading a certification.
pub struct Report {
    /// Present only when there are no errors.
    pub certification: Option<Certification>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Texts and values of a certification that an application has to have in memory.
const TEXTS_LIMIT_MIB: usize = 64;
const VALUES_LIMIT: usize = 1_000_000;
const LANGUAGES_LIMIT: usize = 100;
/// Errors after which no more are looked for: whoever has so many cannot read them.
const ENOUGH_ERRORS: usize = 10_000;

/// Whether there is no use in looking for more errors.
pub(crate) fn are_enough(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.len() >= ENOUGH_ERRORS
        && diagnostics.iter().filter(|found| found.is_error()).count() >= ENOUGH_ERRORS
}

/// Reads and checks a certification. The meaning is only checked when the structure is right.
pub fn check(root: &Path) -> Report {
    let mut diagnostics = Vec::new();
    let mut certification = read(root, &mut diagnostics);
    if let Some(certification) = &certification {
        diagnostics.extend(rules::check(certification));
    }
    if has_errors(&diagnostics) {
        certification = None;
    }
    sort(&mut diagnostics);
    Report {
        certification,
        diagnostics,
    }
}

fn read(root: &Path, diagnostics: &mut Vec<Diagnostic>) -> Option<Certification> {
    // The version goes first: another version may have other files and other rules.
    let manifest = if fs::symlink_metadata(root.join(MANIFEST)).is_ok() {
        match folder::read_text(root, MANIFEST).and_then(|text| Document::parse(MANIFEST, &text)) {
            Ok(manifest) => Some(manifest),
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        }
    } else {
        diagnostics.push(Diagnostic::of_file(
            Code::MissingFile,
            MANIFEST,
            &[MANIFEST],
        ));
        return None;
    };
    if let Some(manifest) = &manifest
        && let Some(problem) = unsupported_standard(manifest)
    {
        diagnostics.push(problem);
        return None;
    }

    let standard = manifest.as_ref().and_then(|manifest| {
        let standard = manifest.value["standard"].as_str();
        standard.map(str::to_string)
    });
    let standard = standard.as_deref();

    let files = folder::list(root, diagnostics);
    let mut data: BTreeMap<Kind, BTreeMap<String, Document>> =
        Kind::ALL.map(|kind| (kind, BTreeMap::new())).into();
    let mut texts = BTreeMap::new();
    let mut translations: BTreeMap<String, Translation> = BTreeMap::new();
    let (mut size, mut values) = (0, manifest.as_ref().map_or(0, Document::len));
    for path in &files {
        if are_enough(diagnostics) {
            return None;
        }
        let role = folder::role(path);
        if let Role::Translation(language, _) = &role {
            // One with only images also counts, and its name can be wrong too.
            translations.entry(language.clone()).or_default();
        }
        if folder::is_loose(path) {
            subtitles(root, path, diagnostics);
            continue;
        }
        if matches!(role, Role::Manifest | Role::About) {
            continue;
        }
        let text = match folder::read_text(root, path) {
            Ok(text) => text,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };
        size += text.len();
        if size > TEXTS_LIMIT_MIB << 20 {
            let limit = format!("texts <= {TEXTS_LIMIT_MIB} MiB");
            diagnostics.push(Diagnostic::of_file(Code::TooComplex, MANIFEST, &[&limit]));
            return None;
        }
        if !path.ends_with(".toml") {
            match role {
                Role::Translation(language, original) => {
                    let translation = translations.entry(language).or_default();
                    translation.texts.insert(original, text);
                }
                _ => {
                    texts.insert(path.clone(), text);
                }
            }
            continue;
        }
        let document = match Document::parse(path, &text) {
            Ok(document) => document,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                continue;
            }
        };
        values += document.len();
        if values > VALUES_LIMIT {
            let limit = format!("values <= {VALUES_LIMIT}");
            diagnostics.push(Diagnostic::of_file(Code::TooComplex, MANIFEST, &[&limit]));
            return None;
        }
        match role {
            Role::Data(kind, id) => {
                let mut document = document;
                structure(kind.schema(), &mut document, standard, diagnostics);
                data.entry(kind).or_default().insert(id, document);
            }
            Role::Translation(language, original) => {
                let translation = translations.entry(language).or_default();
                translation.documents.insert(original, document);
            }
            _ => unreachable!("every other role is not TOML"),
        }
    }
    if translations.len() > LANGUAGES_LIMIT {
        let limit = format!("languages <= {LANGUAGES_LIMIT}");
        diagnostics.push(Diagnostic::of_file(Code::TooComplex, MANIFEST, &[&limit]));
    }
    for id in data[&Kind::Lesson].keys() {
        let text = format!("lessons/{id}.md");
        if !files.contains(&text) {
            let lesson = Kind::Lesson.path(id);
            diagnostics.push(Diagnostic::of_file(Code::MissingFile, lesson, &[&text]));
        }
    }
    for path in texts.keys() {
        if let Role::LessonText(id) = folder::role(path)
            && !files.contains(&Kind::Lesson.path(&id))
        {
            let lesson = Kind::Lesson.path(&id);
            diagnostics.push(Diagnostic::of_file(Code::MissingFile, path, &[&lesson]));
        }
    }

    let mut manifest = manifest?;
    structure("certification", &mut manifest, standard, diagnostics);
    if has_errors(diagnostics) {
        return None;
    }
    structure::apply_defaults(structure::root("certification"), &mut manifest.value);
    for (kind, documents) in &mut data {
        for document in documents.values_mut() {
            structure::apply_defaults(structure::root(kind.schema()), &mut document.value);
        }
    }
    Some(Certification {
        root: root.to_path_buf(),
        files,
        manifest,
        data,
        texts,
        translations,
    })
}

/// The version that something needs, if it did not exist in the one for which the certification is
/// written. The applications that only know that one would reject it without saying why.
fn newer(since: Option<&'static str>, standard: Option<&str>) -> Option<&'static str> {
    since.filter(|since| standard.is_some_and(|standard| version(since) > version(standard)))
}

/// Checks the form of a file, and forgets the keys that only its author understands.
fn structure(
    name: &str,
    document: &mut Document,
    standard: Option<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let root = structure::root(name);
    structure::drop_own_keys(root, &mut document.value);
    diagnostics.extend(structure::validate(name, document));
    structure::visit(root, &document.value, &mut |pointer, _, nodes| {
        let since = structure::keyword(nodes, "x-since").and_then(Value::as_str);
        if let Some(since) = newer(since, standard) {
            let key = pointer.rsplit('/').next().unwrap_or_default();
            diagnostics.push(document.diagnostic(Code::NewerKey, pointer, &[key, since]));
        }
    });
}

fn subtitles(root: &Path, path: &str, diagnostics: &mut Vec<Diagnostic>) {
    const START: &str = "WEBVTT";
    if !path.ends_with(".vtt") {
        return;
    }
    match folder::read_text(root, path) {
        Ok(text) if text.trim_start_matches('\u{feff}').starts_with(START) => {}
        Ok(_) => {
            let arguments = [path, START].map(|text| format!("`{text}`"));
            let arguments = arguments.each_ref().map(String::as_str);
            diagnostics.push(Diagnostic::of_file(Code::InvalidFormat, path, &arguments));
        }
        Err(diagnostic) => diagnostics.push(diagnostic),
    }
}

pub fn unsupported_standard(document: &Document) -> Option<Diagnostic> {
    let version = document.value["standard"].as_str()?;
    let known_form = version.split('.').count() == 2
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    (known_form && support(version) != Support::Supported).then(|| {
        document.diagnostic(
            Code::UnsupportedStandard,
            "/standard",
            &[version, SUPPORTED_STANDARD],
        )
    })
}

impl Certification {
    pub fn get(&self, kind: Kind, id: &str) -> Option<&Document> {
        self.data[&kind].get(id)
    }

    /// Every TOML file, with its schema and identifier.
    pub fn documents(&self) -> impl Iterator<Item = (&'static str, &str, &Document)> {
        let manifest = ("certification", "", &self.manifest);
        let data = self.data.iter().flat_map(|(kind, documents)| {
            documents
                .iter()
                .map(|(id, document)| (kind.schema(), id.as_str(), document))
        });
        std::iter::once(manifest).chain(data)
    }

    /// Machines of a lab.
    pub fn machines(&self, lab: &str) -> &[Value] {
        self.get(Kind::Lab, lab)
            .map_or(&[], |lab| list(&lab.value["machines"]))
    }

    /// Lab of an exercise, through its scenario.
    pub fn lab_of(&self, exercise: &Value) -> Option<&str> {
        let scenario = self.get(Kind::Scenario, exercise["scenario"].as_str()?)?;
        scenario.value["lab"].as_str()
    }
}

/// Items of a list, or none when it is missing.
pub fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Texts of a list.
pub fn strings(value: &Value) -> impl Iterator<Item = &str> {
    list(value).iter().filter_map(Value::as_str)
}

impl Certification {
    /// Whether the certification has a file.
    pub fn has(&self, path: &str) -> bool {
        self.files.contains(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No case can have it while there is only one version.
    #[test]
    fn what_a_later_version_adds_is_newer_only_for_the_previous_ones() {
        assert_eq!(newer(Some("1.2"), Some("1.1")), Some("1.2"));
        assert_eq!(newer(Some("1.10"), Some("1.9")), Some("1.10"));
        assert_eq!(newer(Some("1.2"), Some("1.2")), None);
        assert_eq!(newer(Some("1.2"), Some("1.10")), None);
        assert_eq!(newer(None, Some("1.0")), None);
    }
}
