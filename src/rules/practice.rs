//! Steps, checks and the order between exercises.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::labs;
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::expansion;
use crate::folder::Kind;
use crate::resolution;
use crate::schema::{self, Node};

pub fn check(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    for (id, lab) in &certification.data[&Kind::Lab] {
        let place = Place::new(certification, lab, id);
        place.steps("prepare", diagnostics);
        place.steps("release", diagnostics);
    }
    for scenario in certification.data[&Kind::Scenario].values() {
        let lab = scenario.value["lab"].as_str().unwrap_or_default();
        Place::new(certification, scenario, lab).steps("prepare", diagnostics);
    }
    for exercise in certification.data[&Kind::Exercise].values() {
        let lab = certification.lab_of(&exercise.value).unwrap_or_default();
        let place = Place::new(certification, exercise, lab);
        place.steps("prepare", diagnostics);
        place.steps("solve", diagnostics);
        place.steps("apply", diagnostics);
        place.objectives(diagnostics);
        place.consoles(lab, diagnostics);
        place.credentials(diagnostics);
        place.clean(diagnostics);
        dependencies(certification, exercise, diagnostics);
    }
    cycles(certification, diagnostics);
}

/// What takes the place of the system in a machine that has none.
pub const EMPTY: &str = "empty";

/// A document whose steps or checks act on the machines of a lab.
struct Place<'a> {
    certification: &'a Certification,
    document: &'a Document,
    machines: &'a [Value],
    cloud: Option<&'a Value>,
}

impl<'a> Place<'a> {
    fn new(certification: &'a Certification, document: &'a Document, lab: &str) -> Self {
        Place {
            certification,
            document,
            machines: certification.machines(lab),
            cloud: certification
                .get(Kind::Lab, lab)
                .and_then(|lab| lab.value.get("cloud")),
        }
    }

    /// System of the machine in which something acts.
    fn system(
        &self,
        action: &Value,
        pointer: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<&'a str> {
        let machine = match action["machine"].as_str() {
            Some(id) => {
                let found = self.machines.iter().find(|machine| machine["id"] == id);
                if found.is_none() {
                    let arguments = [id, "[[machines]]"];
                    diagnostics.push(self.document.diagnostic(
                        Code::UnknownReference,
                        pointer,
                        &arguments,
                    ));
                }
                found?
            }
            None => match resolution::only_system(self.machines) {
                Some(only) => only,
                None => {
                    let amount = self.machines.len().to_string();
                    diagnostics.push(self.document.diagnostic(
                        Code::MachineNeeded,
                        pointer,
                        &[&amount],
                    ));
                    return None;
                }
            },
        };
        if machine["empty"] == true {
            return Some(EMPTY);
        }
        let image = self
            .certification
            .get(Kind::Image, machine["image"].as_str()?)?;
        image.value["os"].as_str()
    }

    /// Keys and scripts that the system of the machine does not support.
    fn support(
        &self,
        node: Node,
        action: &Value,
        system: &str,
        pointer: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut report = |what: &str| {
            diagnostics.push(self.document.diagnostic(
                Code::UnsupportedBySystem,
                pointer,
                &[what, system],
            ));
        };
        if system == EMPTY {
            // Nothing can be asked inside it, but others can reach it.
            let is_reached = action["kind"] == "port" && action.get("from").is_some();
            let mut steps = ["run", "script", "file"].into_iter();
            let step = steps.find(|step| action.get(*step).is_some());
            if let Some(what) = action["kind"].as_str().or(step).filter(|_| !is_reached) {
                report(what);
            }
            return;
        }
        schema::visit(node, action, &mut |inner, _, nodes| {
            if schema::keyword(nodes, "x-os").is_some_and(|only| only != system) {
                report(inner.trim_start_matches('/'));
            }
        });
        if let Some(script) = action["script"].as_str() {
            let extension = script.rsplit('.').next().unwrap_or_default();
            if !matches!((system, extension), ("linux", "sh") | ("windows", "ps1")) {
                report(script);
            }
        } else if system == "other" {
            if action.get("file").is_some() {
                report("file");
            }
            if action["restart"] == true {
                report("restart");
            }
            if let Some(kind) = action["kind"].as_str()
                && !matches!(kind, "command" | "procedure")
            {
                report(kind);
            }
        }
    }

    fn steps(&self, key: &str, diagnostics: &mut Vec<Diagnostic>) {
        let node = Node::root("common").resolve("#/$defs/step");
        for (index, step) in list(&self.document.value[key]).iter().enumerate() {
            let pointer = format!("/{key}/{index}");
            if step.get("resource").is_some() && key == "release" {
                let keys = ["`release`, `resource`"];
                let conflict = self
                    .document
                    .diagnostic(Code::ConflictingKeys, &pointer, &keys);
                diagnostics.push(conflict);
                continue;
            }
            if step.get("resource").is_some() {
                self.resource(step, &pointer, diagnostics);
                continue;
            }
            if let Some(system) = self.system(step, &pointer, diagnostics) {
                self.support(node, step, system, &pointer, diagnostics);
            }
        }
    }

