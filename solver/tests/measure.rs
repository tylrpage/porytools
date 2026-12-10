//! The speed-up session's ten goals (`docs/solver.md`, "One model", "The speed-up session"),
//! measured by hand, never in CI: for each, its positions, odds to six decimals and time, all
//! ten at once (one thread each, as the session measured them; the times are for comparing
//! runs on one machine). Each is a kept node of the positions baseline, a report fixture or a
//! real node, so every ticket of the session has a before and after.
//!
//! `MEASURE_CAP=1000000 cargo test --release --test measure -- --ignored --nocapture`
//!
//! The cap defaults to the tests' (`TEST_CAP`, the page's until M6b 47); a goal that is Too big there shows its real
//! size at a higher one. `MEASURE_ONLY=<text>` runs only the goals whose label contains it.
//! `MEASURE_THINNING=all|noSearches|none` sets the thinning option (default `all`, as the kept
//! comparisons run).
//!
//! With `--features profile` each goal also lists where its time went (`src/profile.rs`).
//!
//! Each answered goal also says how the page's estimated time left (M6b 43, "Running it")
//! would have behaved: the estimate of the whole run's time (time taken / share finished) when
//! the page first shows it, and from when on it stays within a quarter of the real time.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Mutex;
use std::time::Instant;

use porytools_solver::solver::{
    Attempt, Expand, GoalAnswer, Horizon, Question, SpeedUps, Thinning, reported_attempt_sharing,
};

mod common;
use common::report::{Report, TEST_CAP};
use common::solver::{import_log, in_hand_all};

