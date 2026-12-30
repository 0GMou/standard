//! Writes the reference of the format from the schemas and the list of problems, so that it cannot
//! say something different.

use std::fmt::Write;

use serde_json::Value;

use crate::certification::strings;
use crate::diagnostic::{Code, Language, Severity};
use crate::structure::{self, Node, keyword, plain};

/// Order in which an author needs the files.
const FILES: [&str; 12] = [
    "certification",
    "lesson",
    "questions",
    "exercise",
    "scenario",
    "variables",
    "lab",
    "image",
    "check",
    "exam",
    "catalog",
    "index",
];

pub fn write() -> String {
    let mut text = String::from(
        "# Reference\n\n\
         <!-- Generated with `validator reference`. Change the schemas instead. -->\n\n\
         Keys of each file, and problems that the validator reports. \
         The meaning of the format is in [format.md](format.md).\n",
    );
    for name in FILES {
        section(&mut text, structure::root(name), 2);
        definitions(&mut text, name);
    }
    text.push_str("\n## Steps and checks\n");
    definitions(&mut text, "common");
    problems(&mut text);
    text
}

/// Definitions that deserve their own section have a title.
fn definitions(text: &mut String, name: &str) {
    let root = structure::root(name);
    let mut names: Vec<_> = root.schema["$defs"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, schema)| schema.get("title").is_some() || schema["oneOf"].is_array())
        .map(|(name, _)| name)
        .filter(|name| *name != "checkKind")
        .collect();
    names.sort_by_key(|name| (*name != "step", *name != "checkUse", name.to_string()));
    for name in names {
        section(text, root.resolve(&format!("#/$defs/{name}")), 3);
    }
}

fn section(text: &mut String, node: Node, level: usize) {
    let title = node.schema["title"].as_str().unwrap_or("Step");
    let title = match level {
        2 => format!("`{title}`"),
        _ => title.to_string(),
    };
    let _ = writeln!(text, "\n{} {title}\n", "#".repeat(level));
    if let Some(description) = node.schema["description"].as_str() {
        let _ = writeln!(text, "{description}\n");
    }
    let mut rows = Vec::new();
    collect(node, "", &mut rows);
    if !rows.is_empty() {
        text.push_str("| Key | Value | Default | Meaning |\n| --- | --- | --- | --- |\n");
        for [key, value, default, meaning] in rows {
            let _ = writeln!(text, "| `{key}` | {value} | {default} | {meaning} |");
        }
    }
}

/// The titles of the tables that have their own section.
fn apart() -> impl Iterator<Item = &'static str> {
    let names = FILES.into_iter().chain(["common"]);
    let tables = names.flat_map(|name| structure::root(name).schema["$defs"].as_object());
    tables
        .flatten()
        .filter_map(|(_, one)| one["title"].as_str())
}

