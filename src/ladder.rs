//! Which exercises can be done together, from the states that each one requires, gives and undoes. The
//! application and the validator look for them in the same way, so what one accepts the other can do.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::certification::strings;
use crate::graph;

mod practices;

pub use practices::Practices;

/// Steps that a search of what an exercise requires can take before giving up.
const PATIENCE: usize = 20_000;
/// The same for each way of filling the slots.
const DRAW_PATIENCE: usize = 2_000;

/// The exercises of a certification, by their position: first those with the lowest `order`.
pub struct Ladder<'a> {
    ids: Vec<&'a str>,
    at: BTreeMap<&'a str, usize>,
    exercises: Vec<Exercise>,
    /// Who gives each state.
    givers: Vec<Vec<usize>>,
}

/// With its states by their position.
struct Exercise {
    requires: Vec<usize>,
    undoes: Vec<usize>,
    gives: Vec<usize>,
    /// What no other exercise can have if both are done.
    claims: Vec<Claim>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Claim {
    Gives(usize),
    /// It requires it and undoes it.
    Spends(usize),
}

/// Some exercises from which as many as `amount` are taken.
#[derive(Clone, Debug)]
pub struct Slot {
    pub among: Vec<usize>,
    pub amount: usize,
}

/// How the exercises that are drawn are going to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// One after another, so each one can use what the others leave.
    Practice,
    /// The same, and only with those that need nothing from out of it.
    Whole,
    /// Each one from its own starting point.
    Apart,
    /// All of them at once, in the same machines. None can depend on what is done in another.
    Shared,
}

/// What a search has found up to now.
#[derive(Default)]
struct Found {
    taken: Vec<usize>,
    /// What the application solves before they begin, when they share their machines.
    solved: Vec<usize>,
}

struct Search<'s> {
    slots: &'s [Slot],
    /// The slot of each exercise.
    place: BTreeMap<usize, usize>,
    way: Way,
    /// Whether what each one requires comes with it when there is room.
    brings: bool,
    rank: &'s [u64],
    steps: Cell<usize>,
}

