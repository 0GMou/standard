//! The ranges of the networks of a lab.

use std::ops::ControlFlow;

use serde_json::Value;

use super::values::{COMBINATIONS, MANY_COMBINATIONS, Values};
use crate::certification::list;
use crate::diagnostic::{Code, Diagnostic, Severity};
use crate::document::Document;
use crate::network::Network;
use crate::text;

pub fn check(lab: &Document, values: &Values, diagnostics: &mut Vec<Diagnostic>) {
    let networks = list(&lab.value["networks"]);
    for (index, network) in networks.iter().enumerate() {
        // A cable has no range.
        let Some(cidr) = network["cidr"].as_str() else {
            continue;
        };
        let mut report = |code, arguments: &[&str]| {
            let pointer = format!("/networks/{index}/cidr");
            diagnostics.push(lab.diagnostic(code, &pointer, arguments));
        };
        if let Some((code, arguments)) = problem(lab, values, &network["id"], cidr) {
            let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
            report(code, &arguments);
        }
        let earlier = networks[..index].iter();
        let found = earlier.filter_map(|other| shared(lab, values, other, network));
        // The worst one is enough.
        let is_warning = |code: Code| code.severity() == Severity::Warning;
        if let Some((code, arguments)) = found.min_by_key(|(code, _)| is_warning(*code)) {
            report(code, &arguments);
        }
    }
}

fn cards(machine: &Value) -> impl Iterator<Item = &Value> {
    let cards = list(&machine["interfaces"]).iter();
    cards.map(|interface| &interface["network"])
}

/// That a network is one with any value of its variables, and has room for its machines.
fn problem(lab: &Document, values: &Values, id: &Value, cidr: &str) -> Option<(Code, Vec<String>)> {
    let machines = list(&lab.value["machines"]).iter();
    let connected = machines.flat_map(cards).filter(|name| *name == id).count();
    values.find(cidr, MANY_COMBINATIONS, &str::to_string, |cidr| {
        let written = cidr.to_string();
        let Some(range) = Network::parse(cidr) else {
            return Some((Code::InvalidNetwork, vec![written]));
        };
        if range.is_reserved() {
            return Some((Code::ReservedNetwork, vec![written]));
        }
        let room = range.last_host();
        (room < connected.max(1) as u128).then(|| {
            let arguments = vec![written, room.to_string(), connected.to_string()];
            (Code::NoRoom, arguments)
        })
    })
}

/// Whether two networks have addresses in common. Apart, they can be two offices that use the same ones. But
/// a machine with a card in both does not know through which one to go.
fn shared<'a>(
    lab: &'a Document,
    values: &Values,
    one: &'a Value,
    other: &'a Value,
) -> Option<(Code, Vec<&'a str>)> {
    let ranges = [one["cidr"].as_str()?, other["cidr"].as_str()?];
    let mut machines = list(&lab.value["machines"]).iter();
    let joined = machines.find(|machine| {
        let is_in = |network: &Value| cards(machine).any(|name| *name == network["id"]);
        is_in(one) && is_in(other)
    });
    let ids = [other, one].map(|network| network["id"].as_str().unwrap_or_default());
    match (overlap(values, ranges), joined) {
        (Overlap::Never, _) => None,
        (Overlap::Always, Some(machine)) => {
            let machine = machine["id"].as_str().unwrap_or_default();
            Some((Code::OverlappingNetworks, [&ids[..], &[machine]].concat()))
        }
        _ => Some((Code::SharedRange, ids.into())),
    }
}

/// Whether two ranges overlap, with the values of their variables.
#[derive(Debug, PartialEq)]
enum Overlap {
    Never,
    Sometimes,
    Always,
}

/// Bits of an address from which two networks are the same once in a million times, or less.
const RARE: usize = 20;

