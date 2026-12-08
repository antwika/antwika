# Colony briefing

What a colony iteration reads first: the colony as it stands, the last
scored run, and where things live. One page; each iteration updates it.
The full history is in `docs/decisions.md` and `docs/colony-scorecard.md`.

## The last scored run

- **Run:** "Iteration 18 (loads too heavy to lift)", `final`, D-252.
- **Snapshots and notes:** `/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter18/final/`
  (`t27000.snap` … `t216000.snap`, `scores.txt`, `log.txt`). Iterations
  14 to 17 are in `iter14/` to `iter17/` beside it. The scratchpad may
  be cleared; if so, replay from tick 0.
- **Score at two hours:** 8 alive, 0 dead; mood 735 / 211; 737 tiles,
  deepest level 26; 26 workshops; 5 rooms; wages 74; 27 supplies marked,
  83 dishes carried down, 76 eaten, no water cask; 95 thefts.
- **Runs split early on small changes:** the same rules gave 491 to 955
  tiles over three seeds. One run's number moving is weak evidence.

## Open problems (the scorecard's latest Next)

1. The same few things are stolen over and over (67 thefts in 9,000
   ticks); cause not traced.
2. Few picks: one or two carried, at times no plain pick in the world.
3. Nobody can lift a fungus-stalk (6 kg; a hand grips 4), so nothing is
   made of them: two-handed carrying or a lighter stalk, the owner's
   choice.
4. Dwarves below use lying food only on their own level or the first;
   water, on any level the stairs lead to (D-249).
5. Bedrooms and the stockpile are not yet placed by the maps.
6. Doors marked near the miners but never built hold their blocks.
7. Older: no water cask has gone down, sweat by load, the key handover's
   teleport (D-194).

## How the colony works, in brief

- **A tick** runs systems side by side; a dwarf's choice is made in
  `think` (each dwarf every few ticks) and carried out by `tasks` the
  tick after (D-131). These two take most of a tick's time (`profile`).
- **Minds are data:** rules, senses and habits in `data/minds/*.ron`,
  compiled into the world by `scripts/worlds.py`. A rule's score is a
  sum of senses; the best rule wins. A `busy` clause in `tasks` holds a
  dwarf at its task; one stuck at a rule scoring 1000 is held by one.
- **Habits:** the first whose `when` holds claims the hand, even if none
  of its branches fits; one early in the list can keep the hand from all
  after it (D-250).
- **Lifting:** a dwarf goes only for what its hand grips and its body
  bears (`lifts`, D-252); `grasp` refuses the rest, every tick.
- **Places:** a rule targets a place set (`data/minds/places.ron`);
  some sets `climb` (looked for wherever on another level the stairs
  lead, each a climb away: beds and water, D-224, D-249).
- **The plan** (`plan.rs`) marks rock to dig, sites for workshops,
  bedrooms (dug below, by the miners at work), doors, beds, walls and
  supplies. Builders each choose a site by its turn and its walk and
  climb (D-228); blocks for marked rooms are kept from workshops
  (D-223).
- **The maps** (`maps.rs`, D-245): the `maps` system counts, on a
  `Footfall` entity a tile, the dwarves' steps and where thirst, hunger
  and tiredness sent them off and how far; halved every `fade_every`
  ticks. The distance fields are worked out by the plan when asked, and
  kept. The plan puts supplies and workshop sites where they spare the
  most walk (D-246). The viewer's `heat [Z]` shows them.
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
