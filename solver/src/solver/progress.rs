//! The share of a run finished (`docs/solver.md`, "Running it"), for the page's estimated time
//! left. The solver can't count its positions up front, but at each place it tries several
//! things (a draw's groups, a decision's options, the goal's alternatives) it knows how many
//! there are: the part of the run it is in is split evenly among them, and a finished one is
//! its share done. Nested draws and options split their part the same way, and a decision's
//! searches' line takes the first half of its part when it finished something (`first_half`,
//! M6b 44). The share only
//! ever rises and is 1 at the end; it is reported every so many positions. It changes no
//! answer and isn't in reports.

use std::cell::Cell;

pub struct Progress<'a> {
    /// The share finished, 0 to 1, never falling.
    done: Cell<f64>,
    /// The part of the run being worked: where it starts and how wide it is.
    start: Cell<f64>,
    width: Cell<f64>,
    /// The last share reported.
    reported: Cell<f64>,
    /// Called with the share every `every` positions, when it has risen.
    on_share: Option<&'a dyn Fn(f64)>,
    every: u64,
}

impl<'a> Progress<'a> {
    pub fn new(on_share: Option<(&'a dyn Fn(f64), u64)>) -> Self {
        Progress {
            done: Cell::new(0.0),
            start: Cell::new(0.0),
            width: Cell::new(1.0),
            reported: Cell::new(0.0),
            on_share: on_share.map(|(f, _)| f),
            every: on_share.map_or(u64::MAX, |(_, every)| every.max(1)),
        }
    }

    fn reach(&self, share: f64) {
        if share > self.done.get() {
            self.done.set(share.min(1.0));
        }
    }

    /// The part being worked split into `n` even parts, one for each thing tried there.
    pub fn split(&self, n: usize) -> Split<'_, 'a> {
        Split {
            progress: self,
            start: self.start.get(),
            width: self.width.get(),
            n: n.max(1) as f64,
        }
    }

    /// The part being worked as two things tried in turn, the first worked while the guard
    /// lives in the part's first half. When it goes, the first half is done and the part being
    /// worked is the second half, for everything after it in the same part (the rest of a
    /// decision, and the plays that follow it).
    pub fn first_half(&self) -> Half<'_, 'a> {
        let start = self.start.get();
        let width = self.width.get();
        self.width.set(width / 2.0);
        Half {
            progress: self,
            start,
            width,
            done: self.done.get(),
        }
    }

    /// Called at each position counted (`positions`): reports the share every `every`.
    pub fn at(&self, positions: u64) {
        if positions.is_multiple_of(self.every) {
            self.report();
        }
    }

    fn report(&self) {
        let share = self.done.get();
        if let Some(on_share) = self.on_share
            && share > self.reported.get()
        {
            self.reported.set(share);
            on_share(share);
        }
    }

    /// The run is over: the whole of it is done, and 1 is reported.
    pub fn finish(&self) {
        self.reach(1.0);
        self.report();
    }
}

/// A part split among the things tried there (`Progress::split`). Each is worked inside
/// `part(i)`; when the split goes, its whole part is done (the rest were skipped).
pub struct Split<'p, 'a> {
    progress: &'p Progress<'a>,
    start: f64,
    width: f64,
    n: f64,
}

impl<'p, 'a> Split<'p, 'a> {
    /// The `i`th thing tried: its part is worked until the guard goes, then it is done.
    pub fn part(&self, i: usize) -> Part<'_, 'p, 'a> {
        let each = self.width / self.n;
        let start = self.start + each * i as f64;
        self.progress.start.set(start);
        self.progress.width.set(each);
        Part {
            split: self,
            end: start + each,
        }
    }
}

impl Drop for Split<'_, '_> {
    fn drop(&mut self) {
        self.progress.start.set(self.start);
        self.progress.width.set(self.width);
        self.progress.reach(self.start + self.width);
    }
}

pub struct Part<'s, 'p, 'a> {
    split: &'s Split<'p, 'a>,
    end: f64,
}

impl Drop for Part<'_, '_, '_> {
    fn drop(&mut self) {
        let progress = self.split.progress;
        progress.start.set(self.split.start);
        progress.width.set(self.split.width);
        progress.reach(self.end);
    }
}

/// The first of two things tried in turn (`Progress::first_half`).
pub struct Half<'p, 'a> {
    progress: &'p Progress<'a>,
    start: f64,
    width: f64,
    /// The share finished when the first thing started.
    done: f64,
}

impl Drop for Half<'_, '_> {
    fn drop(&mut self) {
        // Nothing finished inside the first (no draw, no options): it counts for nothing, and
        // the part is the second's whole.
        if self.progress.done.get() == self.done {
            self.progress.start.set(self.start);
            self.progress.width.set(self.width);
            return;
        }
        let middle = self.start + self.width / 2.0;
        self.progress.start.set(middle);
        self.progress.width.set(self.width / 2.0);
        self.progress.reach(middle);
    }
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn a_first_half_that_finished_something_is_half_the_part_and_the_rest_works_in_the_second() {
        let progress = Progress::new(None);
        {
            let half = progress.first_half();
            // The searches' line had a draw of two groups.
            let split = progress.split(2);
            drop(split.part(0));
            assert_eq!(progress.done.get(), 0.25);
            drop(split);
            drop(half);
        }
        assert_eq!(progress.done.get(), 0.5);
        // The rest of the decision: two options, in the second half.
        let split = progress.split(2);
        drop(split.part(0));
        assert_eq!(progress.done.get(), 0.75);
    }

    #[test]
    fn a_first_half_that_finished_nothing_counts_for_nothing() {
        let progress = Progress::new(None);
        drop(progress.first_half());
        assert_eq!(progress.done.get(), 0.0);
        let split = progress.split(2);
        drop(split.part(0));
        assert_eq!(progress.done.get(), 0.5);
    }

    #[test]
    fn inside_a_part_the_halves_are_of_that_part() {
        let progress = Progress::new(None);
        let split = progress.split(2);
        {
            let _part = split.part(1);
            let half = progress.first_half();
            let inner = progress.split(1);
            drop(inner);
            drop(half);
            assert_eq!(progress.done.get(), 0.75);
        }
        assert_eq!(progress.done.get(), 1.0);
    }
}
