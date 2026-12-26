//! Visible texts: variables and Markdown.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::LazyLock;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use regex::{Captures, Regex};

use crate::diagnostic::Code;
use crate::document::Lines;
use crate::folder::{self, Asset};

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
    /// Hardware address of its first card.
    MachineHardware(&'a str),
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
    let (name, part) = match name.rsplit_once('.') {
        Some((machine, part)) if scope == "machine" => (machine, part),
        _ => (name, ""),
    };
    match scope {
        _ if found[0].starts_with("{{ ") || !NAME.is_match(name) => Placeholder::Malformed,
        "var" => Placeholder::Variable(name),
        "param" => Placeholder::Parameter(name),
        "machine" if part == "address" => Placeholder::MachineAddress(name),
        "machine" if part == "mac" => Placeholder::MachineHardware(name),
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
    /// Version of the standard that it needs.
    since: Option<&'static str>,
}

impl TextProblem {
    pub fn arguments(&self) -> Vec<&str> {
        let detail = std::iter::once(self.detail.as_str());
        detail.chain(self.since).collect()
    }
}

/// Checks a Markdown text. `exists` says whether a path of the certification exists.
pub fn check_markdown(text: &str, exists: impl Fn(&str) -> bool) -> Vec<TextProblem> {
    let mut problems = Vec::new();
    let mut report = |code, offset, detail: &str| {
        problems.push(TextProblem {
            code,
            offset,
            detail: detail.to_string(),
            since: None,
        });
    };
    for (event, range) in Parser::new_ext(text, OPTIONS).into_offset_iter() {
        if let Event::Html(html) | Event::InlineHtml(html) = event {
            let line = html.trim().lines().next().unwrap_or_default();
            report(Code::HtmlNotAllowed, range.start, line);
        }
    }
    for mention in mentions(text) {
        let target = mention.target.as_str();
        if let Some(wrong) = mention.wrong_path(&exists) {
            report(Code::InvalidLink, mention.range.start, wrong);
        } else if mention.is_shown && !mention.is_described {
            report(Code::MissingDescription, mention.range.start, target);
        }
    }
    // A block of HTML produces one event per line.
    let lines = Lines::new(text);
    let line = |problem: &TextProblem| lines.position(problem.offset).0;
    problems.dedup_by(|next, previous| {
        next.code == Code::HtmlNotAllowed
            && previous.code == Code::HtmlNotAllowed
            && line(next) <= line(previous) + 1
    });
    problems
}

/// What the Markdown of a certification has besides the basic one.
pub const OPTIONS: Options = Options::ENABLE_TABLES.union(Options::ENABLE_GFM);

/// Something that a Markdown text shows, or to which it leads.
pub struct Mention {
    /// Image, video or sound, instead of a link.
    pub is_shown: bool,
    pub target: String,
    /// Written between quotes after the target. In a video or a sound, its subtitles.
    pub title: String,
    pub is_described: bool,
    range: Range<usize>,
    /// Where its target is, which can be apart from it.
    written: Range<usize>,
}

impl Mention {
    /// Files of the certification that it needs, apart from the ones that are content by themselves.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let is_file = self.is_shown || self.target.starts_with("files/");
        let target = is_file.then_some(self.target.as_str());
        target.into_iter().chain(self.subtitles())
    }

    /// The problem of needing a later version of the standard.
    pub fn newer(&self, since: &'static str) -> TextProblem {
        TextProblem {
            code: Code::NewerKey,
            offset: self.range.start,
            detail: self.target.clone(),
            since: Some(since),
        }
    }

    fn subtitles(&self) -> Option<&str> {
        let has_them = matches!(folder::asset(&self.target), Asset::Video | Asset::Sound);
        (self.is_shown && has_them && !self.title.is_empty()).then_some(self.title.as_str())
    }

    /// The path that leads nowhere, if there is one.
    fn wrong_path(&self, exists: &impl Fn(&str) -> bool) -> Option<&str> {
        let is_asset = |path: &str| path.starts_with("assets/") && exists(path);
        let is_right = match self.is_shown {
            true => is_asset(&self.target) && folder::asset(&self.target) != Asset::Subtitles,
            false => is_allowed_link(&self.target, exists),
        };
        if !is_right {
            return Some(&self.target);
        }
        let is_wrong = |path: &&str| !(is_asset(path) && folder::asset(path) == Asset::Subtitles);
        self.subtitles().filter(is_wrong)
    }
}

