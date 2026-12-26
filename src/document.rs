//! A TOML file turned into JSON values that remember their position in the source.

use std::collections::HashMap;

use serde_json::{Map, Value};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::diagnostic::{Code, Diagnostic};

#[derive(Clone, Debug)]
pub struct Document {
    /// Path inside the certification, always with `/`.
    pub file: String,
    pub value: Value,
    /// Line and column of each value, by JSON pointer.
    positions: HashMap<String, (usize, usize)>,
}

impl Document {
    pub fn parse(file: &str, source: &str) -> Result<Self, Diagnostic> {
        let lines = Lines::new(source);
        let root = DeTable::parse(source).map_err(|error| {
            let (line, column) = lines.position(error.span().map_or(0, |span| span.start));
            let detail = error.message().lines().collect::<Vec<_>>().join(", ");
            Diagnostic {
                code: Code::TomlSyntax,
                file: file.to_string(),
                line,
                column,
                arguments: vec![detail],
            }
        })?;
        let mut positions = HashMap::new();
        positions.insert(String::new(), (1, 1));
        let value = table(root.get_ref(), "", &lines, &mut positions);
        Ok(Document {
            file: file.to_string(),
            value,
            positions,
        })
    }

    /// How many values it has.
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// Whether something is written there.
    pub fn has(&self, pointer: &str) -> bool {
        self.positions.contains_key(pointer)
    }

    /// Position of a value, or of the closest one that contains it.
    pub fn position(&self, pointer: &str) -> (usize, usize) {
        let mut pointer = pointer;
        loop {
            if let Some(position) = self.positions.get(pointer) {
                return *position;
            }
            pointer = &pointer[..pointer.rfind('/').unwrap_or(0)];
        }
    }

    pub fn diagnostic(&self, code: Code, pointer: &str, arguments: &[&str]) -> Diagnostic {
        let (line, column) = self.position(pointer);
        Diagnostic {
            line,
            column,
            ..Diagnostic::of_file(code, self.file.clone(), arguments)
        }
    }
}

/// Adds a key to a JSON pointer.
pub fn join(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}

type Positions = HashMap<String, (usize, usize)>;

fn table(source: &DeTable, pointer: &str, lines: &Lines, positions: &mut Positions) -> Value {
    let mut result = Map::new();
    for (key, value) in source {
        let pointer = join(pointer, key.get_ref());
        positions.insert(pointer.clone(), lines.position(key.span().start));
        result.insert(
            key.get_ref().to_string(),
            convert(value, &pointer, lines, positions),
        );
    }
    Value::Object(result)
}

fn convert(
    source: &Spanned<DeValue>,
    pointer: &str,
    lines: &Lines,
    positions: &mut Positions,
) -> Value {
    match source.get_ref() {
        DeValue::String(text) => Value::String(text.to_string()),
        DeValue::Integer(number) => {
            i64::from_str_radix(number.as_str(), number.radix()).map_or(Value::Null, Value::from)
        }
        DeValue::Float(number) => float(number.as_str()),
        DeValue::Boolean(value) => Value::Bool(*value),
        DeValue::Datetime(value) => Value::String(value.to_string()),
        DeValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let pointer = join(pointer, &index.to_string());
                positions.insert(pointer.clone(), lines.position(item.span().start));
                convert(item, &pointer, lines, positions)
            })
            .collect(),
        DeValue::Table(entries) => table(entries, pointer, lines, positions),
    }
}

/// `1.0` and `1` are the same number for the standard. Infinity and NaN are not numbers.
fn float(text: &str) -> Value {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    match text.parse::<f64>() {
        Ok(number) if number.fract() == 0.0 && number.abs() < EXACT => Value::from(number as i64),
        Ok(number) => Value::from(number),
        Err(_) => Value::Null,
    }
}

/// Converts byte offsets to line and column.
pub struct Lines<'a> {
    source: &'a str,
    starts: Vec<usize>,
    /// Characters before each piece of the source, so that a very long line is not counted again for
    /// everything that is in it.
    counted: Vec<usize>,
}

/// Bytes of each piece.
const PIECE: usize = 256;

impl<'a> Lines<'a> {
    pub fn new(source: &'a str) -> Self {
        let breaks = source.match_indices('\n').map(|(at, _)| at + 1);
        let mut total = 0;
        let pieces = source.as_bytes().chunks(PIECE).map(|piece| {
            let before = total;
            total += characters(piece);
            before
        });
        let counted = pieces.collect();
        Lines {
            source,
            starts: std::iter::once(0).chain(breaks).collect(),
            counted,
        }
    }

    pub fn position(&self, offset: usize) -> (usize, usize) {
        let offset = offset.min(self.source.len());
        let line = self.starts.partition_point(|start| *start <= offset);
        let start = self.starts[line - 1];
        (line, self.before(offset) - self.before(start) + 1)
    }

    /// Characters before an offset.
    fn before(&self, offset: usize) -> usize {
        let piece = offset / PIECE;
        let counted = self.counted.get(piece).copied();
        // The end of the source can be the beginning of a piece that does not exist.
        let (counted, start) = match counted {
            Some(counted) => (counted, piece * PIECE),
            None => (0, 0),
        };
        counted + characters(&self.source.as_bytes()[start..offset])
    }
}

/// Characters that begin in some bytes of UTF-8.
fn characters(bytes: &[u8]) -> usize {
    bytes.iter().filter(|byte| **byte & 0xc0 != 0x80).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_characters_in_lines_of_any_length() {
        let source = format!("one\n{}\nñ=1", "ñandú ".repeat(200));
        let lines = Lines::new(&source);
        for (offset, _) in source.char_indices().chain([(source.len(), ' ')]) {
            let before = &source[..offset];
            let start = before.rfind('\n').map_or(0, |at| at + 1);
            let expected = (
                before.matches('\n').count() + 1,
                before[start..].chars().count() + 1,
            );
            assert_eq!(lines.position(offset), expected);
        }
    }
}
