//! What a variable can be by itself, without looking at the others.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::certification::list;
use crate::network::Network;
use crate::structure::plain;

/// The values of a variable that does not depend on others. Those of an address are its positions in the
/// network.
#[derive(Clone)]
pub enum Domain {
    List(Vec<String>),
    /// From the first to the last, with both.
    Integers(i128, i128),
    /// Some characters, each one of any of these ranges.
    Characters(&'static [(char, char)], u32),
    /// The networks of this size that are part of another one.
    Networks(Network, u32),
}

impl Domain {
    pub fn of(variable: &Value) -> Option<Self> {
        let integer = |key: &str| variable[key].as_i64().map(i128::from);
        Some(match variable["kind"].as_str()? {
            "choice" => {
                // `80` and `"80"` are the same value.
                let mut seen = BTreeSet::new();
                let values = list(&variable["values"]).iter().map(plain);
                Domain::List(values.filter(|value| seen.insert(value.clone())).collect())
            }
            "integer" | "address" => Domain::Integers(integer("minimum")?, integer("maximum")?),
            "string" => {
                let ranges: &[_] = match variable["characters"].as_str()? {
                    "alphanumeric" => &[('0', '9'), ('A', 'Z'), ('a', 'z')],
                    "hexadecimal" => &[('0', '9'), ('a', 'f')],
                    "digits" => &[('0', '9')],
                    _ => &[('a', 'z')],
                };
                Domain::Characters(ranges, variable["length"].as_u64()? as u32)
            }
            "network" => {
                let pool = Network::parse(variable["pool"].as_str()?)?;
                let prefix = variable["prefix"].as_u64()? as u32;
                pool.contains_prefix(prefix)
                    .then_some(Domain::Networks(pool, prefix))?
            }
            _ => return None,
        })
    }

    pub fn size(&self) -> u128 {
        match self {
            Domain::List(values) => values.len() as u128,
            Domain::Integers(first, last) => u128::try_from(last - first + 1).unwrap_or(0),
            Domain::Characters(ranges, length) => {
                (characters(ranges).count() as u128).saturating_pow(*length)
            }
            Domain::Networks(pool, prefix) => pool.subnets(*prefix),
        }
    }

    /// Every value, in order.
    pub fn all(&self) -> impl Iterator<Item = String> {
        (0..self.size()).map(|place| self.at(place))
    }

    /// The first and the last value, or those of each range of characters. All the ones of a list, which
    /// have no order.
    pub fn ends(&self) -> Vec<String> {
        match self {
            Domain::List(values) => values.clone(),
            Domain::Characters(ranges, length) => {
                let ends = ranges.iter().flat_map(|(first, last)| [first, last]);
                ends.map(|end| end.to_string().repeat(*length as usize))
                    .collect()
            }
            _ => match self.size() {
                0 => Vec::new(),
                1 => vec![self.at(0)],
                size => [0, size - 1].map(|place| self.at(place)).into(),
            },
        }
    }

    /// Whether some value of one is also of the other.
    pub fn meets(&self, other: &Domain) -> bool {
        match (self, other) {
            (Domain::List(values), Domain::List(own)) => {
                let own: BTreeSet<_> = own.iter().collect();
                values.iter().any(|value| own.contains(value))
            }
            (Domain::List(values), domain) | (domain, Domain::List(values)) => {
                values.iter().any(|value| domain.has(value))
            }
            (Domain::Integers(first, last), Domain::Integers(start, end)) => {
                first.max(start) <= last.min(end)
            }
            (Domain::Characters(one, length), Domain::Characters(other, size)) => {
                let is_shared = |c| characters(other).any(|own| own == c);
                length == size && characters(one).any(is_shared)
            }
            (Domain::Networks(pool, prefix), Domain::Networks(other, size)) => {
                prefix == size && pool.overlaps(*other)
            }
            (Domain::Integers(first, last), Domain::Characters(ranges, length))
            | (Domain::Characters(ranges, length), Domain::Integers(first, last)) => {
                // Those with as many digits, and without a zero before them.
                let power = |digits| 10i128.checked_pow(digits).unwrap_or(i128::MAX);
                let start = if *length == 1 { 0 } else { power(length - 1) };
                let end = power(*length) - 1;
                ranges.contains(&('0', '9')) && *first.max(&start) <= *last.min(&end)
            }
            _ => false,
        }
    }

