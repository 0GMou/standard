//! Translations against the original texts.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::certification::Certification;
use crate::diagnostic::{Code, Diagnostic, Diagnostics};
use crate::document::Document;
use crate::folder::{self, Role};
use crate::rules::questions::Report;
use crate::rules::values::Values;
use crate::rules::variables::{self, Lengths};
use crate::rules::{Headings, Place, markdown, practice, questions};
use crate::structure;
use crate::translation;

pub fn check(
    certification: &Certification,
    lengths: &Lengths,
    headings: &Headings,
    used: &mut BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) {
    let own_language = &certification.manifest.value["language"];
    let tag = structure::root("certification")
        .resolve("#/properties/language")
        .schema;
    let tag =
        regex::Regex::new(tag["pattern"].as_str().unwrap_or_default()).expect("valid pattern");
    let total = certification.texts.len()
        + certification
            .documents()
            .map(|(name, _, document)| translation::count(structure::root(name), &document.value))
            .sum::<usize>();
    for path in &certification.files {
        if let Role::Translation(_, original) = folder::role(path)
            && folder::is_loose(&original)
            && !certification.has(&original)
        {
            let problem = Diagnostic::of_file(Code::TranslationMismatch, path, &[&original]);
            diagnostics.push(problem);
        }
    }
    for (language, files) in &certification.translations {
        let folder = format!("translations/{language}");
        if !tag.is_match(language) || own_language == language {
            let arguments = [language.as_str()];
            diagnostics.push(Diagnostic::of_file(
                Code::TranslationMismatch,
                folder,
                &arguments,
            ));
            continue;
        }
        let mut translated = 0;
        for path in files.texts.keys() {
            if certification.texts.contains_key(path) {
                translated += 1;
            } else {
                diagnostics.push(Diagnostic::of_file(
                    Code::TranslationMismatch,
                    format!("{folder}/{path}"),
                    &[path],
                ));
            }
        }
        for (path, document) in &files.documents {
            let Some((name, original)) = certification.original(path) else {
                diagnostics.push(document.diagnostic(Code::TranslationMismatch, "", &[path]));
                continue;
            };
            let own = named(&original.value, &document.value);
            let mut value = own.clone();
            let root = structure::root(name);
            let mut fits = true;
            let mut mismatch = |code, pointer: &str, detail: &str| {
                fits = false;
                if !diagnostics.are_enough() {
                    diagnostics.push(document.diagnostic(code, pointer, &[detail]));
                }
            };
            let outcome = translation::apply(root, &mut value, &document.value, &mut mismatch);
            translated += outcome.translated;
            if fits {
                // What the original must meet, the translation must too.
                let translated = |pointer: &str| structure::by_ids(&value, pointer);
                for problem in structure::problems(name, &value) {
                    let pointer = translated(&problem.pointer);
                    // The rest is of the original, which already has its defaults and lacks some tables.
                    let text = document.value.pointer(&pointer);
                    if text.is_some_and(|text| !text.is_object()) {
                        let refs = problem.refs();
                        diagnostics.push(document.diagnostic(problem.code, &pointer, &refs));
                    }
                }
                let texts: fn(&Values, &Value, &mut Report) = match name {
                    "questions" => questions::texts,
                    "exercise" => practice::texts,
                    _ => |_, _, _| {},
                };
                let values = variables::values(certification, lengths, original);
                // Those of the original are already known.
                let mut known = BTreeSet::new();
                texts(&values, &own, &mut |code, pointer, _| {
                    known.insert((code, pointer.to_string()));
                });
                texts(&values, &value, &mut |code, pointer, arguments| {
                    if !known.contains(&(code, pointer.to_string())) {
                        let pointer = translated(pointer);
                        diagnostics.push(document.diagnostic(code, &pointer, arguments));
                    }
                });
            }
            let place = Place {
                headings,
                language: Some(language),
                file: None,
            };
            for (pointer, text) in outcome.markdown {
                for problem in markdown(certification, &text, place, used) {
                    let detail = [problem.detail.as_str()];
                    diagnostics.push(document.diagnostic(problem.code, &pointer, &detail));
                }
            }
        }
        if translated < total {
            let missing = (total - translated).to_string();
            diagnostics.push(Diagnostic::of_file(
                Code::MissingTranslation,
                folder,
                &[&missing],
            ));
        }
    }
}

/// What a translation is compared with: the original without the tables of its lists that the translation
/// does not name. Many translations of a few texts would look at all the others again and again.
fn named(original: &Value, translation: &Value) -> Value {
    let entries = original.as_object().into_iter().flatten();
    let entries = entries.map(|(key, value)| {
        let is_named = |item: &&Value| match item["id"].as_str() {
            Some(id) => translation[key].get(id).is_some(),
            None => true,
        };
        let value = match value {
            Value::Array(items) => items.iter().filter(is_named).cloned().collect(),
            value => value.clone(),
        };
        (key.clone(), value)
    });
    entries.collect()
}

impl Certification {
    /// Schema and original document of a translated file.
    pub fn original(&self, path: &str) -> Option<(&'static str, &Document)> {
        match folder::role(path) {
            Role::Manifest => Some(("certification", &self.manifest)),
            Role::Data(kind, id) => Some((kind.schema(), self.get(kind, &id)?)),
            _ => None,
        }
    }
}
