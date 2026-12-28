//! Visible texts: variables and Markdown.

use std::collections::{BTreeMap, BTreeSet};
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

/// Whether a text has something else than placeholders, which are the same in every language.
pub fn has_words(text: &str) -> bool {
    !PLACEHOLDER.replace_all(text, "").trim().is_empty()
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

/// How a written answer is compared: without space at both ends, with a single one where there are
/// several, and in lower case unless the case matters.
pub fn normal(text: &str, is_exact: bool) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let text = words.join(" ");
    match is_exact {
        true => text,
        false => text.to_lowercase(),
    }
}

/// What the learner reads of a Markdown text, to know whether two of them look the same.
pub fn visible(text: &str) -> String {
    drawn(text, "---")
}

/// The same without the lines that Markdown draws, which do not say anything.
pub fn readable(text: &str) -> String {
    drawn(text, "")
}

fn drawn(text: &str, rule: &str) -> String {
    let mut visible = String::new();
    for event in Parser::new_ext(text, OPTIONS) {
        match event {
            Event::Text(text) | Event::Code(text) => visible.push_str(&text),
            Event::SoftBreak | Event::HardBreak => visible.push(' '),
            Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => {}
            Event::End(_) => visible.push(' '),
            // What Markdown takes from the text to draw it.
            Event::Rule => visible.push_str(rule),
            Event::Start(Tag::List(Some(first))) => visible.push_str(&format!("{first}. ")),
            // Two images without the same file are different.
            Event::Start(Tag::Image { dest_url, .. }) => {
                visible.extend(["![", &dest_url, "]"]);
            }
            _ => {}
        }
    }
    visible.trim().to_string()
}

/// The names of the headings of a page, to which a link with `#` leads. Each one comes from its text:
/// in lower case, only with its letters, digits, `-` and `_`, and with `-` for each space. One that is
/// repeated is followed by `-1`, `-2`…
#[derive(Default)]
pub struct Headings(BTreeMap<String, usize>);

impl Headings {
    /// The name of the next heading, by its text without format.
    pub fn name(&mut self, text: &str) -> String {
        let name: String = text
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                ' ' => Some('-'),
                '-' | '_' => Some(c),
                c => c.is_alphanumeric().then_some(c),
            })
            .collect();
        let times = self.0.entry(name.clone()).or_default();
        *times += 1;
        match *times {
            1 => name,
            times => format!("{name}-{}", times - 1),
        }
    }
}

/// The names of all the headings of a Markdown text.
pub fn headings(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut headings = Headings::default();
    let mut open: Option<String> = None;
    for event in Parser::new_ext(text, OPTIONS) {
        match event {
            Event::Start(Tag::Heading { .. }) => open = Some(String::new()),
            Event::End(TagEnd::Heading(_)) => {
                names.extend(open.take().map(|text| headings.name(&text)));
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(open) = &mut open {
                    open.push_str(&text);
                }
            }
            _ => {}
        }
    }
    names
}

pub struct TextProblem {
    pub code: Code,
    /// Byte offset in the text.
    pub offset: usize,
    pub detail: String,
}

