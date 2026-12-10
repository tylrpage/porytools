//! The functions the site calls (through `wasm-bindgen`). Records and results cross as JSON
//! strings, typed on the TS side by the types ts-rs generates (`web/src/game/types/`).
//!
//! `#[wasm_bindgen]` generates the JavaScript glue. A Rust `Err` becomes a thrown JS
//! exception (`JsError`).

use wasm_bindgen::prelude::*;

use crate::game::{self, Record};

fn parse(record: &str) -> Result<Record, JsError> {
    Record::from_json(record).map_err(|e| JsError::new(&e.to_string()))
}

/// The state at `node` (`undefined`: the end of the main line) as JSON.
#[wasm_bindgen]
pub fn fold(record: &str, node: Option<u32>) -> Result<String, JsError> {
    let record = parse(record)?;
    let node = match node {
        Some(n) => Some(n as usize),
        None => record.main_line_end(),
    };
    let state = game::fold(&record, node).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&state)?)
}

/// What `viewer` knew at `node` (`undefined`: the start), as a `Knowledge` JSON
/// (`docs/replay-viewer.md`, "Knowledge"). `viewer` `undefined`: Both players. One viewer:
/// their opponent's side has the opponent's deck list.
#[wasm_bindgen]
pub fn knowledge(record: &str, node: Option<u32>, viewer: Option<u8>) -> Result<String, JsError> {
    let record = parse(record)?;
    let node = node.map(|n| n as usize);
    let viewpoint = viewer.map_or(game::Viewpoint::Both, game::Viewpoint::Player);
    let err = |e: game::RecordError| JsError::new(&e.to_string());
    let mut known = game::knowledge_for(&record, node, viewpoint).map_err(err)?;
    if let Some(viewer) = viewer {
        let deck = game::knowledge::opponent_deck(&record, node, viewer).map_err(err)?;
        known.players[1 - viewer as usize].opponent_deck = Some(deck);
    }
    Ok(serde_json::to_string(&known)?)
}

/// The Pokémon in play (by bottom card) that used their Ability this turn, in a state from
/// `fold`, as a JSON array.
#[wasm_bindgen]
pub fn abilities_used(state: &str) -> Result<String, JsError> {
    let state: game::State = serde_json::from_str(state)?;
    Ok(serde_json::to_string(&game::queries::abilities_used_this_turn(
        &state,
    ))?)
}

/// Every consistency error in the record (all branches), as a JSON array of `RecordError`.
#[wasm_bindgen]
pub fn check(record: &str) -> Result<String, JsError> {
    let record = parse(record)?;
    Ok(serde_json::to_string(&game::check(&record))?)
}

/// An all-seeing record as one player sees it, as JSON.
#[wasm_bindgen]
pub fn project(record: &str, player: u8) -> Result<String, JsError> {
    let record = parse(record)?;
    let projected = game::project(&record, player).map_err(|e| JsError::new(&e.to_string()))?;
    Ok(projected.to_json())
}

/// Node 0 of a new game from your decklist against the passive opponent, as you see it
/// (setup odds start here: `docs/solver.md`, "One flow"). `cards`: the card data for every
/// card in the decklist; `decklist`: `[print, count][]`. Returns the record as JSON.
#[wasm_bindgen]
pub fn new_game(cards: &str, decklist: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let decklist: game::record::Contents = serde_json::from_str(decklist)?;
    let session = crate::engine::Session::new_game_from_your_view(&cards, decklist, 0);
    Ok(session.record().to_json())
}

/// The odds of reaching a goal from `node` (`undefined`: the start) by `horizon` (a `Horizon`:
/// `thisTurn` or `nextTurn` in a turn, `yourTurn1` or `yourTurn2` in the setup), from what the
/// turn player knew (`docs/solver.md`). `goal`: a `Goal` as JSON; `cards`: the card data
/// (`cards.json`); `going`: a `Going` (`first` or `second`) for a setup horizon on a record
/// that doesn't say who goes first. Returns a `GoalOdds` as JSON.
#[wasm_bindgen]
pub fn odds(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    going: Option<String>,
) -> Result<String, JsError> {
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let going = parse_going(going)?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let node = node.map(|n| n as usize);
    let speed_ups = crate::solver::SpeedUps::ALL;
    let odds = crate::solver::odds_going_with(&cards, &record, node, &goal, horizon, going, speed_ups)
        .map(|(odds, _)| odds)
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&odds)?)
}

/// A `Going` (`first` or `second`), if given.
fn parse_going(going: Option<String>) -> Result<Option<crate::solver::Going>, JsError> {
    Ok(going
        .map(|g| serde_json::from_value(serde_json::Value::String(g)))
        .transpose()?)
}

