//! Reader and validator of the open standard for certifications.

pub mod catalog;
pub mod certification;
pub mod cloud;
pub mod conformance;
pub mod diagnostic;
mod document;
mod expansion;
pub mod folder;
mod graph;
pub mod guide;
pub mod ladder;
pub mod network;
pub mod reference;
pub mod resolution;
mod rules;
mod structure;
pub mod template;
pub mod text;
mod translation;

/// Newest version of the standard that this library understands.
pub const SUPPORTED_STANDARD: &str = "1.0";
/// The oldest one. What is written for it, or for any other in between, still means the same.
pub const OLDEST_STANDARD: &str = "1.0";

/// Whether something written for a version of the standard can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Supported,
    /// This library is older.
    Newer,
    /// Nothing reads it anymore.
    Older,
}

pub fn support(standard: &str) -> Support {
    let wanted = version(standard);
    match () {
        () if wanted > version(SUPPORTED_STANDARD) => Support::Newer,
        () if wanted < version(OLDEST_STANDARD) => Support::Older,
        () => Support::Supported,
    }
}

/// The numbers of a version, to compare them.
pub(crate) fn version(text: &str) -> Vec<u64> {
    let numbers: Option<Vec<u64>> = text.split('.').map(|part| part.parse().ok()).collect();
    numbers.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_library_reads_what_is_older() {
        for (standard, expected) in [
            (OLDEST_STANDARD, Support::Supported),
            (SUPPORTED_STANDARD, Support::Supported),
            ("0.3", Support::Older),
            ("1.10", Support::Newer),
            ("2.0", Support::Newer),
        ] {
            assert_eq!(support(standard), expected, "{standard}");
        }
    }
}
