//! Replaces each reused check with the checks it stands for.

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::certification::{Certification, list, strings};
use crate::document::join;
use crate::folder::Kind;
use crate::schema::{self, Node};
use crate::text::{self, Placeholder};

/// Expands the checks of an objective. Returns each one with the position, in the list, of the check
/// it comes from.
pub fn expand(certification: &Certification, checks: &[Value]) -> Vec<(usize, Value)> {
    let mut expanded = Vec::new();
    for (index, check) in checks.iter().enumerate() {
        let Some(id) = check["use"].as_str() else {
            expanded.push((index, check.clone()));
            continue;
        };
        let Some(reused) = certification.get(Kind::Check, id) else {
            continue;
        };
        let parameters = check["with"].as_object().cloned().unwrap_or_default();
        for check in list(&reused.value["checks"]) {
            expanded.push((index, fill(check, &parameters)));
        }
    }
    expanded
}

/// Parameters that are missing or not declared when a check is reused.
pub fn mismatched_parameters(certification: &Certification, check: &Value) -> Vec<String> {
    let Some(reused) = check["use"]
        .as_str()
        .and_then(|id| certification.get(Kind::Check, id))
    else {
        return Vec::new();
    };
    let declared: BTreeSet<&str> = strings(&reused.value["parameters"]).collect();
    let given = check["with"].as_object();
    let given: BTreeSet<&str> = given
        .into_iter()
        .flat_map(Map::keys)
        .map(String::as_str)
        .collect();
    declared
        .symmetric_difference(&given)
        .map(|name| name.to_string())
        .collect()
}

fn fill(check: &Value, parameters: &Map<String, Value>) -> Value {
    let mut expressions = BTreeSet::new();
    schema::visit(Node::check(), check, &mut |pointer, _, nodes| {
        if schema::keyword(nodes, "x-regex").is_some() {
            expressions.insert(pointer.to_string());
        }
    });
    let mut filled = fill_value(check, "", parameters, &expressions);
    if check["kind"] == "script" {
        filled["parameters"] = Value::Object(parameters.clone());
    }
    filled
}

fn fill_value(
    value: &Value,
    pointer: &str,
    parameters: &Map<String, Value>,
    expressions: &BTreeSet<String>,
) -> Value {
    match value {
        Value::String(text) => {
            // A value that is only a parameter keeps the type of the parameter.
            if let Some((Placeholder::Parameter(name), whole)) = text::placeholders(text).next()
                && whole == text
                && !expressions.contains(pointer)
            {
                return parameters.get(name).unwrap_or(value).clone();
            }
            let filled = text::replace(text, |placeholder| match placeholder {
                Placeholder::Parameter(name) => {
                    let text = match parameters.get(name)? {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    };
                    Some(match expressions.contains(pointer) {
                        true => text::escape_expression(&text),
                        false => text,
                    })
                }
                _ => None,
            });
            Value::String(filled)
        }
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                fill_value(
                    item,
                    &join(pointer, &index.to_string()),
                    parameters,
                    expressions,
                )
            })
            .collect(),
        Value::Object(entries) => entries
            .iter()
            .map(|(key, value)| {
                let filled = fill_value(value, &join(pointer, key), parameters, expressions);
                (key.clone(), filled)
            })
            .collect::<Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}
