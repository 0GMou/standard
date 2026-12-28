//! What can come out of a draw, trying every way of choosing.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use super::{Ladder, Search, Slot, Way, has_room, places};

/// Exercises that can be tried before giving up. What has not been found by then is not known.
const PATIENCE: usize = 20_000;

/// The practices that some slots can give.
#[derive(Default)]
pub struct Practices {
    /// The exercises that come out in some of them.
    drawn: BTreeSet<usize>,
    /// Those of a slot that takes something.
    candidates: BTreeSet<usize>,
    /// The first one that was found.
    first: BTreeSet<usize>,
    has_others: bool,
    /// Whether there are no more than those that have been found.
    are_all: bool,
}

impl Practices {
    /// Whether an exercise is in none of them. If it is not known, the answer is no.
    pub fn never_have(&self, position: usize) -> bool {
        !self.drawn.contains(&position) && (self.are_all || !self.candidates.contains(&position))
    }

    /// Whether there is only one. If it is not known, the answer is no.
    pub fn are_always_the_same(&self) -> bool {
        self.are_all && !self.has_others
    }

    fn add(&mut self, practice: &[usize]) {
        let practice: BTreeSet<usize> = practice.iter().copied().collect();
        self.drawn.extend(&practice);
        if self.first.is_empty() {
            self.first = practice;
        } else {
            self.has_others |= self.first != practice;
        }
    }

    /// Whether nothing else can be learned from more of them.
    fn is_settled(&self) -> bool {
        self.has_others && self.candidates.is_subset(&self.drawn)
    }
}

impl Ladder<'_> {
    /// What `draw` can give for a practice, whatever its `rank` is.
    pub fn practices(&self, slots: &[Slot]) -> Practices {
        let open = slots.iter().filter(|slot| slot.amount > 0);
        let mut found = Practices {
            candidates: open.flat_map(|slot| slot.among.iter().copied()).collect(),
            ..Practices::default()
        };
        // Almost always, a few draws are enough: each one begins with those that have not come out yet.
        for one in found.candidates.clone() {
            if !found.drawn.contains(&one) {
                let count = self.ids.len() as u64;
                let rank = |position: usize| match position {
                    _ if position == one => 0,
                    _ if found.drawn.contains(&position) => 1 + count + position as u64,
                    _ => 1 + position as u64,
                };
                let rank: Vec<u64> = (0..self.ids.len()).map(rank).collect();
                if let Some(drawn) = self.draw(&[], slots, Way::Practice, &rank) {
                    found.add(&drawn);
                }
            }
        }
        let is_whole = |slot: &Slot| slot.amount == slot.among.len();
        if slots.iter().all(is_whole) {
            found.are_all = true;
        } else if !found.is_settled() {
            let rank = self.plain_rank();
            let mut exploration = Exploration {
                ladder: self,
                search: Search {
                    slots,
                    place: places(slots),
                    way: Way::Practice,
                    brings: true,
                    rank: &rank,
                    steps: Cell::new(PATIENCE),
                },
                twins: self.twins(slots),
                known: BTreeMap::new(),
                found,
            };
            let is_over = exploration.go_on(Vec::new()).is_some();
            let has_patience = exploration.search.steps.get() > 0;
            found = exploration.found;
            found.are_all = is_over && has_patience;
        }
        found
    }

    /// For each exercise, those that are like it in everything but their names, also itself. What one of
    /// them can do, the others can.
    fn twins(&self, slots: &[Slot]) -> Vec<Vec<usize>> {
        let mut is_used: Vec<bool> = self.givers.iter().map(|all| all.len() > 1).collect();
        for exercise in &self.exercises {
            for state in exercise.requires.iter().chain(&exercise.undoes) {
                is_used[*state] = true;
            }
        }
        let place = places(slots);
        let kind = |position: usize| {
            let exercise = &self.exercises[position];
            let gives = exercise.gives.iter().filter(|state| is_used[**state]);
            let gives: Vec<usize> = gives.copied().collect();
            let slot = place.get(&position).copied();
            (slot, gives, &exercise.requires, &exercise.undoes)
        };
        let mut groups: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for position in 0..self.ids.len() {
            groups.entry(kind(position)).or_default().push(position);
        }
        let all = 0..self.ids.len();
        all.map(|position| groups[&kind(position)].clone())
            .collect()
    }
}

