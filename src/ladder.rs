//! Which exercises can be done together, from the states that each one requires, gives and undoes. The
//! application and the validator look for them in the same way, so what one accepts the other can do.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::certification::strings;
use crate::graph;

mod patience;
mod practices;
mod set;

pub use patience::Limit;
use patience::{Patience, Steps};
pub use practices::Practices;
use set::Set;

/// The limit of each search of what an exercise requires.
const PATIENCE: Limit = Limit {
    what: "steps to find how to do an exercise",
    most: 20_000,
};
/// The limit of each way of filling the slots.
const DRAW_PATIENCE: Limit = Limit {
    what: "steps to find so many exercises that can go together",
    most: 2_000,
};
const NO_LIMIT: Limit = Limit {
    what: "",
    most: usize::MAX,
};

/// The exercises of a certification, by their position: first those with the lowest `order`.
pub struct Ladder<'a> {
    ids: Vec<&'a str>,
    at: BTreeMap<&'a str, usize>,
    exercises: Vec<Exercise>,
    /// Who gives each state.
    givers: Vec<Vec<usize>>,
    /// For each exercise, something that at most one of those that will be done together has.
    groups: Vec<Claim>,
    /// The states that all the searches can look at.
    patience: Patience,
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

impl Claim {
    /// Its position among the two of every state.
    fn place(self) -> usize {
        match self {
            Claim::Gives(state) => 2 * state,
            Claim::Spends(state) => 2 * state + 1,
        }
    }
}

/// What some exercises claim when they are done together.
#[derive(Clone)]
struct Together(Set);

impl Together {
    fn gives(&self, state: usize) -> bool {
        self.0.has(Claim::Gives(state).place())
    }

    /// Whether one more can be done with them. One of them cannot be done again.
    fn admits(&self, exercise: &Exercise) -> bool {
        let mut claims = exercise.claims.iter();
        !claims.any(|claim| self.0.has(claim.place()))
    }

    fn add(&mut self, exercise: &Exercise) {
        let claims = exercise.claims.iter();
        claims.for_each(|claim| self.0.put(claim.place()));
    }

