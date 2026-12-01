//! The game record format (`docs/game-format.md`): types, fold, consistency check,
//! projection. `mod x;` includes the file `x.rs`; `pub use` re-exports its items here.

pub mod action;
pub mod fold;
pub mod knowledge;
pub mod project;
pub mod queries;
pub mod record;
pub mod state;

pub use action::{Action, ActionKind, Change, ChangeKind, Loc, NewCard, Zone};
pub use fold::{check, fold};
pub use knowledge::{Knowledge, Viewpoint, knowledge, knowledge_for};
pub use project::{as_they_knew_it, project};
pub use record::{Id, Player, Print, Record, RecordError, Viewer};
pub use state::State;
