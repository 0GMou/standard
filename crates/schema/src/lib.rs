//! Checks JSON values against JSON Schemas, and says which schemas apply to each part of a value.
//!
//! It follows <https://json-schema.org/draft/2020-12>, with only the keywords of [`KEYWORDS`]. One that it
//! does not know is an error when the schemas are read, because ignoring it would let everything pass.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::Deref;

use regex::Regex;
use serde_json::{Number, Value};

/// How the value of a keyword has to be read.
#[derive(Clone, Copy, PartialEq)]
enum Inside {
    /// A schema, or a list of them.
    Schemas,
    /// Schemas by name.
    Names,
    /// Something that is not a schema.
    Other,
}

const KEYWORDS: [(&str, Inside); 36] = [
    ("$defs", Inside::Names),
    ("$ref", Inside::Other),
    ("$schema", Inside::Other),
    ("additionalProperties", Inside::Schemas),
    ("allOf", Inside::Schemas),
    ("anyOf", Inside::Schemas),
    ("const", Inside::Other),
    ("default", Inside::Other),
    ("dependentRequired", Inside::Other),
    ("description", Inside::Other),
    ("else", Inside::Schemas),
    ("enum", Inside::Other),
    ("exclusiveMaximum", Inside::Other),
    ("exclusiveMinimum", Inside::Other),
    ("format", Inside::Other),
    ("if", Inside::Schemas),
    ("items", Inside::Schemas),
    ("maxItems", Inside::Other),
    ("maxLength", Inside::Other),
    ("maxProperties", Inside::Other),
    ("maximum", Inside::Other),
    ("minItems", Inside::Other),
    ("minLength", Inside::Other),
    ("minProperties", Inside::Other),
    ("minimum", Inside::Other),
    ("not", Inside::Schemas),
    ("oneOf", Inside::Schemas),
    ("pattern", Inside::Other),
    ("properties", Inside::Names),
    ("propertyNames", Inside::Schemas),
    ("required", Inside::Other),
    ("then", Inside::Schemas),
    ("title", Inside::Other),
    ("type", Inside::Other),
    ("uniqueItems", Inside::Other),
    // Those that begin like this are notes for who uses the schemas.
    ("x-", Inside::Other),
];

/// A schema that cannot be used, and why.
#[derive(Debug)]
pub struct Unusable(String);

impl fmt::Display for Unusable {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Unusable {}

/// Several files with schemas, which can refer to each other as `name.schema.json#/pointer`.
pub struct Schemas {
    files: BTreeMap<String, Value>,
    /// The expressions of every `pattern`.
    patterns: BTreeMap<String, Regex>,
}

const EXTENSION: &str = ".schema.json";

impl Schemas {
    /// Each file with its name, without extension, and its text.
    pub fn read<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, Unusable> {
        let mut schemas = Schemas {
            files: BTreeMap::new(),
            patterns: BTreeMap::new(),
        };
        for (name, text) in files {
            let fails = |detail: String| Unusable(format!("{name}: {detail}"));
            let schema = serde_json::from_str(text).map_err(|error| fails(error.to_string()))?;
            schemas.prepare(&schema).map_err(fails)?;
            schemas.files.insert(name.to_string(), schema);
        }
        Ok(schemas)
    }

    fn prepare(&mut self, schema: &Value) -> Result<(), String> {
        let entries = match schema {
            Value::Object(entries) => entries,
            Value::Array(schemas) => return schemas.iter().try_for_each(|one| self.prepare(one)),
            _ => return Ok(()),
        };
        for (keyword, value) in entries {
            let is_it = |known: &&(&str, Inside)| match known.0 {
                "x-" => keyword.starts_with("x-"),
                known => known == keyword,
            };
            let known = KEYWORDS.iter().find(is_it);
            match known.ok_or_else(|| format!("unknown keyword {keyword}"))?.1 {
                Inside::Schemas => self.prepare(value)?,
                Inside::Names => {
                    let mut schemas = value.as_object().into_iter().flatten();
                    schemas.try_for_each(|(_, schema)| self.prepare(schema))?;
                }
                Inside::Other => {}
            }
            if let ("pattern", Some(pattern)) = (keyword.as_str(), value.as_str()) {
                let expression = Regex::new(pattern).map_err(|error| error.to_string())?;
                self.patterns.insert(pattern.to_string(), expression);
            }
        }
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// The schema of a whole file.
    pub fn root(&self, name: &str) -> Option<Node<'_>> {
        let (file, schema) = self.files.get_key_value(name)?;
        Some(Node {
            schemas: self,
            file,
            schema,
        })
    }
}

/// A schema and the file it is in, needed to resolve its references.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    schemas: &'a Schemas,
    file: &'a str,
    pub schema: &'a Value,
}

