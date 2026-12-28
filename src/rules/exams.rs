//! Mock exams.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::labs::providers;
use super::order::Place;
use super::practice::tool_limits;
use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;
use crate::ladder::{Ladder, Slot, Way};

pub fn check(
    certification: &Certification,
    ladder: Option<&Ladder>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for exam in certification.data[&Kind::Exam].values() {
        pass_mark(exam, diagnostics);
        sections(certification, exam, diagnostics);
        internet(certification, exam, diagnostics);
        let labs = labs(certification, exam);
        tool_limits(certification, exam, labs, diagnostics);
        let Some(ladder) = ladder else {
            continue;
        };
        let before = diagnostics.len();
        if exam.value["shared-machines"] == true {
            sharing(certification, ladder, exam, diagnostics);
        }
        if diagnostics.len() == before {
            draws(certification, ladder, exam, diagnostics);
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
        // For each block, how many exercises there are, and how many of them have no score.
        let mut exercises: BTreeMap<&str, (u64, u64)> = BTreeMap::new();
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
                    let block = document.value["block"].as_str().unwrap_or_default();
                    let (all, without) = exercises.entry(block).or_insert((0, 0));
                    *all += 1;
                    *without += u64::from(!counts(&document.value));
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
        for (block, (all, without)) in exercises {
            let own = match section["draw"].as_object() {
                Some(draw) => draw.get(block).and_then(Value::as_u64).unwrap_or(0),
                None => all,
            };
            amount += own;
            unscored += without.min(own);
            scored += own.saturating_sub(without);
        }
        if section["draw"].is_object() && section["count"].is_u64() {
            let (pointer, keys) = (format!("{pointer}/draw"), ["`draw`, `count`"]);
            diagnostics.push(exam.diagnostic(Code::ConflictingKeys, &pointer, &keys));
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

/// The exercises of the sections that take all of theirs, with where each one is.
fn fixed<'a>(ladder: &Ladder, exam: &'a Document) -> Vec<(String, &'a str, usize)> {
    let sections = list(&exam.value["sections"]).iter().enumerate();
    sections
        .filter(|(_, section)| section["draw"].is_null() && section["count"].is_null())
        .flat_map(|(index, section)| {
            let ids = strings(&section["exercises"]).enumerate();
            ids.map(move |(position, id)| (format!("/sections/{index}/exercises/{position}"), id))
        })
        .filter_map(|(pointer, id)| Some((pointer, id, ladder.position(id)?)))
        .collect()
}

/// In the same machines, all the exercises are prepared before beginning and the learner does them in any
/// order. So none can destroy what another one asks for, nor be prepared over what the learner still has
/// to do. Those that are picked at random never do it, because the application looks for others.
fn sharing(
    certification: &Certification,
    ladder: &Ladder,
    exam: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let exercises = fixed(ladder, exam);
    let all: Vec<usize> = exercises.iter().map(|(.., position)| *position).collect();
    for (pointer, id, one) in &exercises {
        let exercise = certification.get(Kind::Exercise, id);
        let is_prepared =
            exercise.is_some_and(|exercise| !list(&exercise.value["prepare"]).is_empty());
        // What it requires and is not in the exam is solved before the exam begins.
        let placed: Vec<usize> = all.iter().copied().filter(|other| other != one).collect();
        let rank = ladder.plain_rank();
        let solved = ladder.missing(&placed, &[*one], &rank);
        let is_possible = solved.is_some();
        let solved = match solved {
            Some(solved) => solved,
            None => ladder.missing(&[], &[*one], &rank).unwrap_or_default(),
        };
        for (_, name, other) in &exercises {
            let is_wrong = one != other
                && (ladder.undoes(*one, *other)
                    || ladder.are_alternatives(*one, *other)
                    || (is_prepared && ladder.requires(*one, *other))
                    || solved.iter().any(|before| {
                        ladder.requires(*before, *other)
                            || ladder.undoes(*before, *other)
                            || (!is_possible && ladder.are_alternatives(*before, *other))
                    }));
            if is_wrong {
                diagnostics.push(exam.diagnostic(Code::NotShareable, pointer, &[id, name]));
            }
        }
    }
}

/// Whether the sections that pick exercises at random can have as many as they ask for. Two that do the same
/// are not picked together.
fn draws(
    certification: &Certification,
    ladder: &Ladder,
    exam: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut slots = Vec::new();
    let mut pointers = Vec::new();
    for (index, section) in list(&exam.value["sections"]).iter().enumerate() {
        let own: Vec<&str> = strings(&section["exercises"]).collect();
        let pointer = format!("/sections/{index}");
        let place = Place {
            document: exam,
            pointer: pointer.clone(),
        };
        let mut found = Vec::new();
        if let Some(draw) = section["draw"].as_object() {
            for (position, id) in own.iter().enumerate() {
                let exercise = certification.get(Kind::Exercise, id);
                let block = exercise.and_then(|exercise| exercise.value["block"].as_str());
                if block.is_some_and(|block| !draw.contains_key(block)) {
                    let pointer = format!("{pointer}/exercises/{position}");
                    diagnostics.push(exam.diagnostic(Code::NeverDrawn, &pointer, &[id]));
                }
            }
            let Some(own) = place.slots(certification, ladder, &own, diagnostics) else {
                return;
            };
            pointers.extend(draw.keys().map(|block| format!("{pointer}/draw/{block}")));
            found = own;
        } else if let Some(count) = section["count"].as_u64() {
            // The questions can take the place of the exercises that are missing.
            let questions = questions(certification, section);
            let amount = count.saturating_sub(questions) as usize;
            let among: Vec<usize> = own.iter().filter_map(|id| ladder.position(id)).collect();
            // That there are too few is already known.
            if amount > 0 && amount <= among.len() {
                found.push(Slot { among, amount });
                pointers.push(format!("{pointer}/count"));
            }
        }
        slots.append(&mut found);
    }
    let way = match exam.value["shared-machines"] == true {
        true => Way::Shared,
        false => Way::Apart,
    };
    let fixed = fixed(ladder, exam);
    let fixed: Vec<usize> = fixed.into_iter().map(|(.., position)| position).collect();
    let is_possible = |slots: &[Slot]| {
        let drawn = ladder.draw(&fixed, slots, way, &ladder.plain_rank());
        drawn.is_some()
    };
    if slots.is_empty() || is_possible(&slots) {
        return;
    }
    let place = Place {
        document: exam,
        pointer: String::new(),
    };
    let most = ladder.most(&fixed, &slots, way).into_iter();
    for ((pointer, slot), most) in pointers.iter().zip(&slots).zip(most) {
        if most < slot.amount {
            place.not_enough(pointer, slot.amount, most, diagnostics);
        }
    }
}

/// The labs of the exercises that can come out in an exam.
fn labs<'a>(certification: &'a Certification, exam: &Document) -> BTreeSet<&'a str> {
    let sections = list(&exam.value["sections"]).iter();
    let exercises = sections.flat_map(|section| strings(&section["exercises"]));
    exercises
        .filter_map(|id| certification.get(Kind::Exercise, id))
        .filter_map(|exercise| certification.lab_of(&exercise.value))
        .collect()
}

/// How many questions a section can give. Those of a case count as one.
fn questions(certification: &Certification, section: &Value) -> u64 {
    let sets = strings(&section["questions"]).filter_map(|id| {
        let set = certification.get(Kind::Questions, id)?;
        let all = match set.value["together"] == true {
            true => 1,
            false => list(&set.value["questions"]).len() as u64,
        };
        Some(section["quotas"][id].as_u64().unwrap_or(all))
    });
    sets.sum()
}

/// Cutting the internet leaves without service what depends on it.
fn internet(certification: &Certification, exam: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let internet = &exam.value["internet"];
    if internet == "allowed" {
        return;
    }
    let mut needed = BTreeSet::new();
    for lab in labs(certification, exam) {
        let has_cloud = certification
            .get(Kind::Lab, lab)
            .is_some_and(|lab| lab.value.get("cloud").is_some());
        let providers = providers(certification, lab);
        if has_cloud || providers.iter().all(|name| name.starts_with("cloud:")) {
            needed.insert(Kind::Lab.path(lab));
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
