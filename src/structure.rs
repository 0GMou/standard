//! The JSON Schemas are the only definition of the structure. Besides validating, they say which
//! values have a default, which are visible text and which refer to other files.

use std::sync::LazyLock;

use schema::{Fault, Pointer, Schemas};
pub use schema::{entry, item, keyword};
use serde_json::Value;

use crate::diagnostic::{Code, Diagnostics};
use crate::document::Document;

macro_rules! schemas {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_str!(concat!("../schemas/", $name, ".schema.json")))),*]
    };
}

static SCHEMAS: LazyLock<Schemas> = LazyLock::new(|| {
    let schemas = schemas![
        "common",
        "certification",
        "lesson",
        "questions",
        "variables",
        "image",
        "lab",
        "scenario",
        "check",
        "exercise",
        "exam",
        "catalog",
        "index",
    ];
    Schemas::read(schemas).expect("embedded schemas")
});

pub type Node = schema::Node<'static>;

/// The schema of a kind of file.
pub fn root(name: &str) -> Node {
    SCHEMAS.root(name).expect("known schema")
}

/// The definition of a check, for the values that come from a reused one.
pub fn check() -> Node {
    root("common").resolve("#/$defs/checkKind")
}

/// Calls a function with every value, its pointer and the schemas that apply to it.
pub fn visit(root: Node, value: &Value, action: &mut dyn FnMut(&str, &Value, &[Node])) {
    fn walk(
        nodes: &[Node],
        pointer: &mut Pointer,
        value: &Value,
        action: &mut dyn FnMut(&str, &Value, &[Node]),
    ) {
        action(pointer, value, nodes);
        match value {
            Value::Object(entries) => {
                for (key, value) in entries {
                    let before = pointer.enter(key);
                    walk(&entry(nodes, key, value), pointer, value, action);
                    pointer.leave(before);
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter().enumerate() {
                    let before = pointer.enter(&index.to_string());
                    walk(&item(nodes, value), pointer, value, action);
                    pointer.leave(before);
                }
            }
            _ => {}
        }
    }
    let mut pointer = Pointer::default();
    walk(&root.applicable(value), &mut pointer, value, action);
}

/// Whether a table has only the keys that the standard says, and not names that the author chooses.
pub fn has_known_keys(nodes: &[Node]) -> bool {
    let mut nodes = nodes.iter();
    nodes.any(|node| node.schema["additionalProperties"] == false)
}

/// Takes away the keys that start with `x-` from the tables with known keys. They belong to the author
/// and their tools.
pub fn drop_own_keys(root: Node, value: &mut Value) {
    fn walk(nodes: &[Node], value: &mut Value) {
        match value {
            Value::Object(entries) => {
                if has_known_keys(nodes) {
                    entries.retain(|key, _| !key.starts_with("x-"));
                }
                for (key, value) in entries {
                    walk(&entry(nodes, key, value), value);
                }
            }
            Value::Array(items) => {
                for value in items {
                    walk(&item(nodes, value), value);
                }
            }
            _ => {}
        }
    }
    walk(&root.applicable(value), value);
}

/// Writes the default of every missing value.
pub fn apply_defaults(root: Node, value: &mut Value) {
    fn walk(nodes: &[Node], value: &mut Value) {
        match value {
            Value::Object(entries) => {
                let properties = nodes
                    .iter()
                    .filter_map(|node| Some((node, node.schema["properties"].as_object()?)))
                    .flat_map(|(node, entries)| entries.iter().map(move |entry| (node, entry)));
                for (node, (key, schema)) in properties {
                    if !entries.contains_key(key) && schema.is_object() {
                        let nodes = node.child(schema).applicable(&Value::Null);
                        if let Some(default) = keyword(&nodes, "default") {
                            entries.insert(key.clone(), default.clone());
                        }
                    }
                }
                for (key, value) in entries {
                    walk(&entry(nodes, key, value), value);
                }
            }
            Value::Array(items) => {
                for value in items {
                    walk(&item(nodes, value), value);
                }
            }
            _ => {}
        }
    }
    walk(&root.applicable(value), value);
}

/// Checks the structure of a file.
pub fn validate(name: &str, document: &Document, diagnostics: &mut Diagnostics) {
    look(
        root(name),
        &document.value,
        &mut |code, pointer, arguments| {
            if !diagnostics.are_enough() {
                let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
                diagnostics.push(document.diagnostic(code, pointer, &arguments));
            }
        },
    );
}

/// The problems of the structure of a value.
pub fn problems(name: &str, value: &Value) -> Vec<Problem> {
    found(root(name), value)
}

/// The place in a translation of something of the original: its lists of tables are tables by id.
pub fn by_ids(original: &Value, pointer: &str) -> String {
    let mut value = original;
    let mut result = String::new();
    for part in pointer.split('/').skip(1) {
        let next = match value {
            Value::Array(items) => part.parse().ok().and_then(|at: usize| items.get(at)),
            value => value.get(part),
        };
        let id = next
            .filter(|_| value.is_array())
            .and_then(|item| item["id"].as_str());
        result = format!("{result}/{}", id.unwrap_or(part));
        value = next.unwrap_or(&Value::Null);
    }
    result
}

/// Checks the structure of a check whose parameters have been replaced.
pub fn validate_check(value: &Value) -> Vec<Problem> {
    found(check(), value)
}

pub struct Problem {
    pub code: Code,
    pub pointer: String,
    pub arguments: Vec<String>,
}

impl Problem {
    pub fn refs(&self) -> Vec<&str> {
        self.arguments.iter().map(String::as_str).collect()
    }
}

/// A value as an author would write it, without the quotes of a text.
pub fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

fn shown(value: &Value) -> String {
    format!("`{}`", plain(value))
}

fn list(values: &[Value]) -> String {
    values.iter().map(shown).collect::<Vec<_>>().join(", ")
}

/// Where a value has the character with which the systems end a text, also in its keys.
fn null_characters(pointer: &mut Pointer, value: &Value, action: &mut dyn FnMut(&str)) {
    match value {
        Value::String(text) if text.contains('\0') => action(pointer),
        Value::Object(entries) => {
            for (key, value) in entries {
                let before = pointer.enter(key);
                match key.contains('\0') {
                    true => action(pointer),
                    false => null_characters(pointer, value, action),
                }
                pointer.leave(before);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                let before = pointer.enter(&index.to_string());
                null_characters(pointer, value, action);
                pointer.leave(before);
            }
        }
        _ => {}
    }
}

fn found(node: Node, value: &Value) -> Vec<Problem> {
    let mut problems = Vec::new();
    look(node, value, &mut |code, pointer, arguments| {
        let pointer = pointer.to_string();
        problems.push(Problem {
            code,
            pointer,
            arguments,
        });
    });
    problems
}

/// Calls a function with each problem of the structure of a value: its code, where it is and its arguments.
fn look(node: Node, value: &Value, action: &mut dyn FnMut(Code, &str, Vec<String>)) {
    null_characters(&mut Pointer::default(), value, &mut |pointer| {
        action(Code::NullCharacter, pointer, Vec::new());
    });
    node.check(value, &mut |pointer, value, fault| {
        let (code, arguments) = explain(pointer, value, fault);
        action(code, pointer, arguments);
    });
}

/// What an author is told of each fault.
fn explain(pointer: &str, value: &Value, fault: Fault) -> (Code, Vec<String>) {
    match fault {
        Fault::NotAllowed => {
            let key = pointer.rsplit('/').next().unwrap_or_default();
            (Code::UnknownKey, vec![key.to_string()])
        }
        Fault::Type(Value::Array(types)) => (Code::WrongType, vec![list(types)]),
        Fault::Type(single) => (Code::WrongType, vec![shown(single)]),
        Fault::Value(options) => (Code::InvalidValue, vec![shown(value), list(options)]),
        Fault::Missing(name) => (Code::MissingKey, vec![name.to_string()]),
        Fault::Pattern(schema) | Fault::LeftOut(schema) => (
            Code::InvalidFormat,
            vec![shown(value), shown(&schema["x-example"])],
        ),
        Fault::Date => (
            Code::InvalidFormat,
            vec![shown(value), "`2027-01-15`".to_string()],
        ),
        Fault::Limit(what, relation, limit) => {
            let text = format!("{what} {relation} {limit}");
            (Code::OutOfRange, vec![text.trim_start().to_string()])
        }
        Fault::Repeated => (Code::DuplicateValue, Vec::new()),
        Fault::Options(right, schema) => explain_options(value, right, schema),
    }
}

/// None of the alternatives, or more than one when only one is possible.
fn explain_options(value: &Value, right: usize, schema: &Value) -> (Code, Vec<String>) {
    // Keys that they offer, when each one is a required key.
    let options = ["anyOf", "oneOf"]
        .iter()
        .filter_map(|name| schema[*name].as_array());
    let keys = options
        .flatten()
        .filter_map(|option| option["required"][0].as_str());
    let keys: Vec<_> = keys.map(|key| format!("`{key}`")).collect();
    match schema["x-range"].as_array() {
        Some(range) if value.is_i64() => {
            let range = format!("{} - {}", range[0], range[1]);
            (Code::OutOfRange, vec![range])
        }
        _ if keys.is_empty() => {
            let expected = "`integer`, `{{var.name}}`".to_string();
            (Code::WrongType, vec![expected])
        }
        _ if right > 1 => (Code::ConflictingKeys, vec![keys.join(", ")]),
        _ => (Code::MissingChoice, vec![keys.join(", ")]),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Whether a table has texts of its own, without entering its lists of tables.
    fn has_texts(node: Node, seen: &mut BTreeSet<String>) -> bool {
        let nodes = branches(node);
        nodes.iter().any(|node| node.schema.get("x-text").is_some())
            || nodes
                .iter()
                .filter_map(|node| Some((node, node.schema["properties"].as_object()?)))
                .flat_map(|(node, entries)| entries.values().map(|schema| node.child(schema)))
                .any(|node| seen.insert(format!("{:p}", node.schema)) && has_texts(node, seen))
    }

    /// Every schema that could apply, whatever the value is.
    fn branches(node: Node) -> Vec<Node> {
        let mut nodes = vec![node];
        if let Some(reference) = node.schema["$ref"].as_str() {
            nodes.extend(branches(node.resolve(reference)));
        }
        let options = node.schema["allOf"].as_array().into_iter().flatten();
        let conditions = ["then", "else"]
            .iter()
            .filter_map(|key| node.schema.get(key));
        for schema in options.chain(conditions) {
            nodes.extend(branches(node.child(schema)));
        }
        nodes
    }

    /// Whoever writes a value with another form is told an example of the right one.
    #[test]
    fn every_pattern_has_an_example_that_it_admits() {
        fn walk(node: Node, schema: &'static Value, wrong: &mut Vec<String>) {
            if schema["pattern"].is_string() {
                let example = &schema["x-example"];
                if !example.is_string() || !node.child(schema).admits(example) {
                    wrong.push(schema["pattern"].to_string());
                }
            }
            match schema {
                Value::Object(entries) => entries.values().for_each(|one| walk(node, one, wrong)),
                Value::Array(items) => items.iter().for_each(|one| walk(node, one, wrong)),
                _ => {}
            }
        }
        let mut wrong = Vec::new();
        for name in SCHEMAS.names() {
            let root = root(name);
            walk(root, root.schema, &mut wrong);
        }
        assert_eq!(wrong, Vec::<String>::new());
    }

    /// A translation finds the tables of a list by id, so those with texts need one.
    #[test]
    fn lists_of_tables_with_texts_have_ids() {
        fn walk(node: Node, value: &'static Value, wrong: &mut Vec<String>) {
            match value {
                Value::Object(entries) => {
                    if let Some(items) = entries.get("items").filter(|items| items.is_object()) {
                        let nodes = branches(node.child(items));
                        let is_table = nodes.iter().any(|n| n.schema["properties"].is_object());
                        let has_id = nodes
                            .iter()
                            .any(|n| n.schema["properties"].get("id").is_some());
                        if is_table && !has_id && has_texts(node.child(items), &mut BTreeSet::new())
                        {
                            wrong.push(items.to_string());
                        }
                    }
                    entries.values().for_each(|value| walk(node, value, wrong));
                }
                Value::Array(items) => items.iter().for_each(|value| walk(node, value, wrong)),
                _ => {}
            }
        }
        let mut wrong = Vec::new();
        for name in SCHEMAS.names() {
            let root = root(name);
            walk(root, root.schema, &mut wrong);
        }
        assert_eq!(wrong, Vec::<String>::new());
    }
}
