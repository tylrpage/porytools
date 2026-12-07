//! The solver trace (`docs/solver.md`, "Tracing a line"): the line rules' steps printed where
//! debugging a wrong or failed analysis needs them. Compiled out unless the crate's `trace`
//! feature is on (`cargo test --features trace`): without it `trace!` expands to an empty
//! block, its arguments never evaluated, and `Scope` is an empty type.
//!
//! The trace keeps the line played so far (the steps played and the draw groups entered, on
//! this thread), so a message raised deep in a line can say where it is. Messages go to
//! stderr, or to the buffer of `capture` (tests).

/// Prints a trace message (`format!` arguments) when the `trace` feature is on; nothing
/// otherwise.
macro_rules! trace {
    ($($arg:tt)*) => {{
        #[cfg(feature = "trace")]
        $crate::solver::trace::emit(format!($($arg)*), false);
    }};
}

/// As `trace!`, followed by the line played so far: for where errors, refusals and skips are
/// raised.
macro_rules! trace_at {
    ($($arg:tt)*) => {{
        #[cfg(feature = "trace")]
        $crate::solver::trace::emit(format!($($arg)*), true);
    }};
}

/// Adds a step to the line played so far (`format!` arguments), until the innermost `Scope`
/// around it ends.
macro_rules! trace_step {
    ($($arg:tt)*) => {{
        #[cfg(feature = "trace")]
        $crate::solver::trace::push(format!($($arg)*));
    }};
}

pub(super) use {trace, trace_at, trace_step};

#[cfg(feature = "trace")]
mod on {
    use std::cell::RefCell;

    thread_local! {
        static PATH: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        static SINK: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    /// The steps added inside it are dropped from the line played so far when it ends.
    pub struct Scope(usize);

    impl Scope {
        pub fn new() -> Self {
            Scope(PATH.with(|p| p.borrow().len()))
        }
    }

    impl Default for Scope {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            PATH.with(|p| p.borrow_mut().truncate(self.0));
        }
    }

    pub fn push(step: String) {
        PATH.with(|p| p.borrow_mut().push(step));
    }

    pub fn emit(message: String, with_line: bool) {
        let depth = PATH.with(|p| p.borrow().len());
        let mut text = format!("[trace] {:indent$}{message}", "", indent = depth.min(40));
        if with_line {
            let line = PATH.with(|p| p.borrow().join(" > "));
            let line = if line.is_empty() {
                "(the start)".to_string()
            } else {
                line
            };
            text.push_str(&format!(
                "\n[trace] {:indent$}  line so far: {line}",
                "",
                indent = depth.min(40)
            ));
        }
        let captured = SINK.with(|s| match s.borrow_mut().as_mut() {
            Some(buffer) => {
                buffer.push_str(&text);
                buffer.push('\n');
                true
            }
            None => false,
        });
        if !captured {
            eprintln!("{text}");
        }
    }

    /// Runs `f` with the trace written to a buffer instead of stderr: its result and the
    /// trace.
    #[cfg(test)]
    pub fn capture<R>(f: impl FnOnce() -> R) -> (R, String) {
        let before = SINK.with(|s| s.borrow_mut().replace(String::new()));
        let result = f();
        let text = SINK
            .with(|s| std::mem::replace(&mut *s.borrow_mut(), before))
            .unwrap_or_default();
        (result, text)
    }
}

#[cfg(feature = "trace")]
pub use on::*;

/// The steps added inside it are dropped from the line played so far when it ends (an empty
/// type without the `trace` feature).
#[cfg(not(feature = "trace"))]
#[derive(Default)]
pub struct Scope;

#[cfg(not(feature = "trace"))]
impl Scope {
    #[inline(always)]
    pub fn new() -> Self {
        Scope
    }
}