#[wasm_bindgen]
extern "C" {
    /// A JS function called with the share of a run finished (`line_tree`'s `on_share`).
    pub type ShareCallback;
    #[wasm_bindgen(method, js_name = call)]
    fn call(this: &ShareCallback, this_arg: &JsValue, share: f64);
}

/// How often `line_tree` reports the share finished, in positions (a few times a second).
const SHARE_EVERY: u64 = 1000;

/// The answer by the line rules (`docs/solver.md`, "Line rules and draw groups"), with its line
/// tree, within `max_positions` positions (`undefined`: no cap) and `max_memory` bytes of WASM
/// memory (`undefined`: no limit; `crate::memory`): an `Attempt` as JSON, the
/// answer, too big, or failed with the report's solver section (`solver/report.rs`). The site's one call a goal. Arguments as
/// for `odds`; `on_share`, if given, is called with the share of the run finished as it goes
/// (`solver/progress.rs`, for the page's estimated time left). `thinning`: a `Thinning`
/// (`all`, `noSearches` or `none`; `undefined`: `all`).
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn line_tree(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    going: Option<String>,
    thinning: Option<String>,
    max_positions: Option<f64>,
    max_memory: Option<f64>,
    on_share: Option<ShareCallback>,
) -> Result<String, JsError> {
    let going = parse_going(going)?;
    let thinning: crate::solver::Thinning = match thinning {
        Some(t) => serde_json::from_value(serde_json::Value::String(t))?,
        None => crate::solver::Thinning::All,
    };
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let question = crate::solver::Question {
        cards: &cards,
        record: &record,
        node: node.map(|n| n as usize),
        goal: &goal,
        horizon,
        going,
        speed_ups: crate::solver::SpeedUps::ALL,
        expand: crate::solver::Expand::SHOWN,
        thinning,
    };
    let cap = max_positions.map_or(u64::MAX, |n| n.max(1.0) as u64);
    let memory = max_memory.map_or(u64::MAX, |n| n.max(0.0) as u64);
    let on_share = |share| {
        if let Some(f) = &on_share {
            f.call(&JsValue::NULL, share)
        }
    };
    let attempt = crate::solver::reported_attempt_within(&question, cap, memory, SHARE_EVERY, &on_share);
    Ok(serde_json::to_string(&attempt)?)
}

/// Whether an allocation failed in this module: the WASM ran out of memory, and the call that
/// was running stopped (`crate::memory`). The page reads that run as Too big.
#[wasm_bindgen]
pub fn ran_out_of_memory() -> bool {
    crate::memory::ran_out()
}

/// The line tree from where a line's moves (`Move[]` as JSON) reach, for a chance outcome the
/// tree listed without its line: a `LineStep` as JSON. Other arguments as for `line_tree`
/// (`going` last).
#[wasm_bindgen]
pub fn line_tree_from(
    record: &str,
    node: Option<u32>,
    goal: &str,
    horizon: &str,
    cards: &str,
    moves: &str,
    going: Option<String>,
) -> Result<String, JsError> {
    let going = parse_going(going)?;
    let record = parse(record)?;
    let goal: crate::solver::Goal = serde_json::from_str(goal)?;
    let horizon: crate::solver::Horizon = serde_json::from_value(serde_json::Value::String(horizon.into()))?;
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let moves: Vec<crate::solver::Move> = serde_json::from_str(moves)?;
    let node = node.map(|n| n as usize);
    let step = crate::solver::line_tree_from(
        &cards,
        &record,
        node,
        &goal,
        horizon,
        going,
        &moves,
        crate::solver::Expand::SHOWN,
    )
    .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(serde_json::to_string(&step)?)
}

/// Whether pasted text looks like a PTCG Live log (rather than a record or anything else).
#[wasm_bindgen]
pub fn is_live_log(text: &str) -> bool {
    crate::import::log::looks_like_live_log(text)
}

/// Imports a PTCG Live log (`docs/live-import.md`). `cards`: the card data for every name
/// in the log and the decklist (`cards.json` entries, or the whole file); `input`: an
/// `ImportInput` (decklist, prizes, answers). Returns an `ImportResult` as JSON.
#[wasm_bindgen]
pub fn import_live(log: &str, cards: &str, input: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let input: crate::import::ImportInput = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&crate::import::import(
        log, &cards, &input,
    ))?)
}

/// The prize question for a Live log import: same arguments as `import_live`. Returns a
/// `PrizeQuestion` as JSON.
#[wasm_bindgen]
pub fn prize_question(log: &str, cards: &str, input: &str) -> Result<String, JsError> {
    let cards = crate::card_data::Cards::from_json(cards).map_err(|e| JsError::new(&e))?;
    let input: crate::import::ImportInput = serde_json::from_str(input)?;
    Ok(serde_json::to_string(&crate::import::prize_question(
        log, &cards, &input,
    ))?)
}
