---
name: card-file
description: Write a porytools card file (a card's effect in the `card!` DSL plus its tests, under solver/src/cards/<set>/), and add a DSL word or engine Effect when a card needs one. Use when supporting a card, picking the next card to support, or fixing a card's effect.
---

# Writing a card file

A card file is one Rust file per card: its effect in the `card!` DSL, any one-off hook, and
its tests ([ADR 0002](../../../docs/adr/0002-card-effects-as-rust.md), `docs/engine.md`,
"Card files"). Build it with the `tdd` skill: red → green at the **card file** seam (a small
board, play the card, assert the choices and changes). Use `GLOSSARY.md`'s terms (print,
card file, script, cost, support, review, vanilla, template) in names and comments.

## 1. Pick the card

`docs/engine.md`, "Order of work": cards go in meta order. **The meta ranking build step
isn't built yet** (`ROADMAP.md`, "Card coverage"). Until it is, rank locally and never
commit the result (no counts, shares or ranking files in the repo):

```bash
python3 - <<'EOF'
import json, re, collections
lists = json.load(open('data/test-decklists.json'))['lists']
cards = json.load(open('web/public/data/cards.json'))
status = json.load(open('web/public/data/card-support.json'))['cards']
by_print = {p: c for c in cards['cards'] for p in c['prints']}
copies, ids = collections.Counter(), collections.defaultdict(set)
for lst in lists.values():
    for line in lst:
        m = re.match(r'(\d+) (.+) (\S+) (\S+)$', line)
        if not m: continue
        n, name, s, num = m.groups()
        c = by_print.get(f"{cards['setCodeAliases'].get(s, s)}-{num}")
        if c: copies[c['name']] += int(n); ids[c['name']].add(c['id'])
for name in sorted(copies, key=lambda k: -copies[k])[:40]:
    print(name, {i: status[i] for i in sorted(ids[name])})
EOF
```

(Run it from the repo root.) Take the highest name with a print that isn't `{"review": …}` (supported). A partly
supported card (e.g. Meowth ex POR-62, `{"unsupported": ["Tuck Tail"]}`) shows as
unsupported there; that's expected.

**No partial card files** (owner, 2026-11-29: "There is no point in writing the card file if
it can't be fully supported"). Skip, and say so in your report, any card whose file can't
make it fully supported (every Ability and every attack with text has an effect), and take
the next one. That rules out a card with any part that needs a rules layer the engine hasn't
built (damage other than a flat number is built: `damage_for_each`; a count it doesn't have yet
is a new word). A
continuous effect of a kind declared but not applied yet is fine: support is against the analyses offered (ADR 0006,
`docs/engine.md`, "Status"): a part without its effect makes the card unsupported only when an
offered goal kind under an offered horizon reads what it affects (`cards::support::reads`).
So such a modifier leaves a card supported while no goal reads its value;
attack text always counts (the setup horizons span your turn 1). The only exceptions are Zeraora (TEF-57),
Mr. Mime (TEF-63) and Meowth ex (POR-62), kept as tests of the Paralyzed and Confused
attacks and of a triggered Ability (owner, 2026-11-29); don't copy them as a pattern. Each name has
one card per distinct game text; the card file is keyed by that card's `id` (its **display
print**), which is what `card-support.json` lists.

## 2. Does it need a file at all?