impl<'a> Node<'a> {
    /// The schema to which a reference of this one leads.
    pub fn resolve(self, reference: &str) -> Self {
        let (file, pointer) = reference.split_once('#').expect("reference with fragment");
        let file = match file.trim_end_matches(EXTENSION) {
            "" => self.file,
            name => name,
        };
        let root = self.schemas.root(file).expect("known file");
        root.child(root.schema.pointer(pointer).expect("known definition"))
    }

    /// Another schema of the same file.
    pub fn child(self, schema: &'a Value) -> Self {
        Node { schema, ..self }
    }

    /// Every schema that applies to a value, following references and conditions.
    pub fn applicable(self, value: &Value) -> Vec<Node<'a>> {
        let mut nodes = Vec::new();
        self.collect(value, &mut nodes);
        nodes
    }

    fn collect(self, value: &Value, nodes: &mut Vec<Node<'a>>) {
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

    /// Calls a function with everything in which a value is not as the schema asks: the pointer of the
    /// part, the part and what is wrong with it.
    pub fn check(self, value: &Value, action: &mut dyn FnMut(&str, &Value, Fault)) {
        let pointer = Pointer::default();
        Review { action, pointer }.look(self, value);
    }

    pub fn admits(self, value: &Value) -> bool {
        let mut is_right = true;
        self.check(value, &mut |_, _, _| is_right = false);
        is_right
    }
}

/// What is wrong with a value.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault<'a> {
    /// The schema has no place for it.
    NotAllowed,
    /// It is not of the only type, or of any of the list.
    Type(&'a Value),
    /// It is none of these.
    Value(&'a [Value]),
    Missing(&'a str),
    /// It does not match the `pattern` of this schema.
    Pattern(&'a Value),
    /// It is one of those that this schema leaves out with `not`.
    LeftOut(&'a Value),
    /// It has the pattern of a date, but the calendar does not have it.
    Date,
    /// Something of it goes beyond a limit: the number, `length` or `items`.
    Limit(&'static str, &'static str, &'a Value),
    Repeated,
    /// How many of the options of a schema admit it, which are none or too many.
    Options(usize, &'a Value),
}

/// Whether a day as `2026-02-28` exists. Nothing if it is not even written as one.
fn is_date(text: &str) -> Option<bool> {
    let mut parts = text.splitn(3, '-').map(|part| part.parse::<u32>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    Some((1..=days).contains(&day))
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
pub fn keyword<'a>(nodes: &[Node<'a>], name: &str) -> Option<&'a Value> {
    nodes.iter().find_map(|node| node.schema.get(name))
}

/// Schemas of an entry of an object.
pub fn entry<'a>(nodes: &[Node<'a>], key: &str, value: &Value) -> Vec<Node<'a>> {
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
pub fn item<'a>(nodes: &[Node<'a>], value: &Value) -> Vec<Node<'a>> {
    nodes
        .iter()
        .filter_map(|node| Some(node.child(node.schema.get("items")?)))
        .flat_map(|node| node.applicable(value))
        .collect()
}

