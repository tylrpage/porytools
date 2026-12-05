# 11: Turning effects off and clearing conditions as ways

**Blocked by:** 04, 05, 10

**What to build:** ways that turn off what blocks a piece or an out, offered only then:
replacing the Stadium (Nighttime Mine), discarding a Tool (Tool Scrapper on their Genesect),
switching your Active out of their Flutter Mane's "no Abilities", a lockout on X ("X moved to
the Bench this turn", then the Active piece). Piece (d)'s ways for Asleep and Paralyzed:
evolving X, an effect that removes Special Conditions, Festival Grounds with Energy on X,
switching X out and back.

**Seams:**
- solver: a Tera X short one unit only because of Nighttime Mine, another Stadium in hand:
  replacing it reaches the goal, equal to the reference.
- solver: Mega Lucario ex locked from Mega Brave, Switch in hand and a retreat payable: the
  line switches out and retreats back, equal to the reference.
- solver: a Paralyzed X with Festival Grounds in hand and an Energy to attach: reached.
- solver: Tool Scrapper not proposed when the Tool blocks nothing.

**Acceptance criteria:**

- [ ] Each way is offered only when what it turns off blocks a piece or an out.
- [ ] Piece (d) has its four ways.
- [ ] Equal to the reference search on the boards above.
