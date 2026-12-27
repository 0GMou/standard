//! What authors start from: an empty certification, a complete one, and an empty catalog.

use std::fs;
use std::io;
use std::path::Path;

/// Files with their path and their content.
pub type Files = &'static [(&'static str, &'static str)];

macro_rules! files {
    ($folder:literal: $($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../author-kit/", $folder, "/", $path)))),*]
    };
}

pub const EMPTY: Files = files![
    "template":
    "certification.toml",
    "assets/card.svg",
    "lessons/first-lesson.toml",
    "lessons/first-lesson.md",
    "questions/first-questions.toml",
];

/// With labs, exercises, a mock exam and a translation.
pub const EXAMPLE: Files = files![
    "example":
    "assets/card.svg",
    "certification.toml",
    "checks/private-folder.toml",
    "exams/final.toml",
    "exercises/create-user.toml",
    "exercises/share-folder.toml",
    "images/debian.toml",
    "labs/server.toml",
    "lessons/accounts.md",
    "lessons/accounts.toml",
    "lessons/permissions.md",
    "lessons/permissions.toml",
    "questions/basics.toml",
    "scenarios/office.toml",
    "translations/es/certification.toml",
    "translations/es/exams/final.toml",
    "translations/es/exercises/create-user.toml",
    "translations/es/exercises/share-folder.toml",
    "translations/es/labs/server.toml",
    "translations/es/lessons/accounts.md",
    "translations/es/lessons/accounts.toml",
    "translations/es/lessons/permissions.md",
    "translations/es/lessons/permissions.toml",
    "translations/es/questions/basics.toml",
    "translations/es/scenarios/office.toml",
    "variables/people.toml",
];

const CATALOG: Files = files!["catalog": "catalog.toml", ".gitattributes"];

/// Id of both certifications, replaced by the name of the new folder.
const ID: &str = "id = \"my-certification\"";

/// Creates a certification in a folder that does not exist. The name of the folder becomes its id.
pub fn create(folder: &Path, files: Files) -> io::Result<()> {
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    write(folder, files, |content| {
        content.replace(ID, &format!("id = \"{name}\""))
    })
}

/// Creates a catalog without certifications in a folder that does not exist.
pub fn create_catalog(folder: &Path) -> io::Result<()> {
    write(folder, CATALOG, str::to_string)?;
    fs::create_dir(folder.join("certifications"))
}

fn write(folder: &Path, files: Files, change: impl Fn(&str) -> String) -> io::Result<()> {
    if folder.exists() {
        let detail = format!(
            "{} already exists, and nothing has been written.",
            folder.display()
        );
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, detail));
    }
    for (path, content) in files {
        let target = folder.join(path);
        fs::create_dir_all(target.parent().expect("a file is inside a folder"))?;
        fs::write(target, change(content))?;
    }
    Ok(())
}