/// Goes through all that a draw can choose, with any preference.
struct Exploration<'l, 's> {
    ladder: &'l Ladder<'l>,
    search: Search<'s>,
    twins: Vec<Vec<usize>>,
    /// Whether what has already been looked at can be a part of a practice.
    known: BTreeMap<Vec<usize>, bool>,
    found: Practices,
}

impl Exploration<'_, '_> {
    /// Finds the practices that begin with some exercises, and says whether there are any. None if it has
    /// to stop, because it takes too long or because there is nothing else to know.
    fn go_on(&mut self, mut taken: Vec<usize>) -> Option<bool> {
        taken.sort_unstable();
        if let Some(known) = self.known.get(&taken) {
            return Some(*known);
        }
        let next = self.next(&taken);
        let mut has_any = false;
        if next.is_empty() {
            let wanted: usize = self.search.slots.iter().map(|slot| slot.amount).sum();
            has_any = taken.len() == wanted;
            if has_any {
                self.add(&taken);
            }
        }
        // As a draw does, first those that bring all that they require. The others only come out when
        // none of these can.
        let mut is_sure = false;
        for one in &next {
            let ways = self.ways(&taken, *one);
            let mut are_right = !ways.is_empty();
            for way in ways {
                let is_right = self.try_with(&taken, &way)?;
                has_any |= is_right;
                are_right &= is_right;
            }
            is_sure |= are_right;
        }
        if !is_sure {
            for one in &next {
                has_any |= self.try_with(&taken, &[*one])?;
            }
        }
        self.known.insert(taken, has_any);
        (!self.found.is_settled()).then_some(has_any)
    }

    /// The exercises that a draw can take after others. Of several twins, only the first one.
    fn next(&self, taken: &[usize]) -> Vec<usize> {
        let slots = self.search.slots.iter();
        let all = slots.flat_map(|slot| &slot.among).copied();
        all.filter(|one| self.fits(taken, *one)).collect()
    }

    fn fits(&self, taken: &[usize], one: usize) -> bool {
        let Search { slots, place, .. } = &self.search;
        let mut before = self.twins[one].iter().take_while(|twin| **twin != one);
        !taken.contains(&one)
            && has_room(slots, place, &mut taken.iter(), one)
            && before.all(|twin| taken.contains(twin))
            && !taken
                .iter()
                .any(|other| self.ladder.are_alternatives(one, *other))
    }

    /// Every way of taking an exercise together with all that it requires.
    fn ways(&self, taken: &[usize], one: usize) -> Vec<Vec<usize>> {
        let fits = |chosen: &[usize], next: usize| {
            let all = taken.iter().chain(chosen).chain([&one]);
            self.fits(&all.copied().collect::<Vec<_>>(), next)
        };
        let mut ways = Vec::new();
        let mut keep = |chosen: &[usize]| {
            ways.push(chosen.iter().copied().chain([one]).collect());
            false
        };
        let Search { rank, steps, .. } = &self.search;
        self.ladder
            .look_for(taken, &[one], rank, steps, &fits, &mut keep);
        ways
    }

    fn try_with(&mut self, taken: &[usize], more: &[usize]) -> Option<bool> {
        let steps = self.search.steps.get().checked_sub(1)?;
        self.search.steps.set(steps);
        let all: Vec<usize> = taken.iter().chain(more).copied().collect();
        match self.ladder.solved_before(&self.search, &all) {
            Some(_) => self.go_on(all),
            None => Some(false),
        }
    }

    /// Adds a practice, and those that have a twin in the place of one of its exercises.
    fn add(&mut self, practice: &[usize]) {
        self.found.add(practice);
        for one in practice {
            let twins = &self.twins[*one];
            self.found.has_others |= twins.iter().any(|twin| !practice.contains(twin));
            self.found.drawn.extend(twins);
        }
    }
}
