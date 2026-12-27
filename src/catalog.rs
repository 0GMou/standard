//! A repository with several certifications and the index that describes them.

use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::certification::{self, Certification, list, unsupported_standard};
use crate::diagnostic::{Code, Diagnostic, has_errors, sort};
use crate::document::Document;
use crate::folder::{self, MANIFEST};
use crate::resolution;
use crate::structure;

pub const CATALOG: &str = "catalog.toml";
pub const INDEX: &str = "index.json";
pub const CERTIFICATIONS: &str = "certifications";

pub struct Report {
    /// Content of the index, present only when there are no errors.
    pub index: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Checks a catalog and all its certifications, without looking at the existing index.
pub fn read(root: &Path) -> Report {
    let mut diagnostics = Vec::new();
    let manifest =
        folder::read_text(root, CATALOG).and_then(|text| Document::parse(CATALOG, &text));
    let manifest = match manifest {
        Ok(manifest) => manifest,
        Err(diagnostic) => {
            return Report {
                index: None,
                diagnostics: vec![diagnostic],
            };
        }
    };
    match unsupported_standard(&manifest) {
        Some(problem) => diagnostics.push(problem),
        None => diagnostics.extend(structure::validate("catalog", &manifest)),
    }

    let mut entries = Vec::new();
    for name in folders(&root.join(CERTIFICATIONS), &mut diagnostics) {
        let folder = format!("{CERTIFICATIONS}/{name}");
        let report = certification::check(&root.join(&folder));
        diagnostics.extend(report.diagnostics.into_iter().map(|found| Diagnostic {
            file: format!("{folder}/{}", found.file),
            ..found
        }));
        if let Some(certification) = report.certification {
            let id = certification.manifest.value["id"]
                .as_str()
                .unwrap_or_default();
            if id != name {
                let problem = certification
                    .manifest
                    .diagnostic(Code::FolderMismatch, "/id", &[id]);
                diagnostics.push(Diagnostic {
                    file: format!("{folder}/{MANIFEST}"),
                    ..problem
                });
            }
            match entry(&certification, &folder) {
                Ok(entry) => entries.push(entry),
                Err(path) => {
                    let path = format!("{folder}/{path}");
                    diagnostics.push(Diagnostic::of_file(Code::MissingFile, &path, &[&path]));
                }
            }
        }
    }
    sort(&mut diagnostics);
    let index = (!has_errors(&diagnostics)).then(|| {
        let index = json!({
            "standard": manifest.value["standard"],
            "language": manifest.value["language"],
            "title": manifest.value["title"],
            "description": manifest.value["description"],
            "certifications": entries,
        });
        serde_json::to_string_pretty(&index).expect("plain JSON") + "\n"
    });
    Report { index, diagnostics }
}

/// Checks a catalog and that its index is up to date.
pub fn check(root: &Path) -> Vec<Diagnostic> {
    let Report {
        index,
        mut diagnostics,
    } = read(root);
    if let Some(index) = index
        && !(is_own_index(root)
            && fs::read(root.join(INDEX)).is_ok_and(|own| own == index.as_bytes()))
    {
        diagnostics.push(Diagnostic::of_file(Code::OutdatedIndex, INDEX, &[]));
    }
    diagnostics
}

/// Whether the index is a file of the catalog, and not a link to another place.
fn is_own_index(root: &Path) -> bool {
    fs::symlink_metadata(root.join(INDEX)).is_ok_and(|data| data.is_file())
}

/// Writes the index. A link in its place is replaced, and what it leads to stays as it is.
pub fn write_index(root: &Path, index: &str) -> io::Result<()> {
    let path = root.join(INDEX);
    if fs::symlink_metadata(&path).is_ok_and(|data| data.is_symlink()) {
        fs::remove_file(&path)?;
    }
    fs::write(path, index)
}

/// Names of the folders with certifications. A link could lead outside the catalog.
fn folders(root: &Path, diagnostics: &mut Vec<Diagnostic>) -> Vec<String> {
    let mut names = Vec::new();
    if fs::symlink_metadata(root).is_ok_and(|data| !data.is_dir()) {
        diagnostics.push(Diagnostic::of_file(Code::UnsafePath, CERTIFICATIONS, &[]));
        return names;
    }
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => names.push(name),
            Ok(kind) if kind.is_file() => {}
            _ => {
                let path = format!("{CERTIFICATIONS}/{name}");
                diagnostics.push(Diagnostic::of_file(Code::UnsafePath, path, &[]));
            }
        }
    }
    names.sort();
    names
}

