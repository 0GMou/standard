//! What each file of a certification is, according to its path.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

use crate::diagnostic::{Code, Diagnostic};

pub const MANIFEST: &str = "certification.toml";
const MIB: u64 = 1024 * 1024;
const TEXT_LIMIT_MIB: u64 = 1;
const BINARY_LIMIT_MIB: u64 = 50;
/// Files and folders of a certification.
pub const FILES_LIMIT: usize = 10_000;
const PATH_LIMIT: usize = 200;

/// Kinds of data file. Each one has a folder and a schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Lesson,
    Questions,
    Variables,
    Image,
    Lab,
    Scenario,
    Check,
    Exercise,
    Exam,
}

impl Kind {
    pub const ALL: [Kind; 9] = [
        Kind::Lesson,
        Kind::Questions,
        Kind::Variables,
        Kind::Image,
        Kind::Lab,
        Kind::Scenario,
        Kind::Check,
        Kind::Exercise,
        Kind::Exam,
    ];

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Lesson => "lessons",
            Kind::Questions => "questions",
            Kind::Variables => "variables",
            Kind::Image => "images",
            Kind::Lab => "labs",
            Kind::Scenario => "scenarios",
            Kind::Check => "checks",
            Kind::Exercise => "exercises",
            Kind::Exam => "exams",
        }
    }

    /// Name of the schema, also used by the references between files.
    pub fn schema(self) -> &'static str {
        match self {
            Kind::Lesson => "lesson",
            Kind::Questions => "questions",
            Kind::Variables => "variables",
            Kind::Image => "image",
            Kind::Lab => "lab",
            Kind::Scenario => "scenario",
            Kind::Check => "check",
            Kind::Exercise => "exercise",
            Kind::Exam => "exam",
        }
    }

    pub fn from_schema(name: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|kind| kind.schema() == name)
    }

    pub fn path(self, id: &str) -> String {
        format!("{}/{id}.toml", self.folder())
    }

    /// Whether a certification with only these files already offers something.
    pub fn is_content(self) -> bool {
        matches!(self, Kind::Lesson | Kind::Questions | Kind::Exercise)
    }
}

/// Folders of loose files: name, keyword of the references and allowed extensions.
pub const LOOSE: [(&str, &str, &[&str]); 4] = [
    (
        "assets",
        "asset",
        &[
            "svg", "png", "jpg", "jpeg", "webp", "gif", "mp4", "webm", "mp3", "ogg", "m4a", "vtt",
        ],
    ),
    ("scripts", "script", &["sh", "ps1"]),
    ("files", "file", &[]),
    ("reference", "reference", &["md"]),
];

/// What a file of `assets/` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asset {
    Image,
    Video,
    Sound,
    Subtitles,
}

pub fn asset(path: &str) -> Asset {
    match path.rsplit('.').next().unwrap_or_default() {
        "mp4" | "webm" => Asset::Video,
        "mp3" | "ogg" | "m4a" => Asset::Sound,
        "vtt" => Asset::Subtitles,
        _ => Asset::Image,
    }
}

/// Version of the standard that a file needs, when it is not the oldest one.
pub fn since(path: &str) -> Option<&'static str> {
    let is_new = match role(path) {
        Role::Loose => path.starts_with("assets/") && asset(path) != Asset::Image,
        Role::Translation(_, original) => role(&original) == Role::Loose,
        Role::About => path.starts_with("CHANGELOG."),
        _ => false,
    };
    is_new.then_some("0.3")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Manifest,
    Data(Kind, String),
    LessonText(String),
    Reference,
    /// Image, video, script or file for the machines or the learner.
    Loose,
    /// Language and path of the original.
    Translation(String, String),
    /// Presentation, history and license of the folder itself.
    About,
    Unknown,
}

