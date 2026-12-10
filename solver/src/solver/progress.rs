//! The share of a run finished (`docs/solver.md`, "Running it"), for the page's estimated time
//! left. The solver can't count its positions up front, but at each place it tries several
//! things (a draw's groups, a decision's options, the goal's alternatives) it knows how many
//! there are: the part of the run it is in is split evenly among them, and a finished one is
//! its share done. Nested draws and options split their part the same way. The share only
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
