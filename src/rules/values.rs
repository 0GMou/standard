//! The values that the variables of a document can have.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use regex::{Error, Regex, RegexBuilder};
use serde_json::Value;

use crate::certification::list;
use crate::diagnostic::Code;
use crate::network::Network;
use crate::structure::{self, Node, plain};
use crate::text::{self, Placeholder};

/// The variables of the groups that a document uses.
#[derive(Default)]
pub struct Values<'a> {
    /// Each one with how many bytes its longest value has.
    variables: BTreeMap<&'a str, (&'a Value, usize)>,
    samples: RefCell<BTreeMap<String, Rc<Vec<String>>>>,
}

/// How many values of a composed text are tried.
const COMPOSED: usize = 50;

impl<'a> Values<'a> {
    pub fn new(variables: BTreeMap<&'a str, (&'a Value, usize)>) -> Self {
        Values {
            variables,
            samples: RefCell::default(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&'a Value> {
        self.variables.get(name).map(|(variable, _)| *variable)
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.variables.keys().copied()
    }

    /// Bytes that a text can have once its variables are replaced.
    pub fn longest(&self, text: &str) -> usize {
        let added = text::placeholders(text).map(|(placeholder, _)| match placeholder {
            Placeholder::Variable(name) => self.variables.get(name).map_or(0, |(_, size)| *size),
            _ => 0,
        });
        added.fold(text.len(), usize::saturating_add)
    }

    /// The lowest and the highest value of a variable. There is nothing when it is not always a number.
    pub fn numbers(&self, name: &str) -> Option<(f64, f64)> {
        let variable = self.get(name)?;
        if !matches!(variable["type"].as_str()?, "choice" | "integer" | "lookup") {
            return None;
        }
        let mut limits = (f64::INFINITY, f64::NEG_INFINITY);
        for value in self.samples(name).iter() {
            let number: f64 = value
                .parse()
                .ok()
                .filter(|number: &f64| number.is_finite())?;
            limits = (limits.0.min(number), limits.1.max(number));
        }
        Some(limits)
    }

    /// A text with the values that its variables can have. In those that have too many, with the first
    /// and the last one. Without any when a variable is not known.
    pub fn of(&self, text: &str, shown: impl Fn(&str) -> String) -> Vec<String> {
        self.combine(text, &shown, usize::MAX)
    }

    /// Whether a text can be blank with some of the values.
    pub fn can_be_blank(&self, text: &str) -> bool {
        let is_blank = |text: &String| text.trim().is_empty();
        self.of(text, str::to_string).iter().any(is_blank)
    }

    fn combine(&self, text: &str, shown: &dyn Fn(&str) -> String, most: usize) -> Vec<String> {
        let names = text::placeholders(text).filter_map(|(placeholder, _)| match placeholder {
            Placeholder::Variable(name) => Some(name),
            _ => None,
        });
        let samples: BTreeMap<_, _> = names.map(|name| (name, self.samples(name))).collect();
        let is_known = samples.values().all(|values| !values.is_empty());
        let rounds = samples.values().map(|values| values.len()).max();
        let rounds = if is_known { rounds.unwrap_or(1) } else { 0 };
        (0..rounds.min(most))
            .map(|round| {
                text::replace(text, |placeholder| match placeholder {
                    Placeholder::Variable(name) => {
                        let values = &samples[name];
                        Some(shown(&values[round % values.len()]))
                    }
                    _ => None,
                })
            })
            .collect()
    }

    fn samples(&self, name: &str) -> Rc<Vec<String>> {
        if let Some(known) = self.samples.borrow().get(name) {
            return known.clone();
        }
        // A text that depends on itself finds this, and ends.
        let store = |values| {
            let values = Rc::new(values);
            let mut samples = self.samples.borrow_mut();
            samples.insert(name.to_string(), Rc::clone(&values));
            values
        };
        store(Vec::new());
        let found = self.get(name).map(|variable| self.sample(variable));
        store(found.unwrap_or_default())
    }

    fn sample(&self, variable: &Value) -> Vec<String> {
        let number = |key: &str| variable[key].as_u64().unwrap_or_default();
        match variable["type"].as_str().unwrap_or_default() {
            "choice" => list(&variable["values"]).iter().map(plain).collect(),
            "lookup" => {
                let values = variable["values"].as_object().into_iter().flatten();
                values.map(|(_, value)| plain(value)).collect()
            }
            "integer" => [&variable["minimum"], &variable["maximum"]]
                .map(plain)
                .into(),
            "string" => {
                let ends = match variable["characters"].as_str().unwrap_or_default() {
                    "alphanumeric" => ["0", "A", "Z", "a", "z"].as_slice(),
                    "hexadecimal" => &["0", "9", "a", "f"],
                    "digits" => &["0", "9"],
                    _ => &["a", "z"],
                };
                let length = number("length") as usize;
                ends.iter().map(|end| end.repeat(length)).collect()
            }
            "network" => subnets(variable).iter().map(Network::to_string).collect(),
            "address" => {
                let network = self.get(variable["network"].as_str().unwrap_or_default());
                let ends = [number("minimum"), number("maximum")];
                let networks = network.map(subnets).unwrap_or_default().into_iter();
                networks
                    .zip(ends)
                    .filter(|(network, position)| u128::from(*position) <= network.last_host())
                    .map(|(network, position)| network.address(position.into()).to_string())
                    .collect()
            }
            "text" => {
                let value = variable["value"].as_str().unwrap_or_default();
                match self.longest(value) <= super::variables::VALUE_LIMIT {
                    true => self.combine(value, &|value| value.to_string(), COMPOSED),
                    false => Vec::new(),
                }
            }
            _ => Vec::new(),
        }
    }
}

/// The first and the last network that a variable can give.
fn subnets(variable: &Value) -> Vec<Network> {
    let prefix = variable["prefix"].as_u64().unwrap_or_default() as u32;
    let pool = Network::parse(variable["pool"].as_str().unwrap_or_default());
    let pool = pool.filter(|pool| pool.contains_prefix(prefix));
    let ends = pool.map(|pool| [0, pool.subnets(prefix) - 1].map(|at| pool.subnet(prefix, at)));
    ends.into_iter().flatten().collect()
}

/// The regular expressions of a certification. The same one is only looked at once.
#[derive(Default)]
pub struct Expressions {
    known: HashMap<String, bool>,
    size: usize,
    heavy: usize,
}

/// Different expressions of a certification, with the values of their variables.
const EXPRESSIONS_LIMIT: usize = 20_000;
const EXPRESSIONS_LIMIT_MIB: usize = 16;
/// Bytes from which an expression is slow to prepare, as `\w{100}`. It can have many, but only some are
/// prepared: of the others only the syntax is looked at.
const HEAVY: usize = 256 << 10;
const PREPARED: usize = 100;

impl Expressions {
    /// What is wrong in an expression, with its limit if it is one.
    pub fn problem(&mut self, expression: &str) -> Option<(Code, String)> {
        let invalid = |is_right: bool| (!is_right).then(|| (Code::InvalidRegex, String::new()));
        if let Some(is_right) = self.known.get(expression) {
            return invalid(*is_right);
        }
        self.size += expression.len();
        if self.known.len() >= EXPRESSIONS_LIMIT || self.size > EXPRESSIONS_LIMIT_MIB << 20 {
            let limit = format!("expressions <= {EXPRESSIONS_LIMIT}, {EXPRESSIONS_LIMIT_MIB} MiB");
            return Some((Code::TooComplex, limit));
        }
        let limit = if self.heavy < PREPARED { HEAVY } else { 0 };
        let is_right = match RegexBuilder::new(expression).size_limit(limit).build() {
            Err(Error::CompiledTooBig(_)) if limit > 0 => {
                self.heavy += 1;
                Regex::new(expression).is_ok()
            }
            Err(Error::CompiledTooBig(_)) => true,
            other => other.is_ok(),
        };
        self.known.insert(expression.to_string(), is_right);
        invalid(is_right)
    }
}

/// Whether the expression is right with any value of its variables, because all of them are where a whole
/// group could be. Inside brackets or in a number of times, it depends on the value.
fn admits_any(expression: &str) -> bool {
    let is_right = |expression: &str| {
        let built = RegexBuilder::new(expression).size_limit(0).build();
        matches!(built, Ok(_) | Err(Error::CompiledTooBig(_)))
    };
    let amount = text::placeholders(expression).count();
    let with = |open: usize| {
        let at = Cell::new(0);
        text::replace(expression, |_| {
            let is_open = at.replace(at.get() + 1) == open;
            Some(if is_open { "(?:" } else { "(?:x)" }.to_string())
        })
    };
    // A group that is not closed is only wrong where a group can be.
    amount <= 20 && is_right(&with(usize::MAX)) && !(0..amount).any(|open| is_right(&with(open)))
}

/// Checks what depends on the value of the variables: that the expressions are right with any of them, and
/// the limits of the numbers.
pub fn check(
    node: Node,
    value: &Value,
    values: &Values,
    expressions: &mut Expressions,
    report: &mut dyn FnMut(&str, Code, &str),
) {
    let mut reported = BTreeSet::new();
    structure::visit(node, value, &mut |pointer, value, nodes| {
        let Some(text) = value.as_str() else {
            return;
        };
        if structure::keyword(nodes, "x-regex").is_some()
            && values.longest(text) <= 2 * super::variables::VALUE_LIMIT
            && !(text::placeholders(text).next().is_some() && admits_any(text))
        {
            for expression in values.of(text, regex::escape) {
                // Those of the machines only exist in the lab, and are always an address.
                let expression = text::replace(&expression, |_| Some("10".into()));
                if let Some((code, limit)) = expressions.problem(&expression)
                    && reported.insert(pointer.to_string())
                {
                    report(pointer, code, &limit);
                }
            }
        }
        let range = structure::keyword(nodes, "x-range").map(list);
        if let Some([lowest, highest]) = range
            && let Some(name) = text::single_variable(text)
            && let Some(kind) = values.get(name).and_then(|variable| variable["type"].as_str())
            // The digits of a text or of some random characters can be a number too.
            && !matches!(kind, "text" | "string")
        {
            let range = (lowest.as_f64(), highest.as_f64());
            match values.numbers(name) {
                None => report(pointer, Code::NotANumber, text),
                Some((first, last)) if Some(first) < range.0 || Some(last) > range.1 => {
                    report(pointer, Code::OutOfRange, &format!("{lowest} - {highest}"));
                }
                Some(_) => {}
            }
        }
    });
}
