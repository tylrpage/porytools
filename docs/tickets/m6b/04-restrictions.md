# 04: Restrictions: Ability removal, ACE SPEC, Special Conditions

**Blocked by:** 02

**What to build:** the restriction kind and the Has Ability query (`docs/engine.md`,
Restrictions). Ability removal worked out first; two removers that would remove each other is
`Unsupported`. Restrictions read both players' public boards; each gives a command reason of
its own. Festival Grounds: a Pokémon with any Energy attached recovers from all Special
Conditions and can't get one. A DSL word to discard Tools from Pokémon in play (Tool Scrapper).

Cards: Flutter Mane PRE-43 (Midnight Fluttering; Hex Hurl stays an attack gap), Psyduck ASC-39
(Damp, by DSL word on the Ability's script), Genesect SFA-40 (ACE Nullifier), Festival
Grounds PRE-108, Tool Scrapper ASC-212.

**Seams:**
- engine: their Active Flutter Mane: your Active's Ability gives `NoAbility` (or its own
  reason); your Benched Pokémon's still works.
- engine: your Active Flutter Mane facing their Active Psyduck: Damp doesn't apply.
- engine: two test-only removers facing each other: `Unsupported`.
- engine: their Genesect with a Tool: your ACE SPEC (Secret Box or a test-only one) is
  illegal; after Tool Scrapper discards the Tool, legal.
- engine: Festival Grounds in play and a Paralyzed Active with Energy: it recovers; with no
  Energy it stays Paralyzed until Energy is attached.

**Acceptance criteria:**

- [ ] Restrictions make commands illegal with their own reasons, from both public boards.
- [ ] Ability removal follows the rulings; a cycle is `Unsupported`.
- [ ] The five cards have card files (draft).
- [ ] The registry's Has Ability and Restrictions rows match what was built.
