# The by-kind count

Every place the solver's rules (`solver/src/solver/`, but its tests) ask what kind a card is,
checked by `by_kind_count.rs` beside this file ([ADR 0009](../../docs/adr/0009-solver-pillars.md),
"How a session checks itself"). A place is a file, the function the read sits in, and the
read; the count is how many such reads the function makes. A read not listed fails the test:
judge the card by what its effect does on this board, or justify the read here. A listed read
that is gone fails too: lower the count or take the row out, so the list only shrinks.

The reads counted: `Kind::Pokemon`, `Kind::Energy`, `Kind::Trainer`, `is_tool`, `is_stadium`,
`is_supporter`, `is_basic_pokemon`, a Trainer's subtype (`.trainer`), and the card file's
variants that carry only the kind or whose script is ignored (`CardEffect::Tool`,
`CardEffect::Stadium`, `CardEffect::Item(_)`, ...). The engine and the card DSL read a card's
kind freely and are not counted, nor are tests and card files.

## A limit of the game

Reads that are a limit or a fact of the game (the turn's Supporter, attachment and Stadium play, Bench spots, Tool slots, a card's printed stage), the goal's own words, the card file's shape, or proposals the engine decides.

| File | Function | Read | Count | Reason |
|---|---|---|---|---|
| `ceiling.rs` | `carried` | `is_basic_pokemon` | 1 | A Pokémon that isn't Basic comes into play only by evolving: the card's printed stage. |
| `ceiling.rs` | `matches` | `Kind::Energy` | 1 | The goal's own words: the Energy atom is any Energy card. |
| `ceiling.rs` | `matches` | `Kind::Pokemon` | 1 | The goal's own words: X is a Pokémon of the name the goal gives. |
| `groups.rs` | `ceiling_cap` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `inert.rs` | `of` | `Kind::Energy` | 1 | An Energy card's only own effect is its attach trigger (read from the card file); one without is inert for an In hand goal. |
| `inert.rs` | `of` | `Kind::Pokemon` | 1 | A Pokémon's own effect before the goal is checked is its Ability (read from the card file); attacks end the turn. |
| `inert.rs` | `of` | `Kind::Trainer` | 3 | Dispatch: a Trainer's subtype picks which of the reads below applies. |
| `inert.rs` | `of` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. A Supporter is inert once the turn's is spent. |
| `inert.rs` | `supporter_spent` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `inert.rs` | `supporter_spent_or_playing` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `inert.rs` | `uses` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `inert.rs` | `uses` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `key.rs` | `class` | `is_basic_pokemon` | 1 | Irrelevant Basics are kept apart from other irrelevant cards: a Basic takes a Bench spot when played. |
| `key.rs` | `command` | `is_stadium` | 1 | A Tool or Stadium stays in play once played; another card goes to the discard pile. |
| `key.rs` | `command` | `is_tool` | 1 | A Tool or Stadium stays in play once played; another card goes to the discard pile. |
| `key.rs` | `supporters_dead` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `mod.rs` | `has_basic` | `is_basic_pokemon` | 1 | Setup and mulligans: a hand with no Basic Pokémon is a mulligan. |
| `mod.rs` | `holds_on` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `mod.rs` | `open_setup` | `is_basic_pokemon` | 1 | Setup and mulligans: a hand with no Basic Pokémon is a mulligan. |
| `outs.rs` | `listed_outs` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). A full Bench holds no more. |
| `outs.rs` | `name_in_play` | `Kind::Pokemon` | 1 | An out's requirement of a name in play is a Pokémon's: only Pokémon are in play under a name a card reads. |
| `outs.rs` | `required` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). A full Bench holds no more. |
| `outs.rs` | `usable_in_play_named` | `CardEffect::Energy(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `outs.rs` | `usable_in_play_named` | `CardEffect::Item(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `outs.rs` | `usable_in_play_named` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `outs.rs` | `usable_in_play_named` | `CardEffect::Supporter(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `outs.rs` | `usable_in_play_named` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `outs.rs` | `usable_script` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `outs.rs` | `usable_script` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `pieces.rs` | `goal_names` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `reach.rs` | `can_bring` | `CardEffect::Energy(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `reach.rs` | `can_bring` | `CardEffect::Item(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `reach.rs` | `can_bring` | `CardEffect::Stadium` | 3 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `can_bring` | `CardEffect::Supporter(_)` | 1 | The card file's shape: in play, only a Pokémon has an Ability to use; an Item, Supporter or Energy's script runs from the hand. |
| `reach.rs` | `can_bring` | `CardEffect::Tool` | 3 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `hand_shufflers` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `hand_shufflers` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `may_tell_apart` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `reach.rs` | `new` | `CardEffect::Stadium` | 2 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `new` | `CardEffect::Tool` | 2 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `script_rank` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `script_rank` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `scripts_of` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `reach.rs` | `scripts_of` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `not_considered` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `not_considered` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `requirement_play` | `is_basic_pokemon` | 2 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). |
| `rules.rs` | `searches` | `CardEffect::Item(_)` | 1 | Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below). |
| `rules.rs` | `searches` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `searches` | `CardEffect::Supporter(_)` | 1 | Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below). |
| `rules.rs` | `searches` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `searches_in_hand` | `CardEffect::Item(_)` | 1 | Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below). |
| `rules.rs` | `searches_in_hand` | `CardEffect::Stadium` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules.rs` | `searches_in_hand` | `CardEffect::Supporter(_)` | 1 | Dispatch to the reading of the card's own effect for its kind (Item and Supporter scripts, read by effect below). |
| `rules.rs` | `searches_in_hand` | `CardEffect::Tool` | 1 | The card file's shape: a Tool's or Stadium's file holds no script, only continuous effects. A Stadium or Tool with a script would change the variant, and the compiler finds this match. |
| `rules/board.rs` | `accelerates` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `rules/board.rs` | `attachment_uses` | `Kind::Energy` | 2 | The turn's one attachment is of an Energy card. |
| `rules/board.rs` | `bench_contested` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). |
| `rules/board.rs` | `bench_together` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). |
| `rules/board.rs` | `board_commands` | `is_basic_pokemon` | 1 | A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage. |
| `rules/board.rs` | `counted_energy` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `rules/board.rs` | `dead` | `Kind::Energy` | 2 | The most the turn's one attachment can fill: an Energy card's units. |
| `rules/board.rs` | `dead` | `is_basic_pokemon` | 2 | A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage. |
| `rules/board.rs` | `is_x` | `Kind::Pokemon` | 1 | The goal's own words: X is a Pokémon of the name the goal gives. |
| `rules/board.rs` | `of` | `Kind::Energy` | 1 | The Energy piece's cards: Energy cards with no attach trigger (one with a trigger is judged by its script). |
| `rules/board.rs` | `off_plays` | `Kind::Energy` | 2 | The turn's one attachment is of an Energy card. |
| `rules/board.rs` | `off_plays` | `is_stadium` | 3 | Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off. |
| `rules/board.rs` | `one_active_spot` | `Kind::Pokemon` | 1 | The goal's own words: X is a Pokémon of the name the goal gives. |
| `rules/board.rs` | `room_plays` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). |
| `rules/board.rs` | `stadium_play_kept_for_another` | `is_stadium` | 2 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. |
| `rules/board.rs` | `stadiums_only` | `is_stadium` | 2 | The goal's own words: an In play part naming Stadiums only is a Stadium in play. |
| `rules/board.rs` | `switch_outs` | `Kind::Energy` | 1 | The turn's one attachment is of an Energy card. Attached to a Benched Pokémon, it pays the retreat back. |
| `rules/piece_outs.rs` | `another_stadium_left` | `is_stadium` | 1 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. |
| `rules/piece_outs.rs` | `board_plays` | `is_stadium` | 1 | Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off. |
| `rules/piece_outs.rs` | `piece_answer` | `Kind::Pokemon` | 2 | The goal's own words: an In play part counts Pokémon (a Stadium part isn't answered yet). |
| `rules/piece_outs.rs` | `pieces_tracked` | `Kind::Energy` | 4 | The turn's one attachment is of an Energy card. |
| `rules/piece_outs.rs` | `pieces_tracked` | `is_basic_pokemon` | 1 | Rare Candy is tracked when some card that can be X isn't Basic: the card's printed stage. |
| `rules/piece_outs.rs` | `pieces_tracked` | `is_stadium` | 4 | Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off. |
| `rules/piece_outs.rs` | `pieces_tracked` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `rules/piece_outs.rs` | `pieces_tracked` | `is_tool` | 1 | A Tool in play may be what blocks; a card that discards Tools takes it off. |
| `rules/piece_outs.rs` | `stadium_in_deck_may_help` | `is_stadium` | 1 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. |
| `rules/piece_outs.rs` | `way_answer` | `Kind::Energy` | 1 | The turn's one attachment is of an Energy card. |
| `rules/piece_outs.rs` | `way_answer` | `is_basic_pokemon` | 2 | A Basic is benched from the hand, and Rare Candy evolves a Basic: the card's printed stage. |
| `rules/piece_outs.rs` | `way_answer` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `rules/thin_costs.rs` | `thin_costs` | `Kind::Energy` | 1 | A lower Retreat Cost keeps Energy cards from the discard pile: what a retreat discards. |
| `rules/thin_costs.rs` | `thin_costs` | `Kind::Pokemon` | 1 | Only a Pokémon has attacks whose cost a card file may raise (`thin::lowers_for`). |
| `rules/thin_costs.rs` | `thin_costs` | `is_stadium` | 3 | A Tool or Stadium stays in play once played; another card goes to the discard pile. A Stadium replaces the one in play (to the discard pile); the Tool slots and the turn's Stadium play are their own checks. |
| `rules/thin_costs.rs` | `thin_costs` | `is_tool` | 2 | A Tool or Stadium stays in play once played; another card goes to the discard pile. The Tool slots are their own check. |
| `rules/way_facts.rs` | `decklist_energy` | `Kind::Energy` | 1 | The turn's one attachment is of an Energy card. |
| `rules/way_facts.rs` | `has_a_way` | `Kind::Energy` | 1 | Proposes only: every Energy card may be attached. A card a way can't use is a wasted proposal, never a wrong value. |
| `rules/way_facts.rs` | `has_a_way` | `Kind::Pokemon` | 1 | Proposes only: every Pokémon may be X or go into play. A card a way can't use is a wasted proposal, never a wrong value. |
| `rules/way_facts.rs` | `has_a_way` | `Kind::Trainer` | 1 | Dispatch to the reading of the card's own effect for its kind (a Trainer by what its script does). |
| `rules/way_facts.rs` | `has_a_way` | `is_stadium` | 1 | Proposes each Stadium (one replaces the Stadium in play, which may be what blocks); the engine decides whether its play turned something off. |
| `rules/way_facts.rs` | `short_printed` | `Kind::Energy` | 1 | The goal's own words: Energy attached for Any counts Energy cards, and Energy cards pay attack costs. |
| `sure_outs.rs` | `cap` | `.trainer` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `cap` | `Kind::Energy` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `cap` | `is_basic_pokemon` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `cap` | `is_stadium` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `cap` | `is_tool` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `draw_groups_for` | `CardEffect::Stadium` | 5 | The turn's one Stadium play: a Stadium thin counts against it, and with two Stadiums which one a hand holds can change the line, so each is tracked. Whether its play is free is read from the card file (`thin::free_effect`). |
| `sure_outs.rs` | `draw_groups_for` | `CardEffect::Tool` | 4 | The Tool slots: a Pokémon holds as many Tools as its tool limit. Whether a Tool's play is free is read from its card file (`thin::free_effect`). |
| `sure_outs.rs` | `draw_groups_for` | `Kind::Energy` | 1 | What a retreat discards and a recovery could take back: Energy cards. |
| `sure_outs.rs` | `draw_groups_for` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `sure_outs.rs` | `playable_before_a_shuffle` | `Kind::Energy` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `playable_before_a_shuffle` | `is_basic_pokemon` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `playable_before_a_shuffle` | `is_stadium` | 1 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `playable_before_a_shuffle` | `is_tool` | 2 | Which of the turn's limits a harmless play counts against: the attachment (Energy), Bench spots (Basics), Tool slots, the Stadium play; Items have none. |
| `sure_outs.rs` | `thinners` | `is_supporter` | 1 | One Supporter a turn: the turn's Supporter is played or being played. |
| `thin.rs` | `another_stadium_way` | `is_stadium` | 1 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. |
| `thin.rs` | `free_effect` | `CardEffect::Stadium` | 1 | The card file's shape: only a Tool's or Stadium's file holds continuous effects to read. |
| `thin.rs` | `free_effect` | `CardEffect::Tool` | 1 | The card file's shape: only a Tool's or Stadium's file holds continuous effects to read. |
| `thin.rs` | `free_play` | `.trainer` | 1 | A play from the hand that is no Item, Tool or Stadium is a Supporter, and spends the turn's one Supporter: never a free thin. |
| `thin.rs` | `free_play` | `CardEffect::Stadium` | 1 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. Its cost to the ways is read by the engine (`thin_costs`). |
| `thin.rs` | `free_play` | `CardEffect::Tool` | 2 | The Tool slots: a Pokémon holds as many Tools as its tool limit. Its cost to the ways is read by the engine (`thin_costs`) and its file (`plays_to_no_effect`). |
| `thin.rs` | `free_play` | `Kind::Energy` | 1 | The turn's one attachment is of an Energy card. |
| `thin.rs` | `free_play` | `is_stadium` | 2 | The turn's one Stadium play, and a Stadium of another name replaces the one in play. Its cost to the ways is read by the engine (`thin_costs`). |
| `thin.rs` | `free_play` | `is_tool` | 1 | A play from the hand that is no Item, Tool or Stadium is a Supporter, and spends the turn's one Supporter: never a free thin. |
| `thin.rs` | `known` | `is_basic_pokemon` | 1 | Owner ruling, 2026-12-10 (#118): a Basic whose only unsupported parts are attacks is known to bench. |
| `thin.rs` | `plays_to_no_effect` | `CardEffect::Stadium` | 1 | The card file's shape: only a Tool's or Stadium's file holds continuous effects to read. |
| `thin.rs` | `plays_to_no_effect` | `CardEffect::Tool` | 1 | The card file's shape: only a Tool's or Stadium's file holds continuous effects to read. |
| `thin.rs` | `room_left` | `is_basic_pokemon` | 1 | A Basic Pokémon is what goes onto the Bench from the hand (and needs a Bench spot). |
| `thin.rs` | `tool_slots_kept` | `is_tool` | 2 | The Tool slots: a Pokémon holds as many Tools as its tool limit. |

## Needs the owner's judgment

Reads that stand in for "what does this card do". Each says what the code decides and what judging by effect would mean.

| File | Function | Read | Count | Reason |
|---|---|---|---|---|
| `inert.rs` | `of` | `.trainer` | 1 | Decides: an Item with no card file is inert (an Item with one is judged by its script). By effect: "no card file" means unknown, so judge only cards whose play is known (`thin::known`); an Item with no effect text has nothing to read. |
| `inert.rs` | `of` | `is_stadium` | 1 | Decides: a Stadium is inert for an In hand goal whenever the goal's cards have carriers and nothing recovers from the discard pile, without reading the Stadium's card file. By effect: read its continuous effects (as `thin::plays_to_no_effect` does) and call it inert only when none changes what a way of the goal reads. |
| `inert.rs` | `of` | `is_tool` | 1 | Decides: a Tool (as an Item) with no card file is inert, and a Tool with a card file is never inert, whatever its effects. By effect: a Tool is inert when its continuous effects change nothing the goal reads (`thin::free_effect`), with or without a file. |
| `key.rs` | `class` | `.trainer` | 1 | Decides: Items with no card file are all alike, Supporters with no card file are all alike, and every Supporter with a card file is alike with every other once the turn's Supporter is played. The last is the one-Supporter limit; the first two treat a card with no file as doing nothing. By effect: cards are alike when their plays do the same on this board; a card whose play is unknown is alike with none. |
| `key.rs` | `class` | `Kind::Trainer` | 1 | Decides: only a Trainer can be alike with other cards (see `.trainer`). By effect: any two cards whose plays do the same on this board are alike, whatever their kind. |
| `reach.rs` | `dominated` | `.trainer` | 1 | Decides: playing an Item or a Tool with no card file that the goal doesn't name is dominated (it can't do better than the player's other commands). By effect: dominated when the play is known to change nothing a way reads; a card with no file is unknown, and a Tool's play may change the board (slots, continuous effects). |
| `reach.rs` | `dominated` | `is_tool` | 1 | See `.trainer` in `dominated`: the same rule, for a Tool. |
| `reach.rs` | `hint` | `Kind::Pokemon` | 1 | Decides: in the search's order, a Pokémon whose card file brings nothing ranks above other such cards. Order only, never a value. By effect: rank by what the play does (benching makes room for Abilities and evolutions). |
| `rules.rs` | `searches` | `CardEffect::Energy(_)` | 1 | Decides: an Energy card's attach trigger is never a search from the hand, even if its script searches. By effect: read the attach trigger's script like an Item's, used through the turn's attachment. |
| `rules.rs` | `searches_in_hand` | `CardEffect::Energy(_)` | 1 | See `searches`: the same rule. |
| `rules/way_facts.rs` | `attaches` | `Kind::Energy` | 1 | Decides: an Energy card never attaches Energy by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment. |
| `rules/way_facts.rs` | `deck_searches` | `Kind::Energy` | 1 | Decides: an Energy card never searches the deck by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment. |
| `rules/way_facts.rs` | `discard_searches` | `Kind::Energy` | 1 | Decides: an Energy card never searches the discard pile by its effect, even when its attach trigger's script does. By effect: read the attach trigger's script like any other, used through the turn's attachment. |
| `rules/way_facts.rs` | `discards_tools` | `Kind::Trainer` | 1 | Decides: only a Trainer discards Tools; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script discards Tools, used the way its kind is used. |
| `rules/way_facts.rs` | `rare_candy` | `Kind::Trainer` | 1 | Decides: only a Trainer evolves a Basic straight to a Stage 2; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script evolves a Basic straight to a Stage 2, used the way its kind is used. |
| `rules/way_facts.rs` | `switching` | `Kind::Trainer` | 1 | Decides: only a Trainer switches the Active; a Pokémon's Ability (or an attach trigger) whose script does the same isn't counted, though `turn_scripts` reads it. By effect: any card whose script switches the Active, used the way its kind is used. |
