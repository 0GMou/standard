//! How much the searches can do before they give up.

use std::cell::Cell;

/// Where a search gives up. Then it is not known whether what it was looking for exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limit {
    pub what: &'static str,
    pub most: usize,
}

/// What is left before a limit.
pub struct Patience {
    limit: Limit,
    /// None once it has been exceeded.
    left: Cell<Option<usize>>,
}

impl Patience {
    pub fn new(limit: Limit) -> Self {
        Patience {
            limit,
            left: Cell::new(Some(limit.most)),
        }
    }

    pub fn spend(&self, amount: usize) {
        let left = self.left.get().and_then(|left| left.checked_sub(amount));
        self.left.set(left);
    }

    /// Fails once the limit has been exceeded.
    pub fn check(&self) -> Result<(), Limit> {
        self.left.get().map(|_| ()).ok_or(self.limit)
    }
}

/// The steps of a search. In each one it tries an exercise.
pub struct Steps<'p> {
    own: Patience,
    /// The states that it can look at, together with the other searches.
    states: &'p Patience,
}

impl<'p> Steps<'p> {
    pub fn new(limit: Limit, states: &'p Patience) -> Self {
        let own = Patience::new(limit);
        Steps { own, states }
    }

    /// Takes one more, which looks at some states. Fails if the search has to give up.
    pub fn take(&self, states: usize) -> Result<(), Limit> {
        self.own.spend(1);
        self.look_at(states);
        self.check()
    }

    /// Looks at some states without trying another exercise.
    pub fn look_at(&self, states: usize) {
        self.states.spend(states);
    }

    /// Fails if the search has to give up, or had to.
    pub fn check(&self) -> Result<(), Limit> {
        self.states.check().and(self.own.check())
    }
}
