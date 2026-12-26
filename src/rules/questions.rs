//! Questions: that their answers exist, and that they can be answered.

use std::collections::BTreeSet;

use serde_json::Value;

use super::values::Values;
use crate::certification::{list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::text;

pub fn check(values: &Values, document: &Document, diagnostics: &mut Vec<Diagnostic>) {
    choices(&document.value, &mut |pointer| {
        diagnostics.push(document.diagnostic(Code::DuplicateValue, pointer, &[]));
    });
    for (index, question) in list(&document.value["questions"]).iter().enumerate() {
        let mut report = |code, key: &str, arguments: &[&str]| {
            let pointer = format!("/questions/{index}/{key}");
            diagnostics.push(document.diagnostic(code, &pointer, arguments));
        };
        answers(question, &mut report);
        let gaps_ = list(&question["gaps"]).iter().enumerate();
        let of_gaps = gaps_.map(|(position, gap)| (format!("gaps/{position}/accepted"), gap));
        for (key, owner) in of_gaps.chain([("accepted".to_string(), question)]) {
            for (position, answer) in strings(&owner["accepted"]).enumerate() {
                if values.can_be_blank(answer) {
                    report(
                        Code::InvalidFormat,
                        &format!("{key}/{position}"),
                        &[answer, r"\S"],
                    );
                }
            }
        }
        match question["kind"].as_str().unwrap_or_default() {
            "number" => {
                let value = question["value"].as_str();
                if let Some(value) = value.filter(|value| !is_number(values, value)) {
                    report(Code::NotANumber, "value", &[value]);
                }
            }
            "gaps" => gaps(question, &mut report),
            "hotspot" => areas(question, &mut report),
            _ => {}
        }
    }
}

/// Wrong choices that are the same as a right one: whoever answers could not tell them apart. It also
/// looks at a set that is already translated.
pub fn choices(set: &Value, report: &mut dyn FnMut(&str)) {
    for (index, question) in list(&set["questions"]).iter().enumerate() {
        let is_exact = question["case-sensitive"] == true;
        let mut compare = |right: Vec<&str>, decoys: &Value, pointer: String| {
            let seen = |text: &str| match is_exact {
                true => text.trim().to_string(),
                false => text.trim().to_lowercase(),
            };
            let right: BTreeSet<_> = right.into_iter().map(seen).collect();
            for (position, decoy) in strings(decoys).enumerate() {
                if right.contains(&seen(decoy)) {
                    report(&format!("{pointer}/decoys/{position}"));
                }
            }
        };
        let pairs = list(&question["pairs"]).iter();
        let right = pairs.filter_map(|pair| pair["right"].as_str()).collect();
        compare(right, &question["decoys"], format!("/questions/{index}"));
        for (position, gap) in list(&question["gaps"]).iter().enumerate() {
            let pointer = format!("/questions/{index}/gaps/{position}");
            compare(strings(&gap["accepted"]).collect(), &gap["decoys"], pointer);
        }
    }
}

type Report<'a> = dyn FnMut(Code, &str, &[&str]) + 'a;

fn answers(question: &Value, report: &mut Report) {
    let place = match question["kind"] == "hotspot" {
        true => "areas",
        false => "options",
    };
    let mut verify = |answer: &str, key: &str| {
        if !list(&question[place])
            .iter()
            .any(|option| option["id"] == answer)
        {
            report(Code::UnknownReference, key, &[answer, place]);
        }
    };
    if let Some(answer) = question["answer"].as_str() {
        verify(answer, "answer");
    }
    for (position, answer) in strings(&question["answers"]).enumerate() {
        verify(answer, &format!("answers/{position}"));
    }
    for (position, option) in list(&question["options"]).iter().enumerate() {
        if option.get("credit").is_some() && option["id"] == question["answer"] {
            report(
                Code::MisplacedCredit,
                &format!("options/{position}/credit"),
                &[],
            );
        }
    }
}

/// Whether a text is a variable that always has a number.
fn is_number(values: &Values, text: &str) -> bool {
    text::single_variable(text).is_some_and(|name| {
        // One that does not exist is told with the rest of the variables.
        values.get(name).is_none() || values.numbers(name).is_some()
    })
}

fn gaps(question: &Value, report: &mut Report) {
    let text = question["text"].as_str().unwrap_or_default();
    let written: Vec<&str> = text::gaps(text).collect();
    let known: Vec<&str> = list(&question["gaps"])
        .iter()
        .filter_map(|gap| gap["id"].as_str())
        .collect();
    for id in &written {
        if !known.contains(id) {
            report(Code::UnknownReference, "text", &[id, "gaps"]);
        }
    }
    for (position, id) in known.iter().enumerate() {
        if written.iter().filter(|other| *other == id).count() != 1 {
            let gap = format!("{{{{gap.{id}}}}}");
            report(Code::MisplacedGap, &format!("gaps/{position}"), &[&gap]);
        }
    }
}

fn areas(question: &Value, report: &mut Report) {
    for (position, area) in list(&question["areas"]).iter().enumerate() {
        for (start, size) in [("x", "width"), ("y", "height")] {
            let number = |key: &str| area[key].as_f64().unwrap_or_default();
            if number(start) + number(size) > 100.0 {
                let limit = format!("{start} + {size} ≤ 100");
                report(
                    Code::OutOfRange,
                    &format!("areas/{position}/{size}"),
                    &[&limit],
                );
            }
        }
    }
}
