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
    if minimum >= maximum || !(minimum..=maximum).contains(&number("score")) {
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
        let mut items: Vec<&Value> = Vec::new();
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
                match kind {
                    Kind::Questions => items.extend(list(&document.value["questions"])),
                    _ => items.push(&document.value),
                }
            }
        }
        if items.iter().all(|item| item["scored"] == false) {
            diagnostics.push(exam.diagnostic(Code::NothingScored, &pointer, &[]));
        }
        if let Some(count) = section["count"].as_u64()
            && count > items.len() as u64
        {
            let arguments = [count.to_string(), items.len().to_string()];
            diagnostics.push(exam.diagnostic(
                Code::NotEnoughItems,
                &format!("{pointer}/count"),
                &[&arguments[0], &arguments[1]],
            ));
        }
    }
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
    let is_there = |wanted: &str| exercises.iter().any(|(_, id, _)| *id == wanted);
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
