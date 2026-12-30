//! Problems found in a certification, with their messages in every supported language.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    pub fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "en" => Some(Language::English),
            "es" => Some(Language::Spanish),
            _ => None,
        }
    }
}

macro_rules! codes {
    ($($severity:ident $variant:ident $name:literal $english:literal $spanish:literal)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Code { $($variant),* }

        impl Code {
            pub const ALL: &[Code] = &[$(Code::$variant),*];

            /// Stable name, part of the standard.
            pub fn name(self) -> &'static str {
                match self { $(Code::$variant => $name),* }
            }

            pub fn severity(self) -> Severity {
                match self { $(Code::$variant => Severity::$severity),* }
            }

            /// Message with `{}` where each argument goes.
            pub fn template(self, language: Language) -> &'static str {
                match (self, language) {
                    $((Code::$variant, Language::English) => $english,
                      (Code::$variant, Language::Spanish) => $spanish,)*
                }
            }
        }
    };
}

codes! {
    // First phase: files and structure.
    Error MissingFile "missing-file"
        "The file {} is missing or cannot be read."
        "Falta el archivo {} o no se puede leer."
    Error UnexpectedFile "unexpected-file"
        "This file has no place in a certification. Check its folder, name and extension."
        "Este archivo no tiene sitio en una certificación. Revisa su carpeta, nombre y extensión."
    Error UnsafePath "unsafe-path"
        "Links and names that do not work on every system are not allowed. Use lower case letters, digits, hyphens and dots."
        "No se admiten enlaces ni nombres que no funcionen en todos los sistemas. Usa minúsculas, números, guiones y puntos."
    Error FileTooLarge "file-too-large"
        "The file is larger than {} MiB."
        "El archivo supera los {} MiB."
    Error UnreadableText "unreadable-text"
        "The file is not text in UTF-8."
        "El archivo no es texto en UTF-8."
    Error NullCharacter "null-character"
        "The character U+0000 cannot be in a text: no system admits it in a command or in a path."
        "El carácter U+0000 no puede estar en un texto: ningún sistema lo admite en una orden ni en una ruta."
    Error UnsupportedStandard "unsupported-standard"
        "It is written for version {} of the standard, and this validator understands {}."
        "Está escrita para la versión {} del estándar, y este validador entiende la {}."
    Error TomlSyntax "toml-syntax"
        "The file is not valid TOML: {}."
        "El archivo no es TOML válido: {}."
    Error MissingKey "missing-key"
        "`{}` is missing."
        "Falta `{}`."
    Error UnknownKey "unknown-key"
        "`{}` does not exist here."
        "`{}` no existe aquí."
    Error NewerKey "newer-key"
        "`{}` needs `standard = \"{}\"` in certification.toml."
        "`{}` necesita `standard = \"{}\"` en certification.toml."
    Error MissingChoice "missing-choice"
        "One of these is missing: {}."
        "Falta uno de estos: {}."
    Error ConflictingKeys "conflicting-keys"
        "These cannot go together: {}."
        "Estos no pueden ir juntos: {}."
    Error WrongType "wrong-type"
        "The value must be: {}."
        "El valor debe ser: {}."
    Error InvalidValue "invalid-value"
        "{} is not one of the allowed values: {}."
        "{} no es uno de los valores admitidos: {}."
    Error InvalidFormat "invalid-format"
        "{} does not have the expected form, such as {}."
        "{} no tiene la forma esperada, como {}."
    Error OutOfRange "out-of-range"
        "The value is outside its limit: {}."
        "El valor está fuera de su límite: {}."
    Error DuplicateValue "duplicate-value"
        "The list has repeated values, or some that look the same."
        "La lista tiene valores repetidos, o que se ven igual."
    Error TooComplex "too-complex"
        "No application can be asked for so much. The limit is: {}."
        "No se le puede pedir tanto a una aplicación. El límite es: {}."

    // Second phase: meaning.
    Error DuplicateId "duplicate-id"
        "The id `{}` is already used."
        "El id `{}` ya se usa."
    Error UnknownReference "unknown-reference"
        "`{}` does not exist. Expected: {}."
        "`{}` no existe. Se esperaba: {}."
    Error InvalidRegex "invalid-regex"
        "The regular expression is not valid."
        "La expresión regular no es válida."
    Error HtmlNotAllowed "html-not-allowed"
        "HTML is not allowed in texts. To show {} literally, write it between backticks."
        "No se admite HTML en los textos. Para mostrar {} tal cual, escríbelo entre acentos graves."
    Error NothingShown "nothing-shown"
        "Nothing of this text can be read. What Markdown takes to draw something, such as # or -, is written between backticks: `#`."
        "No se puede leer nada de este texto. Lo que Markdown toma para dibujar algo, como # o -, se escribe entre acentos graves: `#`."
    Error InvalidLink "invalid-link"
        "`{}` cannot be shown or linked. What is shown goes in assets/, with its subtitles in vtt, and links lead to https://, http://, # or a lesson, question set, exercise, exam or file of the certification. Its path is written as it is, without `\\` before any sign."
        "`{}` no se puede mostrar ni enlazar. Lo que se muestra va en assets/, con sus subtítulos en vtt, y los enlaces llevan a https://, http://, # o a una lección, conjunto de preguntas, ejercicio, simulacro o archivo de la certificación. Su ruta se escribe tal cual, sin `\\` delante de ningún signo."
    Error MalformedVariable "malformed-variable"
        "`{}` is not well written. Use {{var.name}}, {{param.name}} or {{machine.id.address}}, without spaces."
        "`{}` está mal escrito. Usa {{var.nombre}}, {{param.nombre}} o {{machine.id.address}}, sin espacios."
    Error MisplacedVariable "misplaced-variable"
        "`{}` cannot be used here."
        "`{}` no se puede usar aquí."
    Error UnknownVariable "unknown-variable"
        "`{}` is not in any of the declared groups of variables."
        "`{}` no está en ninguno de los grupos de variables declarados."
    Error VariableConflict "variable-conflict"
        "The variable `{}` comes from two groups: {}."
        "La variable `{}` viene de dos grupos: {}."
    Error VariableCycle "variable-cycle"
        "The variable `{}` depends on itself."
        "La variable `{}` depende de sí misma."
    Error ImpossibleRange "impossible-range"
        "No value can meet these limits."
        "Ningún valor puede cumplir estos límites."
    Error NotANumber "not-a-number"
        "`{}` is not always a number."
        "`{}` no siempre es un número."
    Error MisplacedGap "misplaced-gap"
        "`{}` must be exactly once in what is read of the question, which leaves out addresses, descriptions of images and names of code blocks."
        "`{}` debe estar una sola vez en lo que se lee de la pregunta, que deja fuera las direcciones, las descripciones de imágenes y los nombres de los bloques de código."
    Error MisplacedCredit "misplaced-credit"
        "The right option already gives all the points."
        "La opción correcta ya da todos los puntos."
    Error InvalidNetwork "invalid-network"
        "`{}` is not a network, such as 10.20.30.0/24."
        "`{}` no es una red, como 10.20.30.0/24."
    Error ReservedNetwork "reserved-network"
        "`{}` has addresses that every computer keeps for itself, such as those of 127.0.0.0/8. Use a private network, such as 10.20.30.0/24."
        "`{}` tiene direcciones que cada ordenador se reserva, como las de 127.0.0.0/8. Usa una red privada, como 10.20.30.0/24."
    Error NoRoom "no-room"
        "`{}` has {} addresses for machines, and {} are connected to it."
        "`{}` tiene {} direcciones para máquinas, y hay {} conectadas a ella."
    Error InvalidAddress "invalid-address"
        "`{}` is not an address of the network {}."
        "`{}` no es una dirección de la red {}."
    Error DuplicateAddress "duplicate-address"
        "Another card already has the address `{}`, or can have it with some of the values."
        "Otra tarjeta ya tiene la dirección `{}`, o puede tenerla con algunos de los valores."
    Error TooManyEnds "too-many-ends"
        "The cable `{}` already joins two cards, and it has no more ends. Put a network device in the middle, or use a network with `kind = \"ip\"`."
        "El cable `{}` ya une dos tarjetas, y no tiene más extremos. Pon un equipo de red en medio, o usa una red con `kind = \"ip\"`."
    Error ParameterMismatch "parameter-mismatch"
        "The parameters do not match those of the reused check: {}."
        "Los parámetros no coinciden con los de la comprobación reutilizada: {}."
    Error IdealBelowMinimum "ideal-below-minimum"
        "The ideal amount is lower than the minimum."
        "La cantidad ideal es menor que la mínima."
    Error NoCommonProvider "no-common-provider"
        "No environment can run all the machines of this lab."
        "Ningún entorno puede ejecutar todas las máquinas de este laboratorio."
    Error NoConsole "no-console"
        "No environment of this lab gives the console of a machine: a container and a cloud do not have it."
        "Ningún entorno de este laboratorio da la consola de una máquina: un contenedor y una nube no la tienen."
    Error MissingShell "missing-shell"
        "A `simulator` source needs `os = \"other\"` and a `shell` with `configuration`."
        "Una fuente `simulator` necesita `os = \"other\"` y un `shell` con `configuration`."
    Error NothingKept "nothing-kept"
        "All the machines are `clean`, so nothing of what the learner has done would be checked."
        "Todas las máquinas están en `clean`, así que no se comprobaría nada de lo que ha hecho quien aprende."
    Error MissingCredentials "missing-credentials"
        "An image without initialization needs `credentials`."
        "Una imagen sin inicialización necesita `credentials`."
    Error UnclosedSection "unclosed-section"
        "The section `{}` has no `%end`."
        "La sección `{}` no tiene `%end`."
    Error MachineNeeded "machine-needed"
        "Say in which machine, because the lab has {}."
        "Indica en qué máquina, porque el laboratorio tiene {}."
    Error CloudNeeded "cloud-needed"
        "The lab does not declare `cloud`."
        "El laboratorio no declara `cloud`."
    Error UnsupportedBySystem "unsupported-by-system"
        "`{}` does not work in a machine with system `{}`."
        "`{}` no funciona en una máquina con sistema `{}`."
    Error DifferentScenario "different-scenario"
        "The exercise `{}` belongs to another scenario."
        "El ejercicio `{}` pertenece a otro escenario."
    Error DependencyCycle "dependency-cycle"
        "These exercises have no possible order: {}."
        "Estos ejercicios no tienen un orden posible: {}."
    Error NoPath "no-path"
        "`{}` can never be done: no exercises that can go together give all that it requires."
        "`{}` no se puede hacer nunca: no hay ejercicios que puedan ir juntos y que dejen todo lo que requiere."
    Error NotShareable "not-shareable"
        "The exercises `{}` and `{}` cannot share machines in an exam: one destroys the result of the other or is prepared over it, or both do the same."
        "Los ejercicios `{}` y `{}` no pueden compartir máquinas en un simulacro: uno destruye el resultado del otro o se prepara sobre él, o los dos hacen lo mismo."
    Error MissingSolve "missing-solve"
        "Another exercise requires what this one gives, so it needs `solve` steps: {}."
        "Otro ejercicio requiere lo que deja este, así que necesita pasos `solve`: {}."
    Error PassOutOfRange "pass-out-of-range"
        "The pass mark must be inside the scale, and higher than its lowest score: with that one, a blank exam would pass."
        "La nota de corte debe estar dentro de la escala, y ser mayor que su nota más baja: con esa, se aprobaría en blanco."
    Error NotEnoughItems "not-enough-items"
        "This asks for {}, and there can be {} at most."
        "Se piden {}, y como mucho puede haber {}."
    Error IncompleteWeights "incomplete-weights"
        "Either every section has `weight` or none does."
        "O todas las secciones tienen `weight` o ninguna."
    Error RepeatedItem "repeated-item"
        "`{}` is already in another section."
        "`{}` ya está en otra sección."
    Error NothingScored "nothing-scored"
        "In this section, everything that is picked could be without score."
        "En esta sección, todo lo que se elija podría no contar para la nota."
    Error InternetNeeded "internet-needed"
        "The internet is cut, but this needs it: {}."
        "Se corta internet, pero esto lo necesita: {}."
    Error EmptyCertification "empty-certification"
        "The certification has no lessons, questions or exercises."
        "La certificación no tiene lecciones, preguntas ni ejercicios."
    Error TranslationMismatch "translation-mismatch"
        "`{}` does not correspond to any text of the original."
        "`{}` no corresponde a ningún texto del original."
    Error TranslationVariables "translation-variables"
        "The translation does not use the same variables as the original: {}."
        "La traducción no usa las mismas variables que el original: {}."
    Error FolderMismatch "folder-mismatch"
        "The folder must have the same name as the id of the certification: {}."
        "La carpeta debe llamarse igual que el id de la certificación: {}."
    Error OutdatedIndex "outdated-index"
        "The index does not match the certifications. Generate it again with `validator index`."
        "El índice no corresponde a las certificaciones. Vuelve a generarlo con `validator index`."
    Warning EmptyCatalog "empty-catalog"
        "The folder `{}` does not exist, so the catalog offers nothing."
        "La carpeta `{}` no existe, así que el catálogo no ofrece nada."
    Warning NotInstallable "not-installable"
        "An `iso` is only used in a `learner` source with `installation`."
        "Una `iso` solo se usa en una fuente `learner` con `installation`."
    Warning OfflineInstallation "offline-installation"
        "`{}` needs a network, and the system is installed without any."
        "`{}` necesita una red, y el sistema se instala sin ninguna."
    Warning NeedsComputer "needs-computer"
        "`{}` does not work in any environment of the lab: a container is not a whole computer, and neither it nor a cloud has cables."
        "`{}` no funciona en ningún entorno del laboratorio: un contenedor no es un ordenador completo, y ni él ni una nube tienen cables."
    Warning OverlappingNetworks "overlapping-networks"
        "The range of `{}` overlaps with the one of `{}`, and `{}` is in both: without separate routing tables, it does not know through which one to go."
        "El rango de `{}` se solapa con el de `{}`, y `{}` está en las dos: sin tablas de rutas separadas, no sabe por cuál ir."
    Warning SharedRange "shared-range"
        "The range of `{}` overlaps with the one of `{}`, or can do it with some of the values."
        "El rango de `{}` se solapa con el de `{}`, o puede hacerlo con algunos de los valores."
    Warning NoWayIn "no-way-in"
        "The learner cannot enter any machine of the lab: all of them have `learner-access = false`, and this exercise does not give the `console` of any."
        "Quien aprende no puede entrar en ninguna máquina del laboratorio: todas tienen `learner-access = false`, y este ejercicio no da la `console` de ninguna."
    Warning UnusedFile "unused-file"
        "Nothing uses this file."
        "Nada usa este archivo."
    Warning MissingDescription "missing-description"
        "`{}` has no description between the brackets. Whoever does not see it needs one."
        "`{}` no tiene descripción entre los corchetes. La necesita quien no lo ve."
    Warning UnknownHeading "unknown-heading"
        "`{}` leads to a heading that does not exist."
        "`{}` lleva a un apartado que no existe."
    Warning EmptyBlock "empty-block"
        "The block `{}` has no content."
        "El bloque `{}` no tiene contenido."
    Warning UncoveredPoint "uncovered-point"
        "Nothing covers the point `{}` of the syllabus."
        "Nada cubre el punto `{}` del temario."
    Warning NeverDrawn "never-drawn"
        "`{}` is never drawn: `draw` has no room for it and for all that it requires."
        "`{}` no sale nunca: `draw` no tiene sitio para él y para todo lo que requiere."
    Warning SamePractice "same-practice"
        "`draw` always takes the same exercises. Write others that give the same states, or ask for fewer."
        "`draw` siempre saca los mismos ejercicios. Escribe otros que dejen los mismos estados, o pide menos."
    Warning MissingTranslation "missing-translation"
        "Texts without translation: {}. They will be shown in the original language."
        "Textos sin traducir: {}. Se mostrarán en el idioma original."
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: Code,
    /// Path inside the certification or catalog, always with `/`.
    pub file: String,
    /// Line and column, counted from 1.
    pub line: usize,
    pub column: usize,
    pub arguments: Vec<String>,
}

