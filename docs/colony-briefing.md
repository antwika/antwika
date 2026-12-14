# Colony briefing

What a colony iteration reads first: the colony as it stands, the last
scored run, and where things live. One page; each iteration updates it.
The full history is in `docs/decisions.md` and `docs/colony-scorecard.md`.

## The last scored run

- **Run:** "Iteration 131 (recipes fetched from a stockpile, paused when made)", D-378.
- **Snapshots and notes:** `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r131/`
  (`t27000.snap` … `t216000.snap`, `scores.txt`, `log.txt`). The
  scratchpad is cleared between sessions: if so, replay from tick 0.
- **Score at two hours:** 8 alive, 0 dead; 507 tiles, deepest level 22; 20 workshops; 7 rooms, 7 homes; 21 thefts.
- **Over the run** (`trend.sh`): mean mood 865, lowest on average 623,
  worst -339 at the 144,000th tick (iteration 130: 957, 847). Judge runs by this, not the score at
  two hours alone.
- **Runs split early on small changes:** the same rules gave 491 to 955
  tiles over three seeds. One run's number moving is weak evidence.
- **Pace:** 15 ticks a second (D-290): the scored run is 216,000 ticks.

## Open problems (the scorecard's latest Next)

1. Caves: the plan knows none; exploring weighs only ore (D-368).
2. Thefts: the idle steal (iteration 126).
3. Doors built twice on a tile: guarded (D-369), cause not found.
4. A crafter carrying one of a thing makes none for another who asks.

- **Recipes' demonstrations** (D-376): `scenes::recipes` plays every
  recipe in a scene of its own (a minute); a recipe never made shows
  there first. A craft is worth the trader's offer or the most bid
  aloud, the more; a kept thing asked for aloud is worth making.
  Makings on a stockpile are hauled to the workshop of a thing asked
  for; what its store holds toward it is not spent on other recipes
  there; a kept thing begun is finished (D-378).

## How the colony works, in brief

- **Workshops** are bays of three by three, walked through, worked at
  their middle (D-292); the plan keeps the bays free of all else. There
  may be several of a kind; a dwarf uses the nearest, and the plan
  builds more below where the dwarves walk, taking apart those on the
  surface or unused (D-296; mark kind 9). The founders have blueprints
  too, and the plan is drawn from the drafting table's level (D-297).
- **Patience** (D-298): a dwarf with no headway for `patience` ticks
  gives up where it goes and sets that place aside for `set_aside`.
- **Fog** (D-293): the colony knows only what its dwarves have seen
  (`Known`, set by `discover`); dwarves weigh nothing under fog, and the
  plan prospects into rock it has not seen and opens ways down to
  levels no dwarf has seen. Scenes know their ground unless
  `known: false`.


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
- **Hauling:** a load goes to the workshop making what is asked for
  aloud of it while short, else the first that takes it (D-254); only
  loads a dwarf can walk to, by stairs (D-255); out of another store too,
  and before all else while asked for (D-266).
- **The opener** is the first miner, or else architect, with room in its
  pack for a stair's blocks (D-257). It takes blocks lying about (D-256),
  and digs down where that parts no floor (D-255).
- **Carrying together:** a hand bears a load within two tiles, lending
  its grip (`grasp`, act 3); a dwarf helps a hauler whose load needs
  more hands, the more the more it cares (D-265). A stack of a kind that
  does not stack moves whole (D-263).
- **Justice:** a judge seen stealing is voted out by those who care more
  than they are fond of it, and tried by the next (D-264).
- **Mining elsewhere:** a miner with no rock on its level goes to marked
  rock the stairs lead to, or takes no mining (D-268); no way down is dug
  beside marked rock (D-269).
- **Stairs by traffic:** the plan marks another stair where the crossings
  between two levels would be spared more walk than its blocks' fetch;
  the opener builds it while blocks can be had (D-276). A full stockpile
  is given nine tiles more (D-275).
- **Places:** a rule targets a place set (`data/minds/places.ron`);
  some sets `climb` (looked for wherever on another level the stairs
  lead, each a climb away: beds and water, D-224, D-249).
- **The plan** (`plan.rs`) marks rock to dig, sites for workshops,
  bedrooms (dug below, by the miners at work), doors, beds, walls and
  supplies. Builders each choose a site by its turn and its walk and
  climb (D-228); blocks for marked rooms are kept from workshops
  (D-223).
- **The weighing architect** (`plan/architect.rs`, `layout.rs`, D-332
  to D-335; on since D-349, `weigh` 1; scene tests of the ladder's rungs
  play under it with `Scene::ladder`): it lists its options, lays
  out rooms and bays by wave function collapse
  (`data/content/layout.ron`), prices each in ticks of work, and marks
  the best worth for its price within the blocks to spare and the share
  of gold the dwarves vote for building (`Polity.build`); must-haves
  (beds, a stockpile, the mint) first. Walls and floors of stone are
  decor (D-333); rooms nobody uses are taken apart when blocks are short
  (mark kind 11). Bedrooms are every `bedroom...` pattern, two by two
  to an L of eleven, each worth its floor as far as the richest dwarf
  could pay (D-347). Room checks in the plan follow the floor a door
  opens onto (`room_floor`), of any shape. Walls are drawn joined
  (D-346); builders clear a wall's site first (D-348).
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