/// One row per key, following the tables inside.
fn collect(node: Node, prefix: &str, rows: &mut Vec<[String; 4]>) {
    let required: Vec<_> = strings(&node.schema["required"]).collect();
    for (key, schema) in node.schema["properties"].as_object().into_iter().flatten() {
        if !schema.is_object() {
            // Its value is what makes it this table and not another one, which is in its title.
            let title = node.schema["title"].as_str().unwrap_or_default();
            if let Some(value) = title.split('`').nth(1) {
                let kind = format!("`{value}`");
                let meaning = "Says which of them it is.".to_string();
                rows.push([format!("{prefix}{key}"), kind, "required".into(), meaning]);
            }
            continue;
        }
        let nodes = node.child(schema).applicable(&Value::Null);
        let get = |name: &str| keyword(&nodes, name);
        let path = format!("{prefix}{key}");
        let default = match get("default") {
            _ if required.contains(&key.as_str()) => "required".to_string(),
            Some(Value::Array(items)) if items.is_empty() => String::new(),
            Some(Value::Object(entries)) if entries.is_empty() => String::new(),
            Some(value) => format!("`{}`", plain(value)),
            None => String::new(),
        };
        let mut meaning = get("description").map(plain).unwrap_or_default();
        if let Some(limits) = limits(&nodes) {
            let _ = write!(meaning, " {limits}");
        }
        match get("x-text").and_then(Value::as_str) {
            Some("name") => meaning.push_str(" Translatable, when it is more than a name."),
            Some(_) => meaning.push_str(" Translatable."),
            None => {}
        }
        if let Some(system) = get("x-os") {
            let _ = write!(meaning, " Only for `{}` machines.", plain(system));
        }
        if let Some(since) = get("x-since") {
            let _ = write!(meaning, " Since version {}.", plain(since));
        }
        rows.push([
            path.clone(),
            value(&nodes),
            default,
            meaning.replace('|', "\\|"),
        ]);

        let is_table = |node: &&Node| {
            let title = node.schema["title"].as_str();
            let is_apart = title.is_some_and(|title| apart().any(|other| other == title));
            node.schema["properties"].is_object() && !is_apart
        };
        if let Some(table) = nodes.iter().find(is_table) {
            collect(*table, &format!("{path}."), rows);
        }
        if let Some(items) = get("items") {
            let owner = nodes.iter().find(|node| node.schema.get("items").is_some());
            let nodes = owner.unwrap_or(&node).child(items).applicable(&Value::Null);
            if let Some(table) = nodes.iter().find(is_table)
                && !table.schema["oneOf"].is_array()
                && !table.schema["allOf"].is_array()
            {
                collect(*table, &format!("{path}[]."), rows);
            }
        }
    }
}

/// How much a value admits, when it is more than what anyone would write by accident.
fn limits(nodes: &[Node]) -> Option<String> {
    let get = |name: &str| keyword(nodes, name);
    if let Some(range) = get("x-range").and_then(Value::as_array) {
        return Some(format!("From {} to {}.", range[0], range[1]));
    }
    if let Some(most) = get("maximum") {
        return Some(match get("minimum") {
            Some(least) => format!("From {least} to {most}."),
            None => format!("Up to {most}."),
        });
    }
    // The limit of a reference is that of the name of what it leads to.
    if let Some(most) = get("maxLength")
        && get("x-ref").is_none()
    {
        return Some(format!("Up to {most} characters."));
    }
    let most = get("maxItems").or_else(|| get("maxProperties"))?;
    Some(format!("Up to {most} items."))
}

fn value(nodes: &[Node]) -> String {
    let get = |name: &str| keyword(nodes, name);
    if let Some(options) = get("enum") {
        let options = options.as_array().into_iter().flatten();
        return options
            .map(|option| format!("`{}`", plain(option)))
            .collect::<Vec<_>>()
            .join(", ");
    }
    if let Some(only) = get("const") {
        return format!("`{}`", plain(only));
    }
    if let Some(kind) = get("x-text") {
        let list = get("type").is_some_and(|kind| kind == "array");
        let kind = if kind == "markdown" {
            "Markdown"
        } else {
            "text"
        };
        return if list {
            format!("list of {kind}")
        } else {
            kind.to_string()
        };
    }
    if let Some(target) = get("x-ref") {
        return format!("reference to {}", plain(target));
    }
    match get("type") {
        Some(Value::String(kind)) => match kind.as_str() {
            "array" => "list".to_string(),
            "object" => "table".to_string(),
            other => other.to_string(),
        },
        Some(kinds) => strings(kinds).collect::<Vec<_>>().join(" or "),
        None if get("x-range").is_some() => "integer or variable".to_string(),
        None => unreachable!("every key says what it admits"),
    }
}

fn problems(text: &mut String) {
    for (severity, title) in [(Severity::Error, "Errors"), (Severity::Warning, "Warnings")] {
        let _ = writeln!(text, "\n## {title}\n\n| Code | Message |\n| --- | --- |");
        for code in Code::ALL.iter().filter(|code| code.severity() == severity) {
            let message = code
                .template(Language::English)
                .replace("`{}`", "…")
                .replace("{}", "…");
            let _ = writeln!(text, "| `{}` | {message} |", code.name());
        }
    }
}