No file for: Basic Energy; a **vanilla** attack (damage, no text); an attack whose whole
text matches an approved **template** (`solver/src/cards/generated.rs`: today only "Your
opponent's Active Pokémon is now Asleep." / Burned / Confused / Paralyzed / Poisoned). Those
are supported and verified from `cards.json` alone. A card file wins over both and makes
the card a draft, so a Pokémon's file gives only the attacks that need it, and only an
Ability with a script. Don't add a template yourself: the owner approves each one.

## 3. Read the card

The text comes from `web/public/data/cards.json` (`rules` for a Trainer, `abilities[].text`
and `attacks[]` for a Pokémon), never from memory or another site. Note each condition,
choice, chance and "if" in it. Look for owner rulings in `docs/engine.md` and errata or
rulings for the card. When the text and the general rules in section 6 settle a case (an
unmet condition, an empty deck, a cost that can't be paid), it's settled: don't ask. Only a
case those leave truly open goes to the owner as a question, never into a test as a guess.

New DSL words are generic: a `Filter`, `Property` or `Condition` takes its type, name or
count as an argument (`of_type(Fighting)`, `in_play_named("Solrock")`), so the next card that
reads another type or name reuses it instead of adding a word.

Before writing the file, grep the tests for the card's prints (every print in `prints`,
and its name): `grep -rn "MEG-55\|Kadabra" solver/src solver/tests`. A test that uses it only
as a blank card (it's in `testing::USED_AS_BLANK`, or a comment says "no card file") moves to
a test-only blank card first (`BLANK_ITEM`, `BLANK_SUPPORTER` in `solver/src/cards/testing.rs`),
or to the owner if the test is about that real card. Test-only cards with card files (the
speed-up rules' kit, M6 35) live in `solver/src/cards/test_only/`, registered in its `ALL`
and seen only by the crate's own tests.

## 4. The file

- Path: `solver/src/cards/<set>/<name>.rs`, `<set>` the display print's set code in lower
  case, `<name>` the card name in ASCII snake case (`poke_pad`, `boss_s_orders`,
  `lillies_determination`, `meowth_ex`, `mr_mime`).
- Register it: `pub(super) mod <name>;` in `<set>/mod.rs`, and `<set>::<name>::def,` in
  `ALL` in `solver/src/cards/mod.rs`. A new set folder gets a `mod.rs` starting
  `//! XYZ: the card files keyed by an XYZ print.` and a `mod xyz;` in `cards/mod.rs` (a
  code starting with a digit needs `#[path = "30c/mod.rs"] mod set_30c;`).
- The test `every_card_file_is_keyed_by_a_display_print_with_its_name_and_kind` fails if the
  print isn't the display print or has two card files, the name differs, an `attack "…"`
  isn't one of the card's, or the kind is wrong (`item:` on a non-Item, `supporter:` on a
  non-Supporter, `ability:` on a card with no Ability).

```rust
// Night Stretcher (ASC-196): "Put a Pokémon or a Basic Energy card from your discard pile into
// your hand."
card! {
    name: "Night Stretcher",
    print: "ASC-196",
    review: Draft,
    item: search(Discard, pokemon().or(basic_energy()), exactly(1), Hand),
}

#[cfg(test)]
mod tests { … }
```

The header comment quotes the text it implements: `// Name (PRINT): "rules"` for a Trainer,
`// Name (PRINT), Ability Name: "…"` or `, Attack {cost}, damage: "…"` for a Pokémon, plus a
line for any owner ruling (with its date).

**`review: Draft`, always.** Only the owner sets `Verified`, after checking it on the test
board. Never change another file's review.

## 5. The DSL (`solver/src/cards/dsl.rs`)

The card's kind is one of:
- `item: script` / `supporter: script` (the Supporter rules, first-turn and one a turn, are
  the engine's; the file doesn't repeat them).
- For a Pokémon, `ability: …` (optional, first) then `attack "Printed Name": script` for
  each attack with text. The engine places the printed damage first, then runs the script.
- For a Special Energy, `energy: provides(Colorless)` (what it provides while attached; a
  list `vec![provides(…), provides(…).when(filter)]` when it depends on the Pokémon, the last
  that holds wins), then `when_attached_from_hand: …` for an attach trigger (Enriching
  Energy's draw), then `continuous: …` for its other effects (Mist Energy's prevention,
  Growing Grass Energy's +20 HP).
- For a Pokémon Tool, `tool: …`; for a Stadium, `stadium: …`: its continuous effects
  (modifiers and restrictions), one or a `vec![…]` (`tool: []` for none). A Stadium's "Once during each
  player's turn, that player may …" is `once_during_each_players_turn: script` after
  `stadium: …` (used by the `UseStadium` command, by either player; Surfing Beach). A Tool or a
  Special Energy then takes `when_damaged_by_an_attack: …` as its last line for "If the
  Pokémon this card is attached to is in the Active Spot and is damaged by an attack from
  your opponent's Pokémon (even if this Pokémon is Knocked Out), …" (Spiky Energy, Lucky
  Helmet). A Pokémon's Ability that is a continuous effect is `continuous: …`
  (after `ability:`, before the attacks); an attack's own cost text ("this attack costs {C}
  less") is a modifier there with `.of_attack("Name")`. The `card!` macro sets each
  effect's source from where it's declared. Attack cost, Retreat Cost, the restrictions, HP
  and the damage order's kinds (damage done and taken, prevention, Weakness/Resistance)
  and Prize cards apply.

A **script** is steps joined with `.then(…)`. Costs come first: `only_if(step)` ("You can
use this card only if you discard 2 other cards": `ConditionNotMet` when it can't be paid).
A condition of playing it comes before them: `provided(in_play_named("Solrock"))` ("if you
have Solrock in play", any name), then `.only_if(cost)`, then `.then(…)` (Lunatone).

Every word is in `dsl.rs` with a doc comment: the text it means, its choices, the changes it
writes, and when it would do nothing or can't be played. This table has one row each, with the
card that added it. Read the doc comment before using a word.

**Script and costs**

| Word | Text it means | Added by |
|---|---|---|
| `.then(…)` (on a step or script) | "…. Then, …": the next steps | Ultra Ball |
| `only_if(step)` | "You can use this card only if you discard 2 other cards" (a cost) | Ultra Ball |
| `provided(condition)` | "if you have Solrock in play" (a condition of playing it) | Lunatone |
| `in_play_named("Solrock")` | a Pokémon of yours in play with that name | Lunatone |
| `.on_bench()` (on `in_play_named`) | "if you have Lunatone on your Bench" (the Active doesn't count) | Solrock ASC-106 |
| `when(condition, step)` | "If …, step" | Dudunsparce |
| `choose_one([mode, mode, …])` | "Choose 1: • … • …" (each mode a script of steps; a mode that would do nothing isn't offered; `Mode` choice, none with one left) | Kieran |

**Conditions**

| Word | Text it means | Added by |
|---|---|---|
| `drew_any()` | "If you drew any cards in this way" | Dudunsparce |
| `put_any_in_deck()` | "If they put any cards on the bottom of their deck in this way" | Special Red Card |
| `prizes_remaining(n)` | "If you have exactly n Prize cards remaining" | Lillie's Determination |
| `opponent_has_prizes(n)` | "if your opponent has exactly n Prize cards remaining" | Briar |
| `knocked_out_during_opponents_last_turn()` | "if any of your Pokémon were Knocked Out during your opponent's last turn" (not in Checkup between turns) | Unfair Stamp (written, not registered yet) |
| `opponent_has_prizes_at_most(n)` | "If your opponent has n or fewer Prize cards remaining" | Special Red Card |
| `stadium_in_play("Festival Grounds")` | "If Festival Grounds is in play" (either player's) | Seaking PRE-21 |
| `this_pokemon_is_active()` | "if this Pokémon is in the Active Spot" (an Ability's user) | Mega Kangaskhan ex |
| `you_switched()` | "If you do", after a switch (an earlier step switched your Active) | Pecharunt ex |

**Steps**

| Word | Text it means | Added by |
|---|---|---|
| `discard(Hand, n)` | discard n other cards from your hand (a choice; none when the hand holds exactly n that qualify) | Ultra Ball |
| `discard(Hand, up_to(n))` | discard up to n cards (a choice of 1 to n in a Trainer or an Ability, 0 to n in an attack; see `up_to`) | Gwynn |
| `.of(filter)` (on a discard) | "a Basic Fighting Energy card" (only cards that pass) | Lunatone |
| `search(Deck, filter, count, Hand \| Bench)` | search your deck for …, put into hand / onto your Bench (Bench: at most the free spaces) | Ultra Ball (Bench: Buddy-Buddy Poffin) |
| `.reveal()` (on a search) | "reveal it" | Ultra Ball |
| `search(Discard, filter, exactly(n), Hand)` | put n … from your discard pile into your hand | Night Stretcher |
| `search(Discard, filter, up_to(n), Deck)` + `shuffle_deck()` | shuffle up to n … from your discard pile into your deck | Sacred Ash |
| one `search(Deck, …, up_to(1), Hand).reveal()` per kind | "a Basic Pokémon, a Stage 1 Pokémon, and a Stage 2 Pokémon" (no word of its own) | Dawn, Hilda |
| `shuffle_deck()` | Then, shuffle your deck. | Ultra Ball |
| `shuffle_hand_into_deck()` | shuffle your hand into your deck | Lillie's Determination |
| `.each_player()` (on a shuffle of the hand or a draw) | "Each player …", yours first | Judge |
| `draw(n)` | draw n cards | Lillie's Determination |
| `.instead(m, condition)` (on a draw) | draw m cards instead if … | Lillie's Determination |
| `.for_each(each)` (on a draw) | draw n cards for each … | Morty's Conviction, Gwynn |
| `opponents_benched_pokemon()` | "for each of your opponent's Benched Pokémon" | Morty's Conviction |
| `card_discarded()` | "for each card you discarded in this way" | Gwynn |
| `draw_until(n)` | draw cards until you have n cards in your hand | test-only kit (M6 35) |
| `opponent_draws(n)` | your opponent draws n cards | Special Red Card |
| `hand_to_bottom_of_deck(whose)` | your opponent shuffles their hand and puts it on the bottom of their deck | Special Red Card |
| `switch_active()` | switch your Active with 1 of your Benched Pokémon | Switch |
| `switch_in_opponents_benched()` | switch in 1 of your opponent's Benched Pokémon | Boss's Orders |
| `evolve_skipping_stage_1()` | Rare Candy's evolve | Rare Candy |
| `attach(Discard, filter, Bench, onto)` | attach a … card from your discard pile to 1 of your Benched … Pokémon | Wondrous Patch |
| `move_between_your_pokemon(filter)` | Move a Basic Energy from 1 of your Pokémon to another of your Pokémon (an `Attached` choice of the card, then an `InPlay` choice of another Pokémon; none with one; would do nothing with no such card attached or one Pokémon in play) | Energy Switch |
| `devolve(filter)` | devolve 1 of your evolved … Pokémon by putting any number of Evolution cards on it into your hand | Strange Timepiece |
| `shuffle_this_pokemon_into_deck()` | shuffle this Pokémon and all attached cards into your deck | Dudunsparce |
| `during_this_turn(effect)` | "During this turn, …" + a continuous effect, in force for your side for the rest of the turn when the played Trainer always runs it (Briar); inside a mode not applied yet (Kieran's `damage_done(30).to(opponents_active().that(pokemon().ex()))`), so its value's goals make the card unsupported | Kieran, Briar |
| `more_damage_this_turn(n)` | "During this turn, your Pokémon's attacks do n more damage to your opponent's Active Pokémon" | test-only kit (M6 35) |
| `unclassified()` | test-only: does nothing, no speed-up rule lists it as safe | test-only kit (M6 35) |
| `opponents_active_is_now(Poisoned)` (Burned, Asleep, Confused, Paralyzed) | Special Condition | Exeggcute |
| `discard_tools_in_play(up_to(2))` | Choose up to 2 Pokémon Tools attached to Pokémon (yours or your opponent's) and discard them. | Tool Scrapper |
| `self_damage(70)` | "This Pokémon also does 70 damage to itself." (after the damage to the opponent) | Hariyama |
| `flip_a_coin()` | Flip a coin. | Zeraora |
| `.if_heads(step)` (on a coin flip) | If heads, … | Zeraora |
| `damage_for_each(per, count)` | damage other than a flat number, from the printed sign: "60×" per × count, "10+" printed + per × count, "100-" printed − per × count (not below 0); the attack's first step, it places the damage (flips first); required for such an attack, never on a flat one | Riolu PRE-50, Pecharunt ex, Mega Kangaskhan ex |
| `coin_heads(n)`, `heads_until_tails()` | counts: "Flip n coins … for each heads" ("Flip a coin. If heads, … more": 1), "Flip a coin until you get tails … for each heads" | Riolu PRE-50, Mega Kangaskhan ex |
| `prize_cards_your_opponent_took()` | count: "for each Prize card your opponent has taken" | Pecharunt ex |
| `cards_in_your_hand()` | count: "for each card in your hand" (as the step runs) | Alakazam MEG-56 |
| `damage_counters(n, on)` | "Put n damage counters on …": skip the damage order; in an attack, "prevent all effects of attacks" on the target stops them; a Knock Out waits for the end of the action | Flutter Mane PRE-43 |
| `on_opponents_active()`, `on_opponents_benched_in_any_way()` | where: "your opponent's Active Pokémon"; "your opponent's Benched Pokémon in any way you like" (one `InPlay` choice, each Benched Pokémon once per counter, min = max = n; none with one) | Flutter Mane PRE-43 |
| `damage_counters_for_each(per, count, on)` | "Place 2 damage counters on … for each …" (a count with no coin flip) | Alakazam MEG-56 |
| `your_active_is_now(Poisoned)` | "the new Active Pokémon is now Poisoned" (your own Active) | Pecharunt ex |
| `.of(filter)` (on `switch_active()`) | "1 of your Benched Darkness Pokémon": only those are options | Pecharunt ex |
| `.of_active(filter)` (on `switch_active()`) | "switch their Active Water Pokémon with …": only while the Active passes (else it would do nothing) | Surfing Beach |

**Attack rules** (an attack's own damage rules, on its script: `does_nothing_unless(c).then(…).not_affected_by_weakness_or_resistance()`; `docs/engine.md`, "Knock Outs, prizes and attacks")

| Word | Text it means | Added by |
|---|---|---|
| `does_nothing_unless(condition)` | "If you don't have Lunatone on your Bench, this attack does nothing." (checked before any damage or text; no change, the turn still ends; the attack stays legal) | Solrock ASC-106 |
| `not_affected_by_weakness_or_resistance()` (alone, or `.…()` on a script) | "This attack's damage isn't affected by Weakness or Resistance." (skips damage steps 3–4) | Solrock ASC-106 |
| `not_affected_by_effects_on_opponents_active()` (alone, or on a script) | "This attack's damage isn't affected by any effects on your opponent's Active Pokémon." (steps 5–6 leave out every effect on the Defending Pokémon itself, prevention included: its Ability, its attached cards; a Stadium's, another Pokémon's Ability, Weakness and Resistance still apply) | test-only Piercing Test Pokémon |

**Lockout words** (an attack's lasting "can't", `docs/engine.md`, "Lockouts"; a step the attack always runs, never under a condition or a coin flip)

| Word | Text it means | Added by |
|---|---|---|
| `this_pokemon_cant_use_next_turn("Mega Brave")` | "During your next turn, this Pokémon can't use Mega Brave." | Riolu ASC-112, Mega Lucario ex |
| `this_pokemon_cant_attack_next_turn()` | "During your next turn, this Pokémon can't attack." | Latias ex |
| `defending_cant_attack_next_turn()` | "During your opponent's next turn, the Defending Pokémon can't attack." | M6b 05 (test-only Clinging Test Pokémon) |
| `defending_cant_retreat_next_turn()` | "During your opponent's next turn, the Defending Pokémon can't retreat." | test-only Clinging Test Pokémon |
| `opponent_cant_play_items_next_turn()` | "During your opponent's next turn, they can't play any Item cards from their hand." | test-only Clinging Test Pokémon |

**Filters** (every property must hold; build a `Filter` only with these words, never by its fields)

| Word | Text it means | Added by |
|---|---|---|
| `any_card()` | a card (any card; its count `exactly(n)`: it must take one while the deck has cards) | Card Search Item (test-only) |
| `pokemon()` | a Pokémon | Ultra Ball |
| `basic_pokemon()` | a Basic Pokémon | Buddy-Buddy Poffin |
| `evolution_pokemon()` | an Evolution Pokémon (Stage 1 or 2) | Hilda |
| `supporter()` | a Supporter | Meowth ex |
| `item()` | an Item card | Item Search Item (test-only) |
| `pokemon_tool()` | a Pokémon Tool card | the map's Tool action (M6c 05) |
| `stadium_card()` | a Stadium card | the map's Stadium action (M6c 05) |
| `basic_energy()` | a Basic Energy card | Night Stretcher |
| `energy()` | an Energy card (Basic or Special) | Hilda |
| `.of_stage(Stage1)` (or `Stage2`) | a Stage 1 Pokémon | Dawn |
| `.without_rule_box()` | "that doesn't have a Rule Box" | Poké Pad |
| `.hp_at_most(n)` | "with 70 HP or less" (printed HP) | Buddy-Buddy Poffin |
| `.of_type(Fighting)` | "a Basic Fighting Energy card", "a Basic Fighting Pokémon" (any type) | Fighting Gong |
| `.of_trainer("Lillie's")` | "Lillie's Pokémon" (the name starts with it) | Lillie's Pearl |
| `.except_named("Pecharunt ex")` | "except any Pecharunt ex" | Pecharunt ex |
| `.or(filter)` | "a Pokémon or a Basic Energy card" (one `.or` per filter; a property after it panics) | Night Stretcher |

**Counts**

| Word | Text it means | Added by |
|---|---|---|
| `up_to(n)` | "a" / "up to n": in a Trainer or an Ability at least 1 when there is one, from any zone (discard pile, in play, hand); in an attack it may take 0; a deck search may always find nothing (hidden). The engine applies this from where the word runs, never per card: don't write a count of your own for it (TPCi 2026-02-19, compendium ruling 2301; owner 2026-12-07) | Ultra Ball |
| `exactly(n)` | exactly n (min n; for a public zone such as the discard pile) | Night Stretcher |
| `any_number()` | "any number" (min 0 anywhere, up to the room) | Precious Trolley |

**Energy words**

| Word | Text it means | Added by |
|---|---|---|
| `provides(Grass)` | "As long as this card is attached to a Pokémon, it provides {G} Energy" (one unit) | Mist Energy, Growing Grass Energy |
| `.and(Colorless)` | one more unit ("provides {C}{C}") | test-only Double Colorless Test Energy |
| `.when(filter)` | "If this card is attached to a Basic Pokémon, it provides …" (the Pokémon's top card) | test-only Basic Fighting Test Energy |
| `when_attached_from_hand: script` (after `energy:`) | "When you attach this card from your hand to a Pokémon, …": an attach trigger, run inside `attachEnergy` (skipped when every step would do nothing, as a card's check) | Enriching Energy |
| `onto(filter, script)` | "… to a Psychic Pokémon, …": the attach trigger fires only onto a Pokémon whose top card passes | Telepathic Psychic Energy |

**Damaged-by-an-attack trigger** (a Tool's or Special Energy's last line, `docs/engine.md`, "Knock Outs, prizes and attacks")

| Word | Text it means | Added by |
|---|---|---|
| `when_damaged_by_an_attack: script` | "If the Pokémon this card is attached to is in the Active Spot and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), …": fires after an `attack` whose damage (more than 0) hit the holder while Active, before the check ladder; one `trigger` action of the card, its owner the controller; skipped when its script would do nothing | Spiky Energy |
| `if_holder(filter, script)` | "If the Darkness Pokémon this card is attached to …": fires only when the holder's top card passes | Punk Helmet |
| `on_attacking_pokemon()` | where, for `damage_counters`: "on the Attacking Pokémon" (the Pokémon that used the latest attack, wherever it is now) | Spiky Energy |

**Continuous effect words** (modifiers and restrictions; `docs/engine.md`, "Continuous effects")

| Word | Text it means | Added by |
|---|---|---|
| `attack_cost(more(&[Colorless]))` | "attacks … cost {C} more" (`less(…)`, `set(&[…])` too) | Nighttime Mine |
| `retreat_cost(less(&[Colorless, Colorless]))` | "The Retreat Cost of … is {C}{C} less" (`set(&[])`: "has no Retreat Cost") | Air Balloon |
| `.to(target)` | whom it applies to, when not the holder: `your_pokemon()`, `opponents_active()`, `each_pokemon_in_play()` | Nighttime Mine |
| `.that(filter)` | on a target: only those whose top card passes ("each Tera Pokémon": `.that(pokemon().tera())`) | Nighttime Mine |
| `.when_holder(filter)` | "If the Pokémon this card is attached to …", "The {G} Pokémon this card is attached to" | Growing Grass Energy |
| `.of_attack("Name")` | the attack's own cost text, on a Pokémon's `continuous:` | test-only Discount Test Pokémon |
| `.while_holder(in_the_active_spot())` (`has_a_tool_attached()`, `has_energy_attached()`) | "As long as this Pokémon is in the Active Spot", "If this Pokémon has a Pokémon Tool attached" | Flutter Mane, Genesect |
| `.that_is(has_energy_attached())` | on a target: "Each Pokémon that has any Energy attached" | Festival Grounds |
| `your_opponent()` | target: "your opponent" (the player), for `cant_play_ace_spec()` | Genesect |
| `no_abilities()`, `no_abilities_except("Name")` | "has no Abilities(, except for Name)": Ability removal | Flutter Mane, test-only Remover Test Pokémon |
| `no_knock_out_itself_abilities()` | Damp: "lose any Ability that requires the Pokémon using it to Knock Out itself" (Abilities marked `.knocks_out_itself()`) | Psyduck |
| `cant_play_ace_spec()` | "can't play any ACE SPEC cards from their hand" | Genesect |
| `no_special_conditions()` | "recovers from all Special Conditions and can't be affected by any Special Conditions" | Festival Grounds |
| `hp(20)`, `damage_done(30)`, `damage_taken(-30)`, `prevent_damage_from_attacks()` ("… by attacks from your opponent's Pokémon"), `prevent_all_damage_from_attacks()` ("… by attacks", self-damage too), `prevent_effects_of_attacks()`, `weakness(…)`, `resistance(…)` | M8's kinds, applied (HP: Knock Outs; the rest: the damage order) | Growing Grass Energy (`hp`), Mist Energy (`prevent_effects_of_attacks`), Brave Bangle (`damage_done`), test-only Guard Test Tool (`prevent_all_damage_from_attacks`) |
| `attack_twice()` | "this Pokémon may use an attack it has twice" (after its first attack and the check ladder the turn goes on: `Attack` again or `EndTurn`) | Seaking PRE-21 |
| `.when(condition)` (on a continuous effect) | "If Festival Grounds is in play": only while the condition holds for the holder's owner (never for a Stadium's) | Seaking PRE-21 |
| `prize_cards(1)` | "your opponent takes 1 more Prize card" (−1: "1 fewer") for Knocking Out the target, read at the Knock Out | Lillie's Pearl, Briar |
| `.if_knocked_out_by(attack_damage())` | on `prize_cards`: "if … is Knocked Out by damage from an attack from your opponent's Pokémon"; `attack_damage().used_by(pokemon().tera())`: "… used by your Tera Pokémon" | Lillie's Pearl, Briar |
| `.tera()` | on a filter: "Tera Pokémon" | Nighttime Mine |
| `.ex()` | on a filter: "Pokémon ex" (Mega Evolution Pokémon ex too) | Brave Bangle |
| `.ancient()` | on a filter: "Ancient Pokémon" (a Pokémon card with the Ancient tag) | Ancient Booster Energy Capsule |

**Ability words**

| Word | Text it means | Added by |
|---|---|---|
| `once_per_turn(script)` | "Once during your turn" (each Pokémon once; a bare script is an Ability with no limit) | Dudunsparce |
| `.when_played_from_hand_to_bench()` | "when you play this Pokémon from your hand onto your Bench" | Meowth ex |
| `.when_played_from_hand_to_evolve()` | "when you play this Pokémon from your hand to evolve 1 of your Pokémon" (Rare Candy too) | Kadabra |
| `.may()` | "you may use this Ability" (a `May` choice; triggered Abilities only) | Meowth ex |
| `.knocks_out_itself()` | an Ability that requires the Pokémon using it to Knock Out itself (a mark Damp reads; the Knock Out isn't a step yet) | test-only Knock Out Draw Test Pokémon |
| `.only_one_per_turn_named("Last-Ditch")` | "more than 1 Ability that has "Last-Ditch" in its name", or the whole name ("more than 1 Lunar Cycle Ability each turn") | Meowth ex |

Real files to copy from: Ultra Ball and Poké Pad (`30c/`, cost, search, reveal), Buddy-Buddy
Poffin (`asc/`, Bench search), Lillie's Determination (`asc/`, draw instead), Boss's Orders
(`asc/`, against an opponent with a deck), Rare Candy (`meg/`), Dudunsparce (`pre/`,
activated Ability), Meowth ex (`por/`, triggered Ability), Precious Trolley (`ssp/`),
Night Stretcher (`asc/`, discard pile search), Fighting Gong (`asc/`, `of_type`), Mist Energy
(`tef/`, a Special Energy's `provides` and `continuous`), Spiky Energy and Lucky Helmet
(`jtg/`, `twm/`, a damaged-by-an-attack trigger, tested with an opponent attacking), Air Balloon (`asc/`, a Tool), Brave
Bangle (`wht/`, a Tool with a target, a condition and a damage kind), Hariyama (`meg/`,
self-damage and a triggered Ability),
Nighttime Mine (`asc/`, a Stadium), Surfing Beach (`meg/`, a Stadium a player uses), Riolu PRE-50 and Mega Kangaskhan ex (`pre/`, `meg/`,
non-flat damage with coin flips), Pecharunt ex (`sfa/`, a filtered switch, non-flat damage by
a count), Flutter Mane and Alakazam (`pre/`, `meg/`, damage counters placed by an attack), Lillie's Pearl (`jtg/`, a Prize-card modifier with a Knock Out condition), Briar (`pre/`, "During this turn"), Unfair Stamp (`twm/`, a condition on the history), Flutter Mane and Genesect (restrictions from an
Ability), Festival Grounds (a Stadium's restriction), Lunatone
(`asc/`, `provided`, a discard of one kind, a limit by name), Solrock (`asc/`, attack rules), Fuecoco, Gligar, Exeggcute
(attacks), Riolu and Mega Lucario ex (`asc/`, a lockout).

## 6. Rules the card must follow (owner rulings, `docs/engine.md`)

All owner rulings, and where to look before asking a new one (rulebook, compendium), are in
`docs/rulings.md`; a new owner ruling gets a row there. The ones a card file meets most:

- **Can't be played** when the text's condition for playing it isn't met
  (`ConditionNotMet`: an `only_if` cost, Rare Candy with no Basic and Stage 2 that fit), or
  when what **both players can see** shows every step would do nothing
  (`WouldHaveNoEffect`: a search of an empty deck or onto a full Bench, a switch with an
  empty Bench). The shuffle after a search isn't an effect of its own.
- Hidden information never stops a card: Poké Pad plays with no Pokémon left in the deck.
  The check reads only public things (counts, the table), never the deck or prizes.
- An empty deck is public: a card or Ability that searches, looks at or draws from the deck
  can't be used with 0 cards there (Ultra Ball, Poké Pad, Dudunsparce, Meowth ex;
  owner 2026-11-28, confirmed 2026-11-29). Lillie's Determination does nothing only with no other
  card in hand and an empty deck.
- The same card rule applies to Abilities (activated and triggered). An attack's script has
  no costs or "would do nothing" check: an attack is legal whatever its effect does.
- Switching by an effect isn't the turn's retreat; an effect putting a Pokémon onto the
  Bench (Precious Trolley) never fires "when you play this Pokémon from your hand onto your
  Bench".
- Coin flips in an attack (owner, 2026-11-29): a flip that changes the attack's damage ("If
  heads, this attack does 30 more damage", "If tails, this attack does nothing") comes
  before the damage; a flip for a side effect ("If heads, … is now Paralyzed") comes after
  it, as Zeraora's does. Confusion's flip comes before the attack (the engine's). A
  damage-changing flip is a count of `damage_for_each` (`coin_heads(1)`), which flips first.
- Official rules and rulings win over PTCG Live; a difference goes in
  `docs/live-differences.md`. Errata and owner rulings each become a test plus a comment
  in the file.

## 7. When the card needs a new word

Add the least that says the card's text, as plain data, named after the text, not the card
(`draw(n)`, not `lillies_draw()`), so later cards reuse it. The card file is the only place a
card's knowledge lives: the solver reads what an effect needs and moves from its words, never
from the card's name or kind (`docs/adr/0009-solver-pillars.md`, pillar 5). If the solver
needs to know something about a card, that is a word or a reader of a word, never a case in
the solver for that card:
- A modifier of an existing step or filter (a new `Property`, a `Filter` method, a field on
  an `Effect` variant with a builder method that `panic!`s on the wrong step, like
  `.reveal()`) before a new variant. Widening an existing step is a new match arm, not a new
  step. The `search` from `Discard` is the example: its arm in `exec` offers the matching
  cards themselves (`Pick::Card`, in pile order) as a `ChoiceKind::Search` choice with min
  from `exactly(n)` (the pile is public, so it must take what it can), skips the choice and
  just moves them when every match must be taken, and writes one `move`, no `lookAtDeck`;
  `does_nothing` is "no card in the pile passes". A deck search's options are prints
  instead (`Pick::Print`), since deck cards have no instance yet.
- `resume`'s search arm that answers the `Prizes` chance is for deck searches only
  (`from: Zone::Deck`). When you widen `Search` to another zone, keep that arm narrow and
  give the new zone its own arms.
- A new `Effect` variant in `solver/src/engine/effect.rs` (or `Condition`, `Property`)
  needs, in that file: `does_nothing` (from public information only), `condition_met`
  (conditions for playing it), `can_pay` (if it can be a cost), the run in `exec` (write
  `ChangeKind`s as the importer would write them; a player's pick is `s.wait(step,
  Pause::Choice(…))`, answered in `resume`; chance is a `Pause::Chance`, rolled or
  called), and the `unsupported` list. A `Property` needs `Filter::passes`; a `Condition`
  needs `holds` and `cannot_hold`.
- No closures, no card-name checks in the engine, nothing the solver caches.
- The solver reads every `Effect`, `Condition` and `Trigger` kind through its facts
  (`solver/facts.rs`): see "Adding a word" below.
  A word that reads something new (a name or kind of Pokémon in play, a kind of card in the
  hand) must say so there, or dominance pruning and inert cards stop being exact.
- A new fact about the table or history the card needs (once-per-turn by name, "if you
  played X this turn", "during your last turn") is a **query** in
  `solver/src/game/queries.rs`: add its row to the state and query registry in
  `docs/game-format.md` ("State and query registry") in the same change. New stored state
  only for something physical on the table, and ask the owner first.
- **Document the word in two places only** (owner, 2026-12-05): its doc comment in
  `dsl.rs` (the card text it means, its choices with kind and min–max, the changes it
  writes, when it would do nothing or can't be played) and one row in the table in section 5,
  naming the card that added it. Not `docs/engine.md` (it keeps the general rules and
  general owner rulings only) and not `card-gaps.md` beyond removing the closed gap. A new
  query still gets its registry row in `docs/game-format.md`.
- If it needs a rules layer the engine hasn't built, stop and ask: that's a
  ticket, not a card file.

### Adding a word: the checklist

Keep it lean (owner, 2026-12-05): a few words per session, then `/clear`; grep for line
numbers and read only those ranges, never a whole file over ~300 lines; test the word through
the real card that needs it (write that card file yourself, red → green), not a test-only
card, unless no real card fits. Card-writer writes the rest of the batch.

1. **Engine** (`engine/effect.rs`): the variant or field, `does_nothing`, `condition_met`,
   `can_pay`, the `exec` arm, the `resume` arm for each choice, `unsupported`. A second
   choice after the first is a new `Step` in `engine/mod.rs` (with its two dispatch lines),
   like `Stage2Onto`, `AttachOnto`. A new `ChoiceKind` needs an arm in
   `solver/tests/common/engine.rs`.
2. **DSL** (`cards/dsl.rs`): the word, with its doc comment.
3. **Solver facts** (`solver/facts.rs`): a new `Effect` variant fails to compile only in
   `Effect::facts`. Give it one arm: start from `..q` (does nothing the solver reads) and set
   each fact the effect has (each field's doc comment says what it means). Leave
   `classified: false` (the card is "not considered" until a line rule reads it), and set
   `harmless: false` if it moves any card. Unsure of a fact? Return `EffectFacts::UNKNOWN`,
   the conservative answer to every one. A wrapper (like `When`) sets `inner`; `walk`
   recurses. A new `Condition` needs its arms in `named_in_play` and `prizes_exactly`; a new
   `Trigger`, in `only_benched_from_hand`. A fact no field says yet is a new field, read by the
   solver where it needs it.
   **Support** (`cards/support.rs`, ADR 0006): a restriction counts as applied. A new `ModifierKind` fails to compile in
   `ModifierKind::value`; give it a `ValueKind`, whose row in `ValueKind::applied` (does the
   engine apply it yet) and in `support::reads` (which goal kinds and horizons read it) must
   be filled in. A new `GoalKind` or `Horizon` (a goal ticket, not a card file) fails the same
   way in `reads`.
4. **History.** A word whose legality or effect reads a new fact about the history is a query
   (registry row), and the position key (`solver/key.rs` `table`) must hold it, or
   `keys::equal_keys_give_equal_legal_commands` fails. Run `cargo test --lib keys` early.
5. `cargo fmt`, clippy, then the full `cargo test` in the background.

## 8. The tests

In the file's `mod tests`, with `use crate::cards::testing::*;`. Expected values come from
the card text, rules and rulings, never from running the code. Name tests as rules
(`with_a_full_bench_it_cannot_be_played`). One per behaviour the text or a ruling gives:
the main line, each choice's options and min/max, each "can't be played" case, each limit.

Helpers (`solver/src/cards/testing.rs`; boards against the passive opponent from called
outcomes):
- `your_turn_1(deck, hand, bench, prizes, draw)` going first (no Supporter or attack on
  turn 1); `your_turn_1_going_second(…)`; `against(first, you: Side, them: Side)` for an
  opponent with a known deck (Benched Pokémon). The hand's first card is the Active, the
  next `bench` go to the Bench. `deck` is `Contents` (`vec![(print.into(), copies)]`)
  totalling 60; hand 7 and prizes 6 come out of it, and the draw too.
- `next_turn(&mut s, draw)`, `attacker_ready(attacker, energy, count)` (going second, Energy
  attached), `attack(&mut s, position)` → the attack's changes.
- `in_hand(&s, print)`, `last_changes(&s)`, `opponents_active`, `opponents_conditions`.
- Hand-written history: `with_action`, `with_damage`, `with_conditions`,
  `with_in_discard(&s, &cards)` (cards of your hand into the discard pile),
  `after_taking_a_prize`, `as_you_saw_it(&s, filled)` (a player-view record with unknown
  prizes).
- `assert_checks(&s)` at the end of every test that writes actions: the record folds with no
  errors, as recorded and as each player saw it.

Drive the session: `s.submit(Command::PlayCard { card })` / `UseAbility { pokemon }` /
`Attack { attack }`; at `s.pause()` a `Pause::Choice` answer with `s.answer(&[Pick::…])`, a
`Pause::Chance` with `s.call(Outcome::…)` (or `s.roll()`). Check a rejection both ways:
`s.legal_commands()` gives the `(command, verdict)` and `s.submit` returns `Err(Reason::…)`
with no node written. Use `const` prints for cards (any print of a card works in a deck:
Boss's Orders' test uses `MEG-114`), plain cards as filler (Makuhita `MEG-72`, Basic
Energy `MEE-1`…`MEE-14`). For "a Trainer with no card file" use `BLANK_ITEM` or
`BLANK_SUPPORTER`, never a real card. A test about unsupported cards uses a test-only card
too (`UNSUPPORTED_TOOL`, or a new one in `testing.rs`), never a real card that will be
supported later (owner, 2026-12-11). Older tests that use a real card move over only when
that card gets its file and they break.

## 9. Finish

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cd solver && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

`cargo test` takes a few minutes: run it with a long timeout (10 minutes) or in the
background. It rewrites `web/public/data/card-support.json` (the site's support and review per
print) and, if a Rust type with a TS export changed, `web/src/game/types/`; commit both.
Run `npm run wasm` in `web/` if you'll use the site. Commit per `CLAUDE.md` and grep the
diff for anything that mustn't be in a public repo.

## Checklist

- [ ] Card picked by the local ranking; skipped cards and why noted for the owner
- [ ] Text copied from `cards.json` into the header comment; rulings found or asked
- [ ] Tests grepped for its prints; any using it as blank moved to a test-only blank card
- [ ] File at `cards/<set>/<name>.rs`, keyed by the display print, `review: Draft`
- [ ] Registered in `<set>/mod.rs` and `ALL`
- [ ] Tests red first, expected values from text and rulings; "can't be played" cases
      (`ConditionNotMet`, `WouldHaveNoEffect`) from public information only
- [ ] Any new word minimal, plain data, documented in `dsl.rs` and the table; any new query in the registry
- [ ] If a small board (`solver/src/solver/tests/small_boards.rs`) or the wide run's games
      use the card, their kept odds are the plain search's before it: rewrite them (the
      commands are in each list's test; `docs/solver.md`, "Testing a speed-up")
- [ ] If the card moves the positions baseline or a kept node past the tests' cap, record
      it again and update those tests in the same change (owner, 2026-12-11; `docs/solver.md`,
      the positions baseline); note the nodes that moved. Don't leave the card unregistered for it
- [ ] The card ends fully supported: `cargo test` green and `card-support.json` shows it as
      `{"review":"draft"}`; committed