/// Where a goal is kept.
enum Kept {
    /// A report fixture's job file, under `tests/fixtures/reports/`.
    Report(&'static str),
    /// A real node of the wide run, the goal every name in hand (as the baseline keeps it).
    RealNode(&'static str, usize, &'static [&'static str]),
}

/// The ten goals, in the order of the session's table.
const GOALS: [(&str, Kept); 10] = [
    (
        "Lucario 23, Riolu and Makuhita",
        Kept::Report("lucario-node-23-riolu-and-makuhita.job.json"),
    ),
    (
        "Lucario 23, Riolu",
        Kept::Report("lucario-node-23-riolu-many-groups.job.json"),
    ),
    (
        "Lucario 26, 2 Riolu and Makuhita",
        Kept::Report("lucario-node-26-ultra-ball-prizes.job.json"),
    ),
    (
        "Lucario 67, Unfair Stamp",
        Kept::Report("lucario-node-67-air-balloon.job.json"),
    ),
    (
        "Festival Lead 25, 2 Applin",
        Kept::Report("flead-node-25-two-applin.job.json"),
    ),
    (
        "Alakazam-Dragapult 37, Kadabra and Dudunsparce",
        Kept::RealNode("alakazam-dragapult", 37, &["Kadabra", "Dudunsparce"]),
    ),
    (
        "Alakazam-Dragapult 37, Abra and Alakazam",
        Kept::RealNode("alakazam-dragapult", 37, &["Abra", "Alakazam"]),
    ),
    (
        "Alakazam-Mlucario 119, Dunsparce and Alakazam",
        Kept::RealNode("alakazam-mlucario", 119, &["Dunsparce", "Alakazam"]),
    ),
    (
        "Alakazam mirror 14, Abra",
        Kept::RealNode("alakazam-mirror", 14, &["Abra"]),
    ),
    (
        "Alakazam-Gengar 30, Abra",
        Kept::RealNode("alakazam-gengar", 30, &["Abra"]),
    ),
];

/// Counts each thread's heap bytes, now and at most, so each goal (one thread each) says what
/// its run held at its peak: the memory a position costs, which sizes the page's position cap
/// (`docs/solver.md`, "Running it"). Native sizes, a little above WASM's (pointers are 8 bytes
/// here, 4 there).
struct Counting;

thread_local! {
    static HELD: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

fn held(change: isize) {
    let _ = HELD.try_with(|h| {
        let now = h.get().saturating_add_signed(change);
        h.set(now);
        let _ = PEAK.try_with(|p| p.set(p.get().max(now)));
    });
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        held(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        held(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        held(new_size as isize - layout.size() as isize);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// The share the page waits for before it shows an estimate (`web/src/replay/timeLeft.ts`).
const SHOWN_FROM: f64 = 0.05;

/// How the estimate of the whole run's time behaved, from the shares reported at times.
fn estimate(shares: &[(f64, f64)], took: f64) -> String {
    let total = |&(at, share): &(f64, f64)| at / share;
    let Some(first) = shares.iter().find(|(_, share)| *share >= SHOWN_FROM) else {
        return "no estimate".into();
    };
    let near = |s: &(f64, f64)| (total(s) - took).abs() <= took / 4.0;
    // From the first report after which every estimate stays near.
    let settled = shares
        .iter()
        .rposition(|s| s.1 >= SHOWN_FROM && !near(s))
        .map_or(first.0, |i| shares.get(i + 1).map_or(took, |s| s.0));
    let at_one = shares.iter().find(|s| s.1 >= 1.0).map_or(took, |s| s.0);
    format!(
        "estimate first {:.1} s at {:.1} s (share {:.2}), within a quarter from {:.1} s, share 1 at {:.1} s",
        total(first),
        first.0,
        first.1,
        settled,
        at_one
    )
}

/// With the `profile` feature, where this thread's run of `took` seconds went
/// (`src/profile.rs`): each part's own time and share, the costliest first, then the
/// stretches timed whole. Nothing without it.
fn profile(took: f64) -> String {
    #[cfg(feature = "profile")]
    {
        let (parts, wholes) = porytools_solver::profile::take();
        let timed: f64 = parts.iter().map(|p| p.1).sum();
        let mut out = String::new();
        let mut row = |part: &str, time: f64, n: Option<u64>| {
            let n = n.map_or(String::new(), |n| format!(", {n} times"));
            out.push_str(&format!(
                "\n    {part}: {time:.2} s ({:.0}%{n})",
                100.0 * time / took
            ));
        };
        for (part, time, n) in parts {
            row(part, time, Some(n));
        }
        row("(outside the parts)", took - timed, None);
        for (part, time, n) in wholes {
            row(&format!("whole: {part}"), time, Some(n));
        }
        out
    }
    #[cfg(not(feature = "profile"))]
    {
        let _ = took;
        String::new()
    }
}

/// The positions a run searched (at the cap when it gave up).
fn positions_of(attempt: &Attempt) -> u64 {
    match attempt {
        Attempt::Answer { positions, .. } => *positions,
        Attempt::TooBig { solver } => solver.too_big.as_ref().map_or(0, |t| t.positions),
        _ => 0,
    }
}

/// One goal's run within `cap`: positions and odds (or what came back instead), and the time.
fn measure(kept: &Kept, cap: u64, thinning: Thinning) -> (String, f64) {
    let run = |question: &Question| {
        let question = &Question {
            thinning,
            ..*question
        };
        let base = HELD.with(Cell::get);
        PEAK.with(|p| p.set(base));
        let started = Instant::now();
        let shares = Mutex::new(Vec::new());
        let attempt = reported_attempt_sharing(question, cap, 1000, &|share| {
            shares
                .lock()
                .unwrap()
                .push((started.elapsed().as_secs_f64(), share));
        });
        let took = started.elapsed().as_secs_f64();
        // The answer as the page gets it, a JSON string beside the tree.
        let json = serde_json::to_string(&attempt).map_or(0, |j| j.len());
        let peak = PEAK.with(Cell::get) - base;
        let searched = positions_of(&attempt);
        let profile = profile(took);
        let result = match attempt {
            Attempt::Answer {
                answer: GoalAnswer::Odds { odds, .. },
                positions,
            } => format!(
                "{positions} positions, {:.6}%; {}",
                odds * 100.0,
                estimate(&shares.lock().unwrap(), took)
            ),
            Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                positions,
            } => format!("{positions} positions, already true"),
            Attempt::TooBig { solver } => match solver.too_big.and_then(|t| t.widest) {
                Some(w) => format!("Too big ({}'s draw of {}, {} groups)", w.card, w.drawn, w.groups),
                None => "Too big".to_string(),
            },
            other => format!("{other:?}").chars().take(120).collect(),
        };
        let memory = format!(
            "; memory at peak {:.0} MB ({:.0} bytes a position), the answer's JSON {:.1} MB",
            peak as f64 / 1e6,
            peak as f64 / searched.max(1) as f64,
            json as f64 / 1e6
        );
        (format!("{result}{memory}{profile}"), took)
    };
    match kept {
        Kept::Report(job) => {
            let report = Report::load(&format!("tests/fixtures/reports/{job}"));
            run(&report.question())
        }
        Kept::RealNode(game, node, names) => {
            let cards = common::cards();
            let record = import_log(&cards, game);
            let goal = in_hand_all(names);
            run(&Question {
                cards: &cards,
                record: &record,
                node: Some(*node),
                goal: &goal,
                horizon: Horizon::ThisTurn,
                going: None,
                speed_ups: SpeedUps::ALL,
                expand: Expand::SHOWN,
                thinning: Thinning::All,
            })
        }
    }
}

#[test]
#[ignore = "measuring by hand: the speed-up session's ten goals, minutes at a high cap"]
fn the_speed_up_sessions_ten_goals() {
    let cap: u64 = std::env::var("MEASURE_CAP")
        .ok()
        .map(|v| v.replace(['_', ','], "").parse().expect("MEASURE_CAP: a number"))
        .unwrap_or(TEST_CAP);
    let only = std::env::var("MEASURE_ONLY").ok();
    let thinning: Thinning = std::env::var("MEASURE_THINNING").ok().map_or(Thinning::All, |v| {
        serde_json::from_value(serde_json::Value::String(v))
            .expect("MEASURE_THINNING: all, noSearches or none")
    });
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for (i, (label, kept)) in GOALS.iter().enumerate() {
            if only.as_ref().is_some_and(|o| !label.contains(o.as_str())) {
                continue;
            }
            let rows = &rows;
            scope.spawn(move || {
                let (result, took) = measure(kept, cap, thinning);
                rows.lock()
                    .unwrap()
                    .push((i, format!("{label}: {result}, {took:.1} s")));
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort();
    println!("Cap {cap} positions, thinning {thinning:?}");
    for (_, row) in rows {
        println!("{row}");
    }
}
