//! The order between exercises, and the practices that are drawn from them.

use std::collections::{BTreeMap, BTreeSet};

use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic, Diagnostics};
use crate::document::Document;
use crate::folder::Kind;
use crate::ladder::{Ladder, Slot, Way};

/// Exercises among which it is possible to choose. A search among more would take too long.
const CHOICE_LIMIT: usize = 1000;
/// Exercises that can be drawn at once.
const DRAW_LIMIT: usize = 200;

pub fn ladder(certification: &Certification) -> Ladder<'_> {
    let exercises = certification.data[&Kind::Exercise].iter();
    Ladder::new(exercises.map(|(id, exercise)| (id.as_str(), &exercise.value)))
}

/// Returns whether the exercises have an order, without which nothing can be drawn.
pub fn check(
    certification: &Certification,
    ladder: &Ladder,
    diagnostics: &mut Diagnostics,
) -> bool {
    let before = diagnostics.count();
    states(certification, diagnostics);
    for cycle in ladder.cycles() {
        let mut names: Vec<&str> = cycle.iter().map(|one| ladder.id(*one)).collect();
        names.sort_unstable();
        let exercises = names
            .iter()
            .filter_map(|id| certification.get(Kind::Exercise, id));
        let keys = ["requires", "undoes", "gives"];
        let has = |exercise: &Document, key: &str| !list(&exercise.value[key]).is_empty();
        let mut places = exercises.flat_map(|exercise| {
            let keys = keys.into_iter().filter(move |key| has(exercise, key));
            keys.map(move |key| (exercise, format!("/{key}")))
        });
        if let Some((exercise, pointer)) = places.next() {
            let names = names.join(", ");
            diagnostics.push(exercise.diagnostic(Code::DependencyCycle, &pointer, &[&names]));
        }
    }
    // Only in what has an order can a way be found.
    if diagnostics.count() > before {
        return false;
    }
    if ladder.has_alternatives() {
        let exercises = &certification.data[&Kind::Exercise];
        if exercises.len() > CHOICE_LIMIT {
            let first = exercises.values().next().expect("there are some");
            diagnostics.push(too_many(
                first,
                "/gives",
                "exercises with `gives`",
                CHOICE_LIMIT,
            ));
            return false;
        }
        for (id, exercise) in exercises {
            let is_reachable = ladder
                .position(id)
                .is_some_and(|position| ladder.is_reachable(position));
            if !is_reachable {
                diagnostics.push(exercise.diagnostic(Code::NoPath, "/requires", &[id]));
            }
        }
    }
    for (id, scenario) in &certification.data[&Kind::Scenario] {
        let own = certification.data[&Kind::Exercise].iter();
        let own = own.filter(|(_, exercise)| exercise.value["scenario"] == id.as_str());
        let own: Vec<&str> = own.map(|(id, _)| id.as_str()).collect();
        let place = Place {
            document: scenario,
            pointer: String::new(),
        };
        let Some(slots) = place.slots(certification, ladder, &own, diagnostics) else {
            continue;
        };
        practice(ladder, &place, &own, &slots, diagnostics);
    }
    true
}

/// Whether someone in the scenario gives each state that is named, and can do it for the learner.
fn states(certification: &Certification, diagnostics: &mut Diagnostics) {
    fn scenario(exercise: &Document) -> &str {
        exercise.value["scenario"].as_str().unwrap_or_default()
    }
    let exercises = &certification.data[&Kind::Exercise];
    // Those that give each state of a scenario and that the application cannot do.
    let mut unsolved: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for (id, exercise) in exercises {
        let is_solved = !list(&exercise.value["solve"]).is_empty();
        let names: BTreeSet<&str> = strings(&exercise.value["gives"]).chain([&**id]).collect();
        for name in names {
            let own = unsolved.entry((scenario(exercise), name)).or_default();
            own.extend((!is_solved).then_some(id.as_str()));
        }
    }
    let mut told = BTreeSet::new();
    for exercise in exercises.values() {
        for key in ["requires", "undoes"] {
            for (index, name) in strings(&exercise.value[key]).enumerate() {
                let pointer = format!("/{key}/{index}");
                let Some(own) = unsolved.get_mut(&(scenario(exercise), name)) else {
                    let problem = match exercises.contains_key(name) {
                        true => exercise.diagnostic(Code::DifferentScenario, &pointer, &[name]),
                        false => {
                            let expected = [name, "`gives`"];
                            exercise.diagnostic(Code::UnknownReference, &pointer, &expected)
                        }
                    };
                    diagnostics.push(problem);
                    continue;
                };
                if key == "undoes" {
                    continue;
                }
                // Any of them can be the one that is missing. Each one is told once, in the first that needs it.
                for id in own.drain(..).filter(|id| told.insert(*id)) {
                    diagnostics.push(exercise.diagnostic(Code::MissingSolve, &pointer, &[id]));
                }
            }
        }
    }
}

