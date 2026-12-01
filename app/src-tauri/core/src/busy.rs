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

/// Lets one piece of work run at a time (an fps test): a second one is
/// told to wait instead of running beside it.
pub struct OneAtATime(std::sync::atomic::AtomicBool);

/// Held while that one piece of work runs.
pub struct OneGuard<'a>(&'a OneAtATime);

impl OneAtATime {
    pub const fn new() -> OneAtATime {
        OneAtATime(std::sync::atomic::AtomicBool::new(false))
    }

    /// None when one is already running.
    pub fn try_take(&self) -> Option<OneGuard<'_>> {
        self.0
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| OneGuard(self))
    }
}

impl Default for OneAtATime {
    fn default() -> OneAtATime {
        OneAtATime::new()
    }
}

impl Drop for OneGuard<'_> {
    fn drop(&mut self) {
        self.0 .0.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_fps_test_runs_at_a_time() {
        static ONE: OneAtATime = OneAtATime::new();
        let first = ONE.try_take();
        assert!(first.is_some());
        assert!(ONE.try_take().is_none(), "a second one waits");
        drop(first);
        assert!(ONE.try_take().is_some(), "free again once the first ends");
        let _ = std::panic::catch_unwind(|| {
            let _g = ONE.try_take();
            panic!("boom");
        });
        assert!(ONE.try_take().is_some(), "a panic still frees it");
    }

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
