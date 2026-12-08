# Colony briefing

What a colony iteration reads first: the colony as it stands, the last
scored run, and where things live. One page; each iteration updates it.
The full history is in `docs/decisions.md` and `docs/colony-scorecard.md`.

## The last scored run

- **Run:** "Iteration 13 (stockpiles near the work)", `run2`, D-233 to
  D-237, with D-238 since (the check and `profile`; changes no play).
- **Snapshots and notes:**
  `/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter13/run2/`
  (`t27000.snap` … `t216000.snap`, `scores.txt`, `log.txt`). The
  scratchpad may be cleared; if it's gone, replay from tick 0.
- **Score at two hours:** 8 alive, 0 dead; mood 315 / 106; 580 tiles,
  deepest level 12; 20 workshops; 0 rooms (7 doors marked, none built);
  wages 6; supplies: 29 dishes carried down, 28 eaten, no water cask.
- **Best run so far, for comparison:** iteration 13's `run1` (648 tiles,
  26 workshops, 7 rooms, mood 704 / 176). Runs split early on small
  changes; one run's number moving is weak evidence on its own.

## Open problems (the scorecard's latest Next)

1. Hauling: stone and stalks lie unhauled while workshops and builders
   wait.
2. Doors marked near the miners but never built hold their blocks and
   count as rooms.
3. No water cask has gone down to a supply yet.
4. Supplies move with the face too often.
5. Older: a miner with no destination (iteration 11), sweat by load,
   the key handover's teleport (D-194).

## How the colony works, in brief

- **A tick** runs systems side by side; a dwarf's choice is made in
  `think` (each dwarf every few ticks) and carried out by `tasks` the
  tick after (D-131). These two take most of a tick's time (`profile`).
- **Minds are data:** rules, senses and habits in `data/minds/*.ron`,
  compiled into the world by `scripts/worlds.py`. A rule's score is a
  sum of senses; the best rule wins. A `busy` clause in `tasks` holds a
  dwarf at its task; one stuck at a rule scoring 1000 is held by one.
- **Places:** a rule targets a place set (`data/minds/places.ron`);
  some sets `climb` (looked for on every level the stairs join, each a
  climb away).
- **The plan** (`plan.rs`) marks rock to dig, sites for workshops,
  bedrooms (dug below, by the miners at work), doors, beds, walls and
  supplies. Builders each choose a site by its turn and its walk and
  climb (D-228); blocks for marked rooms are kept from workshops
  (D-223).
- **Conserved:** water and energy are never made or lost (D-79); water
  moves only through the shared `water` system.
- **Property and money:** wages, rooms, purses, theft and justice per
  the owner's design (memory `colony-property-design`); spills,
  slipping and mopping per memory `colony-spills-design`.

## Where things live

- `packages/games/colony/src/tasks/mod.rs`: `think` and `tasks`, the
  minds (large); `tasks/choice.rs` how a choice is weighed;
  `tasks/supply.rs` supplies; `tasks/ground.rs` the ground a mind sees.
- `plan.rs` the plan; `craft.rs`, `apart.rs`, `dig.rs`, `wear.rs`,
  `slip.rs`; `society/` property, treasury, votes, housing, heirs.
- `packages/games/common/systems/src/`: shared `water`, `walk`,
  `health`, `rest`, `energy`, `perceive`, `hear`.
- Data: `data/content` (kinds, recipes, workshops, builds, strata),
  `data/minds`, `data/creatures`; settings in `compositions/colony.ron`.
- Tests: scenes in `scripts/scenes/*.ron`, scene tests in
  `apps/cli/tests/games/scenes/`.
- The viewer: `apps/cli/examples/look.rs`, driven by the skill's
  scripts.
