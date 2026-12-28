//! Groups of variables, and where each variable can be used.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::Scope;
use super::values::{self, Expressions, Values};
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic, Diagnostics};
use crate::document::Document;
use crate::folder::{self, Kind};
use crate::graph;
use crate::network::{Network, last_host};
use crate::structure::{self, plain};
use crate::text::{self, Placeholder};

/// Bytes that a value can have.
pub const VALUE_LIMIT: usize = 32 << 10;
/// Texts that can be one inside another.
const DEPTH_LIMIT: usize = 32;
/// Variables that a document can use.
const NAMES_LIMIT: usize = 1000;

/// Bytes of the longest value of each variable, by group.
pub type Lengths<'a> = BTreeMap<&'a str, BTreeMap<&'a str, usize>>;

pub fn lengths(certification: &Certification) -> Lengths<'_> {
    let groups = certification.data[&Kind::Variables].iter();
    groups
        .map(|(id, group)| (id.as_str(), measure(&group.value).0))
        .collect()
}

pub fn check<'a>(
    certification: &'a Certification,
    lengths: &Lengths<'a>,
    expressions: &mut Expressions,
    diagnostics: &mut Diagnostics,
) {
    for group in certification.data[&Kind::Variables].values() {
        group_rules(group, diagnostics);
    }
    let mut files = BTreeMap::new();
    let mut made = BTreeMap::new();
    for exercise in certification.data[&Kind::Exercise].values() {
        let scenario = exercise.value["scenario"].as_str().unwrap_or_default();
        let resources: &mut BTreeSet<&str> = made.entry(scenario).or_default();
        resources.extend(own_resources(exercise));
    }
    for (name, id, document) in certification.documents() {
        if diagnostics.are_enough() {
            return;
        }
        let mut scope = Scope::default();
        match Kind::from_schema(name) {
            Some(Kind::Variables) => continue,
            Some(Kind::Check) => {
                scope.parameters = strings(&document.value["parameters"]).collect()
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
        // Those of its lab, of its scenario and of every exercise of the scenario.
        if lab.is_some() {
            let scenario = document.value["scenario"].as_str();
            let siblings = scenario.and_then(|scenario| made.get(scenario));
            let context = certification.context_of(document).into_iter();
            scope.resources = context.flat_map(own_resources).collect();
            scope.resources.extend(siblings.into_iter().flatten());
        }
        let context = certification.context_of(document);
        conflicts(certification, document, &context, diagnostics);
        scope.values = values(certification, lengths, document);
        scope.check(name, document, diagnostics);
        if name == "lab" {
            let report = &mut |pointer: &str, code, detail: &str| {
                diagnostics.push(document.diagnostic(code, pointer, &[detail]));
            };
            let node = structure::root(name);
            values::check(node, &document.value, &scope.values, expressions, report);
        }
        if lab.is_some() {
            substituted_files(certification, document, &scope, &mut files, diagnostics);
        }
    }
}

/// The variables that a document can use.
pub fn values<'a>(
    certification: &'a Certification,
    lengths: &Lengths<'a>,
    document: &'a Document,
) -> Values<'a> {
    let context = certification.context_of(document);
    let mut variables = BTreeMap::new();
    for id in groups(&context) {
        let group = certification.get(Kind::Variables, id);
        for (name, variable) in group
            .iter()
            .filter_map(|group| group.value.as_object())
            .flatten()
        {
            if variables.len() >= NAMES_LIMIT {
                break;
            }
            let length = lengths[id].get(name.as_str()).copied();
            variables.insert(name.as_str(), (variable, length.unwrap_or_default()));
        }
    }
    Values::new(variables)
}

/// The groups of variables of several documents.
fn groups<'a>(context: &[&'a Document]) -> BTreeSet<&'a str> {
    let groups = context.iter();
    groups
        .flat_map(|document| strings(&document.value["variables"]))
        .collect()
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

/// Identifiers of the resources that the steps of a document make in the cloud.
fn own_resources(document: &Document) -> impl Iterator<Item = &str> {
    let steps = ["prepare", "solve"].map(|key| list(&document.value[key]));
    steps
        .into_iter()
        .flatten()
        .filter_map(|step| step["id"].as_str())
}