/// Adds a key to a JSON pointer.
pub fn join(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// The JSON pointer of the part of a value that is being looked at. There is only one for all of them: a
/// copy in each item of a list whose key is very long would take all the memory.
#[derive(Default)]
pub struct Pointer(String);

impl Pointer {
    /// Adds a key, and returns how to come back from it.
    pub fn enter(&mut self, key: &str) -> usize {
        let before = self.0.len();
        self.0.push('/');
        for c in key.chars() {
            match c {
                '~' => self.0.push_str("~0"),
                '/' => self.0.push_str("~1"),
                c => self.0.push(c),
            }
        }
        before
    }

    pub fn leave(&mut self, before: usize) {
        self.0.truncate(before);
    }
}

impl Deref for Pointer {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

struct Review<'a> {
    action: &'a mut dyn FnMut(&str, &Value, Fault),
    pointer: Pointer,
}

impl Review<'_> {
    fn look(&mut self, node: Node, value: &Value) {
        let schema = match node.schema {
            Value::Object(schema) => schema,
            Value::Bool(true) => return,
            _ => return (self.action)(&self.pointer, value, Fault::NotAllowed),
        };
        for (keyword, wanted) in schema {
            let mut found = |fault| (self.action)(&self.pointer, value, fault);
            match keyword.as_str() {
                "$ref" => {
                    let reference = wanted.as_str().expect("reference");
                    self.look(node.resolve(reference), value);
                }
                "allOf" => {
                    for schema in wanted.as_array().into_iter().flatten() {
                        self.look(node.child(schema), value);
                    }
                }
                "if" => {
                    let branch = match node.child(wanted).admits(value) {
                        true => "then",
                        false => "else",
                    };
                    if let Some(schema) = schema.get(branch) {
                        self.look(node.child(schema), value);
                    }
                }
                "anyOf" | "oneOf" => {
                    let options = wanted.as_array().into_iter().flatten();
                    let right = options.filter(|option| node.child(option).admits(value));
                    let right = right.count();
                    if right == 0 || (right > 1 && keyword == "oneOf") {
                        found(Fault::Options(right, node.schema));
                    }
                }
                "not" if node.child(wanted).admits(value) => found(Fault::LeftOut(node.schema)),
                "type" if !is_of_type(value, wanted) => found(Fault::Type(wanted)),
                "enum" => {
                    let options = wanted.as_array().expect("list of values");
                    if !options.iter().any(|option| is_same(option, value)) {
                        found(Fault::Value(options));
                    }
                }
                "const" if !is_same(wanted, value) => {
                    found(Fault::Value(std::slice::from_ref(wanted)));
                }
                _ => match value {
                    Value::Object(entries) => {
                        for (key, value) in entries {
                            self.look_at_entry(node, keyword, key, value);
                        }
                        self.look_at_table(keyword, wanted, value);
                    }
                    Value::Array(items) => {
                        self.look_at_list(node, keyword, wanted, value, items);
                    }
                    Value::String(text) => match keyword.as_str() {
                        "pattern" => {
                            let pattern = wanted.as_str().expect("expression");
                            if !node.schemas.patterns[pattern].is_match(text) {
                                found(Fault::Pattern(node.schema));
                            }
                        }
                        // Without its pattern, there is already another fault.
                        "format" if wanted == "date" && is_date(text) == Some(false) => {
                            found(Fault::Date);
                        }
                        "minLength" if text.chars().count() < amount(wanted) => {
                            found(Fault::Limit("length", ">=", wanted));
                        }
                        "maxLength" if text.chars().count() > amount(wanted) => {
                            found(Fault::Limit("length", "<=", wanted));
                        }
                        _ => {}
                    },
                    Value::Number(number) => {
                        if let Some(relation) = passes(keyword, wanted, number) {
                            found(Fault::Limit("", relation, wanted));
                        }
                    }
                    _ => {}
                },
            }
        }
    }

    /// Looks at something that is inside, by its key.
    fn look_inside(&mut self, node: Node, key: &str, value: &Value) {
        let before = self.pointer.enter(key);
        self.look(node, value);
        self.pointer.leave(before);
    }

    fn look_at_entry(&mut self, node: Node, keyword: &str, key: &str, value: &Value) {
        let is_declared = || node.schema["properties"].get(key).is_some();
        let schema = &node.schema[keyword];
        match keyword {
            "properties" => {
                if let Some(schema) = schema.get(key) {
                    self.look_inside(node.child(schema), key, value);
                }
            }
            "additionalProperties" if !is_declared() => {
                self.look_inside(node.child(schema), key, value);
            }
            "propertyNames" => self.look_inside(node.child(schema), key, &key.into()),
            _ => {}
        }
    }

    fn look_at_table(&mut self, keyword: &str, wanted: &Value, value: &Value) {
        let count = value.as_object().map_or(0, |entries| entries.len());
        let mut need = |names: &Value| {
            let names = names.as_array().into_iter().flatten();
            for name in names.filter_map(Value::as_str) {
                if value.get(name).is_none() {
                    (self.action)(&self.pointer, value, Fault::Missing(name));
                }
            }
        };
        match keyword {
            "required" => need(wanted),
            "dependentRequired" => {
                for (key, names) in wanted.as_object().into_iter().flatten() {
                    if value.get(key).is_some() {
                        need(names);
                    }
                }
            }
            "minProperties" if count < amount(wanted) => {
                (self.action)(&self.pointer, value, Fault::Limit("items", ">=", wanted));
            }
            "maxProperties" if count > amount(wanted) => {
                (self.action)(&self.pointer, value, Fault::Limit("items", "<=", wanted));
            }
            _ => {}
        }
    }

    fn look_at_list(
        &mut self,
        node: Node,
        keyword: &str,
        wanted: &Value,
        value: &Value,
        items: &[Value],
    ) {
        let mut found = |fault| (self.action)(&self.pointer, value, fault);
        match keyword {
            "items" => {
                for (index, item) in items.iter().enumerate() {
                    let schema = node.child(&node.schema["items"]);
                    self.look_inside(schema, &index.to_string(), item);
                }
            }
            "minItems" if items.len() < amount(wanted) => {
                found(Fault::Limit("items", ">=", wanted));
            }
            "maxItems" if items.len() > amount(wanted) => {
                found(Fault::Limit("items", "<=", wanted));
            }
            "uniqueItems" if *wanted == true => {
                let mut seen = BTreeSet::new();
                if !items.iter().all(|item| seen.insert(identity(item))) {
                    found(Fault::Repeated);
                }
            }
            _ => {}
        }
    }
}

