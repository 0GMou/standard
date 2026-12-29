//! A TOML file turned into JSON values that remember their position in the source.

use std::collections::BTreeMap;

pub use schema::{Pointer, join};
use serde_json::{Map, Value};
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use crate::diagnostic::{Code, Diagnostic};

#[derive(Clone, Debug)]
pub struct Document {
    /// Path inside the certification, always with `/`.
    pub file: String,
    pub value: Value,
    /// Where it was read, which does not change with the value.
    source: Place,
}

/// Where a value is, and those that it has inside. A map by JSON pointer would repeat in each one the
/// keys of all those that contain it, which can be very long.
#[derive(Clone, Debug)]
struct Place {
    /// Line and column.
    position: (usize, usize),
    items: Vec<Place>,
    entries: BTreeMap<String, Place>,
}

impl Place {
    fn new(position: (usize, usize)) -> Self {
        Place {
            position,
            items: Vec::new(),
            entries: BTreeMap::new(),
        }
    }

    fn len(&self) -> usize {
        let inside = self.items.iter().chain(self.entries.values());
        1 + inside.map(Place::len).sum::<usize>()
    }

    /// The place to which a pointer leads, or the closest one that contains it, and whether it is that one.
    fn find(&self, pointer: &str) -> (&Self, bool) {
        let mut place = self;
        for part in pointer.split('/').skip(1) {
            let key = part.replace("~1", "/").replace("~0", "~");
            let item = || place.items.get(key.parse::<usize>().ok()?);
            match place.entries.get(&key).or_else(item) {
                Some(inside) => place = inside,
                None => return (place, false),
            }
        }
        (place, true)
    }
}

impl Document {
    pub fn parse(file: &str, source: &str) -> Result<Self, Diagnostic> {
        let lines = Lines::new(source);
        let root = DeTable::parse(source).map_err(|error| {
            let (line, column) = lines.position(error.span().map_or(0, |span| span.start));
            let detail = error.message().lines().collect::<Vec<_>>().join(", ");
            Diagnostic {
                line,
                column,
                ..Diagnostic::of_file(Code::TomlSyntax, file, &[&detail])
            }
        })?;
        let mut place = Place::new((1, 1));
        let value = table(root.get_ref(), &lines, &mut place);
        Ok(Document {
            file: file.to_string(),
            value,
            source: place,
        })
    }

    /// How many values it has.
    pub fn len(&self) -> usize {
        self.source.len()
    }

    /// Whether something is written there.
    pub fn has(&self, pointer: &str) -> bool {
        self.source.find(pointer).1
    }

    /// Position of a value, or of the closest one that contains it.
    pub fn position(&self, pointer: &str) -> (usize, usize) {
        self.source.find(pointer).0.position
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

fn table(source: &DeTable, lines: &Lines, place: &mut Place) -> Value {
    let mut result = Map::new();
    for (key, value) in source {
        let name = key.get_ref().to_string();
        let mut inside = Place::new(lines.position(key.span().start));
        result.insert(name.clone(), convert(value, lines, &mut inside));
        place.entries.insert(name, inside);
    }
    Value::Object(result)
}

fn convert(source: &Spanned<DeValue>, lines: &Lines, place: &mut Place) -> Value {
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
            .map(|item| {
                let mut inside = Place::new(lines.position(item.span().start));
                let value = convert(item, lines, &mut inside);
                place.items.push(inside);
                value
            })
            .collect(),
        DeValue::Table(entries) => table(entries, lines, place),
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
    fn each_value_has_its_position_or_that_of_what_contains_it() {
        let source = "a = 1\n[b]\n\"c/~1\" = [2, { d = 3 }]\n[[e]]\n0 = 4\n";
        let document = Document::parse("one.toml", source).unwrap();
        assert_eq!(document.len(), 10);
        for (pointer, position) in [
            ("", (1, 1)),
            ("/a", (1, 1)),
            ("/b", (2, 2)),
            ("/b/c~1~01/0", (3, 11)),
            ("/b/c~1~01/1/d", (3, 16)),
            ("/e/0/0", (5, 1)),
        ] {
            assert!(document.has(pointer), "{pointer}");
            assert_eq!(document.position(pointer), position, "{pointer}");
        }
        for (pointer, position) in [
            ("/other/a", (1, 1)),
            ("/b/c/0", (2, 2)),
            ("/b/c~1~01/2", (3, 1)),
            ("/b/c~1~01/1/e/f", (3, 14)),
        ] {
            assert!(!document.has(pointer), "{pointer}");
            assert_eq!(document.position(pointer), position, "{pointer}");
        }
    }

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
