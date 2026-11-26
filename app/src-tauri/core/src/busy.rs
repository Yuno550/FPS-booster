//! Counts the changes (and fps tests) running right now, so Quit and closing
//! the window can wait instead of stopping one halfway. Each piece of work
//! holds a guard; the count goes down when the guard drops, even when the
//! work returns early with an error or panics.

use std::sync::atomic::{AtomicUsize, Ordering};

pub struct BusyCount(AtomicUsize);

/// Held while one change runs. Dropping it ends that change.
pub struct BusyGuard<'a>(&'a BusyCount);

impl BusyCount {
    pub const fn new() -> BusyCount {
        BusyCount(AtomicUsize::new(0))
    }

    /// Marks one change as running until the guard drops.
    pub fn enter(&self) -> BusyGuard<'_> {
        self.0.fetch_add(1, Ordering::SeqCst);
        BusyGuard(self)
    }

    /// True while any change is running.
    pub fn busy(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

impl Default for BusyCount {
    fn default() -> BusyCount {
        BusyCount::new()
    }
}

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        self.0 .0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: tray Quit exited in the middle of a change. Quit now asks
    /// this count, which must go back to idle on every way out of the work.
    #[test]
    fn count_follows_every_way_out() {
        static COUNT: BusyCount = BusyCount::new();
        assert!(!COUNT.busy());
        {
            let _a = COUNT.enter();
            let _b = COUNT.enter();
            assert!(COUNT.busy());
        }
        assert!(!COUNT.busy());
        let fails = || -> Result<(), String> {
            let _g = COUNT.enter();
            Err("nope".into())
        };
        assert!(fails().is_err());
        assert!(!COUNT.busy(), "an error still ends it");
        let panicked = std::panic::catch_unwind(|| {
            let _g = COUNT.enter();
            panic!("boom");
        });
        assert!(panicked.is_err());
        assert!(!COUNT.busy(), "a panic still ends it");
    }
}
