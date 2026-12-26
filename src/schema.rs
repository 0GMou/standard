//! The JSON Schemas are the only definition of the structure. Besides validating, they say which
//! values have a default, which are visible text and which refer to other files.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use jsonschema::error::ValidationErrorKind;
use jsonschema::{Retrieve, Uri, ValidationError, Validator};
use serde_json::Value;

use crate::diagnostic::{Code, Diagnostic};
use crate::document::{Document, join};

macro_rules! schemas {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_str!(concat!("../schemas/", $name, ".schema.json")))),*]
    };
}

const BASE: &str = "schema:///";
const EXTENSION: &str = ".schema.json";

static SCHEMAS: LazyLock<BTreeMap<&str, Value>> = LazyLock::new(|| {
    schemas![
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
    ]
    .into_iter()
    .map(|(name, text)| (name, serde_json::from_str(text).expect("embedded schema")))
    .collect()
});

static VALIDATORS: LazyLock<BTreeMap<&str, Validator>> = LazyLock::new(|| {
    SCHEMAS
        .iter()
        .map(|(name, schema)| (*name, compile(name, schema)))
        .collect()
});

/// Validates one check after replacing its parameters.
static CHECK_VALIDATOR: LazyLock<Validator> =
    LazyLock::new(|| compile("common", SCHEMAS["common"].pointer(CHECK_KIND).unwrap()));

const CHECK_KIND: &str = "/$defs/checkKind";

struct Embedded;

impl Retrieve for Embedded {
    fn retrieve(
        &self,
        uri: &Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        let name = uri.path().as_str().trim_start_matches('/');
        SCHEMAS
            .get(name.trim_end_matches(EXTENSION))
            .cloned()
            .ok_or_else(|| format!("unknown schema {uri}").into())
    }
}

fn compile(name: &str, schema: &Value) -> Validator {
    // A fragment of a file keeps its local references through the file that contains it.
    let schema = if schema.get("$schema").is_some() {
        schema.clone()
    } else {
        serde_json::json!({ "$ref": format!("{name}{EXTENSION}#{CHECK_KIND}") })
    };
    jsonschema::options()
        .with_base_uri(format!("{BASE}root/{name}"))
        .with_retriever(Embedded)
        .build(&with_absolute_references(name, schema))
        .expect("valid schema")
}