/// The limit of a number that it goes beyond.
fn passes(keyword: &str, limit: &Value, number: &Number) -> Option<&'static str> {
    let order = compare(number, limit.as_number()?);
    match keyword {
        "minimum" if order.is_lt() => Some(">="),
        "maximum" if order.is_gt() => Some("<="),
        "exclusiveMinimum" if order.is_le() => Some(">"),
        "exclusiveMaximum" if order.is_ge() => Some("<"),
        _ => None,
    }
}

fn amount(limit: &Value) -> usize {
    limit.as_u64().expect("an amount") as usize
}

fn is_of_type(value: &Value, wanted: &Value) -> bool {
    let is = |name: &Value| match name.as_str().expect("name of a type") {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => is_whole(value),
        other => panic!("unknown type {other}"),
    };
    match wanted {
        Value::Array(types) => types.iter().any(is),
        single => is(single),
    }
}

/// `1.0` is also a whole number.
fn is_whole(value: &Value) -> bool {
    let has_no_decimals = |number: f64| number.fract() == 0.0;
    value.is_i64() || value.is_u64() || value.as_f64().is_some_and(has_no_decimals)
}

fn compare(one: &Number, other: &Number) -> Ordering {
    let whole = |number: &Number| number.as_i128();
    if let (Some(one), Some(other)) = (whole(one), whole(other)) {
        return one.cmp(&other);
    }
    let decimals = one.as_f64().partial_cmp(&other.as_f64());
    decimals.unwrap_or(Ordering::Equal)
}

