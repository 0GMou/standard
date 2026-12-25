//! Groups of variables, and where each variable can be used.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::Scope;
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;
use crate::network::{Network, last_host};
use crate::schema::plain;
use crate::text::{self, Placeholder};

pub fn check(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    for group in certification.data[&Kind::Variables].values() {
        group_rules(group, diagnostics);
    }
    for (name, id, document) in certification.documents() {
        let mut scope = Scope::default();
        let mut groups = Vec::new();
        match Kind::from_schema(name) {
            Some(Kind::Variables) => continue,
            Some(Kind::Check) => {
                scope.parameters = strings(&document.value["parameters"]).collect()
            }
            Some(Kind::Questions) => groups.push(document),
            Some(Kind::Lab) => groups.push(document),
            Some(Kind::Scenario | Kind::Exercise) => {
                groups.extend(certification.context_of(document))
            }
            _ => {}
        }
        let lab = match Kind::from_schema(name) {
            Some(Kind::Lab) => Some(id),
            Some(Kind::Scenario) => document.value["lab"].as_str(),
            Some(Kind::Exercise) => certification.lab_of(&document.value),
            _ => None,
        };
        for machine in lab.map_or(&[][..], |lab| certification.machines(lab)) {
            scope.machines.extend(machine["id"].as_str());
        }
        scope.resources = resources(certification, document, lab);
        scope.variables = in_scope(certification, document, &groups, diagnostics);
        scope.check(name, document, diagnostics);
        if lab.is_some() {
            substituted_files(certification, document, &scope, diagnostics);
        }
    }
}

impl Certification {
    /// Documents whose variables an exercise or scenario can use: itself, its scenario and its lab.
    pub fn context_of<'a>(&'a self, document: &'a Document) -> Vec<&'a Document> {
        let mut context = vec![document];
        let scenario = document.value["scenario"]
            .as_str()
            .and_then(|id| self.get(Kind::Scenario, id));
        context.extend(scenario);
        let lab = scenario.unwrap_or(document).value["lab"].as_str();
        context.extend(lab.and_then(|id| self.get(Kind::Lab, id)));
        context
    }
}

/// Identifiers of the resources that the steps make in the space of a document: those of its lab, of its
/// scenario and of every exercise of the scenario.
fn resources<'a>(
    certification: &'a Certification,
    document: &'a Document,
    lab: Option<&str>,
) -> BTreeSet<&'a str> {
    let Some(lab) = lab else {
        return BTreeSet::new();
    };
    let exercises = certification.data[&Kind::Exercise].values();
    let scenario = &document.value["scenario"];
    let siblings =
        exercises.filter(|other| scenario.is_string() && other.value["scenario"] == *scenario);
    let documents = certification
        .context_of(document)
        .into_iter()
        .chain(siblings);
    documents
        .chain(certification.get(Kind::Lab, lab))
        .flat_map(|document| ["prepare", "solve"].map(|key| list(&document.value[key])))
        .flatten()
        .filter_map(|step| step["id"].as_str())
        .collect()
}

/// Names of the variables of several documents. Two groups cannot define the same one.
fn in_scope<'a>(
    certification: &'a Certification,
    document: &Document,
    context: &[&'a Document],
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let groups: BTreeSet<&str> = context
        .iter()
        .flat_map(|document| strings(&document.value["variables"]))
        .collect();
    let mut origins: BTreeMap<&str, &str> = BTreeMap::new();
    for group in groups {
        let variables = certification.get(Kind::Variables, group);
        for name in variables.iter().flat_map(|group| names(&group.value)) {
            if let Some(other) = origins.insert(name, group) {
                let both = format!("{other}, {group}");
                diagnostics.push(document.diagnostic(
                    Code::VariableConflict,
                    "/variables",
                    &[name, &both],
                ));
            }
        }
    }
    origins.into_keys().collect()
}

fn names(group: &Value) -> impl Iterator<Item = &str> {
    group
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .map(String::as_str)
}

