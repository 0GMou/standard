//! Puts the texts of a translation in the place of the original ones.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::diagnostic::Code;
use crate::document::join;
use crate::structure::{self, Node};
use crate::text;

pub struct Mismatch {
    pub code: Code,
    /// Pointer in the translation.
    pub pointer: String,
    pub detail: String,
}

#[derive(Default)]
pub struct Outcome {
    pub mismatches: Vec<Mismatch>,
    /// How many texts have been translated.
    pub translated: usize,
    /// Pointer in the translation and content of the translated Markdown.
    pub markdown: Vec<(String, String)>,
}

/// A translation has the shape of the original, except that a list of tables becomes a table whose
/// keys are the ids.
pub fn apply(root: Node, original: &mut Value, translation: &Value) -> Outcome {
    let mut outcome = Outcome::default();
    let nodes = root.applicable(original);
    walk(&nodes, original, translation, "", &mut outcome);
    outcome
}

fn walk(
    nodes: &[Node],
    original: &mut Value,
    translation: &Value,
    pointer: &str,
    outcome: &mut Outcome,
) {
    let mut mismatch = |code, pointer: &str, detail: String| {
        outcome.mismatches.push(Mismatch {
            code,
            pointer: pointer.to_string(),
            detail,
        });
    };
    let last = pointer.rsplit('/').next().unwrap_or_default().to_string();
    if let Some(kind) = structure::keyword(nodes, "x-text") {
        let is_text = match (&*original, translation) {
            (Value::String(_), Value::String(text)) => !text.is_empty(),
            (Value::Array(_), Value::Array(items)) => items.iter().all(Value::is_string),
            _ => false,
        };
        if !is_text {
            return mismatch(Code::TranslationMismatch, pointer, last);
        }
        let (before, after) = (variables(original), variables(translation));
        let mut different: Vec<_> = before.symmetric_difference(&after).cloned().collect();
        if gaps(original) != gaps(translation) {
            different.push("{{gap.…}}".into());
        }
        if !different.is_empty() {
            mismatch(Code::TranslationVariables, pointer, different.join(", "));
        }
        if kind == "markdown" {
            // Those that the original also loses are already known.
            for id in &lost_gaps(translation) - &lost_gaps(original) {
                mismatch(Code::MisplacedGap, pointer, format!("{{{{gap.{id}}}}}"));
            }
            let texts = texts(translation).map(|text| (pointer.to_string(), text.to_string()));
            outcome.markdown.extend(texts);
        }
        outcome.translated += usize::from(is_missed(kind, original));
        *original = translation.clone();
        return;
    }
    let Some(entries) = translation.as_object() else {
        return mismatch(Code::TranslationMismatch, pointer, last);
    };
    let has_own_keys = original.is_object() && structure::has_known_keys(nodes);
    for (key, translation) in entries {
        // They belong to the author and their tools.
        if has_own_keys && key.starts_with("x-") {
            continue;
        }
        let pointer = join(pointer, key);
        let target = match &mut *original {
            Value::Object(original) => original.get_mut(key).map(|value| {
                let nodes = structure::entry(nodes, key, value);
                (nodes, value)
            }),
            Value::Array(items) => {
                let item = items.iter_mut().find(|item| item["id"] == **key);
                item.map(|value| (structure::item(nodes, value), value))
            }
            _ => None,
        };
        match target {
            Some((nodes, value)) => walk(&nodes, value, translation, &pointer, outcome),
            None => outcome.mismatches.push(Mismatch {
                code: Code::TranslationMismatch,
                pointer,
                detail: key.clone(),
            }),
        }
    }
}

/// The text of a value, or those of a list.
fn texts(value: &Value) -> impl Iterator<Item = &str> {
    let items = value
        .as_array()
        .map_or(std::slice::from_ref(value), Vec::as_slice);
    items.iter().filter_map(Value::as_str)
}

/// Whether a text, or a list of them, has something that a translation cannot leave out. The name of a
/// system is usually the same in all the languages.
fn is_missed(kind: &Value, value: &Value) -> bool {
    kind != "name" && texts(value).any(text::has_words)
}

/// Variables that a text, or a list of texts, contains.
fn variables(value: &Value) -> BTreeSet<String> {
    texts(value)
        .flat_map(text::placeholders)
        .map(|(_, written)| written.to_string())
        .collect()
}

/// Gaps that a text contains, in any order.
fn gaps(value: &Value) -> Vec<&str> {
    let mut gaps: Vec<_> = texts(value).flat_map(text::gaps).collect();
    gaps.sort_unstable();
    gaps
}

fn lost_gaps(value: &Value) -> BTreeSet<&str> {
    texts(value).flat_map(text::lost_gaps).collect()
}

/// How many texts of a document have to be translated.
pub fn count(root: Node, document: &Value) -> usize {
    let mut total = 0;
    structure::visit(root, document, &mut |_, value, nodes| {
        let kind = structure::keyword(nodes, "x-text");
        total += usize::from(kind.is_some_and(|kind| is_missed(kind, value)));
    });
    total
}
