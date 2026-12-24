//! The empty certification that authors start from.

use std::fs;
use std::io;
use std::path::Path;

macro_rules! template {
    ($($path:literal),* $(,)?) => {
        &[$(($path, include_str!(concat!("../author-kit/template/", $path)))),*]
    };
}

pub const FILES: &[(&str, &str)] = template![
    "certification.toml",
    "assets/card.svg",
    "lessons/first-lesson.toml",
    "lessons/first-lesson.md",
    "questions/first-questions.toml",
];

/// Id of the template, replaced by the name of the new folder.
const ID: &str = "id = \"my-certification\"";

/// Creates a certification in a folder that does not exist. The name of the folder becomes its id.
pub fn create(folder: &Path) -> io::Result<()> {
    if folder.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    for (path, content) in FILES {
        let target = folder.join(path);
        fs::create_dir_all(target.parent().expect("a file is inside a folder"))?;
        fs::write(target, content.replace(ID, &format!("id = \"{name}\"")))?;
    }
    Ok(())
}