/// Files that are copied with their variables replaced.
fn substituted_files(
    certification: &Certification,
    document: &Document,
    scope: &Scope,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for list in ["prepare", "solve", "apply", "release"] {
        let steps = document.value[list].as_array().into_iter().flatten();
        for (index, step) in steps.enumerate() {
            let (Some(file), Some(true)) = (step["file"].as_str(), step["substitute"].as_bool())
            else {
                continue;
            };
            let pointer = format!("/{list}/{index}/file");
            let Ok(content) = crate::folder::read_text(&certification.root, file) else {
                diagnostics.push(Diagnostic::of_file(Code::UnreadableText, file, &[]));
                continue;
            };
            for (placeholder, written) in text::placeholders(&content) {
                if let Some(code) = scope.problem(placeholder) {
                    diagnostics.push(document.diagnostic(code, &pointer, &[written]));
                }
            }
        }
    }
}

fn group_rules(group: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let variables = group.value.as_object().expect("a group is a table");
    let mut report = |code, name: &str, key: &str, arguments: &[&str]| {
        diagnostics.push(group.diagnostic(code, &format!("/{name}/{key}"), arguments));
    };
    for (name, variable) in variables {
        for other in strings(&variable["distinct-from"]) {
            if !variables.contains_key(other) {
                report(Code::UnknownVariable, name, "distinct-from", &[other]);
            }
        }
        let limits = (variable["minimum"].as_i64(), variable["maximum"].as_i64());
        if let (Some(minimum), Some(maximum)) = limits
            && minimum > maximum
        {
            report(Code::ImpossibleRange, name, "minimum", &[]);
        }
        match variable["type"].as_str().unwrap_or_default() {
            "network" => {
                let pool = variable["pool"].as_str().unwrap_or_default();
                match Network::parse(pool) {
                    None => report(Code::InvalidNetwork, name, "pool", &[pool]),
                    Some(network) if !network.contains_prefix(prefix(variable)) => {
                        report(Code::ImpossibleRange, name, "prefix", &[]);
                    }
                    Some(_) => {}
                }
            }
            "address" => {
                let network = variable["network"].as_str().unwrap_or_default();
                let target = variables.get(network).filter(|v| v["type"] == "network");
                let Some(target) = target else {
                    report(Code::UnknownVariable, name, "network", &[network]);
                    continue;
                };
                let pool = Network::parse(target["pool"].as_str().unwrap_or_default());
                let last = pool
                    .filter(|pool| pool.contains_prefix(prefix(target)))
                    .map(|pool| last_host(pool.width(), prefix(target)));
                let maximum = variable["maximum"].as_u64().unwrap_or_default();
                if last.is_some_and(|last| u128::from(maximum) > last) {
                    report(Code::ImpossibleRange, name, "maximum", &[]);
                }
            }
            "lookup" => {
                let from = variable["from"].as_str().unwrap_or_default();
                let source = variables.get(from).filter(|v| v["type"] == "choice");
                let Some(source) = source else {
                    report(Code::UnknownVariable, name, "from", &[from]);
                    continue;
                };
                for value in list(&source["values"]).iter().map(plain) {
                    if variable["values"].get(&value).is_none() {
                        report(Code::MissingKey, name, "values", &[&value]);
                    }
                }
            }
            "text" => {
                let value = variable["value"].as_str().unwrap_or_default();
                for (placeholder, written) in text::placeholders(value) {
                    match placeholder {
                        Placeholder::Variable(other) if variables.contains_key(other) => {}
                        Placeholder::Variable(_) => {
                            report(Code::UnknownVariable, name, "value", &[written]);
                        }
                        Placeholder::Malformed => {
                            report(Code::MalformedVariable, name, "value", &[written]);
                        }
                        _ => report(Code::MisplacedVariable, name, "value", &[written]),
                    }
                }
                if depends_on_itself(variables, name) {
                    report(Code::VariableCycle, name, "value", &[name]);
                }
            }
            _ => {}
        }
    }
}

fn prefix(variable: &Value) -> u32 {
    variable["prefix"].as_u64().unwrap_or_default() as u32
}

/// Follows the variables that compose a text.
fn depends_on_itself(variables: &Map<String, Value>, name: &str) -> bool {
    let mut pending = vec![name];
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        let value = variables.get(current).and_then(|v| v["value"].as_str());
        for (placeholder, _) in value.into_iter().flat_map(text::placeholders) {
            if let Placeholder::Variable(next) = placeholder {
                if next == name {
                    return true;
                }
                if seen.insert(next) {
                    pending.push(next);
                }
            }
        }
    }
    false
}
