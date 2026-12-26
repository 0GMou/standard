//! Mock exams.

use std::collections::BTreeSet;

use serde_json::Value;

use super::labs::providers;
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;

pub fn check(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    for exam in certification.data[&Kind::Exam].values() {
        pass_mark(exam, diagnostics);
        sections(certification, exam, diagnostics);
        internet(certification, exam, diagnostics);
        if exam.value["shared-machines"] == true {
            sharing(certification, exam, diagnostics);
        }
    }
}

fn pass_mark(exam: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let number = |key: &str| exam.value["pass"][key].as_f64().unwrap_or_default();
    let (minimum, maximum) = (number("minimum"), number("maximum"));
    let score = number("score");
    // Closer to the lowest one than this, a blank exam would also reach it when the scores are rounded.
    let margin = (maximum - minimum) * 1e-6;
    if minimum >= maximum || score <= minimum + margin || score > maximum {
        diagnostics.push(exam.diagnostic(Code::PassOutOfRange, "/pass", &[]));
    }
}

fn sections(certification: &Certification, exam: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let sections = list(&exam.value["sections"]);
    let weighted = sections
        .iter()
        .filter(|section| section.get("weight").is_some())
        .count();
    if weighted != 0 && weighted != sections.len() {
        diagnostics.push(exam.diagnostic(Code::IncompleteWeights, "/sections", &[]));
    }
    let mut seen = BTreeSet::new();
    for (index, section) in sections.iter().enumerate() {
        let pointer = format!("/sections/{index}");
        let mut amount = 0;
        // How many of them could be without score, and at least how many of the picked ones have it.
        let (mut unscored, mut scored) = (0, 0);
        for (key, kind) in [
            ("questions", Kind::Questions),
            ("exercises", Kind::Exercise),
        ] {
            for (position, id) in strings(&section[key]).enumerate() {
                if !seen.insert((key, id)) {
                    let pointer = format!("{pointer}/{key}/{position}");
                    diagnostics.push(exam.diagnostic(Code::RepeatedItem, &pointer, &[id]));
                }
                let Some(document) = certification.get(kind, id) else {
                    continue;
                };
                let counts = |item: &Value| item["scored"] != false;
                if kind == Kind::Exercise {
                    amount += 1;
                    match counts(&document.value) {
                        true => scored += 1,
                        false => unscored += 1,
                    }
                    continue;
                }
                let questions = list(&document.value["questions"]);
                // A case is taken whole, and counts as one.
                let is_case = document.value["together"] == true;
                let all = if is_case { 1 } else { questions.len() as u64 };
                let quota = section["quotas"][id].as_u64();
                let own = quota.unwrap_or(all);
                amount += own;
                let without = match is_case {
                    true => u64::from(!questions.iter().any(counts)),
                    false => questions.iter().filter(|item| !counts(item)).count() as u64,
                };
                unscored += without.min(own);
                scored += own.saturating_sub(without);
                let pointer = format!("{pointer}/quotas/{id}");
                if quota.is_some() && is_case {
                    let keys = ["quotas, together"];
                    diagnostics.push(exam.diagnostic(Code::ConflictingKeys, &pointer, &keys));
                } else if let Some(quota) = quota.filter(|quota| *quota > all) {
                    not_enough(exam, &pointer, quota, all, diagnostics);
                }
            }
        }
        for id in section["quotas"]
            .as_object()
            .into_iter()
            .flat_map(|sets| sets.keys())
        {
            if !strings(&section["questions"]).any(|set| set == id) {
                let pointer = format!("{pointer}/quotas/{id}");
                let arguments = [id.as_str(), "questions"];
                diagnostics.push(exam.diagnostic(Code::UnknownReference, &pointer, &arguments));
            }
        }
        for key in ["duration-minutes", "break-minutes"] {
            if section.get(key).is_some() && exam.value["navigation"] == "free" {
                let keys = format!("{key}, navigation = \"free\"");
                let pointer = format!("{pointer}/{key}");
                diagnostics.push(exam.diagnostic(Code::ConflictingKeys, &pointer, &[&keys]));
            }
        }
        for (position, id) in strings(&section["allowed-material"]).enumerate() {
            let material = list(&exam.value["allowed-material"]);
            if !material.iter().any(|known| known["id"] == id) {
                let pointer = format!("{pointer}/allowed-material/{position}");
                let arguments = [id, "[[allowed-material]]"];
                diagnostics.push(exam.diagnostic(Code::UnknownReference, &pointer, &arguments));
            }
        }
        let count = section["count"].as_u64();
        if count.is_some_and(|count| count <= unscored) || scored == 0 {
            diagnostics.push(exam.diagnostic(Code::NothingScored, &pointer, &[]));
        }
        if let Some(count) = count.filter(|count| *count > amount) {
            let pointer = format!("{pointer}/count");
            not_enough(exam, &pointer, count, amount, diagnostics);
        }
    }
}

