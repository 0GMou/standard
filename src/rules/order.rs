//! The order between exercises, and the practices that are drawn from them.

use std::collections::{BTreeMap, BTreeSet};

use crate::certification::{Certification, list, strings};
use crate::diagnostic::{Code, Diagnostic, Diagnostics};
use crate::document::Document;
use crate::folder::Kind;
use crate::ladder::{Ladder, Limit, Slot, Way};

/// Exercises among which it is possible to choose. A search among more would take too long.
const CHOICE_LIMIT: usize = 1000;
/// Exercises that can be drawn at once.
const DRAW_LIMIT: usize = 200;
/// For all the searches of a certification. A thousand exercises need a tenth of it.
const SEARCH_LIMIT: Limit = Limit {
    what: "states that all the searches look at",
    most: 2_000_000_000,
};

pub fn ladder(certification: &Certification) -> Ladder<'_> {
    let exercises = certification.data[&Kind::Exercise].iter();
    let exercises = exercises.map(|(id, exercise)| (id.as_str(), &exercise.value));
    Ladder::new(exercises).with_limit(SEARCH_LIMIT)
}

/// Returns whether the exercises have an order, without which nothing can be drawn, and that order can be
/// looked for.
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
            let (what, most) = ("exercises with `gives`", CHOICE_LIMIT);
            diagnostics.push(too_many(first, "/gives", Limit { what, most }));
            return false;
        }
        for (id, exercise) in exercises {
            let position = ladder.position(id).expect("it is an exercise");
            match ladder.is_reachable(position) {
                Ok(true) => {}
                Ok(false) => {
                    diagnostics.push(exercise.diagnostic(Code::NoPath, "/requires", &[id]));
                }
                Err(limit) => diagnostics.push(too_many(exercise, "/requires", limit)),
            }
            if !ladder.has_patience() {
                return false;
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
        let Some(draw) = place.draw(certification, ladder, &own, diagnostics) else {
            continue;
        };
        practice(ladder, scenario, &own, &draw, diagnostics);
        if !ladder.has_patience() {
            return false;
        }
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

pub fn too_many(document: &Document, pointer: &str, limit: Limit) -> Diagnostic {
    let limit = format!("{} <= {}", limit.what, limit.most);
    document.diagnostic(Code::TooComplex, pointer, &[&limit])
}

/// What has to be drawn at once.
#[derive(Default)]
pub struct Draw {
    pub slots: Vec<Slot>,
    /// Where it says how many are taken from each slot.
    pub pointers: Vec<String>,
}

impl Draw {
    /// Whether it can be drawn together with some exercises. If not, it says why.
    pub fn check(
        &self,
        ladder: &Ladder,
        document: &Document,
        fixed: &[usize],
        way: Way,
        diagnostics: &mut Diagnostics,
    ) -> bool {
        let before = diagnostics.count();
        match ladder.most(fixed, &self.slots, way) {
            Ok(most) => {
                for ((slot, pointer), most) in self.slots.iter().zip(&self.pointers).zip(most) {
                    if most < slot.amount {
                        diagnostics.push(not_enough(document, pointer, slot.amount, most));
                    }
                }
            }
            Err(limit) => {
                let pointer = self.pointers.first().map_or("", String::as_str);
                diagnostics.push(too_many(document, pointer, limit));
            }
        }
        diagnostics.count() == before
    }
}

pub fn not_enough(
    document: &Document,
    pointer: &str,
    asked: impl ToString,
    found: impl ToString,
) -> Diagnostic {
    let (asked, found) = (asked.to_string(), found.to_string());
    document.diagnostic(Code::NotEnoughItems, pointer, &[&asked, &found])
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
    pub fn draw(
        &self,
        certification: &Certification,
        ladder: &Ladder,
        among: &[&str],
        diagnostics: &mut Diagnostics,
    ) -> Option<Draw> {
        let place = self.document.value.pointer(&self.pointer)?;
        let draw = place["draw"].as_object()?;
        let before = diagnostics.count();
        let mut found = Draw::default();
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
                diagnostics.push(not_enough(self.document, &pointer, amount, own.len()));
            }
            found.slots.push(Slot { among: own, amount });
            found.pointers.push(pointer);
        }
        let pointer = format!("{}/draw", self.pointer);
        let wanted: usize = found.slots.iter().map(|slot| slot.amount).sum();
        if among.len() > CHOICE_LIMIT || wanted > DRAW_LIMIT {
            let (what, most) = match wanted > DRAW_LIMIT {
                true => ("`draw`", DRAW_LIMIT),
                false => ("exercises for `draw`", CHOICE_LIMIT),
            };
            let limit = Limit { what, most };
            diagnostics.push(too_many(self.document, &pointer, limit));
        }
        (diagnostics.count() == before).then_some(found)
    }
}

fn practice(
    ladder: &Ladder,
    scenario: &Document,
    own: &[&str],
    draw: &Draw,
    diagnostics: &mut Diagnostics,
) {
    if !draw.check(ladder, scenario, &[], Way::Practice, diagnostics) {
        return;
    }
    let practices = match ladder.practices(&draw.slots) {
        Ok(practices) => practices,
        Err(limit) => {
            diagnostics.push(too_many(scenario, "/draw", limit));
            return;
        }
    };
    for id in own {
        let position = ladder.position(id).expect("it is an exercise");
        if practices.never_have(position) {
            diagnostics.push(scenario.diagnostic(Code::NeverDrawn, "/draw", &[id]));
        }
    }
    if practices.are_always_the_same() {
        diagnostics.push(scenario.diagnostic(Code::SamePractice, "/draw", &[]));
    }
}
