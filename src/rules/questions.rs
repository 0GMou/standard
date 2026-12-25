//! Questions: that their answers exist, and that they can be answered.

use serde_json::Value;

use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;
use crate::schema::plain;
use crate::text;

pub fn check(
    certification: &Certification,
    document: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (index, question) in list(&document.value["questions"]).iter().enumerate() {
        let mut report = |code, key: &str, arguments: &[&str]| {
            let pointer = format!("/questions/{index}/{key}");
            diagnostics.push(document.diagnostic(code, &pointer, arguments));
        };
        answers(question, &mut report);
        match question["kind"].as_str().unwrap_or_default() {
            "number" => {
                let value = question["value"].as_str();
                if let Some(value) =
                    value.filter(|value| !is_number(certification, document, value))
                {
                    report(Code::NotANumber, "value", &[value]);
                }
            }
            "gaps" => gaps(question, &mut report),
            "hotspot" => areas(question, &mut report),
            _ => {}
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
fn is_number(certification: &Certification, document: &Document, text: &str) -> bool {
    let Some(name) = text::single_variable(text) else {
        return false;
    };
    let mut groups = strings(&document.value["variables"]);
    let variable =
        groups.find_map(|group| certification.get(Kind::Variables, group)?.value.get(name));
    let is_number = |value: &Value| plain(value).parse::<f64>().is_ok();
    match variable {
        // It is told with the rest of the variables.
        None => true,
        Some(variable) => match variable["type"].as_str().unwrap_or_default() {
            "integer" => true,
            "choice" => list(&variable["values"]).iter().all(is_number),
            "lookup" => variable["values"]
                .as_object()
                .is_some_and(|values| values.values().all(is_number)),
            _ => false,
        },
    }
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
