# Support is relative to the analyses offered

A card is **supported** when every part of it that some analysis the site offers could read
has its effect (any offered goal kind, under any offered horizon); not, as before, when every
part has one (owner grill, 2026-12-05, M6b). M6b lets card files declare damage, HP, Weakness
and prevention modifiers that the engine applies only in M8. No this-turn goal reads them and
the passive opponent's placeholder never makes them matter, so Brave Bangle, Mist Energy and
Growing Grass Energy are supported after M6b. They become unsupported when M8 adds a goal that
reads damage, unless M8 applies those kinds in the same change. Attack text still counts: the
setup horizons ("by your turn 2") span your turn 1, where an attack's text (Triple Draw, Aura
Jab) changes turn 2.

**How it is kept honest:** each declared part names what it can affect (a value kind or a
script), and one function maps each of those to the goal kinds and horizons that read it.
Both are matched exhaustively, so a new value kind or goal kind doesn't compile until its row
is filled in. `cargo test` writes `card-support.json` against the offered list, so adding a
goal kind recomputes every status. A goal kind's ticket names the kinds it reads. One status
per card, site-wide; it doesn't vary with the goal being run.

**Considered options:** "every part has an effect" (Brave Bangle would show unsupported for
the whole of M6b although no answer could change, hiding the cards that do matter); a status
per goal (more precise, but the site shows one status per card and the card-writer's ranking
reads one).

**Consequences:** a status can flip from supported to unsupported when a goal kind lands; that
is the point. Card files are written once: M8 applies kinds they already declare, it doesn't
reopen them.
