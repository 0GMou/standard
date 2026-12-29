//! Images, machines and networks.

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use serde_json::Value;

use super::values::{MANY_COMBINATIONS, Values};
use super::variables::{self, Lengths};
use crate::certification::{Certification, list, strings};
use crate::cloud;
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;
use crate::network::Network;
use crate::text;

pub fn check<'a>(
    certification: &'a Certification,
    lengths: &Lengths<'a>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for image in certification.data[&Kind::Image].values() {
        image_rules(image, diagnostics);
        installation_rules(certification, image, diagnostics);
    }
    for (id, lab) in &certification.data[&Kind::Lab] {
        let values = variables::values(certification, lengths, lab);
        ranges(lab, &values, diagnostics);
        lab_rules(certification, id, lab, &values, diagnostics);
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
        && value["shell"]["configuration"].is_null()
    {
        // It is only reached by its console, and that text is all that is kept of it.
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
    // Only computers with an x86-64 processor have BIOS.
    let is_arm = |source: &Value| {
        let own = source.get("architecture");
        own.unwrap_or(&value["architecture"]) == "arm64"
    };
    let mut disks = list(&value["sources"])
        .iter()
        .filter(|source| is_disk(source));
    if value["firmware"] == "bios" && disks.any(is_arm) {
        let keys = ["`firmware = \"bios\"`, `architecture = \"arm64\"`"];
        diagnostics.push(image.diagnostic(Code::ConflictingKeys, "/firmware", &keys));
    }
}

/// Installers that the application starts by itself.
fn installation_rules(
    certification: &Certification,
    image: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let value = &image.value;
    for (index, source) in list(&value["sources"]).iter().enumerate() {
        let pointer = format!("/sources/{index}");
        let is_installer = source["format"] == "iso";
        let Some(installation) = source.get("installation") else {
            if is_installer {
                let pointer = format!("{pointer}/format");
                diagnostics.push(image.diagnostic(Code::NotInstallable, &pointer, &[]));
            }
            continue;
        };
        let pointer = format!("{pointer}/installation");
        let mut conflict = |keys: String| {
            diagnostics.push(image.diagnostic(Code::ConflictingKeys, &pointer, &[&keys]));
        };
        if !is_installer {
            conflict(format!("`installation`, `format = {}`", source["format"]));
        }
        let kickstart = installation["kickstart"].as_str();
        let (key, system) = match kickstart {
            Some(_) => ("kickstart", ("linux", "cloud-init")),
            None => ("editions", ("windows", "windows-unattend")),
        };
        if value["os"] != system.0 || value["initialization"] != system.1 {
            conflict(format!("`{key}`, `os`, `initialization`"));
        }
        if value["firmware"] == "bios" {
            conflict("`installation`, `firmware = \"bios\"`".into());
        }
        if let Some(file) = kickstart {
            kickstart_rules(certification, file, diagnostics);
        }
    }
}

/// What would only be noticed in the middle of an installation.
fn kickstart_rules(certification: &Certification, file: &str, diagnostics: &mut Vec<Diagnostic>) {
    const SECTIONS: [&str; 8] = [
        "%pre",
        "%pre-install",
        "%post",
        "%onerror",
        "%traceback",
        "%packages",
        "%addon",
        "%certificate",
    ];
    const ONLINE: [&str; 7] = [
        "nfs",
        "url",
        "ostreesetup",
        "ostreecontainer",
        "realm",
        "rdp",
        "rhsm",
    ];
    let content = match crate::folder::read_text(&certification.root, file) {
        Ok(content) => content,
        Err(problem) => return diagnostics.push(problem),
    };
    let mut report = |code, line, argument: &str| {
        let mut found = Diagnostic::of_file(code, file, &[argument]);
        found.line = line;
        diagnostics.push(found);
    };
    let mut open = None;
    for (index, line) in content.lines().enumerate() {
        let word = line.split_whitespace().next().unwrap_or_default();
        if word == "%end" {
            open = None;
        } else if SECTIONS.contains(&word) {
            if let Some((name, line)) = open.replace((word, index + 1)) {
                report(Code::UnclosedSection, line, name);
            }
        } else if open.is_none() && ONLINE.contains(&word) {
            report(Code::OfflineInstallation, index + 1, word);
        }
    }
    if let Some((name, line)) = open {
        report(Code::UnclosedSection, line, name);
    }
}

/// That every network is one with any value of its variables, and has room for its machines.
fn ranges(lab: &Document, values: &Values, diagnostics: &mut Vec<Diagnostic>) {
    let machines = list(&lab.value["machines"]).iter();
    let cards: Vec<_> = machines
        .flat_map(|machine| list(&machine["interfaces"]))
        .filter_map(|interface| interface["network"].as_str())
        .collect();
    for (index, network) in list(&lab.value["networks"]).iter().enumerate() {
        if network["kind"] == "link" {
            continue;
        }
        let cidr = network["cidr"].as_str().unwrap_or_default();
        let connected = cards.iter().filter(|name| network["id"] == **name).count();
        let problem = values.find(cidr, MANY_COMBINATIONS, &str::to_string, |cidr| {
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
        });
        if let Some((code, arguments)) = problem {
            let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
            let pointer = format!("/networks/{index}/cidr");
            diagnostics.push(lab.diagnostic(code, &pointer, &arguments));
        }
    }
}

fn lab_rules(
    certification: &Certification,
    id: &str,
    lab: &Document,
    values: &Values,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let networks = list(&lab.value["networks"]);
    let mut addresses = BTreeSet::new();
    let mut ends: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, machine) in list(&lab.value["machines"]).iter().enumerate() {
        for amount in ["cpus", "memory-mib"] {
            let value = &machine[amount];
            if value["ideal"].as_u64() < value["minimum"].as_u64() {
                let pointer = format!("/machines/{index}/{amount}");
                diagnostics.push(lab.diagnostic(Code::IdealBelowMinimum, &pointer, &[]));
            }
        }
        if let Some(size) = installed_size(certification, machine)
            && machine["disk-gib"].as_u64() < Some(size)
        {
            let pointer = format!("/machines/{index}/disk-gib");
            let limit = format!("disk-gib >= {size}");
            diagnostics.push(lab.diagnostic(Code::OutOfRange, &pointer, &[&limit]));
        }
        if machine["learner-access"] == false && !list(&machine["pages"]).is_empty() {
            let pointer = format!("/machines/{index}/pages");
            let keys = ["`pages`, `learner-access = false`"];
            diagnostics.push(lab.diagnostic(Code::ConflictingKeys, &pointer, &keys));
        }
        // The application could not enter to bring them.
        if machine["empty"] == true && !list(&machine["pages"]).is_empty() {
            let pointer = format!("/machines/{index}/pages");
            let code = Code::UnsupportedBySystem;
            diagnostics.push(lab.diagnostic(code, &pointer, &["pages", EMPTY]));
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
            let is_link = network["kind"] == "link";
            let cards = ends.entry(name).or_default();
            *cards += 1;
            if is_link && *cards > 2 {
                let pointer = format!("{pointer}/network");
                diagnostics.push(lab.diagnostic(Code::TooManyEnds, &pointer, &[name]));
            }
            let Some(address) = interface["address"].as_str() else {
                continue;
            };
            let pointer = format!("{pointer}/address");
            if is_link {
                let keys = ["`address`, `kind = \"link\"`"];
                diagnostics.push(lab.diagnostic(Code::ConflictingKeys, &pointer, &keys));
                continue;
            }
            let cidr = network["cidr"].as_str().unwrap_or_default();
            if !belongs(values, address, cidr) {
                let arguments = [address, cidr];
                diagnostics.push(lab.diagnostic(Code::InvalidAddress, &pointer, &arguments));
            }
            // One of IPv6 can be written in several ways.
            let written: Result<IpAddr, &str> = address.parse().map_err(|_| address);
            if !addresses.insert((name, written)) {
                diagnostics.push(lab.diagnostic(Code::DuplicateAddress, &pointer, &[address]));
            }
        }
    }
    let known = list(&certification.manifest.value["learner-data"]);
    for (index, name) in strings(&lab.value["learner-data"]).enumerate() {
        if !known.iter().any(|datum| datum["id"] == name) {
            let pointer = format!("/learner-data/{index}");
            let arguments = [name, "[[learner-data]]"];
            diagnostics.push(lab.diagnostic(Code::UnknownReference, &pointer, &arguments));
        }
    }
    for (index, kind) in strings(&lab.value["cloud"]["resources"]).enumerate() {
        if cloud::manages_keys(kind) {
            let pointer = format!("/cloud/resources/{index}");
            diagnostics.push(lab.diagnostic(Code::RefusedResource, &pointer, &[kind]));
        }
    }
    // What is in the account cannot be kept with the machines.
    if lab.value["keep-prepared"] == true {
        for (index, step) in list(&lab.value["prepare"]).iter().enumerate() {
            if step["resource"].is_string() {
                let pointer = format!("/prepare/{index}/resource");
                let keys = ["`keep-prepared`, `resource`"];
                diagnostics.push(lab.diagnostic(Code::ConflictingKeys, &pointer, &keys));
            }
        }
    }
    let providers = providers(certification, id);
    if providers.is_empty() {
        diagnostics.push(lab.diagnostic(Code::NoCommonProvider, "", &[]));
    } else if providers.iter().all(|name| is_partial(name)) {
        let only_containers = providers.iter().all(|name| name == CONTAINER);
        whole_computers(lab, only_containers, diagnostics);
    }
}