/// Two values are the same whatever the way in which their numbers are written.
fn is_same(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => compare(one, other).is_eq(),
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .zip(other)
                    .all(|(one, other)| is_same(one, other))
        }
        (Value::Object(one), Value::Object(other)) => {
            let is_in = |(key, one)| other.get(key).is_some_and(|other| is_same(one, other));
            one.len() == other.len() && one.iter().all(is_in)
        }
        _ => one == other,
    }
}

/// A text that is equal for two values only when they are the same, to look for repeated ones without
/// comparing each one with all the others.
fn identity(value: &Value) -> String {
    match value {
        Value::Number(number) => match (number.as_i128(), number.as_f64()) {
            (None, Some(decimal)) if decimal.fract() == 0.0 && decimal.abs() < 1e18 => {
                (decimal as i128).to_string()
            }
            _ => number.to_string(),
        },
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(identity).collect();
            format!("[{}]", items.join(","))
        }
        Value::Object(entries) => {
            let entries: BTreeMap<_, _> = entries.iter().collect();
            let entries = entries
                .into_iter()
                .map(|(key, value)| format!("{}:{}", Value::from(key.as_str()), identity(value)));
            format!("{{{}}}", entries.collect::<Vec<_>>().join(","))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn faults(schema: Value, value: Value) -> Vec<String> {
        let other = r#"{ "$defs": { "short": { "maxLength": 3 } } }"#;
        let schemas = [("one", schema.to_string()), ("other", other.to_string())];
        let schemas = schemas.iter().map(|(name, text)| (*name, text.as_str()));
        let schemas = Schemas::read(schemas).unwrap();
        let root = schemas.root("one").unwrap();
        let mut faults = Vec::new();
        root.check(&value, &mut |pointer, _, fault| {
            faults.push(format!("{pointer} {fault:?}"));
        });
        assert_eq!(root.admits(&value), faults.is_empty());
        faults
    }

    /// Each keyword with a value that it admits, another that it does not, and where it says it.
    #[test]
    fn each_keyword_does_what_the_specification_says() {
        let cases = [
            (
                json!({ "type": "integer" }),
                json!(1.0),
                json!(1.5),
                " Type",
            ),
            (
                json!({ "type": ["string", "null"] }),
                json!(null),
                json!(true),
                " Type",
            ),
            (
                json!({ "format": "date" }),
                json!("2024-02-29"),
                json!("2026-02-29"),
                " Date",
            ),
            (
                json!({ "enum": ["a", 1] }),
                json!(1.0),
                json!("b"),
                " Value",
            ),
            (
                json!({ "const": { "a": [1] } }),
                json!({ "a": [1.0] }),
                json!({ "a": [] }),
                " Value",
            ),
            (
                json!({ "minimum": 0 }),
                json!(-0.0),
                json!(-1),
                " Limit(\"\", \">=\"",
            ),
            (
                json!({ "maximum": 2.5 }),
                json!(2.5),
                json!(3),
                " Limit(\"\", \"<=\"",
            ),
            (
                json!({ "exclusiveMinimum": 0 }),
                json!(0.1),
                json!(0),
                " Limit(\"\", \">\"",
            ),
            (
                json!({ "exclusiveMaximum": 1 }),
                json!(0.9),
                json!(1.0),
                " Limit(\"\", \"<\"",
            ),
            (
                json!({ "minLength": 2 }),
                json!("ñé"),
                json!("ñ"),
                " Limit(\"length\", \">=\"",
            ),
            (
                json!({ "maxLength": 1 }),
                json!("ñ"),
                json!("ab"),
                " Limit(\"length\", \"<=\"",
            ),
            (
                json!({ "pattern": "^a" }),
                json!("ab"),
                json!("ba"),
                " Pattern",
            ),
            (
                json!({ "not": { "const": "a" } }),
                json!("b"),
                json!("a"),
                " LeftOut",
            ),
            (
                json!({ "minItems": 1 }),
                json!([0]),
                json!([]),
                " Limit(\"items\", \">=\"",
            ),
            (
                json!({ "maxItems": 1 }),
                json!([0]),
                json!([0, 0]),
                " Limit(\"items\", \"<=\"",
            ),
            (
                json!({ "uniqueItems": true }),
                json!([1, 2]),
                json!([1, 1.0]),
                " Repeated",
            ),
            (
                json!({ "items": { "type": "null" } }),
                json!([null]),
                json!([null, 1]),
                "/1 Type",
            ),
            (
                json!({ "minProperties": 1 }),
                json!({ "a": 1 }),
                json!({}),
                " Limit(\"items\"",
            ),
            (
                json!({ "maxProperties": 0 }),
                json!({}),
                json!({ "a": 1 }),
                " Limit(\"items\"",
            ),
            (
                json!({ "required": ["a"] }),
                json!({ "a": 1 }),
                json!({}),
                " Missing(\"a\")",
            ),
            (
                json!({ "dependentRequired": { "a": ["b"] } }),
                json!({}),
                json!({ "a": 1 }),
                " Missing(\"b\")",
            ),
            (
                json!({ "properties": { "a/b": { "const": 1 } } }),
                json!({ "a/b": 1 }),
                json!({ "a/b": 2 }),
                "/a~1b Value",
            ),
            (
                json!({ "properties": { "a": true }, "additionalProperties": false }),
                json!({ "a": 1 }),
                json!({ "b": 1 }),
                "/b NotAllowed",
            ),
            (
                json!({ "propertyNames": { "maxLength": 1 } }),
                json!({ "a": 1 }),
                json!({ "ab": 1 }),
                "/ab Limit",
            ),
            (
                json!({ "allOf": [{ "minimum": 1 }] }),
                json!(1),
                json!(0),
                " Limit",
            ),
            (
                json!({ "anyOf": [{ "const": 1 }, { "minimum": 1 }] }),
                json!(1),
                json!(0),
                " Options(0",
            ),
            (
                json!({ "oneOf": [{ "const": 1 }, { "minimum": 1 }] }),
                json!(2),
                json!(1),
                " Options(2",
            ),
            (
                json!({ "if": { "const": 1 }, "then": false, "else": true }),
                json!(2),
                json!(1),
                " NotAllowed",
            ),
            (
                json!({ "$ref": "other.schema.json#/$defs/short" }),
                json!("abc"),
                json!("abcd"),
                " Limit",
            ),
        ];
        for (schema, right, wrong, expected) in cases {
            assert_eq!(
                faults(schema.clone(), right),
                Vec::<String>::new(),
                "{schema}"
            );
            let found = faults(schema.clone(), wrong);
            assert!(
                found.len() == 1 && found[0].starts_with(expected),
                "{schema} {found:?}"
            );
        }
    }

    #[test]
    fn what_is_repeated_is_found_whatever_the_way_in_which_it_is_written() {
        let unique = json!({ "uniqueItems": true });
        for (items, is_right) in [
            (json!([1, "1", true, "true", null, [1], ["1"], "[1]"]), true),
            (json!([{ "a": 1, "b": 2 }, { "b": 2, "a": 1.0 }]), false),
            (json!([{ "a": 1 }, { "a": 2 }, { "b": 1 }]), true),
            (json!([[1, 2], [1.0, 2.0]]), false),
            (json!([0.5, 0.25, 1e300, -0.0, 0]), false),
        ] {
            assert_eq!(
                faults(unique.clone(), items.clone()).is_empty(),
                is_right,
                "{items}"
            );
        }
        // Comparing each one with all the others took minutes.
        let many: Vec<_> = (0..200_000).map(|number| format!("id-{number}")).collect();
        assert!(faults(unique, json!(many)).is_empty());
    }

    #[test]
    fn what_it_does_not_know_is_not_ignored() {
        for schema in [
            r#"{ "items": { "contains": {} } }"#,
            r#"{ "pattern": "(" }"#,
            "{",
        ] {
            assert!(Schemas::read([("one", schema)]).is_err(), "{schema}");
        }
        let notes = r#"{ "x-note": { "contains": 1 }, "properties": { "contains": true } }"#;
        assert!(Schemas::read([("one", notes)]).is_ok());
    }
}