impl<'a> Ladder<'a> {
    /// Of all the exercises of a certification, or only of some of its scenarios.
    pub fn new(exercises: impl IntoIterator<Item = (&'a str, &'a Value)>) -> Self {
        let mut all: Vec<_> = exercises.into_iter().collect();
        all.sort_by_key(|(id, exercise)| (exercise["order"].as_i64().unwrap_or(0), *id));
        let mut states: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        let mut exercises = Vec::new();
        for (id, exercise) in &all {
            let scenario = exercise["scenario"].as_str().unwrap_or_default();
            let mut positions = |names: &mut dyn Iterator<Item = &'a str>| -> Vec<usize> {
                let mut found: Vec<usize> = names
                    .map(|name| {
                        let next = states.len();
                        *states.entry((scenario, name)).or_insert(next)
                    })
                    .collect();
                found.sort_unstable();
                found.dedup();
                found
            };
            let requires = positions(&mut strings(&exercise["requires"]));
            let undoes = positions(&mut strings(&exercise["undoes"]));
            // Each one also gives a state with its own name.
            let gives = positions(&mut strings(&exercise["gives"]).chain([*id]));
            let spent = requires.iter().filter(|state| undoes.contains(state));
            let claims = gives.iter().map(|state| Claim::Gives(*state));
            let claims = claims.chain(spent.map(|state| Claim::Spends(*state)));
            exercises.push(Exercise {
                claims: claims.collect(),
                requires,
                undoes,
                gives,
            });
        }
        let mut givers = vec![Vec::new(); states.len()];
        for (position, exercise) in exercises.iter().enumerate() {
            for state in &exercise.gives {
                givers[*state].push(position);
            }
        }
        let ids: Vec<&str> = all.into_iter().map(|(id, _)| id).collect();
        Ladder {
            at: ids.iter().copied().zip(0..).collect(),
            ids,
            exercises,
            givers,
        }
    }

    pub fn id(&self, position: usize) -> &'a str {
        self.ids[position]
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.at.get(id).copied()
    }

    /// The preference of a search that has none: the order of the exercises.
    pub fn plain_rank(&self) -> Vec<u64> {
        (0..self.ids.len() as u64).collect()
    }

    /// Whether two exercises are different ways of going on: they leave the same, or use up the same. Only
    /// one of them can be done.
    pub fn are_alternatives(&self, one: usize, other: usize) -> bool {
        let others = &self.exercises[other].claims;
        let mut claims = self.exercises[one].claims.iter();
        one != other && claims.any(|claim| others.contains(claim))
    }

    /// Whether some exercise has an alternative. Without any, there is never anything to choose.
    pub fn has_alternatives(&self) -> bool {
        let mut seen = BTreeSet::new();
        let mut claims = self.exercises.iter().flat_map(|exercise| &exercise.claims);
        claims.any(|claim| !seen.insert(*claim))
    }

    pub fn undoes(&self, one: usize, other: usize) -> bool {
        let undone = &self.exercises[one].undoes;
        undone
            .iter()
            .any(|state| self.exercises[other].gives.contains(state))
    }

    /// Whether an exercise asks for something that another one gives.
    pub fn requires(&self, one: usize, other: usize) -> bool {
        let required = &self.exercises[one].requires;
        required
            .iter()
            .any(|state| self.exercises[other].gives.contains(state))
    }

    /// The exercises that have to be done for `targets` to have all that they require, directly or not,
    /// when those of `placed` are already done. None if there is no way. Those with the lowest `rank` are
    /// preferred.
    pub fn missing(&self, placed: &[usize], targets: &[usize], rank: &[u64]) -> Option<Vec<usize>> {
        let steps = Cell::new(PATIENCE);
        self.look_for(placed, targets, rank, &steps, &|_, _| true, &mut |_| true)
    }

    /// The same. `fits` says whether one more can go with those already chosen, and `is_enough` whether a
    /// way is good or another one has to be looked for.
    fn look_for(
        &self,
        placed: &[usize],
        targets: &[usize],
        rank: &[u64],
        steps: &Cell<usize>,
        fits: &dyn Fn(&[usize], usize) -> bool,
        is_enough: &mut dyn FnMut(&[usize]) -> bool,
    ) -> Option<Vec<usize>> {
        let all = placed.iter().chain(targets);
        let mut claims: BTreeSet<Claim> = all
            .flat_map(|position| self.exercises[*position].claims.iter().copied())
            .collect();
        let given = placed.iter().chain(targets);
        let given = given.flat_map(|position| self.exercises[*position].gives.iter().copied());
        let mut given: BTreeSet<usize> = given.collect();
        let required = |position: &usize| self.exercises[*position].requires.iter().copied();
        let mut agenda: Vec<usize> = targets.iter().flat_map(required).collect();
        let sorted = |state: usize| {
            let mut givers = self.givers[state].clone();
            givers.sort_by_key(|position| (rank[*position], *position));
            givers
        };
        let mut chosen: Vec<usize> = Vec::new();
        // Each choice: its place in the agenda, how long that was, who could be chosen and how many of them
        // have been tried.
        let mut choices: Vec<(usize, usize, Vec<usize>, usize)> = Vec::new();
        let mut next = 0;
        loop {
            // What does not need any choice.
            while agenda.get(next).is_some_and(|state| given.contains(state)) {
                next += 1;
            }
            let givers = match agenda.get(next) {
                Some(state) => sorted(*state),
                None if is_enough(&chosen) => return Some(chosen),
                None => Vec::new(),
            };
            choices.push((next, agenda.len(), givers, 0));
            // The next one that can be, going back while there is none.
            loop {
                let (place, length, givers, tried) = choices.last_mut()?;
                let Some(giver) = givers.get(*tried).copied() else {
                    choices.pop();
                    let last = chosen.pop()?;
                    let exercise = &self.exercises[last];
                    exercise.claims.iter().for_each(|claim| {
                        claims.remove(claim);
                    });
                    exercise.gives.iter().for_each(|state| {
                        given.remove(state);
                    });
                    continue;
                };
                *tried += 1;
                steps.set(steps.get().checked_sub(1)?);
                let exercise = &self.exercises[giver];
                let is_free = !exercise.claims.iter().any(|claim| claims.contains(claim));
                if is_free && fits(&chosen, giver) {
                    agenda.truncate(*length);
                    next = *place + 1;
                    claims.extend(&exercise.claims);
                    given.extend(&exercise.gives);
                    agenda.extend(&exercise.requires);
                    chosen.push(giver);
                    break;
                }
            }
        }
    }

    /// The states that an exercise needs, directly or not, when only some exercises are done.
    fn needs(&self, position: usize, among: &BTreeSet<usize>) -> BTreeSet<usize> {
        let mut needed = BTreeSet::new();
        let mut pending = self.exercises[position].requires.clone();
        while let Some(state) = pending.pop() {
            if needed.insert(state) {
                let givers = self.givers[state]
                    .iter()
                    .filter(|giver| among.contains(giver));
                pending.extend(givers.flat_map(|giver| &self.exercises[*giver].requires));
            }
        }
        needed
    }

    /// The exercises that one needs, directly or not, among some of them.
    pub fn needed(&self, position: usize, among: &[usize]) -> BTreeSet<usize> {
        let among: BTreeSet<usize> = among.iter().copied().collect();
        let states = self.needs(position, &among).into_iter();
        let givers = states.flat_map(|state| self.givers[state].iter().copied());
        givers.filter(|giver| among.contains(giver)).collect()
    }

    /// An order in which each exercise finds what it requires, once those of `placed` are done. It changes
    /// that of `left` as little as possible. None if there is no order.
    pub fn order(&self, placed: &[usize], left: &[usize]) -> Option<Vec<usize>> {
        let all: BTreeSet<usize> = placed.iter().chain(left).copied().collect();
        let given = placed
            .iter()
            .flat_map(|position| self.exercises[*position].gives.iter().copied());
        let mut state: BTreeSet<usize> = given.collect();
        let has_undone = left
            .iter()
            .any(|position| !self.exercises[*position].undoes.is_empty());
        let needs: BTreeMap<usize, BTreeSet<usize>> = match has_undone {
            true => left
                .iter()
                .map(|position| (*position, self.needs(*position, &all)))
                .collect(),
            false => BTreeMap::new(),
        };
        let mut left = left.to_vec();
        let mut sorted = Vec::new();
        while !left.is_empty() {
            let is_next = |position: &usize| {
                let exercise = &self.exercises[*position];
                // What it destroys is no longer needed, except by what comes after it.
                let is_needed = |other: &usize| {
                    let needs = &needs[other];
                    other != position
                        && exercise.undoes.iter().any(|state| needs.contains(state))
                        && !exercise.gives.iter().any(|state| needs.contains(state))
                };
                exercise
                    .requires
                    .iter()
                    .all(|required| state.contains(required))
                    && (exercise.undoes.is_empty() || !left.iter().any(is_needed))
            };
            let next = left.iter().position(is_next)?;
            let next = left.remove(next);
            for undone in &self.exercises[next].undoes {
                state.remove(undone);
            }
            state.extend(&self.exercises[next].gives);
            sorted.push(next);
        }
        Some(sorted)
    }

    /// Whether some exercises, one after another, find what each one requires once those of `done` have
    /// happened, also in their order.
    pub fn follows(&self, done: &[usize], then: &[usize]) -> bool {
        let mut state = BTreeSet::new();
        let mut happens = |position: &usize| {
            let exercise = &self.exercises[*position];
            let is_ready = exercise.requires.iter().all(|one| state.contains(one));
            exercise.undoes.iter().for_each(|undone| {
                state.remove(undone);
            });
            state.extend(exercise.gives.iter().copied());
            is_ready
        };
        // What has happened did find it, or it was solved then.
        done.iter().for_each(|one| {
            happens(one);
        });
        then.iter().all(happens)
    }

    /// The groups of exercises that have no possible order, whichever ones are chosen of those that give the
    /// same. One that undoes a state goes after those that give it and those that require it.
    pub fn cycles(&self) -> Vec<Vec<usize>> {
        let count = self.exercises.len();
        // For each state, the moments in which it is given, in which it is no longer needed, and in which
        // whoever uses it up has done it.
        let moment = |state: usize, which: usize| count + 3 * state + which;
        let mut later = vec![Vec::new(); count + 3 * self.givers.len()];
        for (position, exercise) in self.exercises.iter().enumerate() {
            let spends = |state: &usize| exercise.claims.contains(&Claim::Spends(*state));
            for state in &exercise.gives {
                later[position].push(moment(*state, 0));
            }
            for state in &exercise.requires {
                later[moment(*state, 0)].push(position);
                later[position].push(moment(*state, if spends(state) { 2 } else { 1 }));
            }
            for state in &exercise.undoes {
                later[moment(*state, 0)].push(position);
                later[moment(*state, 1)].push(position);
                if !spends(state) {
                    later[moment(*state, 2)].push(position);
                }
            }
        }
        let components = graph::components(&later).into_iter();
        let cycles = components.filter(|component| graph::is_cycle(&later, component));
        let mut cycles: Vec<Vec<usize>> = cycles
            .map(|component| component.into_iter().filter(|one| *one < count).collect())
            .collect();
        cycles.iter_mut().for_each(|cycle| cycle.sort_unstable());
        cycles
    }

    /// Whether an exercise can be done from the beginning, with what the application solves before it.
    pub fn is_reachable(&self, position: usize) -> bool {
        let missing = self.missing(&[], &[position], &self.plain_rank());
        missing.is_some_and(|mut all| {
            all.push(position);
            self.order(&[], &all).is_some()
        })
    }

    /// Takes from each slot as many exercises as it says, together with those of `fixed`. Those with the
    /// lowest `rank` go first, and in a practice each one brings what it requires while there is room.
    /// None if it has not found how.
    pub fn draw(
        &self,
        fixed: &[usize],
        slots: &[Slot],
        way: Way,
        rank: &[u64],
    ) -> Option<Vec<usize>> {
        let solved = match way {
            Way::Shared => self.missing(&[], fixed, rank).unwrap_or_default(),
            _ => Vec::new(),
        };
        let wanted: usize = slots.iter().map(|slot| slot.amount).sum();
        // Bringing what is required can leave without room another way of filling the slots.
        let passes: &[bool] = match way {
            Way::Practice => &[true, false],
            Way::Whole => &[true],
            Way::Apart | Way::Shared => &[false],
        };
        for brings in passes {
            let search = Search {
                slots,
                place: places(slots),
                way,
                brings: *brings,
                rank,
                steps: Cell::new(DRAW_PATIENCE),
            };
            let mut found = Found {
                taken: fixed.to_vec(),
                solved: solved.clone(),
            };
            let mut closed = BTreeSet::new();
            if self.fill(&search, &mut found, fixed.len() + wanted, &mut closed) {
                return Some(found.taken.split_off(fixed.len()));
            }
        }
        None
    }

    /// The most that can be taken from each slot when `draw` finds nothing, from the first to the last.
    pub fn most(&self, fixed: &[usize], slots: &[Slot], way: Way) -> Vec<usize> {
        let rank = self.plain_rank();
        let mut tried = slots.to_vec();
        tried.iter_mut().for_each(|slot| slot.amount = 0);
        for index in 0..slots.len() {
            while tried[index].amount < slots[index].amount {
                tried[index].amount += 1;
                if self.draw(fixed, &tried, way, &rank).is_none() {
                    tried[index].amount -= 1;
                    break;
                }
            }
        }
        tried.into_iter().map(|slot| slot.amount).collect()
    }

    fn fill(
        &self,
        search: &Search,
        found: &mut Found,
        wanted: usize,
        closed: &mut BTreeSet<usize>,
    ) -> bool {
        if found.taken.len() == wanted {
            return true;
        }
        let claims = found.taken.iter();
        let claims = claims.flat_map(|position| &self.exercises[*position].claims);
        let claims: BTreeSet<Claim> = claims.copied().collect();
        let is_free = |position: &usize| {
            let own = &self.exercises[*position].claims;
            !own.iter().any(|claim| claims.contains(claim))
        };
        let mut candidates = Vec::new();
        for (index, slot) in search.slots.iter().enumerate() {
            let taken = found.taken.iter();
            let taken = taken.filter(|one| search.place.get(one) == Some(&index));
            let left = slot.amount - taken.count();
            if left > 0 {
                let own = slot.among.iter().copied();
                let own: Vec<usize> = own
                    .filter(|one| !closed.contains(one) && is_free(one))
                    .collect();
                candidates.push((left, own));
            }
        }
        let mut all: Vec<usize> = candidates
            .iter()
            .flat_map(|(_, own)| own.iter().copied())
            .collect();
        all.sort_by_key(|position| (search.rank[*position], *position));
        let mut newly_closed = Vec::new();
        // First those that bring all that they require, and then those that leave something for the
        // application to solve.
        let turns: &[bool] = match (search.brings, search.way) {
            (true, Way::Whole) => &[true],
            (true, _) => &[true, false],
            (false, _) => &[false],
        };
        let mut is_done = false;
        'turns: for brings in turns {
            for one in &all {
                if closed.contains(one) {
                    continue;
                }
                let has_enough = |(left, own): &(usize, Vec<usize>)| {
                    // At most one of those that claim the same.
                    let open = own.iter().filter(|one| !closed.contains(one));
                    let groups: BTreeSet<_> = open.map(|one| self.group(*one)).collect();
                    groups.len() >= *left
                };
                let Some(steps) = search.steps.get().checked_sub(1) else {
                    break 'turns;
                };
                search.steps.set(steps);
                if !candidates.iter().all(has_enough) {
                    break 'turns;
                }
                let before = (found.taken.len(), found.solved.len());
                if !self.take(search, found, *one, *brings, closed) {
                    continue;
                }
                if self.fill(search, found, wanted, closed) {
                    is_done = true;
                    break 'turns;
                }
                // With others in the place of those that it brought, it could still be right.
                let is_alone = found.taken.len() == before.0 + 1;
                found.taken.truncate(before.0);
                found.solved.truncate(before.1);
                if is_alone {
                    closed.insert(*one);
                    newly_closed.push(*one);
                }
            }
        }
        for one in newly_closed {
            closed.remove(&one);
        }
        is_done
    }

    /// Something that at most one exercise of those that will be done together has.
    fn group(&self, position: usize) -> Claim {
        let exercise = &self.exercises[position];
        let is_common = |claim: &&Claim| match claim {
            Claim::Gives(state) => self.givers[*state].len() > 1,
            Claim::Spends(_) => true,
        };
        let common = exercise.claims.iter().find(is_common);
        *common.unwrap_or(&exercise.claims[0])
    }

    /// Adds an exercise, with what it brings, if it can be done with those already taken.
    fn take(
        &self,
        search: &Search,
        found: &mut Found,
        one: usize,
        brings: bool,
        closed: &BTreeSet<usize>,
    ) -> bool {
        match search.way {
            Way::Apart => {}
            Way::Shared => return self.take_shared(search, found, one),
            Way::Practice | Way::Whole if brings => {
                let taken = &found.taken;
                let fits = |chosen: &[usize], next: usize| {
                    let mut all = taken.iter().chain(chosen).chain([&one]);
                    !closed.contains(&next) && has_room(search.slots, &search.place, &mut all, next)
                };
                let steps = &search.steps;
                let more = self.look_for(taken, &[one], search.rank, steps, &fits, &mut |_| true);
                let Some(more) = more else {
                    return false;
                };
                let mut all = found.taken.clone();
                all.extend(more.into_iter().rev().chain([one]));
                // Something taken before can still need the application.
                let Some(before) = self.solved_before(search, &all) else {
                    return false;
                };
                if search.way == Way::Whole && !before.is_empty() {
                    return false;
                }
                found.taken = all;
                return true;
            }
            Way::Practice | Way::Whole => {
                let mut all = found.taken.clone();
                all.push(one);
                if self.solved_before(search, &all).is_none() {
                    return false;
                }
            }
        }
        found.taken.push(one);
        true
    }

    /// What has to be solved for some exercises to be a practice, if they can be.
    fn solved_before(&self, search: &Search, all: &[usize]) -> Option<Vec<usize>> {
        let steps = &search.steps;
        let missing = self.look_for(&[], all, search.rank, steps, &|_, _| true, &mut |_| true)?;
        let both: Vec<usize> = missing.iter().chain(all).copied().collect();
        self.order(&[], &both).map(|_| missing)
    }

    /// In the same machines, what an exercise requires is solved before all of them begin, and never by
    /// another one of them.
    fn take_shared(&self, search: &Search, found: &mut Found, one: usize) -> bool {
        let (taken, solved) = (&found.taken, &found.solved);
        let is_solved = |one: usize| {
            solved.contains(&one) || solved.iter().any(|it| self.are_alternatives(one, *it))
        };
        if is_solved(one) {
            return false;
        }
        // What is taken gives nothing yet, but no alternative of it can be done.
        let fits = |_: &[usize], next: usize| {
            let mut taken = taken.iter();
            !taken.any(|other| next == *other || self.are_alternatives(next, *other))
        };
        let steps = &search.steps;
        let more = self.look_for(solved, &[one], search.rank, steps, &fits, &mut |_| true);
        let Some(more) = more else {
            return false;
        };
        // What one already taken gives cannot be what this one requires.
        let mut before = solved.clone();
        before.extend(more);
        let among: BTreeSet<usize> = before.iter().copied().collect();
        let is_alone = |one: usize, other: usize| {
            let needs = self.needs(one, &among);
            let undone = &self.exercises[other].undoes;
            !undone.iter().any(|state| needs.contains(state))
        };
        let mut others = taken.iter();
        if !others.all(|other| is_alone(one, *other) && is_alone(*other, one)) {
            return false;
        }
        if self.order(&[], &before).is_none() {
            return false;
        }
        found.solved = before;
        found.taken.push(one);
        true
    }
}