/// What a lab asks for and its environments do not have, when all of them are containers or clouds.
fn whole_computers(lab: &Document, only_containers: bool, diagnostics: &mut Vec<Diagnostic>) {
    let mut report = |pointer: String, what: &str| {
        diagnostics.push(lab.diagnostic(Code::NeedsComputer, &pointer, &[what]));
    };
    for (index, network) in list(&lab.value["networks"]).iter().enumerate() {
        if network["kind"] == "link" {
            report(format!("/networks/{index}/kind"), "link");
        }
    }
    let machines = list(&lab.value["machines"]).iter().enumerate();
    for (index, machine) in machines.filter(|_| only_containers) {
        for (key, is_asked) in [
            ("extra-disks", !list(&machine["extra-disks"]).is_empty()),
            (
                "nested-virtualization",
                machine["nested-virtualization"] == true,
            ),
        ] {
            if is_asked {
                report(format!("/machines/{index}/{key}"), key);
            }
        }
    }
}

/// Size of the largest disk in which the application installs the image of a machine. No system can go
/// into a smaller one afterwards.
fn installed_size(certification: &Certification, machine: &Value) -> Option<u64> {
    let image = certification.get(Kind::Image, machine["image"].as_str()?)?;
    let sources = list(&image.value["sources"]).iter();
    let sizes = sources.filter_map(|source| source["installation"]["disk-gib"].as_u64());
    sizes.max()
}