/// What an application shows, and downloads, before installing a certification. It fails with the path of
/// a file that can no longer be read.
fn entry(certification: &Certification, folder: &str) -> Result<Value, String> {
    let resolved = resolution::resolve(certification, None);
    let manifest = &resolved["certification"];
    let translations: Map<_, _> = certification
        .translations
        .keys()
        .map(|language| {
            let translated = resolution::resolve(certification, Some(language));
            let card = &translated["certification"];
            let texts = json!({ "title": card["title"], "description": card["description"] });
            (language.clone(), texts)
        })
        .collect();
    let needs = needs(&resolved);
    Ok(json!({
        "id": manifest["id"],
        "folder": folder,
        "standard": manifest["standard"],
        "version": manifest["version"],
        "language": manifest["language"],
        "title": manifest["title"],
        "description": manifest["description"],
        "image": manifest["image"],
        "license": manifest["license"],
        "translations": translations,
        "modules": resolved["modules"],
        "labs": needs["labs"],
        "images": needs["images"],
        "files": files(certification)?,
    }))
}

/// What the labs and the images of a resolved certification ask for, as the index says it. After
/// downloading a certification, an application can know with it whether the index told the truth.
pub fn needs(resolved: &Value) -> Value {
    let all = |name: &str| resolved[name].as_object().into_iter().flatten();
    json!({
        "labs": all("labs").map(|(id, lab)| lab_summary(id, lab)).collect::<Vec<_>>(),
        "images": all("images").map(|(id, image)| image_summary(id, image)).collect::<Vec<_>>(),
    })
}

fn lab_summary(id: &str, lab: &Value) -> Value {
    let machines = list(&lab["machines"]);
    let total = |size: &dyn Fn(&Value) -> u64| machines.iter().map(size).sum::<u64>();
    let number = |value: &Value| value.as_u64().unwrap_or_default();
    let cpus = machines
        .iter()
        .map(|machine| number(&machine["cpus"]["minimum"]));
    let mut summary = json!({
        "id": id,
        "title": lab["title"],
        "providers": lab["providers"],
        "machines": machines.len(),
        "cpus": cpus.max().unwrap_or_default(),
        "memory-mib": {
            "minimum": total(&|machine| number(&machine["memory-mib"]["minimum"])),
            "ideal": total(&|machine| number(&machine["memory-mib"]["ideal"])),
        },
        "disk-gib": total(&|machine| {
            let extra = list(&machine["extra-disks"]).iter();
            number(&machine["disk-gib"]) + extra.map(|disk| number(&disk["size-gib"])).sum::<u64>()
        }),
        "internet": list(&lab["networks"]).iter().any(|network| network["internet"] == true),
        "nested-virtualization": machines.iter().any(|m| m["nested-virtualization"] == true),
    });
    if let Some(cloud) = lab.get("cloud") {
        summary["cloud"] = cloud.clone();
    }
    summary
}

fn image_summary(id: &str, image: &Value) -> Value {
    let sources = list(&image["sources"]).iter().map(|source| {
        let mut summary = json!({ "kind": source["kind"] });
        for key in ["architecture", "providers", "service", "node", "size-mib"] {
            if let Some(value) = source.get(key) {
                summary[key] = value.clone();
            }
        }
        summary
    });
    let mut summary = json!({
        "id": id,
        "title": image["title"],
        "architecture": image["architecture"],
        "sources": sources.collect::<Vec<_>>(),
    });
    for key in ["cpu-level", "firmware", "license"] {
        if let Some(value) = image.get(key) {
            summary[key] = value.clone();
        }
    }
    summary
}

fn files(certification: &Certification) -> Result<Vec<Value>, String> {
    certification
        .files
        .iter()
        .map(|path| {
            let content = fs::read(certification.root.join(path)).map_err(|_| path.clone())?;
            let digest = Sha256::digest(&content);
            let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
            Ok(json!({ "path": path, "size": content.len(), "sha256": digest }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template;

    /// Other applications only have the schema to know what the index says.
    #[test]
    fn the_index_is_as_its_schema_says() {
        let folder = std::env::temp_dir().join(format!("catalog-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        template::create_catalog(&folder).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance/valid/complete");
        let own = folder.join(CERTIFICATIONS).join("complete");
        copy(&source.join("certification"), &own);
        let report = read(&folder);
        fs::remove_dir_all(&folder).unwrap();
        let index = report.index.expect("a valid catalog");
        let index: Value = serde_json::from_str(&index).unwrap();
        let entry = &index["certifications"][0];
        assert!(entry["labs"].as_array().is_some_and(|labs| labs.len() > 1));

        assert!(structure::problems("index", &index).is_empty());
        let mut unknown = Vec::new();
        structure::visit(structure::root("index"), &index, &mut |at, _, nodes| {
            let is_copied = ["/cloud/", "/license/", "/sources/"];
            if nodes.is_empty() && !is_copied.iter().any(|part| at.contains(part)) {
                unknown.push(at.to_string());
            }
        });
        assert_eq!(unknown, Vec::<String>::new());
    }

    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            let target = to.join(entry.file_name());
            match entry.path().is_dir() {
                true => copy(&entry.path(), &target),
                false => drop(fs::copy(entry.path(), target).unwrap()),
            }
        }
    }
}
