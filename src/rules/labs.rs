//! Images, machines and networks.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;
use crate::network::Network;
use crate::text;

pub fn check(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    for image in certification.data[&Kind::Image].values() {
        image_rules(image, diagnostics);
    }
    for (id, lab) in &certification.data[&Kind::Lab] {
        lab_rules(certification, id, lab, diagnostics);
    }
}

fn image_rules(image: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let value = &image.value;
    if value["architecture"] != "x86-64" && value.get("cpu-level").is_some() {
        let keys = ["`architecture`, `cpu-level`"];
        diagnostics.push(image.diagnostic(Code::ConflictingKeys, "/cpu-level", &keys));
    }
    if value["os"] != "other" && value.get("shell").is_some() {
        let keys = [format!("`shell`, `os = {}`", value["os"])];
        diagnostics.push(image.diagnostic(Code::ConflictingKeys, "/shell", &[&keys[0]]));
    }
    let mut sources = list(&value["sources"]).iter();
    if let Some(index) = sources.position(|source| source["kind"] == "simulator")
        && value.get("shell").is_none()
    {
        // Nothing can be put inside of what a simulator has, so it is only reached by its console.
        let pointer = format!("/sources/{index}");
        diagnostics.push(image.diagnostic(Code::MissingShell, &pointer, &[]));
    }
    let is_disk = |source: &Value| source["kind"] == "disk" || source["kind"] == "learner";
    if value["initialization"] == "none"
        && value.get("credentials").is_none()
        && list(&value["sources"]).iter().any(is_disk)
    {
        diagnostics.push(image.diagnostic(Code::MissingCredentials, "", &[]));
    }
}

fn lab_rules(
    certification: &Certification,
    id: &str,
    lab: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let networks = list(&lab.value["networks"]);
    for (index, network) in networks.iter().enumerate() {
        if network["kind"] == "link" {
            continue;
        }
        let cidr = network["cidr"].as_str().unwrap_or_default();
        if !has_variables(cidr) && Network::parse(cidr).is_none() {
            let pointer = format!("/networks/{index}/cidr");
            diagnostics.push(lab.diagnostic(Code::InvalidNetwork, &pointer, &[cidr]));
        }
    }
    let mut addresses = BTreeSet::new();
    for (index, machine) in list(&lab.value["machines"]).iter().enumerate() {
        for amount in ["cpus", "memory-mib"] {
            let value = &machine[amount];
            if value["ideal"].as_u64() < value["minimum"].as_u64() {
                let pointer = format!("/machines/{index}/{amount}");
                diagnostics.push(lab.diagnostic(Code::IdealBelowMinimum, &pointer, &[]));
            }
        }
        for (position, interface) in list(&machine["interfaces"]).iter().enumerate() {
            let pointer = format!("/machines/{index}/interfaces/{position}");
            let name = interface["network"].as_str().unwrap_or_default();
            let Some(network) = networks.iter().find(|network| network["id"] == name) else {
                diagnostics.push(lab.diagnostic(
                    Code::UnknownReference,
                    &format!("{pointer}/network"),
                    &[name, "[[networks]]"],
                ));
                continue;
            };
            let Some(address) = interface["address"].as_str() else {
                continue;
            };
            let pointer = format!("{pointer}/address");
            if network["kind"] == "link" {
                let keys = ["`address`, `kind = \"link\"`"];
                diagnostics.push(lab.diagnostic(Code::ConflictingKeys, &pointer, &keys));
                continue;
            }
            let cidr = network["cidr"].as_str().unwrap_or_default();
            if !belongs(certification, lab, address, cidr) {
                let arguments = [address, cidr];
                diagnostics.push(lab.diagnostic(Code::InvalidAddress, &pointer, &arguments));
            }
            if !addresses.insert((name, address)) {
                diagnostics.push(lab.diagnostic(Code::DuplicateAddress, &pointer, &[address]));
            }
        }
    }
    if providers(certification, id).is_empty() {
        diagnostics.push(lab.diagnostic(Code::NoCommonProvider, "", &[]));
    }
}

fn has_variables(text: &str) -> bool {
    text::placeholders(text).next().is_some()
}

/// Whether an address is always inside a network, whatever values the variables get. The addresses reach
/// the systems of the learner, so nothing else can be written in their place.
fn belongs(certification: &Certification, lab: &Document, address: &str, cidr: &str) -> bool {
    let variable = |name: &str| {
        strings(&lab.value["variables"])
            .filter_map(|group| certification.get(Kind::Variables, group))
            .find_map(|group| group.value.get(name))
    };
    // A network that is not valid already has its own problem, as an unknown variable has.
    let is_inside = |address: &str| match Network::parse(cidr) {
        Some(network) => network.admits(address),
        None => !has_variables(cidr) && !has_variables(address),
    };
    let Some(name) = text::single_variable(address) else {
        return is_inside(address);
    };
    variable(name).is_none_or(|variable| match variable["type"].as_str() {
        Some("address") => variable["network"].as_str() == text::single_variable(cidr),
        Some("choice") => list(&variable["values"])
            .iter()
            .all(|value| value.as_str().is_some_and(is_inside)),
        _ => false,
    })
}

/// Environments that can run every machine of a lab. A cloud one carries its service.
pub fn providers(certification: &Certification, lab: &str) -> BTreeSet<String> {
    let own_cloud = certification
        .get(Kind::Lab, lab)
        .and_then(|lab| lab.value["cloud"]["service"].as_str())
        .map(|service| BTreeSet::from([format!("cloud:{service}")]));
    let machines = certification.machines(lab).iter().filter_map(|machine| {
        let image = certification.get(Kind::Image, machine["image"].as_str()?)?;
        let sources = list(&image.value["sources"]).iter();
        Some(sources.flat_map(source_providers).collect())
    });
    machines
        .reduce(|common: BTreeSet<String>, own| &common & &own)
        .or(own_cloud)
        .unwrap_or_default()
}

pub fn source_providers(source: &Value) -> Vec<String> {
    match source["kind"].as_str().unwrap_or_default() {
        "container" => vec!["container".to_string()],
        "cloud" => vec![format!(
            "cloud:{}",
            source["service"].as_str().unwrap_or_default()
        )],
        "simulator" => vec![format!(
            "simulator:{}",
            source["service"].as_str().unwrap_or_default()
        )],
        _ => strings(&source["providers"]).map(str::to_string).collect(),
    }
}
