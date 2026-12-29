use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use standard::diagnostic::{Diagnostic, Language, has_errors};
use standard::{catalog, certification, conformance, guide, reference, resolution, template};

const HELP: &str = "\
Checks certifications written in the open standard.

Usage:
  validator check <folder> [--language en|es] [--json]
      Checks a certification, or a catalog with all its certifications.
  validator catalog <folder>
      Creates an empty catalog, the folder that has the certifications.
  validator new <folder> [--example]
      Creates a certification from the empty template, or from the complete example.
  validator index <folder> [--language en|es] [--json]
      Checks a catalog and writes its index.
  validator resolve <folder> [--language <tag>]
      Prints the complete form of a certification as JSON.
  validator export-conformance <conformance folder> <new folder>
      Writes every conformance case as a complete folder.
  validator guide [--language en|es]
      Prints everything that is needed to write certifications, to read it or to give it to an AI.
  validator reference
      Prints the reference of the format.
  validator version
      Prints the version of the validator and of the standard.

Exit code: 0 without errors, 1 with errors, 2 when the command cannot run.
";

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    match run(&arguments) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        // Whoever reads the output has closed it, as `head` does.
        Err(Failure::Output(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(Failure::Output(error)) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
        Err(Failure::Usage(message)) => {
            eprintln!("{message}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

enum Failure {
    Usage(String),
    Output(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure::Output(error)
    }
}

/// Runs a command. Returns whether there are no errors.
fn run(arguments: &[OsString]) -> Result<bool, Failure> {
    let (positional, options) = split(arguments)?;
    let mut output = io::stdout().lock();
    // The rest are folders, whose names can be something else than text.
    let (command, folders) = match positional.split_first() {
        Some((command, folders)) => (command.to_str().unwrap_or_default(), folders),
        None => ("help", &[][..]),
    };
    match (command, folders) {
        ("check", [folder]) => {
            let language = options.known_language()?;
            let folder = existing(folder)?;
            let diagnostics = if folder.join(catalog::CATALOG).is_file() {
                catalog::check(folder)
            } else {
                certification::check(folder).diagnostics
            };
            report(&mut output, &diagnostics, language, options.json)?;
            Ok(!has_errors(&diagnostics))
        }
        ("new", [folder]) => {
            let files = match options.example {
                true => template::EXAMPLE,
                false => template::EMPTY,
            };
            template::create(Path::new(folder), files)?;
            writeln!(output, "{}", folder.display())?;
            Ok(true)
        }
        ("catalog", [folder]) => {
            template::create_catalog(Path::new(folder))?;
            writeln!(output, "{}", folder.display())?;
            Ok(true)
        }
        ("guide", []) => {
            write!(output, "{}", guide::write(options.known_language()?))?;
            Ok(true)
        }
        ("index", [folder]) => {
            let language = options.known_language()?;
            let folder = existing(folder)?;
            let catalog::Report { index, diagnostics } = catalog::read(folder);
            report(&mut output, &diagnostics, language, options.json)?;
            if let Some(index) = &index {
                catalog::write_index(folder, index)?;
            }
            Ok(index.is_some())
        }
        ("resolve", [folder]) => {
            let report_ = certification::check(existing(folder)?);
            match report_.certification {
                Some(certification) => {
                    let resolved = resolution::resolve(&certification, options.language);
                    writeln!(output, "{resolved:#}")?;
                    Ok(true)
                }
                None => {
                    let mut errors = io::stderr().lock();
                    let language = Language::default();
                    report(&mut errors, &report_.diagnostics, language, options.json)?;
                    Ok(false)
                }
            }
        }
        ("export-conformance", [folder, target]) => {
            conformance::export(existing(folder)?, Path::new(target))?;
            Ok(true)
        }
        ("reference", []) => {
            write!(output, "{}", reference::write())?;
            Ok(true)
        }
        ("version", []) => {
            let version = env!("CARGO_PKG_VERSION");
            let standard = standard::SUPPORTED_STANDARD;
            writeln!(output, "validator {version}, standard {standard}")?;
            Ok(true)
        }
        ("help", []) => {
            write!(output, "{HELP}")?;
            Ok(true)
        }
        _ => Err(Failure::Usage("Unknown command.".to_string())),
    }
}

#[derive(Default)]
struct Options<'a> {
    language: Option<&'a str>,
    json: bool,
    example: bool,
}

impl Options<'_> {
    /// The language of the messages, which are not in every language.
    fn known_language(&self) -> Result<Language, Failure> {
        match self.language {
            None => Ok(Language::default()),
            Some(tag) => Language::from_tag(tag)
                .ok_or_else(|| Failure::Usage(format!("Unknown language: {tag}"))),
        }
    }
}

fn split(arguments: &[OsString]) -> Result<(Vec<&OsStr>, Options<'_>), Failure> {
    let mut positional = Vec::new();
    let mut options = Options::default();
    let mut arguments = arguments.iter().map(OsString::as_os_str);
    while let Some(argument) = arguments.next() {
        match argument.to_str().unwrap_or_default() {
            "--json" => options.json = true,
            "--example" => options.example = true,
            "--language" => {
                let value = arguments.next().and_then(OsStr::to_str);
                options.language =
                    Some(value.ok_or_else(|| Failure::Usage("--language needs a value.".into()))?);
            }
            "--help" | "-h" => positional.push(OsStr::new("help")),
            "--version" => positional.push(OsStr::new("version")),
            option if option.starts_with('-') => {
                return Err(Failure::Usage(format!("Unknown option: {option}")));
            }
            _ => positional.push(argument),
        }
    }
    Ok((positional, options))
}

fn existing(folder: &OsStr) -> Result<&Path, Failure> {
    let path = Path::new(folder);
    match path.is_dir() {
        true => Ok(path),
        false => {
            let folder = folder.display();
            let message = format!("The folder does not exist: {folder}");
            Err(Failure::Usage(message))
        }
    }
}

fn report(
    output: &mut impl Write,
    diagnostics: &[Diagnostic],
    language: Language,
    as_json: bool,
) -> io::Result<()> {
    if as_json {
        let items: Vec<_> = diagnostics
            .iter()
            .map(|found| {
                json!({
                    "severity": found.code.severity().name(),
                    "code": found.code.name(),
                    "file": found.file,
                    "line": found.line,
                    "column": found.column,
                    "message": found.message(language),
                })
            })
            .collect();
        return writeln!(output, "{:#}", json!(items));
    }
    for found in diagnostics {
        writeln!(output, "{}", found.display(language))?;
    }
    let errors = diagnostics.iter().filter(|found| found.is_error()).count();
    let warnings = diagnostics.len() - errors;
    match language {
        Language::English => writeln!(output, "Errors: {errors}. Warnings: {warnings}."),
        Language::Spanish => writeln!(output, "Errores: {errors}. Avisos: {warnings}."),
    }
}
