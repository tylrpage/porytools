# 08: The line tree in Rust

**Blocked by:** 05 First odds

**What to build:** the answer comes with its **line tree** (`GLOSSARY.md`): the best
command at each of the player's decisions, branching at each chance step into its
outcomes, each with its chance and its odds from there. Every path through it is a line
and can be written as a branch of the record, its chance nodes `called`. Spec:
`docs/solver.md`, "The line tree".

- A chance step's outcomes are the multiset outcomes of 05, each with its chance worked out
  from what the player knew.
- A line ends at the goal's check: reached or not.
- The tree crosses to the web through the generated types; it's the solver's, not a UI
  layout (rows in log sentences are 09's).

**Seams:**
- solver: record + node + goal → odds and line tree. Each path, written as a branch,
  passes `check` and folds to the line's end. Seeded sampled play following the tree's
  decisions agrees with its number.

**Acceptance criteria:**

- [ ] Every path of the tree on a real mid-turn node, written as a branch, passes `check`.
- [ ] Sampled play following the tree (seeded Monte Carlo, an oracle sharing no code with
      the solver) agrees with the number within its error.
- [ ] Each chance step's outcome chances sum to 1, and the step's odds are their weighted
      average.
- [ ] At each decision the tree's command has the best odds among the legal ones.