/// Everything that a Markdown text shows, or to which it leads.
pub fn mentions(text: &str) -> Vec<Mention> {
    let mut found: Vec<Mention> = Vec::new();
    // Images that are open: what is inside them is their description.
    let mut open = Vec::new();
    let mut events = Parser::new_ext(text, OPTIONS).into_offset_iter();
    while let Some((event, range)) = events.next() {
        let (is_shown, target, title, id) = match event {
            Event::Start(Tag::Image {
                dest_url,
                title,
                id,
                ..
            }) => (true, dest_url, title, id),
            Event::Start(Tag::Link {
                dest_url,
                title,
                id,
                ..
            }) => (false, dest_url, title, id),
            Event::End(TagEnd::Image) => {
                open.pop();
                continue;
            }
            Event::Text(text) | Event::Code(text) if !text.trim().is_empty() => {
                for index in &open {
                    let image: &mut Mention = &mut found[*index];
                    image.is_described = true;
                }
                continue;
            }
            _ => continue,
        };
        if is_shown {
            open.push(found.len());
        }
        let definition = events.reference_definitions().get(&id);
        found.push(Mention {
            is_shown,
            target: target.to_string(),
            title: title.to_string(),
            is_described: false,
            written: definition.map_or(range.clone(), |found| found.span.clone()),
            range,
        });
    }
    found
}

/// Changes the files of the certification that a Markdown text mentions.
pub fn move_files(text: &str, moved: impl Fn(&str) -> Option<String>) -> String {
    // By where each one starts, because several can share where they are written.
    let mut changes = BTreeMap::new();
    for mention in mentions(text) {
        let Range { start, mut end } = mention.written;
        // The title is the last thing, and the description could have the same path as the target.
        let has_file = |path| mention.files().any(|file| std::ptr::eq(file, path));
        for path in [mention.title.as_str(), mention.target.as_str()] {
            let found = match path.is_empty() {
                true => None,
                false => text[start..end].rfind(path),
            };
            let Some(at) = found.map(|at| start + at) else {
                continue;
            };
            end = at;
            if let Some(new) = moved(path).filter(|_| has_file(path)) {
                changes.insert(at, (at + path.len(), new));
            }
        }
    }
    let mut result = text.to_string();
    for (start, (end, new)) in changes.into_iter().rev() {
        result.replace_range(start..end, &new);
    }
    result
}

fn is_allowed_link(url: &str, exists: &impl Fn(&str) -> bool) -> bool {
    let external = ["https://", "http://", "#"]
        .iter()
        .any(|start| url.starts_with(start));
    let path = url.split('#').next().unwrap_or_default();
    let leads = match path.split_once('/') {
        Some(("lessons", rest)) => rest.ends_with(".md"),
        Some(("questions" | "exercises" | "exams", rest)) => rest.ends_with(".toml"),
        Some(("files", _)) => true,
        _ => false,
    };
    external || (leads && exists(path))
}

/// Version of the standard that a link needs, when it is not the oldest one.
pub fn since(link: &str) -> Option<&'static str> {
    let starts = ["questions/", "exercises/", "exams/", "files/"];
    let is_new = starts.iter().any(|start| link.starts_with(start));
    is_new.then_some("0.3")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_that_are_mentioned_are_moved() {
        let text = "See assets/a.png and `assets/a.png`.\n\n\
                    [![assets/a.png](assets/a.png \"assets/a.png\")](files/a.txt)\n\n\
                    ![Video](assets/a.webm \"assets/a.vtt\") ![b](assets/b.png)\n\n\
                    ![c][c]\n\n[c]: assets/a.png\n";
        let moved = move_files(text, |file| {
            (file != "assets/b.png").then(|| format!("es/{file}"))
        });
        assert_eq!(
            moved,
            "See assets/a.png and `assets/a.png`.\n\n\
             [![assets/a.png](es/assets/a.png \"assets/a.png\")](es/files/a.txt)\n\n\
             ![Video](es/assets/a.webm \"es/assets/a.vtt\") ![b](assets/b.png)\n\n\
             ![c][c]\n\n[c]: es/assets/a.png\n"
        );
    }
}