    /// Whether it can have a value, written in the same way.
    fn has(&self, value: &str) -> bool {
        match self {
            Domain::List(values) => values.iter().any(|own| own == value),
            Domain::Integers(first, last) => {
                let number = value.parse().ok();
                let number = number.filter(|number: &i128| number.to_string() == value);
                number.is_some_and(|number| (*first..=*last).contains(&number))
            }
            Domain::Characters(ranges, length) => {
                let is_own = |c| characters(ranges).any(|own| own == c);
                value.chars().count() == *length as usize && value.chars().all(is_own)
            }
            Domain::Networks(pool, prefix) => Network::parse(value).is_some_and(|network| {
                let is_plain = network.to_string() == value;
                is_plain && network.prefix() == *prefix && pool.overlaps(network)
            }),
        }
    }

    fn at(&self, mut place: u128) -> String {
        match self {
            Domain::List(values) => values[place as usize].clone(),
            Domain::Integers(first, _) => (first + place as i128).to_string(),
            Domain::Characters(ranges, length) => {
                let characters: Vec<_> = characters(ranges).collect();
                let base = characters.len() as u128;
                let mut text = Vec::new();
                for _ in 0..*length {
                    text.push(characters[(place % base) as usize]);
                    place /= base;
                }
                text.iter().rev().collect()
            }
            Domain::Networks(pool, prefix) => pool.subnet(*prefix, place).to_string(),
        }
    }
}

fn characters(ranges: &[(char, char)]) -> impl Iterator<Item = char> {
    ranges.iter().flat_map(|(first, last)| *first..=*last)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_variable_has_all_its_values() {
        for (variable, expected) in [
            (
                json!({ "kind": "choice", "values": [80, "80", "b"] }),
                &["80", "b"][..],
            ),
            (
                json!({ "kind": "integer", "minimum": -1, "maximum": 1 }),
                &["-1", "0", "1"],
            ),
            (
                json!({ "kind": "network", "pool": "10.0.0.0/23", "prefix": 24 }),
                &["10.0.0.0/24", "10.0.1.0/24"],
            ),
        ] {
            let domain = Domain::of(&variable).unwrap();
            assert_eq!(domain.all().collect::<Vec<_>>(), expected);
        }
        let string = |characters, length| {
            let variable = json!({ "kind": "string", "characters": characters, "length": length });
            Domain::of(&variable).unwrap()
        };
        let two = string("hexadecimal", 2);
        assert_eq!(two.size(), 256);
        assert_eq!(two.all().nth(0x3a).unwrap(), "3a");
        assert_eq!(two.ends(), ["00", "99", "aa", "ff"]);
        assert_eq!(string("alphanumeric", 128).size(), u128::MAX);
    }

    #[test]
    fn two_variables_can_share_a_value() {
        let list = |values: &[&str]| Domain::List(values.iter().map(|v| v.to_string()).collect());
        let network = |pool, prefix| Domain::Networks(Network::parse(pool).unwrap(), prefix);
        let digits: &[_] = &[('0', '9')];
        for (one, other, expected) in [
            (list(&["80", "a"]), Domain::Integers(1, 100_000), true),
            (list(&["080", "+8"]), Domain::Integers(1, 100_000), false),
            (
                Domain::Integers(1, 1 << 40),
                Domain::Integers(1 << 40, 1 << 50),
                true,
            ),
            (
                Domain::Integers(1, 1 << 40),
                Domain::Integers(1 << 41, 1 << 50),
                false,
            ),
            (
                Domain::Characters(digits, 20),
                Domain::Characters(&[('a', 'z')], 20),
                false,
            ),
            (
                Domain::Characters(digits, 20),
                Domain::Characters(digits, 21),
                false,
            ),
            (
                Domain::Characters(digits, 6),
                Domain::Integers(1, 100_000),
                true,
            ),
            (
                Domain::Characters(digits, 7),
                Domain::Integers(1, 100_000),
                false,
            ),
            (
                Domain::Characters(&[('a', 'z')], 6),
                Domain::Integers(1, 100_000),
                false,
            ),
            (list(&["10.0.5.0/24"]), network("10.0.0.0/8", 24), true),
            (list(&["10.0.5.0/25"]), network("10.0.0.0/8", 24), false),
            (network("10.0.0.0/8", 24), network("10.1.0.0/16", 24), true),
            (network("10.0.0.0/8", 24), network("10.0.0.0/8", 25), false),
        ] {
            assert_eq!(one.meets(&other), expected);
            assert_eq!(other.meets(&one), expected);
        }
    }
}
