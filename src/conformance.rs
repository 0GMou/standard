//! Reads the conformance cases and builds the folders they describe.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::certification::list;
use crate::document::Document;
use crate::structure;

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

/// What each answer gives and the score of some exams, for the tests of whoever grades them. The questions
/// have their defaults, as in the complete form.
pub fn scoring() -> Value {
    let text = include_str!("../conformance/scoring.toml");
    let mut cases = Document::parse("scoring.toml", text)
        .expect("it is part of this library")
        .value;
    for case in cases["questions"].as_array_mut().into_iter().flatten() {
        let mut set = json!({ "block": "a", "title": "A", "questions": [case["question"]] });
        structure::apply_defaults(structure::root("questions"), &mut set);
        case["question"] = set["questions"][0].take();
    }
    cases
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

/// Writes every case as a complete folder, and those of the score as JSON, for implementations that do
/// not use this library.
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
    let text = serde_json::to_string_pretty(&scoring()).expect("plain JSON") + "\n";
    fs::write(target.join("scoring.json"), text)?;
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::rules::{questions, values::Values};

    /// Everything that can change a grade has a case, and all of them can be written in a certification.
    #[test]
    fn the_cases_of_the_score_are_right() {
        let cases = scoring();
        let mut seen = BTreeSet::new();
        for case in list(&cases["questions"]) {
            let question = &case["question"];
            let set = json!({ "block": "a", "title": "A", "questions": [question] });
            let problems = structure::problems("questions", &set);
            assert!(problems.is_empty(), "{}", question["id"]);
            questions::texts(&Values::default(), &set, &mut |code, pointer, _| {
                panic!("{}: {code:?} {pointer}", question["id"]);
            });
            for answer in list(&case["answers"]) {
                let is_blank = answer["blank"] == true;
                assert!(is_blank != answer["fraction"].is_number(), "{answer}");
            }
            let of = |name: &str| question[name].as_str().unwrap_or_default().to_string();
            seen.insert((of("kind"), of("grading")));
        }
        let kinds = ["multiple", "order", "match", "gaps", "hotspot"];
        for kind in kinds {
            assert!(seen.contains(&(kind.into(), "partial".into())), "{kind}");
        }
        let kinds: BTreeSet<_> = seen.iter().map(|(kind, _)| kind).collect();
        assert_eq!(kinds.len(), 8);
        for exam in list(&cases["exams"]) {
            assert!(
                exam["score"].is_number() && exam["passed"].is_boolean(),
                "{exam}"
            );
        }
    }
}