pub fn role(path: &str) -> Role {
    let (folder, rest) = path.split_once('/').unwrap_or(("", path));
    let (stem, extension) = rest.rsplit_once('.').unwrap_or((rest, ""));
    if folder.is_empty() {
        let is_told = path.starts_with("README.") || path.starts_with("CHANGELOG.");
        let about = path == "LICENSE" || (is_told && extension == "md");
        return match path {
            MANIFEST => Role::Manifest,
            _ if about => Role::About,
            _ => Role::Unknown,
        };
    }
    if folder == "translations" {
        let Some((language, original)) = rest.split_once('/') else {
            return Role::Unknown;
        };
        let translatable = match role(original) {
            Role::Manifest | Role::LessonText(_) | Role::Reference => true,
            Role::Data(kind, _) => !matches!(kind, Kind::Variables | Kind::Check),
            Role::Loose => !original.starts_with("scripts/"),
            _ => false,
        };
        return if translatable {
            Role::Translation(language.to_string(), original.to_string())
        } else {
            Role::Unknown
        };
    }
    if let Some((_, _, extensions)) = LOOSE.iter().find(|(name, ..)| *name == folder) {
        return match extensions.is_empty() || extensions.contains(&extension) {
            true if folder == "reference" => Role::Reference,
            true => Role::Loose,
            false => Role::Unknown,
        };
    }
    match Kind::ALL.into_iter().find(|kind| kind.folder() == folder) {
        Some(_) if !is_id(stem) => Role::Unknown,
        Some(kind) if extension == "toml" => Role::Data(kind, stem.to_string()),
        Some(Kind::Lesson) if extension == "md" => Role::LessonText(stem.to_string()),
        _ => Role::Unknown,
    }
}

/// Whether nobody reads the content of a file, original or translated.
pub fn is_loose(path: &str) -> bool {
    match role(path) {
        Role::Translation(_, original) => role(&original) == Role::Loose,
        role => role == Role::Loose,
    }
}

/// Whether a certification can have a file in this path. An application can ask it before writing a
/// downloaded file.
pub fn admits(path: &str) -> bool {
    let ends = path.match_indices('/').map(|(at, _)| at);
    let mut start = 0;
    ends.chain([path.len()]).all(|end| {
        let name = &path[start..end];
        start = end + 1;
        !name.is_empty() && is_portable(&path[..end], name)
    }) && role(path) != Role::Unknown
}

fn is_id(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_lowercase())
        && text.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Lists the files of a certification, rejecting what could leave the folder or fail in some system.
pub fn list(root: &Path, diagnostics: &mut Vec<Diagnostic>) -> BTreeSet<String> {
    let mut files = BTreeSet::new();
    let mut seen = 0;
    walk(root, "", &mut files, &mut seen, diagnostics);
    // Some systems would take both for the same file.
    let mut names = BTreeSet::new();
    for path in &files {
        if !names.insert(path.to_lowercase()) {
            diagnostics.push(Diagnostic::of_file(Code::UnsafePath, path, &[]));
        }
    }
    files
}

fn walk(
    folder: &Path,
    prefix: &str,
    files: &mut BTreeSet<String>,
    seen: &mut usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(_) => {
            diagnostics.push(Diagnostic::of_file(Code::MissingFile, prefix, &[prefix]));
            return;
        }
    };
    for entry in entries.flatten() {
        *seen += 1;
        if *seen > FILES_LIMIT {
            let limit = format!("files <= {FILES_LIMIT}");
            diagnostics.push(Diagnostic::of_file(Code::TooComplex, MANIFEST, &[&limit]));
            return;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = format!("{prefix}{name}");
        let mut report = |code, arguments: &[&str]| {
            diagnostics.push(Diagnostic::of_file(code, path.clone(), arguments));
        };
        // `file_type` does not follow links.
        let Ok(kind) = entry.file_type() else {
            report(Code::UnsafePath, &[]);
            continue;
        };
        if !is_portable(&path, &name) || !(kind.is_file() || kind.is_dir()) {
            report(Code::UnsafePath, &[]);
        } else if kind.is_dir() {
            let inside = format!("{path}/");
            walk(&entry.path(), &inside, files, seen, diagnostics);
        } else if role(&path) == Role::Unknown {
            report(Code::UnexpectedFile, &[]);
        } else {
            let limit = limit(&path);
            if entry.metadata().map_or(0, |data| data.len()) > limit * MIB {
                report(Code::FileTooLarge, &[&limit.to_string()]);
            } else {
                files.insert(path);
            }
        }
    }
}