/// References are relative to the file that contains them, not to the identifier of the validator.
fn with_absolute_references(name: &str, mut schema: Value) -> Value {
    fn walk(name: &str, value: &mut Value) {
        match value {
            Value::Object(entries) => {
                for (key, value) in entries {
                    match value {
                        Value::String(target) if key == "$ref" => {
                            let (file, fragment) = target.split_once('#').unwrap();
                            let file = match file {
                                "" => format!("{name}{EXTENSION}"),
                                file => file.to_string(),
                            };
                            *target = format!("{BASE}{file}#{fragment}");
                        }
                        value => walk(name, value),
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| walk(name, item)),
            _ => {}
        }
    }
    walk(name, &mut schema);
    schema
}

/// A schema and the file it is in, needed to resolve its references.
#[derive(Clone, Copy)]
pub struct Node {
    file: &'static str,
    pub schema: &'static Value,
}

impl Node {
    pub fn root(name: &str) -> Self {
        let (file, schema) = SCHEMAS.get_key_value(name).expect("known schema");
        Node { file, schema }
    }

    /// The definition of a check, for the values that come from a reused one.
    pub fn check() -> Self {
        Node {
            file: "common",
            schema: SCHEMAS["common"].pointer(CHECK_KIND).unwrap(),
        }
    }

    pub fn resolve(self, reference: &str) -> Self {
        let (file, pointer) = reference.split_once('#').expect("reference with fragment");
        let root = match file.trim_end_matches(EXTENSION) {
            "" => Node::root(self.file),
            name => Node::root(name),
        };
        Node {
            file: root.file,
            schema: root.schema.pointer(pointer).expect("known definition"),
        }
    }

    /// Another schema of the same file.
    pub fn child(self, schema: &'static Value) -> Self {
        Node { schema, ..self }
    }

    /// Every schema that applies to a value, following references and conditions.
    pub fn applicable(self, value: &Value) -> Vec<Node> {
        let mut nodes = Vec::new();
        self.collect(value, &mut nodes);
        nodes
    }

    fn collect(self, value: &Value, nodes: &mut Vec<Node>) {
        nodes.push(self);
        if let Some(reference) = self.schema["$ref"].as_str() {
            self.resolve(reference).collect(value, nodes);
        }
        for schema in self.schema["allOf"].as_array().into_iter().flatten() {
            self.child(schema).collect(value, nodes);
        }
        if let Some(condition) = self.schema.get("if") {
            let branch = if meets(condition, value) {
                "then"
            } else {
                "else"
            };
            if let Some(schema) = self.schema.get(branch) {
                self.child(schema).collect(value, nodes);
            }
        }
    }
}

/// Evaluates the conditions that the schemas use: required keys and constant properties.
fn meets(condition: &Value, value: &Value) -> bool {
    let required = condition["required"].as_array().into_iter().flatten();
    let constants = condition["properties"].as_object().into_iter().flatten();
    required
        .filter_map(Value::as_str)
        .all(|key| value.get(key).is_some())
        && constants
            .filter_map(|(key, schema)| Some((value.get(key)?, schema.get("const")?)))
            .all(|(actual, expected)| actual == expected)
}

/// Value of a keyword in any of the schemas that apply.
pub fn keyword(nodes: &[Node], name: &str) -> Option<&'static Value> {
    nodes.iter().find_map(|node| node.schema.get(name))
}

/// Schemas of an entry of an object.
pub fn entry(nodes: &[Node], key: &str, value: &Value) -> Vec<Node> {
    nodes
        .iter()
        .filter_map(|node| {
            let declared = node.schema["properties"].get(key);
            let schema = declared.or_else(|| node.schema.get("additionalProperties"))?;
            schema.is_object().then(|| node.child(schema))
        })
        .flat_map(|node| node.applicable(value))
        .collect()
}

/// Schemas of an item of a list.
pub fn item(nodes: &[Node], value: &Value) -> Vec<Node> {
    nodes
        .iter()
        .filter_map(|node| Some(node.child(node.schema.get("items")?)))
        .flat_map(|node| node.applicable(value))
        .collect()
}

/// Calls a function with every value, its pointer and the schemas that apply to it.
pub fn visit(root: Node, value: &Value, action: &mut dyn FnMut(&str, &Value, &[Node])) {
    fn walk(
        nodes: &[Node],
        pointer: &str,
        value: &Value,
        action: &mut dyn FnMut(&str, &Value, &[Node]),
    ) {
        action(pointer, value, nodes);
        match value {
            Value::Object(entries) => {
                for (key, value) in entries {
                    walk(
                        &entry(nodes, key, value),
                        &join(pointer, key),
                        value,
                        action,
                    );
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter().enumerate() {
                    let pointer = join(pointer, &index.to_string());
                    walk(&item(nodes, value), &pointer, value, action);
                }
            }
            _ => {}
        }
    }
    walk(&root.applicable(value), "", value, action);
}

/// Takes away the keys that start with `x-` from the tables with known keys. They belong to the author
/// and their tools. Returns their pointers.
pub fn drop_own_keys(root: Node, value: &mut Value) -> Vec<String> {
    fn walk(nodes: &[Node], pointer: &str, value: &mut Value, dropped: &mut Vec<String>) {
        match value {
            Value::Object(entries) => {
                let is_closed = |node: &Node| node.schema["additionalProperties"] == false;
                if nodes.iter().any(is_closed) {
                    entries.retain(|key, _| {
                        let is_own = key.starts_with("x-");
                        dropped.extend(is_own.then(|| join(pointer, key)));
                        !is_own
                    });
                }
                for (key, value) in entries {
                    walk(
                        &entry(nodes, key, value),
                        &join(pointer, key),
                        value,
                        dropped,
                    );
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter_mut().enumerate() {
                    let pointer = join(pointer, &index.to_string());
                    walk(&item(nodes, value), &pointer, value, dropped);
                }
            }
            _ => {}
        }
    }
    let mut dropped = Vec::new();
    walk(&root.applicable(value), "", value, &mut dropped);
    dropped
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
pub fn validate(name: &str, document: &Document) -> Vec<Diagnostic> {
    problems(name, &document.value)
        .into_iter()
        .map(|problem| document.diagnostic(problem.code, &problem.pointer, &problem.refs()))
        .collect()
}

/// The problems of the structure of a value.
pub fn problems(name: &str, value: &Value) -> Vec<Problem> {
    diagnose(&VALIDATORS[name], Node::root(name), value)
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
    diagnose(&CHECK_VALIDATOR, Node::check(), value)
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

fn diagnose(validator: &Validator, root: Node, value: &Value) -> Vec<Problem> {
    validator
        .iter_errors(value)
        .flat_map(|error| translate(root, &error))
        .collect()
}

/// Turns an error of the JSON Schema library into problems of the standard.
fn translate(root: Node, error: &ValidationError) -> Vec<Problem> {
    let pointer = error.instance_path().as_str().to_string();
    let shown = |value: &Value| format!("`{}`", plain(value));
    let problem = |code, pointer: &str, arguments: &[String]| {
        vec![Problem {
            code,
            pointer: pointer.to_string(),
            arguments: arguments.to_vec(),
        }]
    };
    let limit = |text: String| problem(Code::OutOfRange, &pointer, &[text]);
    match error.kind() {
        ValidationErrorKind::Required { property } => {
            let name = property.as_str().unwrap_or_default().to_string();
            problem(Code::MissingKey, &pointer, &[name])
        }
        ValidationErrorKind::AdditionalProperties { unexpected } => unexpected
            .iter()
            .flat_map(|key| {
                problem(
                    Code::UnknownKey,
                    &join(&pointer, key),
                    std::slice::from_ref(key),
                )
            })
            .collect(),
        ValidationErrorKind::FalseSchema => {
            let key = pointer.rsplit('/').next().unwrap_or_default().to_string();
            problem(Code::UnknownKey, &pointer, &[key])
        }
        ValidationErrorKind::Enum { options } => {
            let options = options.as_array().into_iter().flatten();
            let options = options.map(shown).collect::<Vec<_>>().join(", ");
            problem(
                Code::InvalidValue,
                &pointer,
                &[shown(error.instance()), options],
            )
        }
        ValidationErrorKind::Pattern { pattern } => problem(
            Code::InvalidFormat,
            &pointer,
            &[shown(error.instance()), pattern.clone()],
        ),
        ValidationErrorKind::PropertyNames { error } => translate(root, error)
            .into_iter()
            .flat_map(|inner| {
                let name = error.instance().as_str().unwrap_or_default();
                problem(inner.code, &join(&pointer, name), &inner.arguments)
            })
            .collect(),
        ValidationErrorKind::Type { .. } => {
            let expected = schema_of(root, error).map(|schema| match &schema["type"] {
                Value::Array(types) => types.iter().map(shown).collect::<Vec<_>>().join(", "),
                single => shown(single),
            });
            problem(Code::WrongType, &pointer, &[expected.unwrap_or_default()])
        }
        ValidationErrorKind::MinLength { limit: n } => limit(format!("length >= {n}")),
        ValidationErrorKind::MaxLength { limit: n } => limit(format!("length <= {n}")),
        ValidationErrorKind::MinItems { limit: n } => limit(format!("items >= {n}")),
        ValidationErrorKind::MaxItems { limit: n } => limit(format!("items <= {n}")),
        ValidationErrorKind::MinProperties { limit: n } => limit(format!("items >= {n}")),
        ValidationErrorKind::MaxProperties { limit: n } => limit(format!("items <= {n}")),
        ValidationErrorKind::Minimum { limit: n } => limit(format!(">= {n}")),
        ValidationErrorKind::Maximum { limit: n } => limit(format!("<= {n}")),
        ValidationErrorKind::ExclusiveMinimum { limit: n } => limit(format!("> {n}")),
        ValidationErrorKind::UniqueItems => problem(Code::DuplicateValue, &pointer, &[]),
        kind @ (ValidationErrorKind::AnyOf { .. }
        | ValidationErrorKind::OneOfNotValid { .. }
        | ValidationErrorKind::OneOfMultipleValid { .. }) => {
            let keys = alternatives(root, error);
            let range = schema_of(root, error).map(|schema| &schema["x-range"]);
            if let Some(Value::Array(range)) = range
                && error.instance().is_i64()
            {
                limit(format!("{} - {}", range[0], range[1]))
            } else if keys.is_empty() {
                let expected = "`integer`, `{{var.name}}`".to_string();
                problem(Code::WrongType, &pointer, &[expected])
            } else if matches!(kind, ValidationErrorKind::OneOfMultipleValid { .. }) {
                problem(Code::ConflictingKeys, &pointer, &[keys.join(", ")])
            } else {
                problem(Code::MissingChoice, &pointer, &[keys.join(", ")])
            }
        }
        // The schemas use no other keyword.
        _ => problem(
            Code::InvalidFormat,
            &pointer,
            &[shown(error.instance()), error.to_string()],
        ),
    }
}

/// A value as an author would write it, without the quotes of a text.
pub fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

/// Schema that contains the keyword that failed.
fn schema_of(root: Node, error: &ValidationError) -> Option<&'static Value> {
    let path = error.evaluation_path().as_str().to_string();
    let mut node = root;
    let mut segments: Vec<&str> = path.split('/').skip(1).collect();
    segments.pop();
    for segment in segments {
        // The validators start with a reference when they check a fragment.
        node = match (segment, node.schema.get("$ref").and_then(Value::as_str)) {
            ("$ref", Some(reference)) => node.resolve(reference),
            ("$ref", None) => node,
            (segment, _) => {
                let segment = segment.replace("~1", "/").replace("~0", "~");
                let next = match node.schema {
                    Value::Array(items) => items.get(segment.parse::<usize>().ok()?)?,
                    schema => schema.get(&segment)?,
                };
                node.child(next)
            }
        };
    }
    Some(node.schema)
}

/// Keys that an `anyOf` or `oneOf` offers, when each alternative is a required key.
fn alternatives(root: Node, error: &ValidationError) -> Vec<String> {
    let Some(schema) = schema_of(root, error) else {
        return Vec::new();
    };
    ["anyOf", "oneOf"]
        .iter()
        .filter_map(|name| schema.get(name)?.as_array())
        .flatten()
        .filter_map(|option| option["required"][0].as_str())
        .map(|key| format!("`{key}`"))
        .collect()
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
        for name in SCHEMAS.keys() {
            let root = Node::root(name);
            walk(root, root.schema, &mut wrong);
        }
        assert_eq!(wrong, Vec::<String>::new());
    }
}
