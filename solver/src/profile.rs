//! The cost per position by part of the work (`docs/solver.md`, "Running it", "Profiling"):
//! where a slow goal's time goes. Compiled out unless the crate's `profile` feature is on
//! (`cargo test --release --features profile --test measure -- --ignored --nocapture`):
//! without it `profile!` expands to nothing, so answers and speed don't change.
//!
//! Each `profile!("part")` times the rest of its block as that part, less the parts timed
//! inside it (each part's own time), on this thread. `profile!(all "part")` times a stretch
//! of the work whole, inner parts and all, without taking it from the parts around it. `take` returns and clears the thread's
//! totals.

/// Times the rest of the enclosing block as the named part when the `profile` feature is on;
/// nothing otherwise.
macro_rules! profile {
    (all $part:expr) => {
        #[cfg(feature = "profile")]
        let _profile_all = $crate::profile::Whole::new($part);
    };
    ($part:expr) => {
        #[cfg(feature = "profile")]
        let _profile = $crate::profile::Timer::new($part);
    };
}

pub(crate) use profile;

#[cfg(feature = "profile")]
mod on {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct Totals {
        /// Each part's own time and how many times it was entered.
        parts: HashMap<&'static str, (Duration, u64)>,
        /// The parts being timed, innermost last: when each started and its inner parts' time.
        open: Vec<(Instant, Duration)>,
        /// The stretches timed whole, with how many times.
        wholes: HashMap<&'static str, (Duration, u64)>,
    }

    thread_local! {
        static TOTALS: RefCell<Totals> = RefCell::new(Totals::default());
    }

    pub struct Timer(&'static str);

    impl Timer {
        pub fn new(part: &'static str) -> Self {
            TOTALS.with(|t| t.borrow_mut().open.push((Instant::now(), Duration::ZERO)));
            Timer(part)
        }
    }

    impl Drop for Timer {
        fn drop(&mut self) {
            TOTALS.with(|t| {
                let mut t = t.borrow_mut();
                let (start, inner) = t.open.pop().expect("a timer opened");
                let all = start.elapsed();
                if let Some(outer) = t.open.last_mut() {
                    outer.1 += all;
                }
                let entry = t.parts.entry(self.0).or_default();
                entry.0 += all.saturating_sub(inner);
                entry.1 += 1;
            });
        }
    }

    /// A stretch timed whole (`profile!(all ...)`).
    pub struct Whole(&'static str, Instant);

    impl Whole {
        pub fn new(part: &'static str) -> Self {
            Whole(part, Instant::now())
        }
    }

    impl Drop for Whole {
        fn drop(&mut self) {
            let all = self.1.elapsed();
            TOTALS.with(|t| {
                let mut t = t.borrow_mut();
                let entry = t.wholes.entry(self.0).or_default();
                entry.0 += all;
                entry.1 += 1;
            });
        }
    }

    /// A part: its name, its time in seconds and how many times it was timed.
    pub type Part = (&'static str, f64, u64);

    /// This thread's parts, the costliest first (own time in seconds and times entered), and
    /// its stretches timed whole. Clears them.
    pub fn take() -> (Vec<Part>, Vec<Part>) {
        TOTALS.with(|t| {
            let mut t = t.borrow_mut();
            let sorted = |map: &mut HashMap<&'static str, (Duration, u64)>| {
                let mut parts: Vec<_> = map
                    .drain()
                    .map(|(part, (time, n))| (part, time.as_secs_f64(), n))
                    .collect();
                parts.sort_by(|a, b| b.1.total_cmp(&a.1));
                parts
            };
            let parts = sorted(&mut t.parts);
            let wholes = sorted(&mut t.wholes);
            (parts, wholes)
        })
    }
}

#[cfg(feature = "profile")]
pub use on::{Part, Timer, Whole, take};
