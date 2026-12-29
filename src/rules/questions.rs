//! Questions: that their answers exist, and that they can be answered.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::values::{COMBINATIONS, Values};
use crate::certification::{list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::text;

pub fn check(values: &Values, document: &Document, diagnostics: &mut Vec<Diagnostic>) {
    choices(&document.value, &mut |pointer| {
        diagnostics.push(document.diagnostic(Code::DuplicateValue, pointer, &[]));
    });
    if let Some(count) = document.value["count"].as_u64() {
        let all = list(&document.value["questions"]).len() as u64;
        let mut report = |code, arguments: &[&str]| {
            diagnostics.push(document.diagnostic(code, "/count", arguments));
        };
        if document.value["together"] == true {
            report(Code::ConflictingKeys, &["`count`, `together`"]);
        } else if count > all {
            report(
                Code::NotEnoughItems,
                &[&count.to_string(), &all.to_string()],
            );
        }
    }
    for (index, question) in list(&document.value["questions"]).iter().enumerate() {
        let mut report = |code, key: &str, arguments: &[&str]| {
            let pointer = format!("/questions/{index}/{key}");
            diagnostics.push(document.diagnostic(code, &pointer, arguments));
        };
        answers(question, &mut report);
        let gaps_ = list(&question["gaps"]).iter().enumerate();
        let of_gaps = gaps_.map(|(position, gap)| (format!("gaps/{position}/accepted"), gap));
        for (key, owner) in of_gaps.chain([("accepted".to_string(), question)]) {
            blank_answers(values, &owner["accepted"], &mut |position, answer| {
                let arguments = [answer, "`useradd`"];
                report(
                    Code::InvalidFormat,
                    &format!("{key}/{position}"),
                    &arguments,
                );
            });
        }
        for (key, text) in choice_texts(question) {
            let text = text::readable(text);
            // One without anything at all is told with the rest of the texts.
            if !text.is_empty() && values.can_be_blank(&text) {
                report(Code::NothingShown, &key, &[]);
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

/// Accepted answers that can have nothing written, which would never be right.
pub fn blank_answers(values: &Values, accepted: &Value, report: &mut dyn FnMut(usize, &str)) {
    for (position, answer) in strings(accepted).enumerate() {
        if values.can_be_blank(answer) {
            report(position, &format!("`{answer}`"));
        }
    }
}

/// The Markdown texts of a question among which someone chooses, with their keys.
fn choice_texts(question: &Value) -> impl Iterator<Item = (String, &str)> {
    let of = |list_: &'static str, key: &'static str| {
        let items = list(&question[list_]).iter().enumerate();
        items.map(move |(position, item)| {
            let text = item[key].as_str().unwrap_or_default();
            (format!("{list_}/{position}/{key}"), text)
        })
    };
    let decoys = strings(&question["decoys"]).enumerate();
    of("options", "text")
        .chain(of("pairs", "left"))
        .chain(of("pairs", "right"))
        .chain(decoys.map(|(position, text)| (format!("decoys/{position}"), text)))
}

/// Choices that look the same: whoever answers could not tell them apart. It also looks at a set that is
/// already translated.
pub fn choices(set: &Value, report: &mut dyn FnMut(&str)) {
    for (index, question) in list(&set["questions"]).iter().enumerate() {
        let pointer = format!("/questions/{index}");
        let mut seen = BTreeSet::new();
        for (position, option) in list(&question["options"]).iter().enumerate() {
            let text = option["text"].as_str().unwrap_or_default();
            if !seen.insert(text::visible(text)) {
                report(&format!("{pointer}/options/{position}/text"));
            }
        }
        let mut titles = BTreeSet::new();
        for (position, area) in list(&question["areas"]).iter().enumerate() {
            if !titles.insert(area["title"].as_str().map(str::trim)) {
                report(&format!("{pointer}/areas/{position}/title"));
            }
        }
        // Several pairs can have the same right side, which is shown once if it is written the same.
        let mut rights: BTreeMap<String, &str> = BTreeMap::new();
        let mut lefts = BTreeSet::new();
        for (position, pair) in list(&question["pairs"]).iter().enumerate() {
            if !lefts.insert(text::visible(pair["left"].as_str().unwrap_or_default())) {
                report(&format!("{pointer}/pairs/{position}/left"));
            }
            let right = pair["right"].as_str().unwrap_or_default();
            if *rights.entry(text::visible(right)).or_insert(right) != right {
                report(&format!("{pointer}/pairs/{position}/right"));
            }
        }
        for (position, decoy) in strings(&question["decoys"]).enumerate() {
            if rights.insert(text::visible(decoy), decoy).is_some() {
                report(&format!("{pointer}/decoys/{position}"));
            }
        }
        let normal = |text: &str| text::normal(text, question["case-sensitive"] == true);
        for (place, gap) in list(&question["gaps"]).iter().enumerate() {
            let mut known: BTreeSet<_> = strings(&gap["accepted"]).map(normal).collect();
            for (position, decoy) in strings(&gap["decoys"]).enumerate() {
                if !known.insert(normal(decoy)) {
                    report(&format!("{pointer}/gaps/{place}/decoys/{position}"));
                }
            }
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

/// Whether a text is a variable that always has a number. One that does not exist is told with the rest of
/// the variables.
fn is_number(values: &Values, text: &str) -> bool {
    let is_wrong = |value: &str| {
        let number = value.parse().ok().filter(|number: &f64| number.is_finite());
        number.is_none().then_some(())
    };
    let wrong = values.find(text, COMBINATIONS, &str::to_string, is_wrong);
    text::single_variable(text).is_some() && wrong.is_none()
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
