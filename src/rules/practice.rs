//! Steps and checks.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::labs::{EMPTY, MUTE};
use super::questions::{Report, blank_answers};
use super::values::{self, Expressions, Values};
use super::variables::{self, Lengths};
use super::{labs, too_long};
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::expansion;
use crate::folder::Kind;
use crate::resolution;
use crate::structure::{self, Node, plain};
use crate::text::{self, Placeholder};

pub fn check<'a>(
    certification: &'a Certification,
    lengths: &Lengths<'a>,
    expressions: &mut Expressions,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut sizes = Sizes::new(certification);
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
        if sizes.admit(exercise, diagnostics) {
            let values = variables::values(certification, lengths, exercise);
            place.objectives(&values, expressions, diagnostics);
        }
        place.consoles(lab, diagnostics);
        place.way_in(diagnostics);
        tool_limits(certification, exercise, [lab], diagnostics);
        place.credentials(diagnostics);
        place.clean(diagnostics);
    }
}

/// What the texts of an exercise must meet in every language, with any value of their variables.
pub fn texts(values: &Values, exercise: &Value, report: &mut Report) {
    for (index, objective) in list(&exercise["objectives"]).iter().enumerate() {
        blank_answers(values, objective, &format!("/objectives/{index}"), report);
    }
}

/// A limit for the programs of some labs in which it can never be known whether they are used.
pub fn tool_limits<'a>(
    certification: &Certification,
    document: &Document,
    labs: impl IntoIterator<Item = &'a str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let labs: Vec<_> = labs.into_iter().collect();
    if list(&document.value["tool-limits"]).is_empty() || labs.is_empty() {
        return;
    }
    let mut report = |code, arguments: &[&str]| {
        diagnostics.push(document.diagnostic(code, "/tool-limits", arguments));
    };
    let systems = labs
        .iter()
        .map(|lab| labs::without_record(certification, lab));
    let systems: Option<Vec<_>> = systems.collect();
    if let Some([system, ..]) = systems.as_deref() {
        report(Code::UnsupportedBySystem, &["tool-limits", system]);
    }
    let mut labs = labs.iter();
    if labs.all(|lab| labs::only_in_containers(certification, lab)) {
        report(Code::NeedsComputer, &["tool-limits"]);
    }
}

/// How much the reused checks take once they are in the place of those that use them.
struct Sizes<'a> {
    /// Bytes of each file of checks, and times that each parameter is in it.
    files: BTreeMap<&'a str, (usize, BTreeMap<String, usize>)>,
    total: usize,
}

const EXPANDED_LIMIT_MIB: usize = 64;

impl<'a> Sizes<'a> {
    fn new(certification: &'a Certification) -> Self {
        let checks = certification.data[&Kind::Check].iter();
        let files = checks.map(|(id, document)| {
            let content = document.value["checks"].to_string();
            let mut times = BTreeMap::new();
            for (placeholder, _) in text::placeholders(&content) {
                if let Placeholder::Parameter(name) = placeholder {
                    *times.entry(name.to_string()).or_default() += 1;
                }
            }
            (id.as_str(), (content.len(), times))
        });
        Sizes {
            files: files.collect(),
            total: 0,
        }
    }

    /// Adds the checks of an exercise. Returns whether they can still be looked at.
    fn admit(&mut self, exercise: &Document, diagnostics: &mut Vec<Diagnostic>) -> bool {
        let limit = EXPANDED_LIMIT_MIB << 20;
        let was_right = self.total <= limit;
        let objectives = list(&exercise.value["objectives"]).iter();
        for check in objectives.flat_map(|objective| list(&objective["checks"])) {
            let used = check["use"].as_str().and_then(|id| self.files.get(id));
            let Some((size, times)) = used else {
                continue;
            };
            let filled = times.iter().map(|(name, times)| {
                let value = check["with"].get(name).map(plain);
                value.map_or(0, |value| value.len()).saturating_mul(*times)
            });
            self.total = filled.fold(self.total + size, usize::saturating_add);
        }
        if was_right && self.total > limit {
            let limit = format!("checks <= {EXPANDED_LIMIT_MIB} MiB");
            let problem = exercise.diagnostic(Code::TooComplex, "/objectives", &[&limit]);
            diagnostics.push(problem);
        }
        self.total <= limit
    }
}