/// Largest size of a file, in MiB.
fn limit(path: &str) -> u64 {
    match is_loose(path) {
        true => BINARY_LIMIT_MIB,
        false => TEXT_LIMIT_MIB,
    }
}

/// The same limit in bytes. What a text or a file has inside cannot pass it either once its variables
/// are replaced.
pub fn largest(path: &str) -> usize {
    (limit(path) * MIB) as usize
}

/// Names that mean the same in Windows, Linux and macOS.
fn is_portable(path: &str, name: &str) -> bool {
    const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
    let stem = name.split('.').next().unwrap_or_default();
    let device = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    let numbered = matches!(device, "com" | "lpt") && stem.len() == device.len() + 1;
    let reserved = RESERVED.contains(&stem) || numbered;
    // Language tags and the presentation files are the only names with capitals.
    let capitals = path.starts_with("translations/") || role(path) == Role::About;
    let allowed = |c: char| {
        c.is_ascii_lowercase()
            || c.is_ascii_digit()
            || matches!(c, '-' | '_' | '.')
            || (capitals && c.is_ascii_uppercase())
    };
    let is_short = path.len() <= PATH_LIMIT;
    is_short
        && !reserved
        && !name.starts_with('.')
        && !name.ends_with('.')
        && name.chars().all(allowed)
}

/// Reads a text without following links, nor reading more than what it can have.
pub fn read_text(root: &Path, path: &str) -> Result<String, Diagnostic> {
    let missing = |_| Diagnostic::of_file(Code::MissingFile, path, &[path]);
    let full = root.join(path);
    if !fs::symlink_metadata(&full).map_err(missing)?.is_file() {
        return Err(Diagnostic::of_file(Code::UnsafePath, path, &[]));
    }
    let limit = limit(path);
    let mut bytes = Vec::new();
    let file = fs::File::open(&full).map_err(missing)?;
    file.take(limit * MIB + 1)
        .read_to_end(&mut bytes)
        .map_err(missing)?;
    if bytes.len() as u64 > limit * MIB {
        let limit = limit.to_string();
        return Err(Diagnostic::of_file(Code::FileTooLarge, path, &[&limit]));
    }
    String::from_utf8(bytes).map_err(|_| Diagnostic::of_file(Code::UnreadableText, path, &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows cannot create these files, so no conformance case can have them.
    #[test]
    fn names_reserved_by_windows_are_not_portable() {
        for name in ["con.txt", "nul", "aux.tar.gz", "com1.txt", "lpt9"] {
            assert!(!is_portable(&format!("files/{name}"), name), "{name}");
        }
        for name in ["console.txt", "com.txt", "com10.txt", "null", "notes.txt"] {
            assert!(is_portable(&format!("files/{name}"), name), "{name}");
        }
    }

    #[test]
    fn only_paths_inside_the_folder_are_admitted() {
        for path in [
            "certification.toml",
            "README.md",
            "translations/pt-BR/lessons/one.md",
            "translations/pt-BR/assets/one.webm",
            "files/etc/app/settings.conf",
        ] {
            assert!(admits(path), "{path}");
        }
        let long = format!("files/{}", "a".repeat(PATH_LIMIT));
        for path in [
            "",
            &long,
            "/etc/passwd",
            "../certification.toml",
            "files/../../outside",
            "files//double",
            "files/",
            "files/con.txt",
            "files\\outside",
            "c:/files/one",
            "other/file.toml",
            "translations/pt-BR/scripts/one.sh",
        ] {
            assert!(!admits(path), "{path}");
        }
    }
}
