# 05: Lockouts from attacks

**Blocked by:** 02

**What to build:** lasting "can't" effects of attacks read from the history with their
boundary (`docs/engine.md`, Lockouts): "during your next turn, this Pokémon can't use <attack>",
and the opponent's "the Defending Pokémon can't attack / retreat", "can't play Items" when
their card has a card file. On a Pokémon, ended by moving to the Bench or evolving. A DSL word
for each (the attack-lockout gap in `docs/card-gaps.md`).

Cards: Riolu ASC-112 (Accelerating Stab), Mega Lucario ex ASC-113 (Mega Brave; Aura Jab stays
a gap).

**Seams:**
- engine: Mega Lucario ex used Mega Brave last turn: Mega Brave illegal this turn, Aura Jab
  not locked; after Switch and a retreat back, Mega Brave legal.
- engine: Riolu used Accelerating Stab last turn and evolves: no lockout.
- engine: a test-only opponent attack "the Defending Pokémon can't retreat during your
  opponent's next turn" in the record: retreat illegal, Switch legal.
- solver: Can attack "Mega Lucario ex, Mega Brave" on the locked board is false; the goal part
  reads the lockout.

**Acceptance criteria:**

- [ ] Lockouts are read from the history and end as ruled.
- [ ] The opponent's last-turn lockouts apply when their card has a card file.
- [ ] Riolu ASC-112 and Mega Lucario ex's Mega Brave have card files.
- [ ] The Lockouts registry row matches.
