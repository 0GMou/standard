//! The complete form of a certification: defaults written, checks expanded and texts in one language.
//! Every implementation of the standard must reach the same result.

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::SUPPORTED_STANDARD;
use crate::certification::{Certification, list};
use crate::expansion;
use crate::folder::{Kind, MANIFEST};
use crate::rules::providers;
use crate::schema::Node;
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
            translation::apply(Node::root(name), &mut value, &translated.value);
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
    json!(translated.unwrap_or(&certification.texts[path]))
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
    for key in ["prepare", "solve", "release"] {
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
