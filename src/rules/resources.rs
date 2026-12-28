//! What the steps make in the account of the learner, and which of them can already name it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::certification::{Certification, list};
use crate::diagnostic::{Code, Diagnostic};
use crate::document::Document;
use crate::folder::Kind;

/// The lists of a document that can make something in the account, in the order in which they run.
const LISTS: [&str; 2] = ["prepare", "solve"];

/// A step: its list, by its place in `LISTS`, and its place in the list.
type Step = (usize, usize);

/// Those that the steps of a document make, in order.
fn own(document: &Document) -> impl Iterator<Item = (&str, Step, &Value)> {
    let lists = LISTS.iter().enumerate();
    lists.flat_map(|(at, key)| {
        let steps = list(&document.value[*key]).iter().enumerate();
        steps.filter_map(move |(index, step)| Some((step["id"].as_str()?, (at, index), step)))
    })
}

/// The resources that the exercises of each scenario make.
pub struct Exercises<'a>(BTreeMap<&'a str, BTreeMap<&'a str, Makers<'a>>>);

/// The file of the first exercise that makes a resource, and whether there are others.
type Makers<'a> = (&'a str, bool);

impl<'a> Exercises<'a> {
    pub fn new(certification: &'a Certification) -> Self {
        let mut scenarios: BTreeMap<_, BTreeMap<&str, Makers>> = BTreeMap::new();
        for exercise in certification.data[&Kind::Exercise].values() {
            let scenario = exercise.value["scenario"].as_str().unwrap_or_default();
            let made = scenarios.entry(scenario).or_default();
            for (id, ..) in own(exercise) {
                let (first, has_others) = made.entry(id).or_insert((&exercise.file, false));
                *has_others |= *first != exercise.file;
            }
        }
        Exercises(scenarios)
    }
}

/// The resources that the texts of a document can name.
#[derive(Default)]
pub struct Resources<'a> {
    file: &'a str,
    /// Those of its lab and of its scenario, which are always made before.
    before: BTreeSet<&'a str>,
    /// Those of all the exercises of its scenario. The others can be done before or not.
    exercises: Option<&'a BTreeMap<&'a str, Makers<'a>>>,
    /// Its own ones, with the step that makes each one.
    own: BTreeMap<&'a str, Step>,
}

impl<'a> Resources<'a> {
    /// `context` is the document with its scenario and its lab.
    pub fn new(context: &[&'a Document], exercises: &'a Exercises<'a>) -> Self {
        let document = context[0];
        let mut resources = Resources {
            file: &document.file,
            before: context[1..]
                .iter()
                .flat_map(|one| own(one))
                .map(|(id, ..)| id)
                .collect(),
            exercises: document.value["scenario"]
                .as_str()
                .and_then(|id| exercises.0.get(id)),
            own: BTreeMap::new(),
        };
        for (id, step, _) in own(document) {
            resources.own.entry(id).or_insert(step);
        }
        resources
    }

    /// Why a resource cannot be named in a place of the document, if it cannot.
    pub fn problem(&self, id: &str, pointer: &str) -> Option<Code> {
        let step = step(pointer);
        let maker = self.exercises.and_then(|made| made.get(id));
        let is_of_others = self.before.contains(id)
            || maker.is_some_and(|(first, has_others)| *has_others || *first != self.file);
        let is_made = |step| is_of_others || self.own.get(id).is_some_and(|own| *own < step);
        let is_known = is_of_others || self.own.contains_key(id);
        let is_empty = self.before.is_empty()
            && self.own.is_empty()
            && self.exercises.is_none_or(BTreeMap::is_empty);
        match step {
            Some(step) if is_made(step) => None,
            Some(_) if !is_known && !is_empty => Some(Code::UnknownVariable),
            _ => Some(Code::MisplacedVariable),
        }
    }
}

/// The step to which a text belongs, if what is in the account can be named there.
fn step(pointer: &str) -> Option<Step> {
    let mut parts = pointer.split('/').skip(1);
    let name = parts.next()?;
    let at = LISTS.iter().position(|list| *list == name)?;
    let index = parts.next()?.parse().ok()?;
    let is_place = matches!(parts.next()?, "run" | "properties");
    is_place.then_some((at, index))
}

/// Two steps that make something with the same id: whoever names it would receive any of them.
pub fn check(certification: &Certification, diagnostics: &mut Vec<Diagnostic>) {
    for (id, scenario) in &certification.data[&Kind::Scenario] {
        let mut made = BTreeMap::new();
        let exercises = certification.data[&Kind::Exercise].values();
        let lab = scenario.value["lab"].as_str();
        let lab = lab.and_then(|lab| certification.get(Kind::Lab, lab));
        let documents = lab.into_iter().chain([scenario]);
        for document in documents.chain(exercises.filter(|one| one.value["scenario"] == **id)) {
            for (id, (at, index), step) in own(document) {
                let thing = (&step["resource"], &step["name"]);
                if *made.entry(id).or_insert(thing) != thing {
                    let pointer = format!("/{}/{index}/id", LISTS[at]);
                    diagnostics.push(document.diagnostic(Code::DuplicateId, &pointer, &[id]));
                }
            }
        }
    }
}
