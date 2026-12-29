//! The values that the variables of a document can have.

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::ops::ControlFlow;
use std::rc::Rc;

use regex::{Error, Regex, RegexBuilder};
use serde_json::{Map, Value};

use super::domain::Domain;
use crate::certification::strings;
use crate::diagnostic::Code;
use crate::network::Network;
use crate::structure::{self, Node, plain};
use crate::text::{self, Placeholder};

/// The variables of the groups that a document uses.
#[derive(Default)]
pub struct Values<'a> {
    /// Each one with how many bytes its longest value has. One that depends on itself has none.
    variables: BTreeMap<&'a str, (&'a Value, usize)>,
    work: Rc<Work>,
}

/// Bytes that have been written to try values, in a whole certification.
#[derive(Default)]
pub struct Work(Cell<usize>);

impl Work {
    const LIMIT_MIB: usize = 1024;
    /// How many of them can be to try all the values of some texts, and not only a few.
    const WHOLE: usize = (Self::LIMIT_MIB << 20) / 4;
    /// What looking at a value takes, however short it is.
    const LEAST: usize = 16;

    /// The limit, once it has been passed. From there nothing else is tried.
    pub fn problem(&self) -> Option<String> {
        let limit = Self::LIMIT_MIB;
        (self.0.get() > limit << 20).then(|| format!("values of the variables <= {limit} MiB"))
    }

    fn add(&self, bytes: usize) {
        self.0.set(self.0.get().saturating_add(bytes + Self::LEAST));
    }
}

/// A text that is compared with others.
pub struct Reading<'t> {
    text: &'t str,
    /// Its variable, when it is not only what is written.
    name: Option<String>,
    /// All that it can be, if that does not depend on several variables. Of an address, its positions.
    domain: Option<Domain>,
    /// Bytes that have to be read to compare it.
    size: usize,
}

/// Combinations of values up to which all of them are tried, where looking at each one is slow.
pub const COMBINATIONS: usize = 1_000;
/// And where it is fast.
pub const MANY_COMBINATIONS: usize = 1 << 20;