    /// Only what is reached by its console can ask the application for a password.
    fn credentials(&self, diagnostics: &mut Vec<Diagnostic>) {
        for (index, own) in list(&self.document.value["credentials"]).iter().enumerate() {
            let pointer = format!("/credentials/{index}");
            if let Some(system) = self.system(own, &pointer, diagnostics)
                && system != "other"
            {
                let arguments = ["credentials", system];
                let problem = Code::UnsupportedBySystem;
                diagnostics.push(self.document.diagnostic(problem, &pointer, &arguments));
            }
        }
    }

    /// Something that is made in the account of the learner.
    fn resource(&self, step: &Value, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
        let mut report = |code, arguments: &[&str]| {
            diagnostics.push(self.document.diagnostic(code, pointer, arguments));
        };
        if step.get("machine").is_some() || step["as-learner"] == true || step["restart"] == true {
            report(
                Code::ConflictingKeys,
                &["`resource`, `machine`, `as-learner`, `restart`"],
            );
        }
        let kind = step["resource"].as_str().unwrap_or_default();
        match self.cloud {
            None => report(Code::CloudNeeded, &[]),
            // The application would not find it to delete it.
            Some(cloud) if !strings(&cloud["resources"]).any(|known| known == kind) => {
                report(Code::UnknownReference, &[kind, "cloud.resources"]);
            }
            Some(_) => {}
        }
    }

    /// The machines that are only used through their console.
    fn consoles(&self, lab: &str, diagnostics: &mut Vec<Diagnostic>) {
        self.known("console", diagnostics);
        for (index, id) in strings(&self.document.value["console"]).enumerate() {
            let machine = self.machines.iter().find(|machine| machine["id"] == id);
            let image = machine.and_then(|machine| machine["image"].as_str());
            let image = image.and_then(|image| self.certification.get(Kind::Image, image));
            let system = image.and_then(|image| image.value["os"].as_str());
            if let Some(system) = system.filter(|system| *system != "linux") {
                let pointer = format!("/console/{index}");
                diagnostics.push(self.document.diagnostic(
                    Code::UnsupportedBySystem,
                    &pointer,
                    &["console", system],
                ));
            }
        }
        let has_consoles = !list(&self.document.value["console"]).is_empty();
        let providers = labs::providers(self.certification, lab);
        let lacks_it = |name: &String| name == "container" || name.starts_with("cloud:");
        if has_consoles && !providers.is_empty() && providers.iter().all(lacks_it) {
            diagnostics.push(self.document.diagnostic(Code::NoConsole, "/console", &[]));
        }
    }

    /// Whether the machines of a list exist, and have a system. An empty one is always used through its
    /// console, and there is nothing in it to come back to.
    fn known(&self, key: &str, diagnostics: &mut Vec<Diagnostic>) {
        for (index, id) in strings(&self.document.value[key]).enumerate() {
            let found = self.machines.iter().find(|machine| machine["id"] == id);
            let (code, arguments) = match found {
                None => (Code::UnknownReference, [id, "[[machines]]"]),
                Some(machine) if machine["empty"] == true => {
                    (Code::UnsupportedBySystem, [key, EMPTY])
                }
                Some(_) => continue,
            };
            let pointer = format!("/{key}/{index}");
            diagnostics.push(self.document.diagnostic(code, &pointer, &arguments));
        }
    }

    /// What is checked as it was at the beginning, after applying what the learner has made.
    fn clean(&self, diagnostics: &mut Vec<Diagnostic>) {
        self.known("clean", diagnostics);
        let value = &self.document.value;
        let clean: BTreeSet<_> = strings(&value["clean"]).collect();
        let is_clean =
            |machine: &Value| machine["id"].as_str().is_some_and(|id| clean.contains(id));
        if !clean.is_empty() && self.machines.iter().all(is_clean) {
            diagnostics.push(self.document.diagnostic(Code::NothingKept, "/clean", &[]));
        }
        for key in ["clean", "apply"] {
            if list(&value[key]).is_empty() {
                continue;
            }
            let mut conflict = |other: &str| {
                let keys = format!("`{key}`, `{other}`");
                diagnostics.push(self.document.diagnostic(
                    Code::ConflictingKeys,
                    &format!("/{key}"),
                    &[&keys],
                ));
            };
            // One that does not start cannot be applied anything.
            if !list(&value["console"]).is_empty() {
                conflict("console");
            }
            // The account has no points to come back to.
            if self.cloud.is_some() {
                conflict("cloud");
            }
        }
    }

    /// What the learner used is only known in the machines that they left.
    fn unknown_uses(&self, check: &Value, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
        let mut clean = strings(&self.document.value["clean"]);
        if check["kind"] == "procedure" && clean.any(|id| check["machine"] == id) {
            let keys = ["`clean`, `procedure`"];
            diagnostics.push(
                self.document
                    .diagnostic(Code::ConflictingKeys, pointer, &keys),
            );
        }
    }

