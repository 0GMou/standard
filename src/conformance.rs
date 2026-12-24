//! Reads the conformance cases and builds the folders they describe.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::certification::list;
use crate::document::Document;

/// A certification that must be rejected, or accepted with warnings. It is written as changes to a
/// valid one.
pub struct Case {
    pub name: String,
    base: PathBuf,
    changes: Vec<Value>,
    pub expected: Vec<Expected>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Expected {
    pub file: String,
    pub line: u64,
    pub code: String,
}

/// Names of the valid certifications.
pub fn valid(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(root.join("valid"))? {
        folders.push(entry?.path());
    }
    folders.sort();
    Ok(folders)
}

pub fn cases(root: &Path) -> io::Result<Vec<Case>> {
    let mut cases = Vec::new();
    for entry in fs::read_dir(root.join("invalid"))? {
        let path = entry?.path();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let document = Document::parse(&name, &fs::read_to_string(&path)?)
            .map_err(|problem| failure(&format!("{name}: {:?}", problem.arguments)))?;
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let base = document.value["base"].as_str().unwrap_or("complete");
        cases.push(Case {
            name: name.to_string(),
            base: root.join("valid").join(base).join("certification"),
            changes: list(&document.value["changes"]).to_vec(),
            expected: list(&document.value["expected"])
                .iter()
                .map(|expected| Expected {
                    file: text(&expected["file"]),
                    line: expected["line"].as_u64().unwrap_or(1),
                    code: text(&expected["code"]),
                })
                .collect(),
        });
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

impl Case {
    /// Writes the certification in a new folder.
    pub fn build(&self, folder: &Path) -> io::Result<()> {
        copy(&self.base, folder)?;
        for change in &self.changes {
            let path = change["file"].as_str().unwrap_or_default();
            let target = folder.join(path);
            if change["delete"] == true {
                fs::remove_file(target)?;
            } else if let Some(content) = change["content"].as_str() {
                fs::create_dir_all(target.parent().expect("a file is inside a folder"))?;
                fs::write(target, content)?;
            } else {
                let find = change["find"].as_str().unwrap_or_default();
                let replace = change["replace"].as_str().unwrap_or_default();
                let original = fs::read_to_string(&target)?;
                if original.matches(find).count() != 1 {
                    let name = &self.name;
                    return Err(failure(&format!(
                        "{name}: {path} must contain `{find}` once"
                    )));
                }
                fs::write(target, original.replace(find, replace))?;
            }
        }
        Ok(())
    }
}

/// Writes every case as a complete folder, for implementations that do not use this library.
pub fn export(root: &Path, target: &Path) -> io::Result<()> {
    for folder in valid(root)? {
        let name = folder.file_name().unwrap_or_default();
        copy(&folder, &target.join("valid").join(name))?;
    }
    for case in cases(root)? {
        let folder = target.join("invalid").join(&case.name);
        case.build(&folder.join("certification"))?;
        let expected: Vec<_> = case
            .expected
            .iter()
            .map(|expected| {
                json!({ "file": expected.file, "line": expected.line, "code": expected.code })
            })
            .collect();
        let text = serde_json::to_string_pretty(&expected).expect("plain JSON") + "\n";
        fs::write(folder.join("expected.json"), text)?;
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn failure(message: &str) -> io::Error {
    io::Error::other(message.to_string())
}