fn too_many(document: &Document, pointer: &str, what: &str, limit: usize) -> Diagnostic {
    document.diagnostic(Code::TooComplex, pointer, &[&format!("{what} <= {limit}")])
}

/// What has a `draw`: a scenario, or a section of an exam.
pub struct Place<'a> {
    pub document: &'a Document,
    /// Where it is in its file, without anything if it is all of it.
    pub pointer: String,
}

impl Place<'_> {
    /// How many exercises it takes of each block, among some of them. Nothing if it has no `draw`, or a
    /// wrong one.
    pub fn slots(
        &self,
        certification: &Certification,
        ladder: &Ladder,
        among: &[&str],
        diagnostics: &mut Diagnostics,
    ) -> Option<Vec<Slot>> {
        let place = self.document.value.pointer(&self.pointer)?;
        let draw = place["draw"].as_object()?;
        let before = diagnostics.count();
        let mut slots = Vec::new();
        for (block, amount) in draw {
            let pointer = format!("{}/draw/{block}", self.pointer);
            let amount = amount.as_u64().unwrap_or_default() as usize;
            let mut blocks = list(&certification.manifest.value["blocks"]).iter();
            if !blocks.any(|known| known["id"] == block.as_str()) {
                let expected = [block.as_str(), "[[blocks]]"];
                diagnostics.push(self.document.diagnostic(
                    Code::UnknownReference,
                    &pointer,
                    &expected,
                ));
                continue;
            }
            let is_in = |id: &&&str| {
                let exercise = certification.get(Kind::Exercise, id);
                exercise.is_some_and(|exercise| exercise.value["block"] == block.as_str())
            };
            let own: Vec<usize> = among
                .iter()
                .filter(is_in)
                .filter_map(|id| ladder.position(id))
                .collect();
            if amount > own.len() {
                self.not_enough(&pointer, amount, own.len(), diagnostics);
            }
            slots.push(Slot { among: own, amount });
        }
        let pointer = format!("{}/draw", self.pointer);
        let wanted: usize = slots.iter().map(|slot| slot.amount).sum();
        if among.len() > CHOICE_LIMIT || wanted > DRAW_LIMIT {
            let (what, limit) = match wanted > DRAW_LIMIT {
                true => ("`draw`", DRAW_LIMIT),
                false => ("exercises for `draw`", CHOICE_LIMIT),
            };
            diagnostics.push(too_many(self.document, &pointer, what, limit));
        }
        (diagnostics.count() == before).then_some(slots)
    }

    pub fn not_enough(
        &self,
        pointer: &str,
        asked: usize,
        found: usize,
        diagnostics: &mut Diagnostics,
    ) {
        let arguments = [asked.to_string(), found.to_string()];
        let arguments = [arguments[0].as_str(), &arguments[1]];
        let problem = Code::NotEnoughItems;
        diagnostics.push(self.document.diagnostic(problem, pointer, &arguments));
    }
}

fn practice(
    ladder: &Ladder,
    place: &Place,
    own: &[&str],
    slots: &[Slot],
    diagnostics: &mut Diagnostics,
) {
    let rank = ladder.plain_rank();
    if ladder.draw(&[], slots, Way::Practice, &rank).is_none() {
        let most = ladder.most(&[], slots, Way::Practice);
        let blocks = place.document.value["draw"].as_object();
        let blocks = blocks.into_iter().flat_map(|draw| draw.keys());
        for ((block, slot), most) in blocks.zip(slots).zip(most) {
            if most < slot.amount {
                place.not_enough(&format!("/draw/{block}"), slot.amount, most, diagnostics);
            }
        }
        return;
    }
    let practices = ladder.practices(slots);
    for id in own {
        let position = ladder.position(id).expect("it is an exercise");
        if practices.never_have(position) {
            let problem = place.document.diagnostic(Code::NeverDrawn, "/draw", &[id]);
            diagnostics.push(problem);
        }
    }
    if practices.are_always_the_same() {
        let problem = place.document.diagnostic(Code::SamePractice, "/draw", &[]);
        diagnostics.push(problem);
    }
}