    fn objectives(&self, diagnostics: &mut Vec<Diagnostic>) {
        for (index, objective) in list(&self.document.value["objectives"]).iter().enumerate() {
            let checks = list(&objective["checks"]);
            let pointer_of = |check: usize| format!("/objectives/{index}/checks/{check}");
            let mut wrong = BTreeSet::new();
            for (position, check) in checks.iter().enumerate() {
                let names = expansion::mismatched_parameters(self.certification, check);
                if !names.is_empty() {
                    wrong.insert(position);
                    diagnostics.push(self.document.diagnostic(
                        Code::ParameterMismatch,
                        &pointer_of(position),
                        &[&names.join(", ")],
                    ));
                }
            }
            for (origin, check) in expansion::expand(self.certification, checks) {
                if !wrong.contains(&origin) {
                    let reused = checks[origin].get("use").is_some();
                    self.check(&check, reused, &pointer_of(origin), diagnostics);
                    self.unknown_uses(&check, &pointer_of(origin), diagnostics);
                }
            }
        }
    }

    fn check(&self, check: &Value, reused: bool, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
        if reused {
            // The parameters can put a value of the wrong type in a check that was right.
            let mut plain = check.clone();
            if let Some(entries) = plain.as_object_mut() {
                entries.remove("parameters");
            }
            let problems = schema::validate_check(&plain);
            for problem in &problems {
                let refs = problem.refs();
                diagnostics.push(self.document.diagnostic(problem.code, pointer, &refs));
            }
            if !problems.is_empty() {
                return;
            }
        }
        if check["kind"] == "cloud-resource" {
            if self.cloud.is_none() {
                diagnostics.push(self.document.diagnostic(Code::CloudNeeded, pointer, &[]));
            }
            return;
        }
        let Some(system) = self.system(check, pointer, diagnostics) else {
            return;
        };
        self.support(Node::check(), check, system, pointer, diagnostics);
        if let Some(from) = check["from"].as_str() {
            let found = self.machines.iter().find(|machine| machine["id"] == from);
            let problem = match found {
                None => Some((Code::UnknownReference, [from, "[[machines]]"])),
                Some(machine) if machine["empty"] == true => {
                    Some((Code::UnsupportedBySystem, ["from", EMPTY]))
                }
                Some(_) => None,
            };
            if let Some((code, arguments)) = problem {
                diagnostics.push(self.document.diagnostic(code, pointer, &arguments));
            }
            if check["protocol"] == "udp" {
                let keys = ["`from`, `udp`"];
                diagnostics.push(
                    self.document
                        .diagnostic(Code::ConflictingKeys, pointer, &keys),
                );
            }
        }
    }
}

fn dependencies(
    certification: &Certification,
    exercise: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for key in ["requires", "undoes"] {
        for (index, id) in strings(&exercise.value[key]).enumerate() {
            let Some(other) = certification.get(Kind::Exercise, id) else {
                continue;
            };
            let pointer = format!("/{key}/{index}");
            if other.value["scenario"] != exercise.value["scenario"] {
                diagnostics.push(exercise.diagnostic(Code::DifferentScenario, &pointer, &[id]));
            }
            if key == "requires" && list(&other.value["solve"]).is_empty() {
                diagnostics.push(exercise.diagnostic(Code::MissingSolve, &pointer, &[id]));
            }
        }
    }
}

/// An exercise goes after those it requires. One that undoes another goes after it and after every
/// exercise that requires it. There must be an order that meets all of this.
fn cycles(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    let exercises = &certification.data[&Kind::Exercise];
    let mut later: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (id, exercise) in exercises {
        for required in strings(&exercise.value["requires"]) {
            later.entry(required).or_default().insert(id);
        }
        for undone in strings(&exercise.value["undoes"]) {
            later.entry(undone).or_default().insert(id);
            for (other, value) in exercises {
                if other != id && strings(&value.value["requires"]).any(|name| name == undone) {
                    later.entry(other).or_default().insert(id);
                }
            }
        }
    }
    let reachable = |start: &str| {
        let mut seen = BTreeSet::new();
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for next in later.get(current).into_iter().flatten() {
                if seen.insert(*next) {
                    pending.push(next);
                }
            }
        }
        seen
    };
    let mut reported = BTreeSet::new();
    for (id, exercise) in exercises {
        let after = reachable(id);
        if !after.contains(id.as_str()) || reported.contains(id.as_str()) {
            continue;
        }
        let cycle: BTreeSet<&str> = after
            .into_iter()
            .filter(|other| reachable(other).contains(id.as_str()))
            .collect();
        let names = cycle.iter().copied().collect::<Vec<_>>().join(", ");
        let key = match list(&exercise.value["requires"]).is_empty() {
            true => "/undoes",
            false => "/requires",
        };
        diagnostics.push(exercise.diagnostic(Code::DependencyCycle, key, &[&names]));
        reported.extend(cycle);
    }
}