impl<'a> Values<'a> {
    pub fn new(variables: BTreeMap<&'a str, (&'a Value, usize)>, work: Rc<Work>) -> Self {
        Values { variables, work }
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

    /// Looks for something in a text, with the values that its variables can have at the same time. With
    /// more than `most` combinations, it only looks at some of them. `shown` is how a value is written in
    /// the text.
    pub fn find<T>(
        &self,
        text: &str,
        most: usize,
        shown: &dyn Fn(&str) -> String,
        mut look: impl FnMut(&str) -> Option<T>,
    ) -> Option<T> {
        let mut found = None;
        self.each(&[text], most, shown, &mut |texts| {
            found = look(&texts[0]);
            match found {
                Some(_) => ControlFlow::Break(()),
                None => ControlFlow::Continue(()),
            }
        });
        found
    }

    /// Whether a text can be blank with some of the values.
    pub fn can_be_blank(&self, text: &str) -> bool {
        let is_blank = |text: &str| text.trim().is_empty().then_some(());
        let rest = text::replace(text, |placeholder| {
            matches!(placeholder, Placeholder::Variable(_)).then(String::new)
        });
        let found =
            is_blank(&rest).and_then(|()| self.find(text, COMBINATIONS, &str::to_string, is_blank));
        found.is_some()
    }

    /// Whether two variables can never have the same value.
    pub fn are_different(&self, one: &str, other: &str) -> bool {
        let avoids = |one, other| {
            let mut own = self.get(one).into_iter();
            own.any(|own| strings(&own["distinct-from"]).any(|name| name == other))
        };
        avoids(one, other) || avoids(other, one)
    }

    /// Prepares a text to compare it with others. Only what is written and a single variable are compared, so
    /// there is nothing for the rest. `read` is what counts of a text.
    pub fn reading<'t>(&self, text: &'t str, read: &dyn Fn(&str) -> String) -> Option<Reading<'t>> {
        if self.work.problem().is_some() {
            return None;
        }
        let shown = read(text);
        let Some(name) = text::single_variable(&shown) else {
            let is_written = text::placeholders(&shown).next().is_none();
            return is_written.then(|| Reading {
                text,
                name: None,
                size: shown.len(),
                domain: Some(Domain::List(vec![shown])),
            });
        };
        let variable = self.get(name)?;
        let domain = match variable["kind"] == "lookup" {
            false => Domain::of(variable),
            true => {
                let keys = Domain::of(self.get(self.source(name))?)?;
                let values = keys.all().filter_map(|key| variable["values"].get(&key));
                Some(Domain::List(values.map(plain).collect()))
            }
        };
        let mut size = 0;
        let domain = domain.map(|domain| match domain {
            Domain::List(values) => {
                let read = values.iter().map(|value| {
                    let value = read(&text::replace(text, |_| Some(value.clone())));
                    self.work.add(value.len());
                    size += value.len() + Work::LEAST;
                    value
                });
                Domain::List(read.collect())
            }
            // The others have nothing that can be read in another way.
            other => other,
        });
        Some(Reading {
            text,
            name: Some(name.to_string()),
            size,
            domain,
        })
    }

    /// Whether two texts can be the same with some of the values. In doubt, they are not.
    pub fn can_match(&self, one: &Reading, other: &Reading, read: &dyn Fn(&str) -> String) -> bool {
        let written = |reading: &Reading| match (&reading.name, &reading.domain) {
            (None, Some(Domain::List(values))) => values.first().cloned(),
            _ => None,
        };
        let names = [one, other].map(|reading| reading.name.as_deref());
        self.work.add(one.size + other.size);
        if self.work.problem().is_some() {
            return false;
        }
        let network = |name| self.get(name)?["network"].as_str();
        let networks = names.map(|name| name.and_then(network));
        let sources = names.map(|name| name.map(|name| self.source(name)));
        if let [Some(one), Some(other)] = names
            && self.are_different(one, other)
        {
            return false;
        }
        // Those that come from the same choice go together, as those of two that are different.
        let are_apart = match sources {
            [Some(one), Some(other)] => one != other && !self.are_different(one, other),
            _ => true,
        };
        // In one network, the same address is the same position.
        let are_comparable = networks[0] == networks[1];
        if let [Some(one), Some(other)] = [&one.domain, &other.domain]
            && are_apart
            && are_comparable
        {
            return one.meets(other);
        }
        if let (Some(address), Some(name), _) | (_, Some(name), Some(address)) =
            (written(one), names[1].or(names[0]), written(other))
            && self.get(name).is_some_and(|own| own["kind"] == "address")
        {
            return self.has_address(name, &address);
        }
        let mut is_same = false;
        let texts = [one.text, other.text];
        self.each(&texts, COMBINATIONS, &str::to_string, &mut |texts| {
            is_same = read(&texts[0]) == read(&texts[1]);
            match is_same {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            }
        });
        is_same
    }

    /// What the networks of a variable are part of, and the prefix that they have.
    pub fn networks(&self, name: &str) -> Option<(Network, u32)> {
        match Domain::of(self.get(name)?)? {
            Domain::Networks(pool, prefix) => Some((pool, prefix)),
            _ => None,
        }
    }

    /// Whether an address can be the one of a variable, which can be in too many networks to try them.
    fn has_address(&self, name: &str, address: &str) -> bool {
        let found = self.get(name).and_then(|variable| {
            let (pool, prefix) = self.networks(variable["network"].as_str()?)?;
            let is_plain = address
                .parse()
                .is_ok_and(|own: IpAddr| own.to_string() == address);
            let position = pool.position(prefix, address).filter(|_| is_plain)?;
            let same = Domain::List(vec![position.to_string()]);
            Some(Domain::of(variable)?.meets(&same))
        });
        found.unwrap_or_default()
    }

    /// The variable from which the value of another one comes, or itself.
    fn source<'b>(&'b self, name: &'b str) -> &'b str {
        let from = self
            .get(name)
            .and_then(|variable| variable["from"].as_str());
        from.unwrap_or(name)
    }

    /// Calls a function with several texts, once for each combination of values that their variables can
    /// have. Returns whether it has been called with all of them. When a variable is not known, there are
    /// none.
    pub fn each(
        &self,
        texts: &[&str],
        most: usize,
        shown: &dyn Fn(&str) -> String,
        action: &mut dyn FnMut(&[String]) -> ControlFlow<()>,
    ) -> bool {
        if self.work.problem().is_some() {
            return false;
        }
        let mut plan = Plan::default();
        let templates = texts.iter().map(|text| plan.template(self, text));
        let Some(templates) = templates.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let sizes = texts.iter().map(|text| self.longest(text));
        let size = sizes.fold(plan.size + Work::LEAST, usize::saturating_add);
        let left = Work::WHOLE.saturating_sub(self.work.0.get());
        let are_few = plan.choose(most.min(left / size));
        let is_over = Cell::new(false);
        let mut visit = |values: &[String]| {
            let texts = templates.iter().map(|one| one.fill(values, shown));
            let texts: Vec<_> = texts.collect();
            self.work.add(texts.iter().map(String::len).sum());
            let flow = action(&texts);
            is_over.set(flow.is_break());
            flow
        };
        let mut search = Search {
            plan: &plan,
            work: &self.work,
            round: None,
            values: Vec::new(),
            steps: usize::MAX,
        };
        if are_few {
            let is_whole = search.run(&mut visit).is_continue();
            return is_whole && plan.is_whole();
        }
        for round in 0..plan.rounds() {
            search.round = Some(round);
            search.steps = Search::STEPS + plan.parts.len();
            let _ = search.run(&mut |values| {
                let _ = visit(values);
                // The next one is of another round.
                ControlFlow::Break(())
            });
            if is_over.get() {
                break;
            }
        }
        false
    }
}