fn not_enough(
    exam: &Document,
    pointer: &str,
    asked: u64,
    amount: u64,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let arguments = [asked.to_string(), amount.to_string()];
    let arguments = [arguments[0].as_str(), &arguments[1]];
    diagnostics.push(exam.diagnostic(Code::NotEnoughItems, pointer, &arguments));
}

/// In the same machines, all the exercises are prepared before beginning and the learner does them in any
/// order. So none can destroy what another one asks for, nor be prepared over what the learner still has
/// to do.
fn sharing(certification: &Certification, exam: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let sections = list(&exam.value["sections"]);
    let exercises: Vec<(String, &str, &Value)> = sections
        .iter()
        .enumerate()
        .flat_map(|(index, section)| {
            let ids = strings(&section["exercises"]).enumerate();
            ids.map(move |(position, id)| (format!("/sections/{index}/exercises/{position}"), id))
        })
        .filter_map(|(pointer, id)| {
            let exercise = certification.get(Kind::Exercise, id)?;
            Some((pointer, id, &exercise.value))
        })
        .collect();
    let names: BTreeSet<_> = exercises.iter().map(|(_, id, _)| *id).collect();
    let is_there = |wanted: &str| names.contains(wanted);
    for (pointer, id, exercise) in &exercises {
        let is_prepared = !list(&exercise["prepare"]).is_empty();
        let own = strings(&exercise["requires"]).filter(|_| is_prepared);
        // What it requires and is not in the exam is solved before the exam begins.
        let mut solved = BTreeSet::new();
        let mut pending: Vec<&str> = strings(&exercise["requires"]).collect();
        let mut needed = Vec::new();
        while let Some(other) = pending.pop() {
            if !is_there(other)
                && solved.insert(other)
                && let Some(other) = certification.get(Kind::Exercise, other)
            {
                needed.extend(strings(&other.value["requires"]));
                pending.extend(strings(&other.value["requires"]));
            }
        }
        let conflicts = strings(&exercise["undoes"]).chain(own).chain(needed);
        let conflicts: BTreeSet<_> = conflicts.filter(|other| is_there(other)).collect();
        for other in conflicts {
            diagnostics.push(exam.diagnostic(Code::NotShareable, pointer, &[id, other]));
        }
    }
}

/// Cutting the internet leaves without service what depends on it.
fn internet(certification: &Certification, exam: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let internet = &exam.value["internet"];
    if internet == "allowed" {
        return;
    }
    let mut needed = BTreeSet::new();
    for section in list(&exam.value["sections"]) {
        for id in strings(&section["exercises"]) {
            let lab = certification
                .get(Kind::Exercise, id)
                .and_then(|exercise| certification.lab_of(&exercise.value));
            let Some(lab) = lab else { continue };
            let has_cloud = certification
                .get(Kind::Lab, lab)
                .is_some_and(|lab| lab.value.get("cloud").is_some());
            let providers = providers(certification, lab);
            if has_cloud || providers.iter().all(|name| name.starts_with("cloud:")) {
                needed.insert(Kind::Lab.path(lab));
            }
        }
    }
    if internet == "computer-offline" {
        let material = list(&exam.value["allowed-material"]).iter();
        needed.extend(material.filter_map(|item| item["url"].as_str().map(str::to_string)));
    }
    if !needed.is_empty() {
        let names = needed.into_iter().collect::<Vec<_>>().join(", ");
        diagnostics.push(exam.diagnostic(Code::InternetNeeded, "/internet", &[&names]));
    }
}
