//! Visible texts: variables and Markdown.

use std::sync::LazyLock;

use pulldown_cmark::{Event, Options, Parser, Tag};
use regex::{Captures, Regex};

use crate::diagnostic::Code;

static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{\s*(var|param|machine|resource)\.([^{}]*)\}\}").unwrap());

static GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{gap\.([^{}]*)\}\}").unwrap());

static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9]*(-[a-z0-9]+)*$").unwrap());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placeholder<'a> {
    Variable(&'a str),
    Parameter(&'a str),
    MachineAddress(&'a str),
    /// What identifies something of the cloud.
    Resource(&'a str),
    Malformed,
}

/// Every `{{…}}` of the standard in a text, with how it is written. Any other `{{…}}` is plain text.
pub fn placeholders(text: &str) -> impl Iterator<Item = (Placeholder<'_>, &str)> {
    PLACEHOLDER.captures_iter(text).map(|found| {
        let whole = found.get(0).unwrap().as_str();
        (classify(&found), whole)
    })
}

/// Every gap that a question has to complete, by its id, as many times as it is written.
pub fn gaps(text: &str) -> impl Iterator<Item = &str> {
    GAP.captures_iter(text)
        .map(|found| found.get(1).unwrap().as_str())
}

fn classify<'a>(found: &Captures<'a>) -> Placeholder<'a> {
    let (_, [scope, name]) = found.extract();
    let (name, address) = match name.strip_suffix(".address") {
        Some(machine) if scope == "machine" => (machine, true),
        _ => (name, false),
    };
    match scope {
        _ if found[0].starts_with("{{ ") || !NAME.is_match(name) => Placeholder::Malformed,
        "var" => Placeholder::Variable(name),
        "param" => Placeholder::Parameter(name),
        "machine" if address => Placeholder::MachineAddress(name),
        "resource" => Placeholder::Resource(name),
        _ => Placeholder::Malformed,
    }
}

/// Replaces what the function knows and leaves the rest as it is.
pub fn replace(text: &str, value: impl Fn(Placeholder) -> Option<String>) -> String {
    PLACEHOLDER
        .replace_all(text, |found: &Captures| {
            value(classify(found)).unwrap_or_else(|| found[0].to_string())
        })
        .into_owned()
}

/// Whether the text is exactly one variable, and which one.
pub fn single_variable(text: &str) -> Option<&str> {
    match placeholders(text).next()? {
        (Placeholder::Variable(name), whole) if whole == text => Some(name),
        _ => None,
    }
}

pub struct TextProblem {
    pub code: Code,
    /// Byte offset in the text.
    pub offset: usize,
    pub detail: String,
}

/// Checks a Markdown text. `exists` says whether a path of the certification exists.
pub fn check_markdown(text: &str, exists: impl Fn(&str) -> bool) -> Vec<TextProblem> {
    let mut problems = Vec::new();
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
        let (code, detail) = match event {
            Event::Html(html) | Event::InlineHtml(html) => {
                let line = html.trim().lines().next().unwrap_or_default().to_string();
                (Code::HtmlNotAllowed, line)
            }
            Event::Start(Tag::Image { dest_url, .. })
                if !(dest_url.starts_with("assets/") && exists(&dest_url)) =>
            {
                (Code::InvalidLink, dest_url.to_string())
            }
            Event::Start(Tag::Link { dest_url, .. }) if !is_allowed_link(&dest_url, &exists) => {
                (Code::InvalidLink, dest_url.to_string())
            }
            _ => continue,
        };
        problems.push(TextProblem {
            code,
            offset: range.start,
            detail,
        });
    }
    // A block of HTML produces one event per line.
    problems.dedup_by(|next, previous| {
        next.code == Code::HtmlNotAllowed
            && previous.code == Code::HtmlNotAllowed
            && text[previous.offset..next.offset].matches('\n').count() <= 1
    });
    problems
}

/// Images that a Markdown text shows.
pub fn images(text: &str) -> Vec<String> {
    Parser::new_ext(text, Options::ENABLE_TABLES)
        .filter_map(|event| match event {
            Event::Start(Tag::Image { dest_url, .. }) => Some(dest_url.to_string()),
            _ => None,
        })
        .collect()
}

fn is_allowed_link(url: &str, exists: &impl Fn(&str) -> bool) -> bool {
    let external = ["https://", "http://", "#"]
        .iter()
        .any(|start| url.starts_with(start));
    let path = url.split('#').next().unwrap_or_default();
    external || (path.starts_with("lessons/") && path.ends_with(".md") && exists(path))
}

/// Escapes a value that goes inside a regular expression, except the variables it still contains.
pub fn escape_expression(text: &str) -> String {
    let mut escaped = String::new();
    let mut end = 0;
    for found in PLACEHOLDER.find_iter(text) {
        escaped.push_str(&regex::escape(&text[end..found.start()]));
        escaped.push_str(found.as_str());
        end = found.end();
    }
    escaped + &regex::escape(&text[end..])
}
