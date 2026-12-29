//! Runs the conformance cases against this implementation.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use standard::certification::check;
use standard::conformance::{Case, Expected, cases, valid};
use standard::diagnostic::{Code, Diagnostic, Language, Severity};
use standard::{catalog, guide, reference, resolution, template};

const CATALOG: &str = "standard = \"1.0\"\nlanguage = \"en\"\ntitle = \"T\"\ndescription = \"D\"\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("conformance")
}

/// An empty folder for one test.
fn workspace(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn found(diagnostics: &[Diagnostic], severity: Severity) -> BTreeSet<Expected> {
    diagnostics
        .iter()
        .filter(|found| found.code.severity() == severity)
        .map(|found| Expected {
            file: found.file.clone(),
            line: found.line as u64,
            code: found.code.name().to_string(),
        })
        .collect()
}

fn severity(code: &str) -> Severity {
    Code::ALL
        .iter()
        .find(|known| known.name() == code)
        .unwrap_or_else(|| panic!("unknown code {code}"))
        .severity()
}

#[test]
fn valid_certifications_resolve_to_the_expected_form() {
    for folder in valid(&root()).unwrap() {
        let report = check(&folder.join("certification"));
        assert_eq!(found(&report.diagnostics, Severity::Error), BTreeSet::new());
        let certification = report.certification.expect("a valid certification");
        let mut compared = 0;
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let Some(rest) = name.strip_prefix("expected.") else {
                continue;
            };
            let language = rest.strip_suffix("json").unwrap().strip_suffix('.');
            let expected: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let resolved = resolution::resolve(&certification, language);
            assert!(resolved == expected, "{} is different", path.display());
            compared += 1;
        }
        assert!(compared > 0, "{} has nothing to compare", folder.display());
    }
}

/// The tools that copy the cases, such as git, could take away what this one tests.
#[test]
fn the_case_of_windows_lines_has_them() {
    let folder = root().join("valid/windows-lines/certification");
    for file in [
        "certification.toml",
        "lessons/only.md",
        "questions/file.toml",
    ] {
        let text = fs::read_to_string(folder.join(file)).unwrap();
        let lines = text.matches('\n').count();
        assert!(lines > 0 && text.matches("\r\n").count() == lines, "{file}");
    }
}