/// Two groups that are used together cannot define the same variable, nor have too many.
fn conflicts(
    certification: &Certification,
    document: &Document,
    context: &[&Document],
    diagnostics: &mut Diagnostics,
) {
    let mut origins: BTreeMap<&str, &str> = BTreeMap::new();
    for group in groups(context) {
        let variables = certification.get(Kind::Variables, group);
        for name in variables.iter().flat_map(|group| names(&group.value)) {
            if origins.len() >= NAMES_LIMIT {
                let limit = format!("variables <= {NAMES_LIMIT}");
                diagnostics.push(document.diagnostic(Code::TooComplex, "/variables", &[&limit]));
                return;
            }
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
    read: &mut BTreeMap<String, Option<Substituted>>,
    diagnostics: &mut Diagnostics,
) {
    // Everything that a document can copy has the same variables, so each file is looked at once.
    let mut seen = BTreeSet::new();
    for list in ["prepare", "solve", "apply", "release"] {
        let steps = document.value[list].as_array().into_iter().flatten();
        for (index, step) in steps.enumerate() {
            let (Some(file), Some(true)) = (step["file"].as_str(), step["substitute"].as_bool())
            else {
                continue;
            };
            if !seen.insert(file) {
                continue;
            }
            let pointer = format!("/{list}/{index}/file");
            let found = read.entry(file.to_string()).or_insert_with(|| {
                let content = folder::read_text(&certification.root, file).ok()?;
                let mut found = Substituted {
                    size: content.len(),
                    ..Substituted::default()
                };
                for (_, written) in text::placeholders(&content) {
                    *found.times.entry(written.to_string()).or_default() += 1;
                }
                Some(found)
            });
            let Some(found) = found else {
                diagnostics.push(Diagnostic::of_file(Code::UnreadableText, file, &[]));
                continue;
            };
            let mut size = found.size;
            for (written, times) in &found.times {
                size = size.saturating_add(scope.values.longest(written).saturating_mul(*times));
                for (placeholder, written) in text::placeholders(written) {
                    if let Some(code) = scope.problem(placeholder) {
                        diagnostics.push(document.diagnostic(code, &pointer, &[written]));
                    }
                }
            }
            let largest = folder::largest(file);
            if size > 2 * largest {
                let limit = format!("{file} <= {} MiB", (2 * largest) >> 20);
                diagnostics.push(document.diagnostic(Code::TooComplex, &pointer, &[&limit]));
            }
        }
    }
}

/// What matters of a file that is copied with its variables replaced.
#[derive(Default)]
struct Substituted {
    size: usize,
    /// Each placeholder, with how many times it is there.
    times: BTreeMap<String, usize>,
}

/// Names of the variables of a group that depend on themselves, and of those that are too large.
struct Wrong<'a> {
    cycles: BTreeSet<&'a str>,
    large: BTreeSet<&'a str>,
}

/// Bytes of the longest value of each variable of a group.
fn measure(group: &Value) -> (BTreeMap<&str, usize>, Wrong<'_>) {
    let variables: Vec<_> = group.as_object().into_iter().flatten().collect();
    let at: BTreeMap<&str, usize> = variables
        .iter()
        .enumerate()
        .map(|(index, (name, _))| (name.as_str(), index))
        .collect();
    let composed = |variable: &'_ Value| -> Vec<usize> {
        let value = variable["value"].as_str().into_iter();
        value
            .flat_map(text::placeholders)
            .filter_map(|(placeholder, _)| match placeholder {
                Placeholder::Variable(name) => at.get(name).copied(),
                _ => None,
            })
            .collect()
    };
    let edges: Vec<_> = variables.iter().map(|(_, one)| composed(one)).collect();
    let mut wrong = Wrong {
        cycles: BTreeSet::new(),
        large: BTreeSet::new(),
    };
    // Bytes, and texts one inside another.
    let mut sizes = vec![(0, 0); variables.len()];
    for component in graph::components(&edges) {
        if graph::is_cycle(&edges, &component) {
            let names = component.iter().map(|index| variables[*index].0.as_str());
            wrong.cycles.extend(names);
            continue;
        }
        let index = component[0];
        let (name, variable) = variables[index];
        let mut size = own_length(variable);
        let mut depth = 0;
        for inner in &edges[index] {
            size += sizes[*inner].0;
            depth = depth.max(sizes[*inner].1 + 1);
        }
        if size > VALUE_LIMIT || depth > DEPTH_LIMIT {
            wrong.large.insert(name);
            // It is told once, and not in all those that use it.
            (size, depth) = (0, 0);
        }
        sizes[index] = (size, depth);
    }
    let sizes = sizes.into_iter().map(|(size, _)| size);
    (at.into_keys().zip(sizes).collect(), wrong)
}

/// Bytes of the longest value of a variable, without those that it takes from others.
fn own_length(variable: &Value) -> usize {
    let longest = |value: &Value| plain(value).len();
    match variable["kind"].as_str().unwrap_or_default() {
        "choice" => list(&variable["values"]).iter().map(longest).max(),
        "lookup" => {
            let values = variable["values"].as_object();
            values.and_then(|values| values.values().map(longest).max())
        }
        "integer" => [&variable["minimum"], &variable["maximum"]]
            .map(longest)
            .into_iter()
            .max(),
        "string" => variable["length"].as_u64().map(|length| length as usize),
        "text" => variable["value"].as_str().map(str::len),
        // An IPv6 network.
        _ => Some(43),
    }
    .unwrap_or_default()
}