    fn remove(&mut self, exercise: &Exercise) {
        let claims = exercise.claims.iter();
        claims.for_each(|claim| self.0.remove(claim.place()));
    }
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
    place: Vec<Option<usize>>,
    way: Way,
    /// Whether what each one requires comes with it when there is room.
    brings: bool,
    rank: &'s [u64],
    steps: Steps<'s>,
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
            let spent = requires
                .iter()
                .filter(|state| undoes.binary_search(state).is_ok());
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
        let is_common = |claim: &&Claim| match claim {
            Claim::Gives(state) => givers[*state].len() > 1,
            Claim::Spends(_) => true,
        };
        let group = |exercise: &Exercise| {
            let common = exercise.claims.iter().find(is_common);
            *common.unwrap_or(&exercise.claims[0])
        };
        let ids: Vec<&str> = all.into_iter().map(|(id, _)| id).collect();
        Ladder {
            at: ids.iter().copied().zip(0..).collect(),
            ids,
            groups: exercises.iter().map(group).collect(),
            exercises,
            givers,
            patience: Patience::new(NO_LIMIT),
        }
    }

    /// The same, with a limit for the states that all its searches look at. An application does not need
    /// it, because it only does one each time.
    pub fn with_limit(self, limit: Limit) -> Self {
        Ladder {
            patience: Patience::new(limit),
            ..self
        }
    }

    /// Whether its searches are still within that limit.
    pub fn has_patience(&self) -> bool {
        self.patience.check().is_ok()
    }

    fn steps(&self) -> Steps<'_> {
        Steps::new(PATIENCE, &self.patience)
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
        one != other && share(&self.exercises[one].claims, &self.exercises[other].claims)
    }

    /// Whether some exercise has an alternative. Without any, there is never anything to choose.
    pub fn has_alternatives(&self) -> bool {
        let mut seen = BTreeSet::new();
        let mut claims = self.exercises.iter().flat_map(|exercise| &exercise.claims);
        claims.any(|claim| !seen.insert(*claim))
    }

    pub fn undoes(&self, one: usize, other: usize) -> bool {
        share(&self.exercises[one].undoes, &self.exercises[other].gives)
    }

    /// Whether an exercise asks for something that another one gives.
    pub fn requires(&self, one: usize, other: usize) -> bool {
        share(&self.exercises[one].requires, &self.exercises[other].gives)
    }

    /// The exercises that have to be done for `targets` to have all that they require, directly or not,
    /// when those of `placed` are already done. None if there is no way. Those with the lowest `rank` are
    /// preferred.
    pub fn missing(&self, placed: &[usize], targets: &[usize], rank: &[u64]) -> Option<Vec<usize>> {
        let missing = self.missing_soon(placed, targets, rank, &self.steps());
        missing.ok().flatten()
    }

    /// The same. It fails if it gives up, because then it is not known whether there is a way.
    fn missing_soon(
        &self,
        placed: &[usize],
        targets: &[usize],
        rank: &[u64],
        steps: &Steps,
    ) -> Result<Option<Vec<usize>>, Limit> {
        let done = self.together(placed.iter().chain(targets), steps);
        self.look_for(done, targets, rank, steps, &|_, _| true, &mut |_| true)
    }

    fn together<'p>(&self, all: impl IntoIterator<Item = &'p usize>, steps: &Steps) -> Together {
        let mut together = Together(Set::new(2 * self.givers.len()));
        steps.look_at(together.0.size());
        for position in all {
            let exercise = &self.exercises[*position];
            steps.look_at(exercise.claims.len());
            together.add(exercise);
        }
        together
    }

    /// Looks for what `targets` require. `done` has them and all that is already done. `fits` says whether
    /// one more can go with those already chosen, and `is_enough` whether a way is good or another one has
    /// to be looked for.
    fn look_for(
        &self,
        mut done: Together,
        targets: &[usize],
        rank: &[u64],
        steps: &Steps,
        fits: &dyn Fn(&[usize], usize) -> bool,
        is_enough: &mut dyn FnMut(&[usize]) -> bool,
    ) -> Result<Option<Vec<usize>>, Limit> {
        let required = |position: &usize| self.exercises[*position].requires.iter().copied();
        let mut agenda: Vec<usize> = targets.iter().flat_map(required).collect();
        steps.look_at(agenda.len());
        let sorted = |state: usize| {
            let mut givers = self.givers[state].clone();
            steps.look_at(givers.len());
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
            while agenda.get(next).is_some_and(|state| done.gives(*state)) {
                next += 1;
            }
            let givers = match agenda.get(next) {
                Some(state) => sorted(*state),
                None if is_enough(&chosen) => return Ok(Some(chosen)),
                None => Vec::new(),
            };
            choices.push((next, agenda.len(), givers, 0));
            // The next one that can be, going back while there is none.
            loop {
                let Some((place, length, givers, tried)) = choices.last_mut() else {
                    return Ok(None);
                };
                let Some(giver) = givers.get(*tried).copied() else {
                    choices.pop();
                    if let Some(last) = chosen.pop() {
                        done.remove(&self.exercises[last]);
                    }
                    continue;
                };
                *tried += 1;
                let exercise = &self.exercises[giver];
                steps.take(exercise.claims.len() + exercise.requires.len())?;
                if done.admits(exercise) && fits(&chosen, giver) {
                    agenda.truncate(*length);
                    next = *place + 1;
                    done.add(exercise);
                    agenda.extend(&exercise.requires);
                    chosen.push(giver);
                    break;
                }
            }
        }
    }

    /// The states that an exercise needs, directly or not, when only some exercises are done.
    fn needs(&self, position: usize, among: &Set, steps: &Steps) -> Set {
        let mut needed = Set::new(self.givers.len());
        steps.look_at(needed.size());
        let mut pending = self.exercises[position].requires.clone();
        while let Some(state) = pending.pop() {
            steps.look_at(1);
            if !needed.has(state) {
                needed.put(state);
                steps.look_at(self.givers[state].len());
                let givers = self.givers[state].iter();
                let givers = givers.filter(|giver| among.has(**giver));
                pending.extend(givers.flat_map(|giver| &self.exercises[*giver].requires));
            }
        }
        needed
    }

    fn set<'p>(&self, exercises: impl IntoIterator<Item = &'p usize>) -> Set {
        let mut set = Set::new(self.ids.len());
        exercises.into_iter().for_each(|one| set.put(*one));
        set
    }

    /// The exercises that one needs, directly or not, among some of them.
    pub fn needed(&self, position: usize, among: &[usize]) -> BTreeSet<usize> {
        let needs = self.needs(position, &self.set(among), &self.steps());
        let is_needed = |one: &usize| {
            let mut gives = self.exercises[*one].gives.iter();
            gives.any(|state| needs.has(*state))
        };
        among.iter().copied().filter(is_needed).collect()
    }

    /// An order in which each exercise finds what it requires, once those of `placed` are done. It changes
    /// that of `left` as little as possible. None if there is no order.
    pub fn order(&self, placed: &[usize], left: &[usize]) -> Option<Vec<usize>> {
        let sorted = self.order_soon(placed, left, &self.steps());
        sorted.ok().flatten()
    }

    /// The same. It fails if it gives up.
    fn order_soon(
        &self,
        placed: &[usize],
        left: &[usize],
        steps: &Steps,
    ) -> Result<Option<Vec<usize>>, Limit> {
        let all = self.set(placed.iter().chain(left));
        let mut given = Set::new(self.givers.len());
        steps.look_at(all.size() + given.size());
        for position in placed {
            let exercise = &self.exercises[*position];
            steps.look_at(exercise.gives.len());
            exercise.gives.iter().for_each(|one| given.put(*one));
        }
        let has_undone = left
            .iter()
            .any(|position| !self.exercises[*position].undoes.is_empty());
        let needs: BTreeMap<usize, Set> = match has_undone {
            true => left
                .iter()
                .map(|position| (*position, self.needs(*position, &all, steps)))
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
                    steps.look_at(exercise.undoes.len() + exercise.gives.len());
                    other != position
                        && exercise.undoes.iter().any(|state| needs.has(*state))
                        && !exercise.gives.iter().any(|state| needs.has(*state))
                };
                steps.look_at(exercise.requires.len());
                exercise
                    .requires
                    .iter()
                    .all(|required| given.has(*required))
                    && (exercise.undoes.is_empty() || !left.iter().any(is_needed))
            };
            let next = left.iter().position(is_next);
            steps.check()?;
            let Some(next) = next else {
                return Ok(None);
            };
            let next = left.remove(next);
            let exercise = &self.exercises[next];
            exercise.undoes.iter().for_each(|one| given.remove(*one));
            exercise.gives.iter().for_each(|one| given.put(*one));
            sorted.push(next);
        }
        Ok(Some(sorted))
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
    pub fn is_reachable(&self, position: usize) -> Result<bool, Limit> {
        let steps = self.steps();
        let before = self.solved_before(&[position], &self.plain_rank(), &steps);
        before.map(|before| before.is_some())
    }

    /// For each of some exercises that are done in the same machines, those that it cannot be with, by
    /// their place in `all`. All of them are prepared before beginning and the learner does them in any
    /// order. So none can destroy what another one gives, nor be prepared over it: `is_prepared` says which
    /// ones have something to prepare.
    pub fn clashes<'c>(
        &'c self,
        all: &'c [usize],
        is_prepared: &'c dyn Fn(usize) -> bool,
    ) -> impl Iterator<Item = Result<BTreeSet<usize>, Limit>> + 'c {
        let rank = self.plain_rank();
        let done = self.together(all, &self.steps());
        let mut holders: BTreeMap<Claim, Vec<usize>> = BTreeMap::new();
        for (place, one) in all.iter().enumerate() {
            for claim in &self.exercises[*one].claims {
                holders.entry(*claim).or_default().push(place);
            }
        }
        all.iter().map(move |one| {
            let (together, steps) = (done.clone(), self.steps());
            steps.look_at(together.0.size());
            // What it requires and none of them gives is solved before they begin.
            let any = |_: &[usize], _: usize| true;
            let mut solved =
                self.look_for(together, &[*one], &rank, &steps, &any, &mut |_| true)?;
            let is_possible = solved.is_some();
            if !is_possible {
                solved = self.missing_soon(&[], &[*one], &rank, &self.steps())?;
            }
            let solved = solved.unwrap_or_default();
            // What nobody else can give, or use up.
            let own = |who: usize, are_required: bool, are_claimed: bool| {
                let exercise = &self.exercises[who];
                let required = exercise.requires.iter().filter(move |_| are_required);
                let given = required.chain(&exercise.undoes);
                let given = given.map(|state| Claim::Gives(*state));
                let claims = exercise.claims.iter().filter(move |_| are_claimed);
                given.chain(claims.copied()).map(move |claim| (who, claim))
            };
            let before = solved.iter().flat_map(|one| own(*one, true, !is_possible));
            let mut others = BTreeSet::new();
            for (who, claim) in own(*one, is_prepared(*one), true).chain(before) {
                let holders = holders.get(&claim).into_iter().flatten().copied();
                let holders = holders.inspect(|_| steps.look_at(1));
                others.extend(holders.filter(|place| ![*one, who].contains(&all[*place])));
            }
            self.patience.check().map(|()| others)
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
        self.draw_soon(fixed, slots, way, rank).ok().flatten()
    }

    /// The same. It fails if it gives up.
    fn draw_soon(
        &self,
        fixed: &[usize],
        slots: &[Slot],
        way: Way,
        rank: &[u64],
    ) -> Result<Option<Vec<usize>>, Limit> {
        let solved = match way {
            Way::Shared => self.missing_soon(&[], fixed, rank, &self.steps())?,
            _ => None,
        };
        let solved = solved.unwrap_or_default();
        let wanted: usize = slots.iter().map(|slot| slot.amount).sum();
        // Bringing what is required can leave without room another way of filling the slots.
        let passes: &[bool] = match way {
            Way::Practice => &[true, false],
            Way::Whole => &[true],
            Way::Apart | Way::Shared => &[false],
        };
        let mut have_ended = Ok(());
        for brings in passes {
            let search = Search {
                slots,
                place: self.places(slots),
                way,
                brings: *brings,
                rank,
                steps: Steps::new(DRAW_PATIENCE, &self.patience),
            };
            let mut found = Found {
                taken: fixed.to_vec(),
                solved: solved.clone(),
            };
            let mut closed = Set::new(self.ids.len());
            if self.fill(&search, &mut found, fixed.len() + wanted, &mut closed) {
                return Ok(Some(found.taken.split_off(fixed.len())));
            }
            have_ended = have_ended.and(search.steps.check());
        }
        have_ended.map(|()| None)
    }

    /// How many `draw` can take from each slot, at most as many as it asks for. If there are not enough,
    /// the first ones go before the last ones.
    pub fn most(&self, fixed: &[usize], slots: &[Slot], way: Way) -> Result<Vec<usize>, Limit> {
        let rank = self.plain_rank();
        let is_possible = |slots: &[Slot]| {
            let drawn = self.draw_soon(fixed, slots, way, &rank)?;
            Ok(drawn.is_some())
        };
        let mut tried = slots.to_vec();
        if !is_possible(slots)? {
            tried.iter_mut().for_each(|slot| slot.amount = 0);
            for index in 0..slots.len() {
                while tried[index].amount < slots[index].amount {
                    tried[index].amount += 1;
                    if !is_possible(&tried)? {
                        tried[index].amount -= 1;
                        break;
                    }
                }
            }
        }
        let most = tried.into_iter().map(|slot| slot.amount).collect();
        self.patience.check().map(|()| most)
    }

    fn fill(&self, search: &Search, found: &mut Found, wanted: usize, closed: &mut Set) -> bool {
        if found.taken.len() == wanted {
            return true;
        }
        let done = self.together(&found.taken, &search.steps);
        let is_free = |position: &usize| {
            let exercise = &self.exercises[*position];
            search.steps.look_at(exercise.claims.len());
            done.admits(exercise)
        };
        let mut candidates = Vec::new();
        for (index, slot) in search.slots.iter().enumerate() {
            let taken = found.taken.iter();
            let taken = taken.filter(|one| search.place[**one] == Some(index));
            let left = slot.amount - taken.count();
            if left > 0 {
                let own = slot.among.iter().copied();
                let own: Vec<usize> = own
                    .filter(|one| !closed.has(*one) && is_free(one))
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
                if closed.has(*one) {
                    continue;
                }
                let has_enough = |(left, own): &(usize, Vec<usize>)| {
                    // At most one of those that claim the same.
                    let mut open = own.iter().filter(|one| !closed.has(**one));
                    let mut groups = BTreeSet::new();
                    open.any(|one| groups.insert(self.groups[*one]) && groups.len() >= *left)
                };
                let must_stop = search.steps.take(all.len()).is_err();
                if must_stop || !candidates.iter().all(has_enough) {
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
                    closed.put(*one);
                    newly_closed.push(*one);
                }
            }
        }
        for one in newly_closed {
            closed.remove(one);
        }
        is_done
    }

    /// Adds an exercise, with what it brings, if it can be done with those already taken.
    fn take(
        &self,
        search: &Search,
        found: &mut Found,
        one: usize,
        brings: bool,
        closed: &Set,
    ) -> bool {
        match search.way {
            Way::Apart => {}
            Way::Shared => return self.take_shared(search, found, one),
            Way::Practice | Way::Whole if brings => {
                let taken = &found.taken;
                let fits = |chosen: &[usize], next: usize| {
                    let mut all = taken.iter().chain(chosen).chain([&one]);
                    !closed.has(next) && has_room(search, &mut all, next)
                };
                let (rank, steps) = (search.rank, &search.steps);
                let done = self.together(taken.iter().chain([&one]), steps);
                let more = self.look_for(done, &[one], rank, steps, &fits, &mut |_| true);
                let Ok(Some(more)) = more else {
                    return false;
                };
                let mut all = found.taken.clone();
                all.extend(more.into_iter().rev().chain([one]));
                // Something taken before can still need the application.
                let Ok(Some(before)) = self.solved_before(&all, rank, steps) else {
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
                let before = self.solved_before(&all, search.rank, &search.steps);
                if !matches!(before, Ok(Some(_))) {
                    return false;
                }
            }
        }
        found.taken.push(one);
        true
    }

    /// What has to be solved for some exercises to be a practice, if they can be.
    fn solved_before(
        &self,
        all: &[usize],
        rank: &[u64],
        steps: &Steps,
    ) -> Result<Option<Vec<usize>>, Limit> {
        let Some(missing) = self.missing_soon(&[], all, rank, steps)? else {
            return Ok(None);
        };
        let both: Vec<usize> = missing.iter().chain(all).copied().collect();
        let sorted = self.order_soon(&[], &both, steps)?;
        Ok(sorted.map(|_| missing))
    }

    /// In the same machines, what an exercise requires is solved before all of them begin, and never by
    /// another one of them.
    fn take_shared(&self, search: &Search, found: &mut Found, one: usize) -> bool {
        let (rank, steps) = (search.rank, &search.steps);
        let mut done = self.together(&found.solved, steps);
        if !done.admits(&self.exercises[one]) {
            return false;
        }
        done.add(&self.exercises[one]);
        // What is taken gives nothing yet, but no alternative of it can be done.
        let taken = self.together(&found.taken, steps);
        let fits = |_: &[usize], next: usize| taken.admits(&self.exercises[next]);
        let more = self.look_for(done, &[one], rank, steps, &fits, &mut |_| true);
        let Ok(Some(more)) = more else {
            return false;
        };
        // What one already taken gives cannot be what this one requires.
        let mut before = found.solved.clone();
        before.extend(more);
        let among = self.set(&before);
        let own = self.needs(one, &among, steps);
        let destroys = |one: usize, needs: &Set| {
            let mut undone = self.exercises[one].undoes.iter();
            undone.any(|state| needs.has(*state))
        };
        let is_wrong = |other: &usize| {
            destroys(*other, &own) || destroys(one, &self.needs(*other, &among, steps))
        };
        if found.taken.iter().any(is_wrong) {
            return false;
        }
        if !matches!(self.order_soon(&[], &before, steps), Ok(Some(_))) {
            return false;
        }
        found.solved = before;
        found.taken.push(one);
        true
    }

    /// The slot of each exercise that is in one.
    fn places(&self, slots: &[Slot]) -> Vec<Option<usize>> {
        let mut places = vec![None; self.ids.len()];
        for (index, slot) in slots.iter().enumerate() {
            slot.among.iter().for_each(|one| places[*one] = Some(index));
        }
        places
    }
}

/// Whether the slot of an exercise has room for it with others that are already in.
fn has_room(search: &Search, others: &mut dyn Iterator<Item = &usize>, one: usize) -> bool {
    let Some(slot) = search.place[one] else {
        return false;
    };
    let same = others.filter(|other| search.place[**other] == Some(slot));
    same.count() < search.slots[slot].amount
}

/// Whether two sorted lists have something in common.
fn share<T: Ord>(one: &[T], other: &[T]) -> bool {
    let (mut one, mut other) = (one.iter().peekable(), other.iter().peekable());
    while let (Some(first), Some(second)) = (one.peek(), other.peek()) {
        match first.cmp(second) {
            Ordering::Less => drop(one.next()),
            Ordering::Greater => drop(other.next()),
            Ordering::Equal => return true,
        }
    }
    false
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
        assert_eq!(ladder.most(&[], &slots, Way::Practice), Ok(vec![4]));
        // In the same machines none depends on another, so only one of each ladder.
        assert_eq!(ladder.most(&[], &slots, Way::Shared), Ok(vec![2]));
        assert_eq!(ladder.most(&[], &slots, Way::Apart), Ok(vec![4]));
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
            let practices = ladder.practices(&[slot(&ladder, 2)]).unwrap();
            practices.are_always_the_same()
        };
        assert!(is_same(&exercises));
        exercises["other"] = one(&["a"]);
        assert!(!is_same(&exercises));
    }

    #[test]
    fn what_is_not_found_in_time_can_still_exist() {
        let one =
            |requires: &[&str], gives: &[&str]| json!({ "requires": requires, "gives": gives });
        let states: Vec<String> = (1..=14).map(|n| format!("s{n}")).collect();
        let states: Vec<&str> = states.iter().map(String::as_str).collect();
        let mut exercises = json!({ "end": one(&states, &["t"]), "p": one(&[], &["p", "t"]) });
        for state in &states {
            exercises[format!("a-{state}")] = one(&[], &[state]);
            exercises[format!("b-{state}")] = one(&[], &[state]);
        }
        // What gives this one cannot go with the end, which is only seen after all the others.
        exercises["a-s1"] = one(&["p"], &["s1"]);
        let is_reachable = |exercises: &Value| {
            let ladder = ladder(exercises);
            ladder.is_reachable(ladder.position("end").unwrap())
        };
        assert_eq!(is_reachable(&exercises), Err(PATIENCE));
        exercises["b-s1"]["order"] = json!(-1);
        assert_eq!(is_reachable(&exercises), Ok(true));
        exercises["p"]["gives"] = json!(["t"]);
        exercises["b-s1"]["requires"] = json!(["t"]);
        assert_eq!(is_reachable(&exercises), Ok(false));
    }

    #[test]
    fn what_cannot_be_drawn_in_time_could_still_be() {
        let mut exercises = json!({});
        for state in 0..10 {
            for way in 0..10 {
                let gives = [format!("s{state}"), format!("s{}", state + 1)];
                exercises[format!("e{state}-{way}")] = json!({ "gives": gives });
            }
        }
        let ladder = ladder(&exercises);
        let most = |amount| ladder.most(&[], &[slot(&ladder, amount)], Way::Practice);
        assert_eq!(most(5), Ok(vec![5]));
        assert_eq!(most(6), Err(DRAW_PATIENCE));
    }

    #[test]
    fn all_the_searches_have_one_limit() {
        let exercises = users();
        let limit = Limit {
            what: "states",
            most: 100,
        };
        let ladder = ladder(&exercises).with_limit(limit);
        let one = ladder.position("allow").unwrap();
        let mut found = (0..100).map(|_| ladder.is_reachable(one));
        assert_eq!(found.next(), Some(Ok(true)));
        assert_eq!(found.last(), Some(Err(limit)));
        assert!(!ladder.has_patience());
        let slots = [slot(&ladder, 1)];
        assert_eq!(ladder.most(&[], &slots, Way::Practice), Err(limit));
        assert!(ladder.practices(&slots).is_err());
        assert_eq!(ladder.clashes(&[one], &|_| true).next(), Some(Err(limit)));
    }

    /// Once it is exceeded nothing else is looked for, so whoever asks has to know it.
    #[test]
    fn the_limit_of_all_is_never_exceeded_in_silence() {
        let exercises = users();
        for most in 0..300 {
            let what = "states";
            let new = || ladder(&exercises).with_limit(Limit { what, most });
            for one in 0..new().ids.len() {
                let (among, amount) = (vec![one], 1);
                let slots = [Slot { among, amount }];
                for way in [Way::Practice, Way::Whole, Way::Apart, Way::Shared] {
                    let ladder = new();
                    let has_told = ladder.most(&[], &slots, way).is_err();
                    assert_eq!(has_told, !ladder.has_patience(), "{way:?} {one} {most}");
                }
                let ladder = new();
                let has_told = ladder.practices(&slots).is_err();
                assert_eq!(has_told, !ladder.has_patience(), "{one} {most}");
                let ladder = new();
                let has_told = ladder.clashes(&[one], &|_| true).any(|one| one.is_err());
                assert_eq!(has_told, !ladder.has_patience(), "{one} {most}");
            }
        }
    }

    #[test]
    fn what_cannot_be_in_the_same_machines_is_told_of_both() {
        let exercises = users();
        let ladder = ladder(&exercises);
        let clashes = |ids: &[&str], is_prepared: bool| -> Vec<Vec<usize>> {
            let all: Vec<_> = ids.iter().map(|id| ladder.position(id).unwrap()).collect();
            let is_prepared = |_| is_prepared;
            let clashes = ladder.clashes(&all, &is_prepared);
            clashes.map(|one| Vec::from_iter(one.unwrap())).collect()
        };
        let none: [usize; 0] = [];
        assert_eq!(clashes(&["create", "create-number"], false), [[1], [0]]);
        assert_eq!(clashes(&["create", "create-second"], true), [none, none]);
        // It can be prepared before the other one, unless it has something of its own over it.
        assert_eq!(clashes(&["create", "allow"], false), [none, none]);
        assert_eq!(clashes(&["create", "allow"], true), [vec![], vec![0]]);
        assert_eq!(clashes(&["allow", "forbid"], false), [vec![], vec![0]]);
        // The user of the last two is made before they begin, so nobody else can make it.
        assert_eq!(
            clashes(&["create", "allow", "allow-file"], false),
            [vec![], vec![2], vec![1]]
        );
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
        let practices = ladder.practices(&slots).unwrap();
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
            let practices = ladder.practices(&slots).unwrap();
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