/// The variables on which some texts depend, each one after those on which it depends.
#[derive(Default)]
struct Plan<'a> {
    parts: Vec<Part<'a>>,
    places: BTreeMap<&'a str, usize>,
    /// For each name, the places of those that cannot have its value.
    named: BTreeMap<&'a str, Vec<usize>>,
    /// Bytes of the longest value of all of them.
    size: usize,
}

struct Part<'a> {
    source: Source<'a>,
    /// The earlier ones that cannot have the same value.
    different: Vec<usize>,
}

enum Source<'a> {
    /// Any of its values. Those of an address are positions of the network of another one.
    Free {
        domain: Domain,
        network: Option<usize>,
        /// Those that are tried, when they are not all.
        some: Option<Vec<String>>,
    },
    Lookup(usize, &'a Map<String, Value>),
    Text(Template<'a>),
}

/// A text in pieces: what is written, and the place of the variable that comes after it.
struct Template<'a>(Vec<(&'a str, Option<usize>)>);

impl Template<'_> {
    fn fill(&self, values: &[String], shown: &dyn Fn(&str) -> String) -> String {
        let mut text = String::new();
        for (written, place) in &self.0 {
            text.push_str(written);
            text.extend(place.map(|place| shown(&values[place])));
        }
        text
    }
}

impl<'a> Plan<'a> {
    fn template(&mut self, values: &Values<'a>, text: &'a str) -> Option<Template<'a>> {
        let mut pieces = Vec::new();
        let mut end = 0;
        for (placeholder, written) in text::placeholders(text) {
            if let Placeholder::Variable(name) = placeholder {
                let start = written.as_ptr() as usize - text.as_ptr() as usize;
                pieces.push((&text[end..start], Some(self.add(values, name)?)));
                end = start + written.len();
            }
        }
        pieces.push((&text[end..], None));
        Some(Template(pieces))
    }

    /// The place of a variable, which is added with those on which it depends.
    fn add(&mut self, values: &Values<'a>, name: &str) -> Option<usize> {
        if let Some(place) = self.places.get(name) {
            return Some(*place);
        }
        let (name, (variable, size)) = values.variables.get_key_value(name)?;
        let variable: &'a Value = variable;
        let mut other = |key: &str, kind: &str| {
            let name = variable[key].as_str()?;
            let is_right = values.get(name)?["kind"] == kind;
            is_right.then(|| self.add(values, name))?
        };
        let source = match variable["kind"].as_str()? {
            "lookup" => Source::Lookup(other("from", "choice")?, variable["values"].as_object()?),
            "text" if *size == 0 => return None,
            "text" => Source::Text(self.template(values, variable["value"].as_str()?)?),
            kind => Source::Free {
                network: match kind {
                    "address" => Some(other("network", "network")?),
                    _ => None,
                },
                domain: Domain::of(variable)?,
                some: None,
            },
        };
        let place = self.parts.len();
        let mut different = self.named.remove(name).unwrap_or_default();
        for other in strings(&variable["distinct-from"]) {
            match self.places.get(other) {
                Some(place) => different.push(*place),
                None => self.named.entry(other).or_default().push(place),
            }
        }
        self.parts.push(Part { source, different });
        self.places.insert(name, place);
        self.size = self.size.saturating_add(size + Work::LEAST);
        Some(place)
    }

    /// Chooses the values that are tried of each variable, so that there are up to `most` combinations:
    /// all of them in those that have few, and the ends in the others. Returns whether they are not more.
    fn choose(&mut self, most: usize) -> bool {
        let mut free = Vec::new();
        let mut total = 1u128;
        for part in &mut self.parts {
            if let Source::Free { domain, some, .. } = &mut part.source {
                let ends = some.insert(domain.ends()).len() as u128;
                total = total.saturating_mul(ends);
                free.push((domain.size(), ends, some));
            }
        }
        if total > most as u128 {
            return false;
        }
        free.sort_by_key(|(size, ..)| *size);
        for (size, ends, some) in free {
            let whole = (total / ends.max(1)).saturating_mul(size);
            if whole <= most as u128 {
                total = whole;
                *some = None;
            }
        }
        true
    }

    fn some(&self) -> impl Iterator<Item = &Vec<String>> {
        self.parts.iter().filter_map(|part| match &part.source {
            Source::Free { some, .. } => some.as_ref(),
            _ => None,
        })
    }

    fn is_whole(&self) -> bool {
        self.some().next().is_none()
    }

    /// Enough to try each one of the chosen values once.
    fn rounds(&self) -> usize {
        self.some().map(Vec::len).max().unwrap_or(1)
    }
}

