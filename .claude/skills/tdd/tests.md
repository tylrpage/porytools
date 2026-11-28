# Good and bad tests

Sketches: the real engine API is whatever `docs/engine.md` settles; the shape is what matters.

## Good: behaviour through the seam

```rust
#[test]
fn going_first_cannot_play_a_supporter_on_turn_1() {
    let game = setup(deck("iono-deck"), Going::First);
    let result = game.check(Command::play("Iono"));
    assert_eq!(result.rejection(), Some(Reason::FirstTurnSupporter));
}
```

- Uses the public interface only (commands in, actions or rejections out)
- Survives internal refactors
- Names the rule (what), not the mechanism (how)
- One logical assertion

## Bad: implementation details

```rust
// BAD: reaches into the step queue instead of observing the result
#[test]
fn nest_ball_pushes_search_step() {
    let mut engine = Engine::new(board());
    engine.play(nest_ball());
    assert!(matches!(engine.queue[0], Step::Search { .. }));
}

// GOOD: the observable outcome at the engine seam
#[test]
fn nest_ball_benches_a_basic() {
    let game = board().hand(["Nest Ball"]).deck(["Charmander"]);
    let record = game.play("Nest Ball").choose("Charmander");
    assert_eq!(record.state().bench_names(Player::You), ["Charmander"]);
}
```

Red flags: testing private functions, asserting the order of internal calls, a test that
breaks on a refactor with no behaviour change, a name that says how.

## Bad: tautological

```rust
// BAD: recomputes the expected odds the way the code does
let expected = hypergeometric(60, 4, 7, 1);
assert_eq!(odds::at_least_one(60, 4, 7), expected);

// GOOD: an independent, known value
assert!((odds::at_least_one(60, 4, 7) - 0.3995).abs() < 1e-4);
```