/// The slot of each exercise.
fn places(slots: &[Slot]) -> BTreeMap<usize, usize> {
    let slots = slots.iter().enumerate();
    slots
        .flat_map(|(index, slot)| slot.among.iter().map(move |one| (*one, index)))
        .collect()
}

/// Whether the slot of an exercise has room for it with others that are already in.
fn has_room(
    slots: &[Slot],
    place: &BTreeMap<usize, usize>,
    others: &mut dyn Iterator<Item = &usize>,
    one: usize,
) -> bool {
    let Some(slot) = place.get(&one) else {
        return false;
    };
    let same = others.filter(|other| place.get(other) == Some(slot));
    same.count() < slots[*slot].amount
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Two ways of making a user, two of letting them be administrator, and two ends.
    fn users() -> Value {
        let one = |requires: &[&str], gives: &[&str], undoes: &[&str]| json!({ "scenario": "office", "requires": requires, "gives": gives, "undoes": undoes });
        json!({
            "create": one(&[], &["user"], &[]),
            "create-number": one(&[], &["user"], &[]),
            "create-second": one(&[], &["second"], &[]),
            "allow": one(&["user"], &["admin"], &[]),
            "allow-file": one(&["user"], &["admin"], &[]),
            "forbid": one(&["admin"], &[], &["admin"]),
            "forbid-and-delete": one(&["admin", "second"], &[], &["admin", "second"]),
        })
    }

    fn ladder(exercises: &Value) -> Ladder<'_> {
        let all = exercises.as_object().unwrap().iter();
        Ladder::new(all.map(|(id, exercise)| (id.as_str(), exercise)))
    }

    fn slot(ladder: &Ladder, amount: usize) -> Slot {
        Slot {
            among: (0..ladder.ids.len()).collect(),
            amount,
        }
    }

    /// Several preferences, always the same ones.
    fn ranks(count: usize) -> impl Iterator<Item = Vec<u64>> {
        let mix = |seed: u64| {
            let mixed = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb) >> 8
        };
        let rank = move |seed: u64, one: u64| mix((seed * 1000 + one).wrapping_mul(0x9e37_79b9));
        (1..=300).map(move |seed| (0..count as u64).map(|one| rank(seed, one)).collect())
    }

    fn names(ladder: &Ladder, all: &[usize]) -> Vec<String> {
        all.iter().map(|one| ladder.id(*one).to_string()).collect()
    }

    #[test]
    fn each_exercise_of_a_practice_finds_what_it_requires() {
        let exercises = users();
        let ladder = ladder(&exercises);
        let mut seen = BTreeSet::new();
        for amount in 1..=4 {
            for rank in ranks(7) {
                let slots = [slot(&ladder, amount)];
                let drawn = ladder.draw(&[], &slots, Way::Practice, &rank).unwrap();
                assert_eq!(drawn.len(), amount);
                // Nothing from out of it is needed.
                let sorted = ladder.order(&[], &drawn).unwrap();
                for (index, one) in sorted.iter().enumerate() {
                    assert!(
                        !sorted[..index]
                            .iter()
                            .any(|other| ladder.are_alternatives(*one, *other))
                    );
                }
                let mut set = names(&ladder, &drawn);
                set.sort();
                seen.insert(set);
            }
        }
        // All those that exist: 3 of one exercise, 6 of two, 8 of three and 8 of four.
        assert_eq!(seen.len(), 25);
    }

    #[test]
    fn what_uses_up_several_states_goes_after_the_last_one() {
        let exercises = users();
        let ladder = ladder(&exercises);
        let end = ladder.position("forbid-and-delete").unwrap();
        let missing = ladder.missing(&[], &[end], &ladder.plain_rank()).unwrap();
        let mut all = missing;
        all.insert(0, end);
        let sorted = ladder.order(&[], &all).unwrap();
        assert_eq!(sorted.last(), Some(&end));
        assert_eq!(sorted.len(), 4);
    }

    #[test]
    fn what_was_undone_is_not_there_for_the_next_one() {
        let exercises = users();
        let ladder = ladder(&exercises);
        let of = |ids: &[&str]| -> Vec<usize> {
            let positions = ids.iter().map(|id| ladder.position(id).unwrap());
            positions.collect()
        };
        assert!(ladder.follows(&of(&["create"]), &of(&["allow", "forbid"])));
        assert!(!ladder.follows(&[], &of(&["allow"])));
        assert!(!ladder.follows(&of(&["create", "allow", "forbid"]), &of(&["forbid"])));
    }

    #[test]
    fn there_is_no_more_than_what_can_go_together() {
        let exercises = users();
        let ladder = ladder(&exercises);
        let slots = [slot(&ladder, 5)];
        assert_eq!(
            ladder.draw(&[], &slots, Way::Practice, &ladder.plain_rank()),
            None
        );
        assert_eq!(ladder.most(&[], &slots, Way::Practice), [4]);
        // In the same machines none depends on another, so only one of each ladder.
        assert_eq!(ladder.most(&[], &slots, Way::Shared), [2]);
        assert_eq!(ladder.most(&[], &slots, Way::Apart), [4]);
    }

    #[test]
    fn what_is_shared_does_not_depend_on_another_task() {
        let exercises = users();
        let ladder = ladder(&exercises);
        for rank in ranks(7) {
            let slots = [slot(&ladder, 2)];
            let drawn = ladder.draw(&[], &slots, Way::Shared, &rank).unwrap();
            assert!(!ladder.requires(drawn[0], drawn[1]) && !ladder.requires(drawn[1], drawn[0]));
            assert!(!ladder.are_alternatives(drawn[0], drawn[1]));
        }
    }

    #[test]
    fn another_giver_is_looked_for_when_the_first_one_does_not_fit() {
        let one =
            |requires: &[&str], gives: &[&str]| json!({ "requires": requires, "gives": gives });
        let exercises = json!({
            "all-at-once": one(&[], &["user", "admin"]),
            "allow": one(&["user"], &["admin"]),
            "create": one(&[], &["user"]),
            "end": one(&["admin"], &[]),
        });
        let ladder = ladder(&exercises);
        let [create, end, allow] =
            ["create", "end", "allow"].map(|id| ladder.position(id).unwrap());
        let rank = ladder.plain_rank();
        assert_eq!(ladder.missing(&[create], &[end], &rank), Some(vec![allow]));
        assert_eq!(
            ladder.missing(&[], &[end], &rank),
            ladder.position("all-at-once").map(|one| vec![one])
        );
    }

    #[test]
    fn a_ladder_without_alternatives_is_always_the_same() {
        let one = |requires: &[&str]| json!({ "requires": requires });
        let mut exercises = json!({ "a": one(&[]), "b": one(&["a"]), "c": one(&["b"]) });
        let is_same = |exercises: &Value| {
            let ladder = ladder(exercises);
            let practices = ladder.practices(&[slot(&ladder, 2)]);
            practices.are_always_the_same()
        };
        assert!(is_same(&exercises));
        exercises["other"] = one(&["a"]);
        assert!(!is_same(&exercises));
    }

    #[test]
    fn a_large_battery_is_drawn_soon() {
        let mut exercises = json!({});
        for ladder in 0..40 {
            for rung in 0..5 {
                for way in 0..3 {
                    let state = |rung| format!("s{ladder}-{rung}");
                    let requires: Vec<_> =
                        (rung > 0).then(|| state(rung - 1)).into_iter().collect();
                    exercises[format!("e{ladder}-{rung}-{way}")] =
                        json!({ "requires": requires, "gives": [state(rung)] });
                }
            }
        }
        let ladder = ladder(&exercises);
        let slots = [slot(&ladder, 100)];
        for rank in ranks(600).take(5) {
            let drawn = ladder.draw(&[], &slots, Way::Practice, &rank).unwrap();
            assert!(ladder.order(&[], &drawn).is_some());
        }
        let practices = ladder.practices(&slots);
        assert!((0..600).all(|one| !practices.never_have(one)));
    }

    #[test]
    fn what_is_said_of_a_draw_is_what_comes_out() {
        let one = |block: &str, requires: &[&str], gives: &[&str], undoes: &[&str]| json!({ "block": block, "requires": requires, "gives": gives, "undoes": undoes });
        let weekend = json!({
            "bring-both": one("accounts", &[], &["user", "guest"], &[]),
            "bring-guest": one("accounts", &[], &["guest"], &[]),
            "bring-user": one("accounts", &[], &["user"], &[]),
            "dismiss-guest": one("accounts", &["guest"], &[], &["guest"]),
            "keep-guest": one("accounts", &["guest"], &["veteran"], &["guest"]),
            "make-team": one("accounts", &[], &["team"], &[]),
            "hand-keys": one("files", &["veteran"], &[], &[]),
            "leave-map": one("files", &["user", "guest"], &[], &[]),
            "share-rota": one("files", &["user", "team"], &[], &[]),
        });
        // Whoever greets can bring a user that leaves no place for the other one.
        let crowded = json!({
            "create": one("accounts", &[], &["user"], &[]),
            "greet": one("accounts", &["user"], &[], &[]),
            "copy-user": one("files", &[], &["user"], &[]),
            "make-team": one("files", &["user"], &["team"], &[]),
            "read-team": one("files", &["user", "team"], &[], &[]),
        });
        let all = [(1, 1), (1, 2), (2, 1), (2, 2), (3, 1), (4, 1)].map(|draw| (&weekend, draw));
        for (exercises, (accounts, files)) in all.into_iter().chain([(&crowded, (2, 1))]) {
            let ladder = ladder(exercises);
            let slots = [("accounts", accounts), ("files", files)].map(|(block, amount)| Slot {
                among: (0..ladder.ids.len())
                    .filter(|one| exercises[ladder.id(*one)]["block"] == block)
                    .collect(),
                amount,
            });
            let draws: BTreeSet<BTreeSet<usize>> = ranks(ladder.ids.len())
                .map(|rank| ladder.draw(&[], &slots, Way::Practice, &rank).unwrap())
                .map(BTreeSet::from_iter)
                .collect();
            let practices = ladder.practices(&slots);
            for one in 0..ladder.ids.len() {
                let never = !draws.iter().any(|drawn| drawn.contains(&one));
                let place = format!("{} in {accounts}, {files}", ladder.id(one));
                assert_eq!(practices.never_have(one), never, "{place}");
            }
            let is_same = practices.are_always_the_same();
            assert_eq!(is_same, draws.len() == 1, "{accounts}, {files}: {draws:?}");
        }
    }
}