impl Diagnostic {
    /// A problem of a whole file.
    pub fn of_file(code: Code, file: impl Into<String>, arguments: &[&str]) -> Self {
        Diagnostic {
            code,
            file: file.into(),
            line: 1,
            column: 1,
            arguments: arguments.iter().copied().map(shortened).collect(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.code.severity() == Severity::Error
    }

    pub fn message(&self, language: Language) -> String {
        let template = self.code.template(language);
        let mut message = String::new();
        let mut arguments = self.arguments.iter();
        let mut rest = template;
        // `{{…}}` is literal text about variables; only a lone `{}` is an argument.
        while let Some(at) = rest.find("{}") {
            message.push_str(&rest[..at]);
            message.push_str(arguments.next().map_or("", String::as_str));
            rest = &rest[at + 2..];
        }
        message.push_str(rest);
        message
    }

    /// The problem in one line. What the certification says cannot write another one, nor give orders to
    /// the terminal or to the service that shows it.
    pub fn display(&self, language: Language) -> impl fmt::Display {
        let text = format!(
            "{}:{}:{}: {}[{}]: {}",
            self.file,
            self.line,
            self.column,
            self.code.severity().name(),
            self.code.name(),
            self.message(language)
        );
        let mut line = String::with_capacity(text.len());
        for c in text.chars() {
            match c.is_control() {
                true => line.extend(c.escape_default()),
                false => line.push(c),
            }
        }
        line
    }
}

/// Characters of each end of an argument that a message shows.
const SHOWN: usize = 200;

/// An argument without what is in the middle, if it is very long. It can be a whole text of the
/// certification, and it is repeated in every problem that names it.
fn shortened(text: &str) -> String {
    let start = text.char_indices().nth(SHOWN);
    let end = text.char_indices().nth_back(SHOWN - 1);
    match (start, end) {
        (Some((start, _)), Some((end, _))) if start < end => {
            format!("{}…{}", &text[..start], &text[end..])
        }
        _ => text.to_string(),
    }
}

/// The errors, and apart from them the warnings, that are kept. Whoever has so many cannot read them.
const ENOUGH: usize = 10_000;

/// What is found while something is checked.
#[derive(Default)]
pub struct Diagnostics {
    kept: Vec<Diagnostic>,
    /// How many there are, also those that are not kept. Many warnings cannot hide an error.
    errors: usize,
    warnings: usize,
}

impl Diagnostics {
    pub fn push(&mut self, found: Diagnostic) {
        let count = match found.is_error() {
            true => &mut self.errors,
            false => &mut self.warnings,
        };
        *count += 1;
        if *count <= ENOUGH {
            self.kept.push(found);
        }
    }

    /// How many have been found, to know whether there are more than before.
    pub fn count(&self) -> usize {
        self.errors + self.warnings
    }

    pub fn have_errors(&self) -> bool {
        self.errors > 0
    }

    /// Whether there is no use in looking for more errors, because they are no longer kept.
    pub fn are_enough(&self) -> bool {
        self.errors >= ENOUGH
    }

    pub fn has(&self, code: Code) -> bool {
        self.kept.iter().any(|found| found.code == code)
    }

    /// By file and position, without repetitions.
    pub fn sorted(mut self) -> Vec<Diagnostic> {
        self.kept.sort_by(|a, b| {
            (&a.file, a.line, a.column, a.code, &a.arguments).cmp(&(
                &b.file,
                b.line,
                b.column,
                b.code,
                &b.arguments,
            ))
        });
        self.kept.dedup();
        self.kept
    }
}

pub fn has_errors(diagnostics: &[Diagnostic]) -> bool {
    diagnostics.iter().any(Diagnostic::is_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_warnings_do_not_hide_an_error() {
        let mut diagnostics = Diagnostics::default();
        for line in 0..=ENOUGH {
            let warning = Diagnostic::of_file(Code::UnusedFile, "files/one", &[]);
            diagnostics.push(Diagnostic { line, ..warning });
        }
        assert!(!diagnostics.have_errors() && !diagnostics.are_enough());
        diagnostics.push(Diagnostic::of_file(Code::EmptyCertification, "two", &[]));
        assert!(diagnostics.have_errors());
        assert_eq!(diagnostics.count(), ENOUGH + 2);
        let kept = diagnostics.sorted();
        assert_eq!(kept.len(), ENOUGH + 1);
        assert_eq!(kept.last().unwrap().code, Code::EmptyCertification);
    }

    #[test]
    fn a_long_argument_only_shows_its_ends() {
        let whole = "ñ".repeat(2 * SHOWN);
        assert_eq!(shortened(&whole), whole);
        let long = format!("`{}`", "ñ".repeat(100_000));
        let short = shortened(&long);
        assert_eq!(short.chars().count(), 2 * SHOWN + 1);
        assert!(short.starts_with("`ñ") && short.contains("ñ…ñ") && short.ends_with("ñ`"));
    }
}