/// Checks a Markdown text. `exists` says whether a path of the certification exists, and `has_heading`
/// whether a page, or the text itself when it has no path, has a heading.
pub fn check_markdown(
    text: &str,
    exists: impl Fn(&str) -> bool,
    has_heading: impl Fn(&str, &str) -> bool,
) -> Vec<TextProblem> {
    let mut problems = Vec::new();
    let mut report = |code, offset, detail: &str| {
        problems.push(TextProblem {
            code,
            offset,
            detail: detail.to_string(),
        });
    };
    for (event, range) in Parser::new_ext(text, OPTIONS).into_offset_iter() {
        if let Event::Html(html) | Event::InlineHtml(html) = event {
            let line = html.trim().lines().next().unwrap_or_default();
            report(Code::HtmlNotAllowed, range.start, line);
        }
    }
    let mut is_disguised = false;
    for mention in mentions(text) {
        let target = mention.target.as_str();
        let mut wrong = mention.wrong_path(&exists);
        if wrong.is_none() && !is_disguised {
            // Only the first one is told: looking for many, one inside another, would take too long.
            wrong = mention.disguised_path(text);
            is_disguised = wrong.is_some();
        }
        if let Some(wrong) = wrong {
            report(Code::InvalidLink, mention.range.start, wrong);
        } else if mention.is_shown && !mention.is_described {
            report(Code::MissingDescription, mention.range.start, target);
        } else if let Some((page, heading)) = mention.heading()
            && !has_heading(page, heading)
        {
            report(Code::UnknownHeading, mention.range.start, target);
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

    /// The page of the certification and the heading to which it leads.
    fn heading(&self) -> Option<(&str, &str)> {
        let (page, heading) = self.target.split_once('#')?;
        let is_own = page.is_empty() || page.starts_with("lessons/");
        (!self.is_shown && is_own && !heading.is_empty()).then_some((page, heading))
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

    /// The path of the certification that is written in another way, as `my\_file.txt`. Whoever looks for
    /// the files of a text without reading its Markdown would not find it.
    fn disguised_path(&self, text: &str) -> Option<&str> {
        let is_external = !self.is_shown && is_external(&self.target);
        let path = self.target.split('#').next();
        let path = path.filter(|_| !is_external)?;
        let written = &text[self.written.clone()];
        // It can also be in the description. In a quote, the next line starts with its sign.
        let is_target = |at: &usize| {
            let before =
                written[..*at].trim_end_matches(|c: char| c.is_whitespace() || "<>".contains(c));
            before.ends_with("](") || before.ends_with("]:")
        };
        let mut places = written.rmatch_indices(path).map(|(at, _)| at);
        let Some(at) = places.find(is_target) else {
            return Some(path);
        };
        let after = &written[at + path.len()..];
        self.subtitles().filter(|title| !after.contains(title))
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

/// Whether a link leads out of the page, or to another part of it, and not to a file.
fn is_external(url: &str) -> bool {
    let mut starts = ["https://", "http://", "#"].iter();
    starts.any(|start| url.starts_with(start))
}

fn is_allowed_link(url: &str, exists: &impl Fn(&str) -> bool) -> bool {
    let path = url.split('#').next().unwrap_or_default();
    let leads = match path.split_once('/') {
        Some(("lessons", rest)) => rest.ends_with(".md"),
        Some(("questions" | "exercises" | "exams", rest)) => rest.ends_with(".toml"),
        Some(("files", _)) => true,
        _ => false,
    };
    is_external(url) || (leads && exists(path))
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
    fn only_words_have_to_be_translated() {
        for text in ["{{var.user}}", " {{machine.server.address}} "] {
            assert!(!has_words(text), "{text}");
        }
        for text in ["The {{var.user}}", "12", "{{other}}"] {
            assert!(has_words(text), "{text}");
        }
    }

    #[test]
    fn what_looks_the_same_is_the_same() {
        assert_eq!(visible("**A** `b`\nc"), visible("A b c"));
        // What changes in a file can be only its spaces.
        assert_ne!(visible("```\na:\n  b\n```"), visible("```\na:\nb\n```"));
        assert_ne!(visible("`-r`"), visible("`-R`"));
        assert_ne!(visible("1."), visible("2."));
        assert_ne!(visible("![x](assets/a.png)"), visible("![x](assets/b.png)"));
        assert_eq!(
            normal("  systemctl \t start  SSHD ", false),
            "systemctl start sshd"
        );
        assert_eq!(normal(" Ñu ", true), "Ñu");
    }

    #[test]
    fn what_markdown_takes_from_a_text_cannot_be_read() {
        for text in ["#", "-", ">", "---", "* * * * *", " ", "[](https://a.b)"] {
            assert_eq!(readable(text), "", "{text}");
        }
        for text in ["`#`", "`---`", "\\#", "/", "a", "![](assets/a.png)"] {
            assert_ne!(readable(text), "", "{text}");
        }
    }

    #[test]
    fn a_path_is_written_as_it_is() {
        let wrong = |text: &str| {
            let problems = check_markdown(text, |_| true, |_, _| true);
            problems.iter().any(|found| found.code == Code::InvalidLink)
        };
        for text in [
            "[a](files/my_file.txt)",
            "[files/my_file.txt](<files/my_file.txt> \"a\")",
            "> [a](\n> files/my_file.txt)",
            "[a](lessons/my_lesson.md#a\\_b)",
            "[a](https://a.b/c\\_d)",
            "![a](assets/a_b.webm 'assets/a_b.vtt')",
            "[![a](assets/a_b.png)](files/my_file.txt \"a \\\" b\")",
            "[a][b]\n\n[b]:\n  files/my_file.txt",
        ] {
            assert!(!wrong(text), "{text}");
        }
        for text in [
            "[a](files/my\\_file.txt)",
            "[files/my_file.txt](files/my&#95;file.txt)",
            "![a](assets/a\\_b.png)",
            "![assets/a_b.vtt](assets/a_b.webm \"assets/a\\_b.vtt\")",
            "[a][b]\n\n[b]: files\\/my_file.txt",
        ] {
            assert!(wrong(text), "{text}");
        }
    }

    #[test]
    fn a_heading_has_the_name_that_its_text_gives() {
        let text =
            "# Users & groups\n\n## The `/etc/passwd` file\n\n## Año_1\n\n## Año_1\n\n    # no\n";
        let expected = ["users--groups", "the-etcpasswd-file", "año_1", "año_1-1"];
        assert_eq!(headings(text), expected.map(String::from).into());
    }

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