fn has_variables(text: &str) -> bool {
    text::placeholders(text).next().is_some()
}

/// Whether an address is always inside a network, whatever values the variables get. The addresses reach
/// the systems of the learner, so nothing else can be written in their place.
fn belongs(values: &Values, address: &str, cidr: &str) -> bool {
    // A network that is not valid already has its own problem, as an unknown variable has.
    let is_inside = |address: &str| match Network::parse(cidr) {
        Some(network) => network.admits(address),
        None => !has_variables(cidr) && !has_variables(address),
    };
    let Some(name) = text::single_variable(address) else {
        return is_inside(address);
    };
    values
        .get(name)
        .is_none_or(|variable| match variable["kind"].as_str() {
            Some("address") => variable["network"].as_str() == text::single_variable(cidr),
            Some("choice") => list(&variable["values"])
                .iter()
                .all(|value| value.as_str().is_some_and(is_inside)),
            _ => false,
        })
}

/// What takes the place of the system in a machine that has none.
pub const EMPTY: &str = "empty";
/// And in one whose image does not say how to talk with it.
pub const MUTE: &str = "other, without shell";

/// System of a machine.
pub fn system<'a>(certification: &'a Certification, machine: &Value) -> Option<&'a str> {
    if machine["empty"] == true {
        return Some(EMPTY);
    }
    let image = certification.get(Kind::Image, machine["image"].as_str()?)?;
    match image.value["os"].as_str()? {
        "other" if image.value.get("shell").is_none() => Some(MUTE),
        system => Some(system),
    }
}

/// The system of a lab, when no machine of it can say which programs the learner uses.
pub fn without_record<'a>(certification: &'a Certification, lab: &str) -> Option<&'a str> {
    let machines = certification.machines(lab).iter();
    let mut systems = machines.filter_map(|machine| system(certification, machine));
    let first = systems.next()?;
    let has_none = |system: &str| ["other", MUTE, EMPTY].contains(&system);
    (has_none(first) && systems.all(has_none)).then_some(first)
}

/// Environments that can run every machine of a lab. A cloud one carries its service.
pub fn providers(certification: &Certification, lab: &str) -> BTreeSet<String> {
    let own_cloud = certification
        .get(Kind::Lab, lab)
        .and_then(|lab| lab.value["cloud"]["service"].as_str())
        .map(|service| BTreeSet::from([format!("cloud:{service}")]));
    let machines = certification.machines(lab).iter().filter_map(|machine| {
        if machine["empty"] == true {
            return Some(["hyper-v", "kvm", "proxmox"].map(String::from).into());
        }
        let image = certification.get(Kind::Image, machine["image"].as_str()?)?;
        let sources = list(&image.value["sources"]).iter();
        Some(sources.flat_map(source_providers).collect())
    });
    machines
        .reduce(|common: BTreeSet<String>, own| &common & &own)
        .or(own_cloud)
        .unwrap_or_default()
}

/// The environment that shares the system of the computer, and only has its files.
pub const CONTAINER: &str = "container";

/// Whether an environment does not give whole computers: it has no consoles and no cables.
pub fn is_partial(provider: &str) -> bool {
    provider == CONTAINER || provider.starts_with("cloud:")
}

/// Whether a lab can only run in containers, which have no services and no record of the programs.
pub fn only_in_containers(certification: &Certification, lab: &str) -> bool {
    let providers = providers(certification, lab);
    !providers.is_empty() && providers.iter().all(|name| name == CONTAINER)
}

pub fn source_providers(source: &Value) -> Vec<String> {
    match source["kind"].as_str().unwrap_or_default() {
        "container" => vec![CONTAINER.to_string()],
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
