//! A repository with several certifications and the index that describes them.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::certification::{self, Certification, list, unsupported_standard};
use crate::diagnostic::{Code, Diagnostic, Diagnostics};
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

/// Checks a catalog and all its certifications. The existing index is only looked at when there are none.
pub fn read(root: &Path) -> Report {
    let mut diagnostics = Diagnostics::default();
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
        None => structure::validate("catalog", &manifest, &mut diagnostics),
    }

    let mut entries = Vec::new();
    for name in folders(root, &mut diagnostics) {
        if diagnostics.are_enough() {
            break;
        }
        let folder = format!("{CERTIFICATIONS}/{name}");
        let report = certification::check(&root.join(&folder));
        for found in report.diagnostics {
            let file = format!("{folder}/{}", found.file);
            diagnostics.push(Diagnostic { file, ..found });
        }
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
    let index = (!diagnostics.have_errors()).then(|| {
        let index = json!({
            "standard": manifest.value["standard"],
            "language": manifest.value["language"],
            "title": manifest.value["title"],
            "description": manifest.value["description"],
            "certifications": entries,
        });
        serde_json::to_string_pretty(&index).expect("plain JSON") + "\n"
    });
    Report {
        index,
        diagnostics: diagnostics.sorted(),
    }
}

/// Checks a catalog and that its index is up to date.
pub fn check(root: &Path) -> Vec<Diagnostic> {
    let Report {
        index,
        mut diagnostics,
    } = read(root);
    if let Some(index) = index
        && own_index(root).is_none_or(|own| own != index.as_bytes())
    {
        diagnostics.push(Diagnostic::of_file(Code::OutdatedIndex, INDEX, &[]));
    }
    diagnostics
}

/// The index that the catalog has, if it is a file of its own and not a link to another place.
fn own_index(root: &Path) -> Option<Vec<u8>> {
    let path = root.join(INDEX);
    let is_own = fs::symlink_metadata(&path).is_ok_and(|data| data.is_file());
    is_own.then(|| fs::read(path).ok())?
}

/// Writes the index next to its place and then moves it there, so nobody finds half of it. A link in its
/// place is replaced, and what it leads to stays as it is.
pub fn write_index(root: &Path, index: &str) -> io::Result<()> {
    let new = root.join(format!("{INDEX}.new"));
    match fs::remove_file(&new) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = File::create_new(&new)?;
    let written = file
        .write_all(index.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let moved = written.and_then(|()| fs::rename(&new, root.join(INDEX)));
    if moved.is_err() {
        let _ = fs::remove_file(new);
    }
    moved
}

/// Names of the folders with certifications. A link could lead outside the catalog. One that cannot be
/// read is not empty: its certifications would disappear from the index without a word.
fn folders(root: &Path, diagnostics: &mut Diagnostics) -> Vec<String> {
    let mut names = Vec::new();
    let folder = root.join(CERTIFICATIONS);
    if fs::symlink_metadata(&folder).is_ok_and(|data| !data.is_dir()) {
        diagnostics.push(Diagnostic::of_file(Code::UnsafePath, CERTIFICATIONS, &[]));
        return names;
    }
    let problem = |code| {
        let folder = format!("{CERTIFICATIONS}/");
        Diagnostic::of_file(code, CERTIFICATIONS, &[&folder])
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            // Git does not keep an empty folder, as that of a new catalog.
            let is_new = error.kind() == ErrorKind::NotFound && !had_certifications(root);
            diagnostics.push(problem(match is_new {
                true => Code::EmptyCatalog,
                false => Code::MissingFile,
            }));
            return names;
        }
    };
    for entry in entries {
        let Ok(entry) = entry else {
            diagnostics.push(problem(Code::MissingFile));
            break;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{CERTIFICATIONS}/{name}");
        match entry.file_type() {
            Ok(kind) if kind.is_file() => {}
            Ok(kind) if kind.is_dir() && folder::is_portable(&path, &name) => names.push(name),
            _ => diagnostics.push(Diagnostic::of_file(Code::UnsafePath, path, &[])),
        }
    }
    names.sort();
    names
}

/// Whether the index that the catalog has offers something.
fn had_certifications(root: &Path) -> bool {
    let index = own_index(root).unwrap_or_default();
    let index: Value = serde_json::from_slice(&index).unwrap_or_default();
    !list(&index["certifications"]).is_empty()
}

/// What an application shows, and downloads, before installing a certification. It fails with the path of
/// a file that can no longer be read.
fn entry(certification: &Certification, folder: &str) -> Result<Value, String> {
    let resolved = resolution::resolve(certification, None);
    let manifest = &resolved["certification"];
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
        "translations": translations(certification),
        "modules": resolved["modules"],
        "labs": needs["labs"],
        "images": needs["images"],
        "files": files(certification)?,
    }))
}

/// The texts that the index has in each language to which a certification is translated. As with what it
/// asks for, an application can know with them whether the index told the truth.
pub fn translations(certification: &Certification) -> Value {
    let original = resolution::resolve(certification, None);
    let languages = certification.translations.keys();
    let translations: Map<_, _> = languages
        .map(|language| {
            let translated = resolution::resolve(certification, Some(language));
            let card = &translated["certification"];
            let texts = json!({
                "title": card["title"],
                "description": card["description"],
                "labs": changed(&original["labs"], &translated["labs"], &LAB_TEXTS),
                "images": changed(&original["images"], &translated["images"], &IMAGE_TEXTS),
            });
            (language.clone(), texts)
        })
        .collect();
    translations.into()
}

/// What is shown of a lab before installing it, by its name in the index and its place in the lab.
const LAB_TEXTS: [(&str, &str); 2] = [("title", "/title"), ("permissions", "/cloud/permissions")];
/// The same of an image.
const IMAGE_TEXTS: [(&str, &str); 2] = [("title", "/title"), ("notice", "/license/notice")];

/// The texts that say something else in another language, by the id of what has them.
fn changed(original: &Value, translated: &Value, texts: &[(&str, &str)]) -> Value {
    let mut all = Map::new();
    for (id, translated) in translated.as_object().into_iter().flatten() {
        let changed = texts.iter().filter_map(|(name, place)| {
            let text = translated.pointer(place)?;
            let is_same = original[id].pointer(place) == Some(text);
            (!is_same).then(|| (name.to_string(), text.clone()))
        });
        let changed: Map<_, _> = changed.collect();
        if !changed.is_empty() {
            all.insert(id.clone(), changed.into());
        }
    }
    all.into()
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
        let translated = &entry["translations"]["es"];
        let permissions = json!(["Crear y borrar redes"]);
        assert_eq!(translated["labs"]["bridge"]["permissions"], permissions);
        assert_eq!(translated["labs"].get("office"), None);
        let notice = &translated["images"]["windows"]["notice"];
        assert_eq!(notice, "Deja de funcionar a los 180 días.");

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

    /// Nobody could download it in Windows, and the application would not do it either.
    #[test]
    fn a_folder_has_a_name_that_every_system_admits() {
        let folder = std::env::temp_dir().join(format!("names-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        template::create_catalog(&folder).unwrap();
        fs::create_dir_all(folder.join(CERTIFICATIONS).join("Linux")).unwrap();
        let report = read(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert!(report.index.is_none());
        let expected = Diagnostic::of_file(Code::UnsafePath, "certifications/Linux", &[]);
        assert_eq!(report.diagnostics, [expected]);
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