/// A document whose steps or checks act on the machines of a lab.
struct Place<'a> {
    certification: &'a Certification,
    document: &'a Document,
    machines: &'a [Value],
    cloud: Option<&'a Value>,
    only_in_containers: bool,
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
            only_in_containers: labs::only_in_containers(certification, lab),
        }
    }

    /// The machine in which something acts, if it says which one or there is only one.
    fn machine(&self, action: &Value) -> Option<&'a Value> {
        match action["machine"].as_str() {
            Some(id) => self.machines.iter().find(|machine| machine["id"] == id),
            None => resolution::only_system(self.machines),
        }
    }

    /// System of the machine in which something acts.
    fn system(
        &self,
        action: &Value,
        pointer: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<&'a str> {
        if let Some(machine) = self.machine(action) {
            return labs::system(self.certification, machine);
        }
        let amount = self.machines.len().to_string();
        let (code, arguments) = match action["machine"].as_str() {
            Some(id) => (Code::UnknownReference, vec![id, "[[machines]]"]),
            None => (Code::MachineNeeded, vec![amount.as_str()]),
        };
        diagnostics.push(self.document.diagnostic(code, pointer, &arguments));
        None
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
        if system == EMPTY || system == MUTE {
            // Nothing can be asked inside it, but others can reach it.
            let is_reached = action["kind"] == "port" && action.get("from").is_some();
            let mut steps = ["run", "script", "file"].into_iter();
            let step = steps.find(|step| action.get(*step).is_some());
            if let Some(what) = action["kind"].as_str().or(step).filter(|_| !is_reached) {
                report(what);
            }
            return;
        }
        structure::visit(node, action, &mut |inner, _, nodes| {
            if structure::keyword(nodes, "x-os").is_some_and(|only| only != system) {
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
                && kind != "command"
            {
                report(kind);
            }
        }
    }

    /// A path that depends on the folder in which it is looked for, which nobody has chosen.
    fn full_path(
        &self,
        action: &Value,
        system: &str,
        pointer: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let key = if action["kind"] == "file" {
            "path"
        } else {
            "to"
        };
        let Some(path) = action[key].as_str() else {
            return;
        };
        let starts = |starts: &[&str]| starts.iter().any(|start| path.starts_with(start));
        let (is_full, example) = match system {
            "linux" => (starts(&["/"]), "`/etc/hosts`"),
            // It can also be of another computer, or start with a variable of the system.
            "windows" => {
                let drive = path.strip_prefix(|c: char| c.is_ascii_alphabetic());
                let inside = drive.and_then(|path| path.strip_prefix(':'));
                let is_in_drive = inside.is_some_and(|path| path.starts_with(['\\', '/']));
                let is_full = is_in_drive || starts(&[r"\\", "//", "%"]);
                (is_full, r"`C:\Windows\win.ini`")
            }
            _ => return,
        };
        // What a variable of the certification has is only known in the lab.
        if !is_full && !starts(&["{{"]) {
            let (pointer, path) = (format!("{pointer}/{key}"), format!("`{path}`"));
            let problem = Code::InvalidFormat;
            diagnostics.push(
                self.document
                    .diagnostic(problem, &pointer, &[&path, example]),
            );
        }
    }

    fn steps(&self, key: &str, diagnostics: &mut Vec<Diagnostic>) {
        let node = structure::root("common").resolve("#/$defs/step");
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
                self.full_path(step, system, &pointer, diagnostics);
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
            let system = machine.and_then(|machine| labs::system(self.certification, machine));
            // That an empty one has nothing to start is already known.
            if let Some(system) = system.filter(|system| !["linux", EMPTY].contains(system)) {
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
        let mut names = providers.iter();
        if has_consoles && !providers.is_empty() && names.all(|name| labs::is_partial(name)) {
            diagnostics.push(self.document.diagnostic(Code::NoConsole, "/console", &[]));
        }
    }

    /// That the learner can work in some machine. The console of one is a way in too.
    fn way_in(&self, diagnostics: &mut Vec<Diagnostic>) {
        let is_closed =
            |machine: &Value| machine["empty"] != true && machine["learner-access"] == false;
        let has_console = !list(&self.document.value["console"]).is_empty();
        if !self.machines.is_empty()
            && self.machines.iter().all(is_closed)
            && self.cloud.is_none()
            && !has_console
        {
            let problem = Code::NoWayIn;
            diagnostics.push(self.document.diagnostic(problem, "/scenario", &[]));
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
        let machine = self.machine(check).map(|machine| &machine["id"]);
        if check["kind"] == "procedure" && clean.any(|id| machine.is_some_and(|own| own == id)) {
            let keys = ["`clean`, `procedure`"];
            diagnostics.push(
                self.document
                    .diagnostic(Code::ConflictingKeys, pointer, &keys),
            );
        }
    }

    fn objectives(
        &self,
        values: &Values,
        expressions: &mut Expressions,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        texts(
            values,
            &self.document.value,
            &mut |code, pointer, arguments| {
                diagnostics.push(self.document.diagnostic(code, pointer, arguments));
            },
        );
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
                    let pointer = pointer_of(origin);
                    self.check(&check, reused, &pointer, diagnostics);
                    let mut report = |code, detail: &str| {
                        diagnostics.push(self.document.diagnostic(code, &pointer, &[detail]));
                    };
                    let report_ = &mut |_: &str, code, detail: &str| report(code, detail);
                    values::check(structure::check(), &check, values, expressions, report_);
                    if reused && let Some(limit) = too_long(values.longest(&check.to_string())) {
                        report(Code::TooComplex, &limit);
                    }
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
            let problems = structure::validate_check(&plain);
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
        self.support(structure::check(), check, system, pointer, diagnostics);
        self.full_path(check, system, pointer, diagnostics);
        if let Some(kind @ ("service" | "procedure")) = check["kind"].as_str()
            && self.only_in_containers
        {
            let problem = Code::NeedsComputer;
            diagnostics.push(self.document.diagnostic(problem, pointer, &[kind]));
        }
        if let Some(from) = check["from"].as_str() {
            let found = self.machines.iter().find(|machine| machine["id"] == from);
            let system = found.and_then(|found| labs::system(self.certification, found));
            let problem = match (found, system) {
                (None, _) => Some((Code::UnknownReference, [from, "[[machines]]"])),
                // It is the one that is asked.
                (_, Some(system @ (EMPTY | MUTE | "other"))) => {
                    Some((Code::UnsupportedBySystem, ["from", system]))
                }
                _ => None,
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
