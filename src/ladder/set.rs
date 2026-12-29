//! Which ones of some things, by their position.

#[derive(Clone)]
pub struct Set(Vec<u64>);

impl Set {
    /// Without any of `count` things.
    pub fn new(count: usize) -> Self {
        Set(vec![0; count.div_ceil(64)])
    }

    pub fn has(&self, one: usize) -> bool {
        self.0[one / 64] & (1 << (one % 64)) != 0
    }

    pub fn put(&mut self, one: usize) {
        self.0[one / 64] |= 1 << (one % 64);
    }

    pub fn remove(&mut self, one: usize) {
        self.0[one / 64] &= !(1 << (one % 64));
    }

    /// What it takes to make another one like it, or to look at all of it.
    pub fn size(&self) -> usize {
        self.0.len()
    }
}