#[test]
fn every_case_reports_exactly_the_expected_problems() {
    let folder = workspace("cases");
    let cases = cases(&root()).unwrap();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let failures: Vec<_> = std::thread::scope(|scope| {
        let parts = cases.chunks(cases.len().div_ceil(threads));
        let running: Vec<_> = parts
            .map(|part| scope.spawn(|| wrong_cases(&folder, part)))
            .collect();
        let ended = running.into_iter();
        ended.flat_map(|part| part.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Those that do not report exactly what they expect.
fn wrong_cases(folder: &Path, cases: &[Case]) -> Vec<String> {
    let mut failures = Vec::new();
    for case in cases {
        let target = folder.join(&case.name);
        case.build(&target).unwrap();
        let report = check(&target);
        let expected: BTreeSet<_> = case.expected.iter().cloned().collect();
        let (errors, warnings): (BTreeSet<_>, BTreeSet<_>) = expected
            .into_iter()
            .partition(|expected| severity(&expected.code) == Severity::Error);
        let actual = found(&report.diagnostics, Severity::Error);
        // The base has a warning of its own, so the others only have to be present.
        if actual != errors || !warnings.is_subset(&found(&report.diagnostics, Severity::Warning)) {
            failures.push(format!(
                "{}\n  expected {errors:?} {warnings:?}\n  found {:?}",
                case.name, report.diagnostics
            ));
        }
        assert_eq!(
            report.certification.is_some(),
            errors.is_empty(),
            "{}",
            case.name
        );
    }
    failures
}

/// These need a file that a case cannot describe, belong to a catalog, or need a second version of the
/// standard. Other tests cover them.
const OUTSIDE_THE_CASES: [&str; 6] = [
    "file-too-large",
    "unreadable-text",
    "folder-mismatch",
    "outdated-index",
    "empty-catalog",
    "newer-key",
];

#[test]
fn every_code_has_a_case() {
    let covered: BTreeSet<String> = cases(&root())
        .unwrap()
        .into_iter()
        .flat_map(|case| case.expected)
        .map(|expected| expected.code)
        .collect();
    let missing: Vec<_> = Code::ALL
        .iter()
        .map(|code| code.name())
        .filter(|name| !covered.contains(*name) && !OUTSIDE_THE_CASES.contains(name))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn what_authors_start_from_is_valid() {
    for (name, files) in [
        ("template", template::EMPTY),
        ("example", template::EXAMPLE),
    ] {
        let folder = workspace(name).join("new-one");
        template::create(&folder, files).unwrap();
        let report = check(&folder);
        assert_eq!(report.diagnostics, Vec::new());
        let certification = report.certification.unwrap();
        let resolved = resolution::resolve(&certification, None);
        assert_eq!(resolved["certification"]["id"], "new-one");
        let again = template::create(&folder, files);
        assert!(again.is_err(), "it must not overwrite");

        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("author-kit");
        let embedded: BTreeSet<_> = files.iter().map(|(path, _)| path.to_string()).collect();
        assert_eq!(certification.files, embedded);
        let source = check(&source.join(name)).certification.unwrap();
        assert_eq!(source.files, embedded);
    }
}

/// Those of the guides that begin with their path.
#[test]
fn the_files_of_the_guides_go_with_the_example() {
    for guide in ["guide.md", "guide.es.md"] {
        let folder = workspace(guide).join("new-one");
        template::create(&folder, template::EXAMPLE).unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("author-kit");
        let text = fs::read_to_string(source.join(guide)).unwrap();
        fs::copy(
            folder.join("assets/card.svg"),
            folder.join("assets/plan.svg"),
        )
        .unwrap();
        let mut written = 0;
        for block in text.split("```toml\n# ").skip(1) {
            let (path, content) = block.split_once('\n').unwrap();
            let content = content.split("```").next().unwrap();
            // Some go after what a file already has.
            let (path, before) = match path.split_once(',') {
                Some((path, _)) => (path, fs::read_to_string(folder.join(path)).unwrap() + "\n"),
                None => (path, String::new()),
            };
            fs::write(folder.join(path), before + content).unwrap();
            written += 1;
        }
        assert_eq!(written, 36);
        // Some are of no use without the rest of a lab, and none is translated.
        let problems = found(&check(&folder).diagnostics, Severity::Error);
        assert_eq!(problems, BTreeSet::new(), "{guide}");
    }
}

#[test]
fn a_new_catalog_only_needs_its_index() {
    let folder = workspace("new-catalog").join("one");
    template::create_catalog(&folder).unwrap();
    let certification = folder.join("certifications/first");
    template::create(&certification, template::EXAMPLE).unwrap();
    let report = catalog::read(&folder);
    assert_eq!(report.diagnostics, Vec::new());
    fs::write(folder.join("index.json"), report.index.unwrap()).unwrap();
    assert_eq!(catalog::check(&folder), Vec::new());
}

/// Whoever follows the first steps of a guide finds no errors.
#[test]
fn the_first_steps_of_the_guides_work() {
    for guide in ["guide.md", "guide.es.md"] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("author-kit");
        let text = fs::read_to_string(source.join(guide)).unwrap();
        let steps = text.split("\n## ").nth(1).unwrap();
        let mut folder = workspace(&format!("steps-of-{guide}"));
        let mut done = Vec::new();
        for line in steps.lines().map(str::trim) {
            if let Some(inside) = line.strip_prefix("cd ") {
                folder.push(inside);
            } else if let Some(order) = line.strip_prefix("validator ") {
                let output = Command::new(env!("CARGO_BIN_EXE_validator"))
                    .args(order.split(' '))
                    .current_dir(&folder)
                    .output()
                    .unwrap();
                let said = String::from_utf8_lossy(&output.stdout);
                assert!(output.status.success(), "{line}: {said}");
                done.push(order.split(' ').next().unwrap());
            }
        }
        assert_eq!(done, ["catalog", "new", "index"]);
        assert_eq!(catalog::check(&folder), Vec::new());
    }
}

#[test]
fn the_guide_has_everything() {
    for language in [Language::English, Language::Spanish] {
        let guide = guide::write(language);
        for (path, content) in template::EXAMPLE {
            assert!(guide.contains(&format!("\n`{path}`:\n")) && guide.contains(content));
            assert!(!content.contains("````"), "{path}");
        }
        assert!(guide.contains(&reference::write()));
    }
}

#[test]
fn unreadable_and_large_files_are_rejected() {
    let folder = workspace("files").join("one");
    template::create(&folder, template::EMPTY).unwrap();
    fs::write(folder.join("lessons/first-lesson.md"), [0xff, 0xfe]).unwrap();
    fs::write(folder.join("LICENSE"), vec![b'a'; 1024 * 1024 + 1]).unwrap();
    let codes: Vec<_> = check(&folder)
        .diagnostics
        .iter()
        .map(|found| found.code)
        .collect();
    assert_eq!(codes, [Code::FileTooLarge, Code::UnreadableText]);
}

#[cfg(unix)]
#[test]
fn links_are_rejected() {
    let folder = workspace("links").join("one");
    template::create(&folder, template::EMPTY).unwrap();
    std::os::unix::fs::symlink("/etc", folder.join("files")).unwrap();
    std::os::unix::fs::symlink("/etc/hostname", folder.join("assets/name.svg")).unwrap();
    let codes: Vec<_> = check(&folder)
        .diagnostics
        .iter()
        .map(|found| found.code)
        .collect();
    assert_eq!(codes, [Code::UnsafePath, Code::UnsafePath]);

    let catalog_folder = workspace("linked-catalog");
    fs::write(catalog_folder.join("catalog.toml"), CATALOG).unwrap();
    fs::create_dir(catalog_folder.join("certifications")).unwrap();
    std::os::unix::fs::symlink(&folder, catalog_folder.join("certifications/one")).unwrap();
    let report = catalog::read(&catalog_folder);
    let codes: Vec<_> = report.diagnostics.iter().map(|found| found.code).collect();
    assert_eq!(codes, [Code::UnsafePath]);
}

/// Only where both can exist.
#[cfg(target_os = "linux")]
#[test]
fn names_that_are_the_same_in_other_systems_are_rejected() {
    let folder = workspace("same-names").join("one");
    template::create(&folder, template::EMPTY).unwrap();
    for name in ["README.es.md", "README.ES.md"] {
        fs::write(folder.join(name), "text").unwrap();
    }
    let problems = found(&check(&folder).diagnostics, Severity::Error);
    let codes: Vec<_> = problems.iter().map(|found| found.code.as_str()).collect();
    assert_eq!(codes, ["unsafe-path"]);
}

#[cfg(unix)]
#[test]
fn nothing_is_read_or_written_through_a_link() {
    let folder = workspace("outside");
    let one = folder.join("one");
    template::create(&one, template::EMPTY).unwrap();
    fs::rename(one.join("certification.toml"), folder.join("outside.toml")).unwrap();
    std::os::unix::fs::symlink("../outside.toml", one.join("certification.toml")).unwrap();
    let problems = check(&one).diagnostics;
    assert_eq!(problems.first().unwrap().code, Code::UnsafePath);

    std::os::unix::fs::symlink("outside.toml", folder.join(catalog::INDEX)).unwrap();
    let before = fs::read(folder.join("outside.toml")).unwrap();
    catalog::write_index(&folder, "{}").unwrap();
    assert_eq!(fs::read(folder.join("outside.toml")).unwrap(), before);
    assert_eq!(fs::read(folder.join(catalog::INDEX)).unwrap(), b"{}");
}

/// A short exercise with some keys of its own.
fn write_exercise(folder: &Path, id: &str, keys: &str) {
    let text = format!(
        "block = \"accounts\"\ntitle = \"One\"\nscenario = \"office\"\nminutes = 5\n\
         statement = \"One.\"\nsolution = \"One.\"\n{keys}\n\n\
         [[objectives]]\nid = \"one\"\ntitle = \"One\"\n\
         checks = [{{ kind = \"file\", path = \"/one\" }}]\n"
    );
    fs::write(folder.join(format!("exercises/{id}.toml")), text).unwrap();
}

fn quoted(names: impl Iterator<Item = String>) -> String {
    names.map(|name| format!("\"{name}\",")).collect()
}

/// Each of these took minutes, or all the memory, when nothing had a limit.
#[test]
fn what_is_too_much_is_rejected_soon() {
    let folder = workspace("too-much");
    let new = |name: &str| {
        let one = folder.join(name);
        template::create(&one, template::EXAMPLE).unwrap();
        fs::remove_dir_all(one.join("translations")).unwrap();
        one
    };
    let add = |path: PathBuf, text: &str| {
        let before = fs::read_to_string(&path).unwrap_or_default();
        fs::write(path, before + text).unwrap();
    };
    let has = |one: &Path, code| {
        check(one)
            .diagnostics
            .iter()
            .any(|found| found.code == code)
    };

    let chain = new("chain");
    let link = |n| {
        format!(
            "\n[v{n}]\nkind = \"text\"\nvalue = \"{{{{var.v{}}}}}\"\n",
            n + 1
        )
    };
    let links: String = (0..900).map(link).collect();
    add(
        chain.join("variables/people.toml"),
        &(links + "\n[v900]\nkind = \"integer\"\nminimum = 1\nmaximum = 2\n"),
    );
    assert!(has(&chain, Code::TooComplex));

    let checks = new("checks");
    let one = format!(
        "{{ kind = \"file\", path = \"/a\", contains = \"{}\" }},",
        "a".repeat(1000)
    );
    add(
        checks.join("checks/large.toml"),
        &format!("checks = [{}]", one.repeat(900)),
    );
    let uses = "{ use = \"large\" },".repeat(1000);
    let objective =
        format!("\n[[objectives]]\nid = \"large\"\ntitle = \"Large\"\nchecks = [{uses}]\n");
    add(checks.join("exercises/create-user.toml"), &objective);
    assert!(has(&checks, Code::TooComplex));

    // Each item is inside a key that nobody would write again for all of them.
    let key = new("key");
    let list = format!("x-{} = [{}]\n", "a".repeat(20_000), "1,".repeat(90_000));
    let manifest = key.join("certification.toml");
    let text = list + &fs::read_to_string(&manifest).unwrap();
    fs::write(manifest, text).unwrap();
    assert!(check(&key).certification.is_some());

    let line = new("line");
    add(
        line.join("lessons/accounts.md"),
        &"<b>ñ</b>".repeat(100_000),
    );
    assert!(has(&line, Code::HtmlNotAllowed));

    let expression = new("expression");
    let matches = r"\w".repeat(100_000);
    add(
        expression.join("exercises/create-user.toml"),
        &format!(
            "\n[[objectives]]\nid = \"large\"\ntitle = \"Large\"\n\
             checks = [{{ kind = \"file\", path = \"/a\", matches = '{matches}' }}]\n"
        ),
    );
    assert!(has(&expression, Code::OutOfRange));

    let images = new("images");
    let nested = [
        "![".repeat(40_000),
        "a\n".repeat(120_000),
        "][card]".repeat(40_000),
        "\n\n[card]: assets/card.svg\n".to_string(),
    ];
    add(images.join("lessons/accounts.md"), &nested.concat());
    assert!(check(&images).certification.is_some());

    // Nobody can give the first state, and each of the last ones only sees it after trying all the others.
    let ways = new("ways");
    let solve = "solve = [{ run = \"true\" }]";
    let states = quoted((0..60).map(|n| format!("s{n}")));
    for n in 0..60 {
        let own = quoted((0..90).map(|other| format!("s{n}-{other}")));
        let requires = if n == 0 { "requires = [\"p\"]\n" } else { "" };
        for way in ["a", "b"] {
            let keys = format!("{requires}gives = [\"s{n}\", {own}]\n{solve}");
            write_exercise(&ways, &format!("{way}{n}"), &keys);
        }
    }
    write_exercise(&ways, "p", &format!("gives = [\"t\"]\n{solve}"));
    for n in 0..20 {
        let keys = format!("requires = [{states}]\ngives = [\"t\"]");
        write_exercise(&ways, &format!("x{n}"), &keys);
    }
    let problems = check(&ways).diagnostics;
    let late = problems.iter().filter(|one| one.code == Code::TooComplex);
    assert_eq!(late.count(), 20);
    assert!(problems.iter().all(|one| one.code != Code::NoPath));

    let shared = new("shared");
    for n in 0..300 {
        let own = quoted((0..95).map(|other| format!("s{n}-{other}")));
        write_exercise(&shared, &format!("e{n}"), &format!("gives = [{own}]"));
    }
    let all = quoted((0..300).map(|n| format!("e{n}")));
    for exam in 0..5 {
        let text = format!(
            "title = \"One\"\nduration-minutes = 60\nshared-machines = true\n\
             pass = {{ score = 70, official = false }}\n\n\
             [[sections]]\nid = \"one\"\ntitle = \"One\"\nexercises = [{all}]\n"
        );
        fs::write(shared.join(format!("exams/exam-{exam}.toml")), text).unwrap();
    }
    assert!(!check(&shared).diagnostics.iter().any(Diagnostic::is_error));

    // Each of these translates one title of a set with a thousand questions.
    let languages = new("languages");
    let question = |n| {
        format!(
            "[[questions]]\nid = \"q{n}\"\nkind = \"text\"\ntext = \"Write {n}.\"\naccepted = [\"{n}\"]\n"
        )
    };
    let questions: String = (0..1000).map(question).collect();
    let set = format!("block = \"accounts\"\ntitle = \"Many\"\n{questions}");
    fs::write(languages.join("questions/many.toml"), set).unwrap();
    for language in ["a", "b", "c"]
        .iter()
        .flat_map(|one| ('a'..='z').map(move |two| format!("{one}{two}")))
    {
        let folder = languages
            .join("translations")
            .join(language)
            .join("questions");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("many.toml"), "title = \"All\"\n[questions]\n").unwrap();
    }
    assert!(
        !check(&languages)
            .diagnostics
            .iter()
            .any(Diagnostic::is_error)
    );
}

/// Nobody reads millions of problems, and an application would keep all of them in its memory.
#[test]
fn a_problem_is_told_where_it_is_and_not_wherever_it_is_seen() {
    let folder = workspace("repeated");
    let copies = folder.join("copies");
    template::create(&copies, template::EXAMPLE).unwrap();
    let names: String = (0..20_000).map(|n| format!("{{{{var.a{n}}}}}")).collect();
    fs::create_dir_all(copies.join("files")).unwrap();
    fs::write(copies.join("files/names.txt"), names).unwrap();
    let step =
        "\n[[prepare]]\nfile = \"files/names.txt\"\nto = \"/etc/names\"\nsubstitute = true\n";
    let scenario = copies.join("scenarios/office.toml");
    let text = fs::read_to_string(&scenario).unwrap() + &step.repeat(5);
    fs::write(scenario, text).unwrap();
    let found = check(&copies).diagnostics;
    let unknown = found.iter().filter(|one| one.code == Code::UnknownVariable);
    assert_eq!(unknown.count(), 10_000);

    let states = folder.join("states");
    template::create(&states, template::EXAMPLE).unwrap();
    let names = quoted((0..30).map(|n| format!("state-{n}")));
    for n in 0..30 {
        for (id, key) in [("give", "gives"), ("take", "requires")] {
            write_exercise(&states, &format!("{id}-{n}"), &format!("{key} = [{names}]"));
        }
    }
    let found = check(&states).diagnostics;
    let errors = found.iter().filter(|one| one.is_error());
    let errors: Vec<_> = errors.map(|one| (one.code, one.file.as_str())).collect();
    assert_eq!(errors, [(Code::MissingSolve, "exercises/take-0.toml"); 30]);
}

/// Windows and Linux admit names that are not Unicode.
#[test]
fn a_folder_can_have_any_name() {
    #[cfg(windows)]
    let name: OsString = std::os::windows::ffi::OsStringExt::from_wide(&[u16::from(b'x'), 0xd800]);
    #[cfg(unix)]
    let name: OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'x', 0xff]);
    let folder = workspace("any-name").join(name);
    let run = |command: &str| {
        let mut program = Command::new(env!("CARGO_BIN_EXE_validator"));
        let output = program.arg(command).arg(&folder).output().unwrap();
        output.status.code()
    };
    assert_eq!(run("check"), Some(2));
    assert_eq!(run("catalog"), Some(0));
    assert_eq!(run("index"), Some(0));
}

#[test]
fn a_problem_takes_one_line() {
    let folder = workspace("one-line").join("one");
    template::create(&folder, template::EMPTY).unwrap();
    let manifest = folder.join("certification.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let text = text.replace("language = \"en\"", "language = \"\\n::error::\\u001b[2J\"");
    fs::write(&manifest, text).unwrap();
    let problem = &check(&folder).diagnostics[0];
    let shown = problem.display(Language::English).to_string();
    assert!(
        shown.contains("\\n::error::") && !shown.contains(char::is_control),
        "{shown}"
    );
}

#[test]
fn catalog_index_follows_its_certifications() {
    let folder = workspace("catalog");
    fs::write(folder.join("catalog.toml"), CATALOG).unwrap();
    let codes = |folder: &Path| -> Vec<_> {
        let diagnostics = catalog::check(folder);
        diagnostics.iter().map(|found| found.code).collect()
    };
    let write_index = |folder: &Path| {
        // What is left when the one before was cut halfway.
        fs::write(folder.join("index.json.new"), "{").unwrap();
        catalog::write_index(folder, &catalog::read(folder).index.unwrap()).unwrap();
        assert!(!folder.join("index.json.new").exists());
    };
    assert_eq!(codes(&folder), [Code::EmptyCatalog, Code::OutdatedIndex]);
    write_index(&folder);
    assert_eq!(codes(&folder), [Code::EmptyCatalog]);

    let certification = folder.join("certifications/one");
    template::create(&certification, template::EMPTY).unwrap();
    assert_eq!(codes(&folder), [Code::OutdatedIndex]);
    write_index(&folder);
    assert_eq!(codes(&folder), []);
    let index: Value =
        serde_json::from_slice(&fs::read(folder.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["certifications"][0]["id"], "one");
    assert_eq!(
        index["certifications"][0]["files"]
            .as_array()
            .unwrap()
            .len(),
        5
    );

    fs::rename(&certification, folder.join("certifications/two")).unwrap();
    assert_eq!(codes(&folder), [Code::FolderMismatch]);

    // An empty index would take away from everyone what the catalog offered.
    fs::rename(folder.join("certifications"), folder.join("other")).unwrap();
    assert_eq!(codes(&folder), [Code::MissingFile]);
    fs::create_dir(folder.join("certifications")).unwrap();
    assert_eq!(codes(&folder), [Code::OutdatedIndex]);
}

#[test]
fn reference_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/reference.md");
    let written = fs::read_to_string(path).unwrap_or_default();
    assert!(
        written == reference::write(),
        "run `cargo run -- reference > docs/reference.md`"
    );
}

/// An author who only reads the reference finds every key of the format in it.
#[test]
fn reference_has_every_key() {
    // The keys that go together in each section, by what goes before them.
    let mut tables = BTreeMap::<(usize, &str), BTreeSet<&str>>::new();
    let text = reference::write();
    let mut section = 0;
    for line in text.lines() {
        section += usize::from(line.starts_with('#'));
        if let Some(key) = line
            .strip_prefix("| `")
            .and_then(|rest| rest.split('`').next())
        {
            let (before, name) = key.rsplit_once('.').unwrap_or(("", key));
            tables.entry((section, before)).or_default().insert(name);
        }
    }
    fn look(schema: &Value, action: &mut dyn FnMut(BTreeSet<&str>)) {
        if let Some(keys) = schema["properties"].as_object() {
            action(keys.keys().map(String::as_str).collect());
        }
        let inside = schema.as_object().into_iter().flatten();
        for (name, value) in inside.filter(|(name, _)| *name != "if") {
            match value {
                Value::Array(items) => items.iter().for_each(|item| look(item, action)),
                Value::Object(entries) if ["properties", "$defs"].contains(&name.as_str()) => {
                    entries.values().for_each(|one| look(one, action));
                }
                value => look(value, action),
            }
        }
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas");
    for file in fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let schema: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        look(&schema, &mut |keys| {
            let is_there = tables.values().any(|table| table.is_superset(&keys));
            assert!(is_there, "{}: {keys:?}", path.display());
        });
    }
}
