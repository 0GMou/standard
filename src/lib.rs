//! Reader and validator of the open standard for certifications.

pub mod catalog;
pub mod certification;
pub mod conformance;
pub mod diagnostic;
mod document;
mod expansion;
pub mod folder;
pub mod guide;
pub mod network;
pub mod reference;
pub mod resolution;
mod rules;
mod schema;
pub mod template;
pub mod text;
mod translation;

/// Version of the standard that this library understands.
pub const SUPPORTED_STANDARD: &str = "0.2";