fn overlap(values: &Values, ranges: [&str; 2]) -> Overlap {
    if ranges[0] == ranges[1] {
        return Overlap::Always;
    }
    let names = ranges.map(text::single_variable);
    let parts = [0, 1].map(|index| match names[index] {
        Some(name) => values.networks(name),
        None => Network::parse(ranges[index]).map(|network| (network, network.prefix())),
    });
    // There can be too many to try them.
    if let [Some((pool, prefix)), Some((other, size))] = parts {
        let are_different =
            matches!(names, [Some(one), Some(other)] if values.are_different(one, other));
        if !pool.overlaps(other) || prefix == size && are_different {
            return Overlap::Never;
        }
        // Of all the parts of the larger pool that are as large as the larger network, it is only in one.
        let parts = pool.prefix().min(other.prefix())..prefix.min(size);
        return match parts.len() {
            0 => Overlap::Always,
            1..RARE => Overlap::Sometimes,
            _ => Overlap::Never,
        };
    }
    let (mut some, mut all) = (false, true);
    let is_whole = values.each(&ranges, COMBINATIONS, &str::to_string, &mut |ranges| {
        let networks = [0, 1].map(|index| Network::parse(&ranges[index]));
        let is_shared = matches!(networks, [Some(one), Some(other)] if one.overlaps(other));
        some |= is_shared;
        all &= is_shared;
        ControlFlow::Continue(())
    });
    match (some, all && is_whole) {
        (false, _) => Overlap::Never,
        (true, true) => Overlap::Always,
        (true, false) => Overlap::Sometimes,
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use serde_json::json;

    use super::*;

    #[test]
    fn two_ranges_can_overlap_with_some_values() {
        let network = |pool: &str, prefix: u32, other: &[&str]| json!({ "kind": "network", "pool": pool, "prefix": prefix, "distinct-from": other });
        let group = json!({
            "a": network("10.0.0.0/8", 24, &["b", "c"]),
            "b": network("10.0.0.0/8", 24, &[]),
            "c": network("10.0.0.0/8", 25, &[]),
            "d": network("10.7.0.0/16", 24, &[]),
            "only": network("10.7.1.0/24", 24, &[]),
            "wide": network("fd00::/8", 64, &[]),
            "n": { "kind": "integer", "minimum": 1, "maximum": 200 },
        });
        let group = group.as_object().unwrap().iter();
        let variables = group.map(|(name, variable)| (name.as_str(), (variable, 20)));
        let values = Values::new(variables.collect(), Rc::default());
        for (one, other, expected) in [
            ("10.1.0.0/16", "10.1.2.0/24", Overlap::Always),
            ("10.1.0.0/16", "10.2.2.0/24", Overlap::Never),
            ("10.1.0.0/16", "fd00::/64", Overlap::Never),
            ("{{var.a}}", "{{var.a}}", Overlap::Always),
            ("{{var.a}}", "{{var.b}}", Overlap::Never),
            // They are never the same, but one can be inside the other.
            ("{{var.a}}", "{{var.c}}", Overlap::Sometimes),
            ("{{var.a}}", "{{var.d}}", Overlap::Sometimes),
            ("{{var.a}}", "10.0.0.0/8", Overlap::Always),
            ("{{var.a}}", "10.1.2.0/24", Overlap::Sometimes),
            ("{{var.only}}", "10.7.1.128/25", Overlap::Always),
            ("{{var.only}}", "10.7.0.0/16", Overlap::Always),
            ("{{var.only}}", "10.8.0.0/16", Overlap::Never),
            ("{{var.wide}}", "fd00:1::/64", Overlap::Never),
            (
                "10.{{var.n}}.0.0/16",
                "10.{{var.n}}.2.0/24",
                Overlap::Always,
            ),
            ("10.{{var.n}}.0.0/16", "10.7.0.0/16", Overlap::Sometimes),
            ("10.{{var.n}}.0.0/16", "10.0.0.0/16", Overlap::Never),
            ("10.{{var.none}}.0.0/16", "10.0.0.0/8", Overlap::Never),
        ] {
            assert_eq!(overlap(&values, [one, other]), expected, "{one} {other}");
            assert_eq!(overlap(&values, [other, one]), expected, "{other} {one}");
        }
    }
}
