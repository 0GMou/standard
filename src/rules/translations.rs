//! Translations against the original texts.

use std::collections::BTreeSet;

use crate::certification::Certification;
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::{self, Role};
use crate::rules::markdown;
use crate::schema::Node;
use crate::translation;

pub fn check(
    certification: &Certification,
    used: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let own_language = &certification.manifest.value["language"];
    let tag = Node::root("certification")
        .resolve("#/properties/language")
        .schema;
    let tag =
        regex::Regex::new(tag["pattern"].as_str().unwrap_or_default()).expect("valid pattern");
    let total = certification.texts.len()
        + certification
            .documents()
            .map(|(name, _, document)| translation::count(Node::root(name), &document.value))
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
            let mut value = original.value.clone();
            let outcome = translation::apply(Node::root(name), &mut value, &document.value);
            translated += outcome.translated;
            for mismatch in outcome.mismatches {
                diagnostics.push(document.diagnostic(
                    mismatch.code,
                    &mismatch.pointer,
                    &[&mismatch.detail],
                ));
            }
            for (pointer, text) in outcome.markdown {
                for problem in markdown(certification, &text, used) {
                    diagnostics.push(document.diagnostic(
                        problem.code,
                        &pointer,
                        &problem.arguments(),
                    ));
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