/// Gives values to the variables of a plan, one after another.
struct Search<'a> {
    plan: &'a Plan<'a>,
    work: &'a Work,
    /// Each one starts with other values, and ends with the first combination that is possible.
    round: Option<usize>,
    values: Vec<String>,
    /// Those that are left to give up.
    steps: usize,
}

impl Search<'_> {
    const STEPS: usize = 1_000;
    /// How many more are tried of a variable that has to be different from others.
    const OTHERS: usize = 100;

    fn run(&mut self, visit: &mut dyn FnMut(&[String]) -> ControlFlow<()>) -> ControlFlow<()> {
        let plan = self.plan;
        let Some(part) = plan.parts.get(self.values.len()) else {
            return visit(&self.values);
        };
        let (domain, network, some) = match &part.source {
            Source::Free {
                domain,
                network,
                some,
            } => (domain, network, some),
            Source::Lookup(from, values) => {
                return match values.get(&self.values[*from]) {
                    Some(value) => self.give(part, plain(value), visit),
                    None => ControlFlow::Continue(()),
                };
            }
            Source::Text(template) => {
                let value = template.fill(&self.values, &str::to_string);
                return self.give(part, value, visit);
            }
        };
        let network = network.map(|place| Network::parse(&self.values[place]));
        let address = |position: String| match network {
            None => Some(position),
            Some(network) => {
                let position = position.parse().ok()?;
                let network = network.filter(|network| position <= network.last_host())?;
                Some(network.address(position).to_string())
            }
        };
        let Some(some) = some else {
            for value in domain.all().filter_map(address) {
                self.give(part, value, visit)?;
            }
            return ControlFlow::Continue(());
        };
        let start = self.round.map_or(0, |round| round % some.len().max(1));
        let is_bound = self.round.is_some() && !part.different.is_empty();
        let others = domain.all().take(if is_bound { Self::OTHERS } else { 0 });
        let chosen = some[start..].iter().chain(&some[..start]).cloned();
        for value in chosen.chain(others).filter_map(address) {
            self.give(part, value, visit)?;
        }
        ControlFlow::Continue(())
    }

    /// Goes on with the next variable, if this one can have the value.
    fn give(
        &mut self,
        part: &Part,
        value: String,
        visit: &mut dyn FnMut(&[String]) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.steps = self.steps.saturating_sub(1);
        self.work.add(value.len());
        if self.steps == 0 || self.work.problem().is_some() {
            return ControlFlow::Break(());
        }
        let mut different = part.different.iter();
        if different.any(|other| self.values[*other] == value) {
            return ControlFlow::Continue(());
        }
        self.values.push(value);
        let flow = self.run(visit);
        self.values.pop();
        flow
    }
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
    /// Whether some more can be looked at, and there is still enough for the rest of the certification.
    fn has_room(&self, amount: usize, bytes: usize) -> bool {
        self.known.len() + amount <= EXPRESSIONS_LIMIT / 2
            && self.size + amount.saturating_mul(bytes) <= (EXPRESSIONS_LIMIT_MIB << 20) / 2
    }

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
    structure::visit(node, value, &mut |pointer, value, nodes| {
        let Some(text) = value.as_str() else {
            return;
        };
        if structure::keyword(nodes, "x-regex").is_some()
            && values.longest(text) <= 2 * super::variables::VALUE_LIMIT
            && !(text::placeholders(text).next().is_some() && admits_any(text))
        {
            let most = match expressions.has_room(COMBINATIONS, values.longest(text)) {
                true => COMBINATIONS,
                false => 0,
            };
            let problem = values.find(text, most, &regex::escape, |expression| {
                // Those of the machines only exist in the lab, and are always an address.
                expressions.problem(&text::replace(expression, |_| Some("10".into())))
            });
            if let Some((code, limit)) = problem {
                report(pointer, code, &limit);
            }
        }
        let range = structure::keyword(nodes, "x-range").and_then(Value::as_array);
        if let Some([lowest, highest]) = range.map(Vec::as_slice)
            && let Some(variable) = text::single_variable(text).and_then(|name| values.get(name))
        {
            // Of what is written, a zero before a number is a mistake. Among random digits there can be one.
            let is_written = matches!(variable["kind"].as_str(), Some("choice" | "lookup"));
            let wrong = values.find(text, COMBINATIONS, &str::to_string, |value| {
                let number = whole_number(value).filter(|_| !is_written || !has_zeros(value));
                let is_inside = lowest.as_f64() <= number && number <= highest.as_f64();
                (!is_inside).then_some(number)
            });
            match wrong {
                None => {}
                Some(None) => report(pointer, Code::NotANumber, text),
                Some(_) => report(pointer, Code::OutOfRange, &format!("{lowest} - {highest}")),
            }
        }
    });
}

