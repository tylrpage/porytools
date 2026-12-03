# 20: A position cap, then sampled big chance steps

**Blocked by:** 19 Cards that don't matter to the goal as one class · 16 Solver in Web
Workers · 34 Sure-out groups, then the later draw

**What to build:** every goal gets an answer within the budget (owner, 2026-12-01, ticket
17). Spec: `docs/solver.md`, "Expectimax".

- **Budget:** about 10 seconds on the owner's desktop, all workers.
- **Exact first:** the search runs exactly up to a position cap, tuned so it stays inside
  the budget. Most turns finish here, and the answer is exact as now.
- **Then sampled:** a goal that hits the cap reruns with its big chance steps (more than a
  set number of outcomes) sampled: a seeded number of outcomes drawn by their chance, the
  rest exact. Still no clairvoyance: each sampled outcome is only seen after the step, as in
  play. Seeded from the inputs, so a rerun gives the same answer. Note: a max over noisy
  estimates leans high; keep it small (same samples across a decision's options) and test
  it.
- **The result:** a sampled answer reads "About 62% (±2)", the margin from the samples'
  spread (a 95% interval, rounded up to whole points). An exact answer reads as now. The
  line tree of a sampled answer marks its sampled steps.

**Seams:**
- solver: on goals small enough to search exactly, the sampled answer is within its margin
  of the exact one, over many seeds; the same seed gives the same answer.
- Replay page: the "About … (±…)" wording, and exact answers unchanged.

**Acceptance criteria:**

- [ ] A goal that hits the cap still answers inside the budget on a real node.
- [ ] Over the oracle set, the exact answer lies inside the sampled margin at about the
      stated rate.
- [ ] Two runs give the same answer.
- [ ] The result says "About N% (±M)" only for sampled answers.