/// Whether some variables that have to be different never can, because they have too few values.
fn impossible<'a>(variables: &'a Map<String, Value>) -> Option<&'a str> {
    /// With more it would take too long, and the certification has the benefit of the doubt.
    const VALUES: usize = 100;
    const TRIES: usize = 5_000;
    let mut different: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (name, variable) in variables {
        for other in strings(&variable["distinct-from"]) {
            if let Some((other, _)) = variables.get_key_value(other) {
                different.entry(name).or_default().insert(other);
                different.entry(other).or_default().insert(name);
            }
        }
    }
    let possible = |name: &str| -> Option<Vec<String>> {
        let variable = &variables[name];
        match variable["kind"].as_str()? {
            "choice" => Some(list(&variable["values"]).iter().map(plain).collect()),
            "integer" => {
                let limit = |key: &str| variable[key].as_i64().map(i128::from);
                let (first, last) = (limit("minimum")?, limit("maximum")?);
                (last - first < VALUES as i128)
                    .then(|| (first..=last).map(|n| n.to_string()).collect())
            }
            _ => None,
        }
    };
    let mut pending: Vec<(&'a str, Vec<String>)> = Vec::new();
    for name in different.keys() {
        // One that has more values than others it has to avoid can always be the last.
        if let Some(values) = possible(name)
            && values.len() <= different[name].len().min(VALUES)
        {
            pending.push((name, values));
        }
    }
    pending.sort_by_key(|(_, values)| values.len());
    let earlier: Vec<Vec<usize>> = pending
        .iter()
        .enumerate()
        .map(|(index, (name, _))| {
            let is_different = |other: &usize| different[name].contains(pending[*other].0);
            (0..index).filter(is_different).collect()
        })
        .collect();
    // Each one with the value that is being tried.
    let mut chosen: Vec<usize> = vec![0];
    let mut deepest = 0;
    for _ in 0..TRIES {
        let depth = chosen.len() - 1;
        let (_, values) = pending.get(depth)?;
        deepest = deepest.max(depth);
        let start = chosen[depth];
        let is_free = |value: &String| {
            let mut others = earlier[depth].iter();
            !others.any(|other| pending[*other].1[chosen[*other] - 1] == *value)
        };
        match (start..values.len()).find(|at| is_free(&values[*at])) {
            Some(at) => {
                chosen[depth] = at + 1;
                chosen.push(0);
            }
            None => {
                chosen.pop();
                if chosen.is_empty() {
                    return Some(pending[deepest].0);
                }
            }
        }
    }
    None
}

fn group_rules(group: &Document, diagnostics: &mut Diagnostics) {
    let variables = group.value.as_object().expect("a group is a table");
    if variables.len() > NAMES_LIMIT {
        let limit = format!("variables <= {NAMES_LIMIT}");
        diagnostics.push(group.diagnostic(Code::TooComplex, "", &[&limit]));
        return;
    }
    let (_, wrong) = measure(&group.value);
    let mut report = |code, name: &str, key: &str, arguments: &[&str]| {
        diagnostics.push(group.diagnostic(code, &format!("/{name}/{key}"), arguments));
    };
    if let Some(name) = impossible(variables) {
        report(Code::ImpossibleRange, name, "distinct-from", &[]);
    }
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
        match variable["kind"].as_str().unwrap_or_default() {
            "network" => {
                let pool = variable["pool"].as_str().unwrap_or_default();
                match Network::parse(pool) {
                    None => report(Code::InvalidNetwork, name, "pool", &[pool]),
                    Some(network) if !network.contains_prefix(prefix(variable)) => {
                        report(Code::ImpossibleRange, name, "prefix", &[]);
                    }
                    Some(network) if network.is_reserved() => {
                        report(Code::ReservedNetwork, name, "pool", &[pool]);
                    }
                    Some(_) => {}
                }
            }
            "address" => {
                let network = variable["network"].as_str().unwrap_or_default();
                let target = variables.get(network).filter(|v| v["kind"] == "network");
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
                let source = variables.get(from).filter(|v| v["kind"] == "choice");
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
                if wrong.cycles.contains(name.as_str()) {
                    report(Code::VariableCycle, name, "value", &[name]);
                }
                if wrong.large.contains(name.as_str()) {
                    let limit = format!("{} KiB, {DEPTH_LIMIT} levels", VALUE_LIMIT >> 10);
                    report(Code::TooComplex, name, "value", &[&limit]);
                }
            }
            _ => {}
        }
    }
}

fn prefix(variable: &Value) -> u32 {
    variable["prefix"].as_u64().unwrap_or_default() as u32
}
