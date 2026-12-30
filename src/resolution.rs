//! The complete form of a certification: defaults written, checks expanded and texts in one language.
//! Every implementation of the standard must reach the same result.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::SUPPORTED_STANDARD;
use crate::certification::{Certification, list};
use crate::expansion;
use crate::folder::{Kind, MANIFEST};
use crate::rules::providers;
use crate::structure;
use crate::text;
use crate::translation;

/// Resolves a certification. Texts without translation stay in the original language.
pub fn resolve(certification: &Certification, language: Option<&str>) -> Value {
    let mut result = Map::new();
    for (name, id, document) in certification.documents() {
        let mut value = document.value.clone();
        let path = Kind::from_schema(name).map_or(MANIFEST.to_string(), |kind| kind.path(id));
        let translated = language
            .and_then(|language| certification.translations.get(language))
            .and_then(|translation| translation.documents.get(&path));
        if let Some(translated) = translated {
            let root = structure::root(name);
            translation::apply(root, &mut value, &translated.value, &mut |_, _, _| {});
        }
        if let Some(language) = language {
            move_files(certification, language, name, &mut value);
        }
        let Some(kind) = Kind::from_schema(name) else {
            result.insert("certification".into(), value);
            continue;
        };
        match kind {
            Kind::Check => continue,
            Kind::Lesson => {
                value["text"] = text(certification, language, &format!("lessons/{id}.md"));
            }
            Kind::Lab => {
                value["providers"] = json!(providers(certification, id));
                fill_steps(&mut value, certification.machines(id));
            }
            Kind::Scenario => {
                let lab = value["lab"].as_str().unwrap_or_default();
                let machines = certification.machines(lab);
                fill_steps(&mut value, machines);
            }
            Kind::Exercise => {
                let lab = certification.lab_of(&value).unwrap_or_default();
                let machines = certification.machines(lab);
                fill_steps(&mut value, machines);
                fill_checks(certification, &mut value, machines);
            }
            _ => {}
        }
        let group = result.entry(kind.folder()).or_insert_with(|| json!({}));
        group[id] = value;
    }
    let reference: Map<_, _> = certification
        .texts
        .keys()
        .filter(|path| path.starts_with("reference/"))
        .map(|path| (path.clone(), text(certification, language, path)))
        .collect();
    result.insert("reference".into(), reference.into());
    for kind in Kind::ALL {
        if kind != Kind::Check {
            result.entry(kind.folder()).or_insert_with(|| json!({}));
        }
    }
    let mut result = Value::Object(result);
    result["modules"] = json!(modules(&result));
    result["standard"] = json!(SUPPORTED_STANDARD);
    result
}

fn text(certification: &Certification, language: Option<&str>, path: &str) -> Value {
    let translated = language
        .and_then(|language| certification.translations.get(language))
        .and_then(|translation| translation.texts.get(path));
    let text = translated.unwrap_or(&certification.texts[path]);
    json!(match language {
        Some(language) => moved_files(certification, language, text),
        None => text.clone(),
    })
}

/// The file of a translation that is shown instead of the original one.
fn translated_file(certification: &Certification, language: &str, path: &str) -> Option<String> {
    let translated = format!("translations/{language}/{path}");
    certification.has(&translated).then_some(translated)
}

fn moved_files(certification: &Certification, language: &str, text: &str) -> String {
    text::move_files(text, |path| translated_file(certification, language, path))
}

/// Puts the translated images, videos and downloads in the place of the original ones.
fn move_files(certification: &Certification, language: &str, name: &str, value: &mut Value) {
    let mut changes = Vec::new();
    structure::visit(
        structure::root(name),
        value,
        &mut |pointer, value, nodes| {
            let has = |keyword, expected: &str| {
                structure::keyword(nodes, keyword).is_some_and(|found| found == expected)
            };
            let new = |text: &Value| {
                let text = text.as_str().unwrap_or_default();
                json!(moved_files(certification, language, text))
            };
            if has("x-ref", "asset") {
                let path = value.as_str().unwrap_or_default();
                let translated = translated_file(certification, language, path);
                changes.extend(translated.map(|path| (pointer.to_string(), json!(path))));
            } else if has("x-text", "markdown") {
                let new = match value {
                    Value::Array(texts) => texts.iter().map(new).collect(),
                    text => new(text),
                };
                changes.push((pointer.to_string(), new));
            }
        },
    );
    for (pointer, new) in changes {
        *value.pointer_mut(&pointer).expect("it has been visited") = new;
    }
}

/// The machine in which everything happens, if only one has a system.
pub fn only_system(machines: &[Value]) -> Option<&Value> {
    let mut systems = machines.iter().filter(|machine| machine["empty"] != true);
    systems.next().filter(|_| systems.next().is_none())
}

/// Writes the machine of an action that happens in one, when the lab has only that one.
fn fill_machine(action: &mut Value, machines: &[Value]) {
    if let Some(only) = only_system(machines)
        && action.get("machine").is_none()
        && action["kind"] != "cloud-resource"
        && action.get("resource").is_none()
    {
        action["machine"] = only["id"].clone();
    }
}

fn fill_steps(value: &mut Value, machines: &[Value]) {
    for key in ["prepare", "solve", "apply", "release", "credentials"] {
        for step in value
            .get_mut(key)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            fill_machine(step, machines);
        }
    }
}

fn fill_checks(certification: &Certification, exercise: &mut Value, machines: &[Value]) {
    let objectives = exercise["objectives"].as_array_mut();
    for objective in objectives.into_iter().flatten() {
        let expanded = expansion::expand(certification, list(&objective["checks"]));
        objective["checks"] = expanded
            .into_iter()
            .map(|(_, mut check)| {
                fill_machine(&mut check, machines);
                check
            })
            .collect();
    }
}

/// Parts of the application that a resolved certification needs. Nothing declares them: they follow
/// from the content.
pub fn modules(resolved: &Value) -> BTreeSet<&'static str> {
    let all = |name: &str| {
        resolved[name]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, v)| v)
    };
    let has = |value: &Value| !list(value).is_empty();
    let mut modules = BTreeSet::new();
    let mut add = |name, needed| {
        if needed {
            modules.insert(name);
        }
    };
    add("theory", all("lessons").next().is_some());
    add("tests", all("questions").next().is_some());
    add("practice", all("exercises").next().is_some());
    add("exam", all("exams").next().is_some());
    add(
        "license-notices",
        all("images").any(|image| image.get("license").is_some()),
    );
    for lab in all("labs") {
        let parts = list(&lab["machines"]).len() > 1 || list(&lab["networks"]).len() > 1;
        add("lab-map", parts);
    }
    for exercise in all("exercises") {
        let records = list(&exercise["objectives"])
            .iter()
            .flat_map(|objective| list(&objective["checks"]))
            .any(|check| check["kind"] == "procedure");
        add("procedure-log", records || has(&exercise["tool-limits"]));
        add(
            "hints",
            has(&exercise["hints"]) || exercise.get("solution").is_some(),
        );
        add("deliverable", exercise.get("deliverable").is_some());
    }
    for exam in all("exams") {
        add("floating-timer", exam["timer"] == "floating");
        add("internet-cut", exam["internet"] != "allowed");
        add("reference-material", has(&exam["allowed-material"]));
        add("procedure-log", has(&exam["tool-limits"]));
        add("deliverable", exam.get("deliverable").is_some());
    }
    modules
}
