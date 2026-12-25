//! Everything that is needed to write a certification, in a single text.

use std::fmt::Write;

use crate::diagnostic::Language;
use crate::reference;
use crate::template::EXAMPLE;

const FORMAT: &str = include_str!("../docs/format.md");

pub fn write(language: Language) -> String {
    let guide = match language {
        Language::English => include_str!("../author-kit/guide.md"),
        Language::Spanish => include_str!("../author-kit/guide.es.md"),
    };
    let mut text = [guide, FORMAT, &reference::write()].join("\n---\n\n");
    text.push_str("\n---\n\n# A complete certification\n\nEach file, after its path.\n");
    for (path, content) in EXAMPLE {
        // None of them has a longer mark inside.
        let kind = path.rsplit('.').next().unwrap_or_default();
        let _ = write!(text, "\n`{path}`:\n\n````{kind}\n{content}````\n");
    }
    text
}