/// A number written only with digits, and its sign if it is negative.
fn whole_number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let is_right = !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit());
    text.parse().ok().filter(|_| is_right)
}

/// Whether a whole number has zeros that do not count.
fn has_zeros(number: &str) -> bool {
    number != "0" && number.trim_start_matches('-').starts_with('0')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// All that some texts become, and whether nothing else is possible.
    fn tried(group: &Value, texts: &[&str], most: usize) -> (Vec<String>, bool) {
        let group = group.as_object().unwrap().iter();
        let variables = group.map(|(name, variable)| (name.as_str(), (variable, 10)));
        let values = Values::new(variables.collect(), Rc::default());
        let mut found = Vec::new();
        let is_whole = values.each(texts, most, &str::to_string, &mut |texts| {
            found.push(texts.join(" "));
            ControlFlow::Continue(())
        });
        (found, is_whole)
    }

    #[test]
    fn all_the_combinations_are_tried_when_they_are_few() {
        let group = json!({
            "a": { "kind": "choice", "values": ["x", "y"], "distinct-from": ["b"] },
            "b": { "kind": "choice", "values": ["y", "z"] },
            "c": { "kind": "lookup", "from": "a", "values": { "x": 1, "y": 2, "z": 3 } },
            "d": { "kind": "text", "value": "{{var.c}}{{var.a}}" },
            "n": { "kind": "network", "pool": "10.0.0.0/23", "prefix": 24 },
            "o": { "kind": "address", "network": "n", "minimum": 254, "maximum": 255 },
        });
        for (texts, expected) in [
            (&["{{var.a}}{{var.b}}"][..], &["xy", "xz", "yz"][..]),
            (
                &["{{var.c}}", "{{var.d}} {{other}}"],
                &["1 1x {{other}}", "2 2y {{other}}"],
            ),
            // There is nothing in the last position of a network.
            (&["{{var.o}}"], &["10.0.0.254", "10.0.1.254"]),
            (&["-"], &["-"]),
        ] {
            assert_eq!(
                tried(&group, texts, 10),
                (expected.iter().map(|t| t.to_string()).collect(), true)
            );
        }
        assert_eq!(tried(&group, &["{{var.none}}"], 10), (Vec::new(), false));
    }

    #[test]
    fn two_texts_match_only_if_some_values_do_it() {
        let group = json!({
            "a": { "kind": "choice", "values": ["*x*", 2], "distinct-from": ["b"] },
            "b": { "kind": "choice", "values": ["x", 2] },
            "c": { "kind": "choice", "values": [2, 3] },
            "of-a": { "kind": "lookup", "from": "a", "values": { "*x*": 2, "2": "x" } },
            "of-b": { "kind": "lookup", "from": "b", "values": { "x": "w", "2": "x" } },
            "of-c": { "kind": "lookup", "from": "c", "values": { "2": 1, "3": "x", "4": "z" } },
            "n": { "kind": "integer", "minimum": 1, "maximum": 1_000_000_000 },
            "s": { "kind": "string", "length": 9, "characters": "digits" },
            "t": { "kind": "text", "value": "{{var.c}}0" },
            "office": { "kind": "network", "pool": "10.0.0.0/8", "prefix": 24 },
            "shop": { "kind": "network", "pool": "10.0.0.0/8", "prefix": 24, "distinct-from": ["office"] },
            "low": { "kind": "address", "network": "office", "minimum": 5, "maximum": 9 },
            "mid": { "kind": "address", "network": "office", "minimum": 9, "maximum": 20 },
            "high": { "kind": "address", "network": "office", "minimum": 10, "maximum": 20 },
            "away": { "kind": "address", "network": "shop", "minimum": 5, "maximum": 9 },
        });
        let group = group.as_object().unwrap().iter();
        let variables = group.map(|(name, variable)| (name.as_str(), (variable, 40)));
        let values = Values::new(variables.collect(), Rc::default());
        let can_match = |texts: [&str; 2]| {
            let [one, other] = texts.map(|text| values.reading(text, &text::visible));
            Some(values.can_match(&one?, &other?, &text::visible))
        };
        for (one, other, expected) in [
            // What is read, which is not always what is written.
            ("{{var.a}}", "**x**", Some(true)),
            ("`{{var.a}}`", "x", Some(false)),
            ("{{var.a}}", "{{var.b}}", Some(false)),
            ("{{var.a}}", "{{var.c}}", Some(true)),
            ("{{var.a}}", "{{var.of-a}}", Some(false)),
            ("{{var.of-a}}", "{{var.of-b}}", Some(false)),
            ("{{var.of-a}}", "{{var.of-c}}", Some(true)),
            ("{{var.of-c}}", "z", Some(false)),
            ("{{var.n}}", "5000", Some(true)),
            ("{{var.n}}", "05000", Some(false)),
            ("{{var.n}}", "{{var.s}}", Some(true)),
            ("{{var.t}}", "30", Some(true)),
            ("{{var.t}}", "{{var.c}}", Some(false)),
            ("{{var.low}}", "{{var.mid}}", Some(true)),
            ("{{var.low}}", "{{var.high}}", Some(false)),
            ("{{var.low}}", "{{var.away}}", Some(false)),
            ("{{var.low}}", "10.77.3.6", Some(true)),
            ("10.77.3.10", "{{var.low}}", Some(false)),
            ("{{var.a}} or {{var.b}}", "x", None),
            ("{{var.none}}", "x", None),
        ] {
            assert_eq!(can_match([one, other]), expected, "{one} {other}");
            assert_eq!(can_match([other, one]), expected, "{other} {one}");
        }
    }

    #[test]
    fn nothing_is_tried_from_the_limit() {
        let group = json!({ "a": { "kind": "choice", "values": ["x", "y"] } });
        let variables = BTreeMap::from([("a", (&group["a"], 1))]);
        let values = Values::new(variables, Rc::default());
        let find = || {
            values.find("{{var.a}}", 10, &str::to_string, |text| {
                (text == "y").then_some(())
            })
        };
        assert!(find().is_some() && values.reading("{{var.a}}", &str::to_string).is_some());
        assert_eq!(values.work.problem(), None);
        values.work.add(Work::LIMIT_MIB << 20);
        assert!(find().is_none() && values.reading("{{var.a}}", &str::to_string).is_none());
        assert!(values.work.problem().is_some());
    }

    #[test]
    fn only_some_are_tried_when_they_are_many() {
        let group = json!({
            "a": { "kind": "integer", "minimum": 1, "maximum": 1000, "distinct-from": ["b", "c"] },
            "b": { "kind": "integer", "minimum": 1, "maximum": 1000 },
            "c": { "kind": "integer", "minimum": 1, "maximum": 1000, "distinct-from": ["b"] },
        });
        let text = ["{{var.a}} {{var.b}} {{var.c}}"];
        // The ends of the three, which cannot be different, have to take another value.
        let (found, is_whole) = tried(&group, &text, 0);
        assert!(!is_whole && found.len() == 2, "{found:?}");
        for text in found {
            let values: std::collections::BTreeSet<_> = text.split(' ').collect();
            assert_eq!(values.len(), 3, "{text}");
        }
        // All the values of one, with the ends of the other.
        let (found, is_whole) = tried(&group, &["{{var.a}} {{var.b}}"], 2000);
        assert!(!is_whole && found.len() == 1998, "{}", found.len());
    }
}
