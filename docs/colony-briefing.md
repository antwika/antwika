# Colony briefing

What a colony iteration reads first: the colony as it stands, the last
scored run, and where things live. One page; each iteration updates it.
The full history is in `docs/decisions.md` and `docs/colony-scorecard.md`.

## The last scored run

- **Run:** "Iteration 175 (a tile several head for is the first's)",
  D-449 to D-451, on seeds 1 to 3 to one hour (`n1` to `n3`; baseline
  `h1` to `h3`, iteration 174's).
- **To 108,000 ticks:** mean mood over the run 857/789/798 (base
  825/798/774), lowest on average 452/-81/183 (220/101/75), tiles mined
  1,305/1,496/1,392, rooms 19/26/30; seed 2 lost a dwarf (a cask carrier
  frozen a step from a deep pool, open problem 1).
- **What iterations 170 to 175 changed:** the architect drafts with its
  role's bonus and `draft_eager` more (D-444, D-446); blood and clutter
  seen every eighth tick (D-445); a raw mushroom's harm below a cut
  (D-448); a tile several dwarves head for is the first's by slot
  (D-449): read as neither's, the crowd changed task every few ticks;
  which loads are asked for, once a tick (D-450): a busy colony played
  at 4 ticks a second. Not taken: lamps of three times the fuel (D-447),
  the architect weighing every fourth tick and rock marked to keep miners
  busy (D-451). The viewer's `fields COMPONENT` shows a component by its
  field names.
- **Lamp oil** (D-454): lampnuts pressed into jars at the millstone or
  the apothecary, poured into barrels on a stockpile; lamps refilled at a
  barrel or a torch; oil cans hauled from a barrel to a torch burnt half
  down; lampnuts sown on the surface grow into lampnut bushes. Oil is
  still scarce: the dwarves eat most lampnuts, and torches mostly burn
  logs.
- **A thousand dwarves** play at some 90 ticks a second (D-452): make a
  crowd with `python3 scripts/worlds.py crowd 1000 FILE` and measure it
  with `CROWD=FILE TICKS=1800 cargo test --release -p antwika-cli --test
  games a_crowd_from_a_file -- --ignored --nocapture` (each system's ms a
  tick, and a checksum: a speed-up must leave it unchanged).
- **A one-hour run takes some 20 to 25 minutes** with three side by
  side: judge iterations to one hour (`replay.sh DIR - 108000`).
- **The mood ebbs a point every eight ticks** (`ebb_every`): a drain
  slower than that, the dark's every ten, never shows.
- **One thing a tile** (D-405): `space.rs` is what stands where; every
  system that builds asks it, and the viewer's `overlaps` (and the
  four-seed test) list any two things on one tile. **One crafter a
  workshop** (D-406), and another workshop of a number all of whose are
  busy (D-407, `busy_share`; `workshops` in the viewer shows each one's
  ticks worked).
- **Dwarves say what is news to those who hear it** (D-408), one thing at
  a time, when the urge comes (D-409): `talk`, a new trait of the
  Temper, scales the urge and the want of company; `talk` in the viewer
  counts the bubbles.
- **Needs run at a third of the pace** (D-401): `sweat_slow`, `burn_slow`,
  `wear_every`, `toil_every` 3 and `lonely_every` 12.
- **Tuning is data** (D-390): every weight is a setting in
  `data/tuning.ron` or the composition, the minds' weights by name;
  `sweep.sh` tries settings live from a snapshot. A change to the minds
  needs runs from tick 0: snapshots carry the minds.
- **Runs split early on small changes:** the same rules gave 491 to 955
  tiles over three seeds. One run's number moving is weak evidence.
- **Pace:** 15 ticks a second (D-290): the scored run is 216,000 ticks.

## Open problems (the scorecard's latest Next)

0. A cask carrier froze a step from a deep pool and died of thirst
   (seed 2 of iteration 175, Brakk at 6,5 L16 from the 93,000th tick,
   `n2/t81000.snap`): its walker never moves, and holding the cask it
   never turns to drink. The pool counts as reachable.
1. Seed 1 cooks nothing: no hearth is ever built (every food worth a
   coin, no want names a roast). Two ways to one, dearer dishes (D-396)
   and cooked food's mood (D-398), built it but cost every seed its mood:
   what a colony builds first, and why it matters so, comes first.
2. Deep dwarves die on seed 1 when the colony digs deeper (D-395's half,
   not taken, twice): starving on mushrooms far from food, hands failing.
3. An idle dwarf takes the least bad of its errands, worth less than
   nothing (drinking full); a rest of its own (D-400, not taken).
4. The treasurer carries wages as coins: those deep get theirs seldom
   (a store's food is paid from the account since D-392).
5. A thing a thief gives back is set down where it stands, not carried to
   its owner (D-394).
6. Caves: the plan knows none; exploring weighs ore found (D-368, D-395).

- **What changed in iterations 144 to 158:** a store's food paid from
  the account (D-392); a worn-out pick ranks below one that lasts (D-393);
  a thief convicted gives the thing back and pays the fine, by the
  owner's choice (D-394); unseen rock worth the ore found so far (D-395);
  walled in below, nothing above is a climb away (D-397); bad water harms
  only one who drinks it (D-399). Not taken: D-396, D-398, D-400, and
  D-395's half.
- **Mind changes need whole runs:** a snapshot carries the minds it was
  saved with, and a rule's new operation moves every later slot, so runs
  part from the start; judge by three seeds.

- **Recipes' demonstrations** (D-376): `scenes::recipes` plays every
  recipe in a scene of its own (a minute); a recipe never made shows
  there first. A dwarf with no pick, of any trade, or whose pick is gone
  from where it saw it, asks for a pick first; what the rock leaves
  counts as had in the steps to a thing (D-379 to D-381). A spare pick
  is put away in its owner's chest (D-382). A dwarf shut in from water
  and the stairs has its way out marked, and puts down what weighs it
  but its pick (D-385, D-386); none unwinds with nothing to unwind
  (D-387). A craft is worth the trader's offer or the most bid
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

- The colony is in crates under `packages/games/colony/crates/` (D-431):
  `core/src` holds what every system shares, each module's helpers, and
  the other crates only kernels. `tasks/src/tasks.rs`: `think` and
  `tasks`, the minds (large); `core/src/tasks/choice.rs` how a choice is
  weighed; `core/src/tasks/supply.rs` supplies; `core/src/tasks/ground.rs`
  the ground a mind sees.
- `plan/src/plan.rs` the plan and `plan/src/plan/architect.rs`;
  `craft/`, `mood/`, `body/`, `land/`, `society/` the other kernels, each
  over its module of the same name in `core/src` (`craft.rs`, `apart.rs`,
  `dig.rs`, `wear.rs`, `slip.rs`; `society/` property, treasury, votes,
  housing, heirs).
- `packages/games/common/systems/src/`: shared `water`, `walk`,
  `health`, `rest`, `energy`, `perceive`, `hear`.
- Data: `data/content` (kinds, recipes, workshops, builds, strata),
  `data/minds`, `data/creatures`; settings in `compositions/colony.ron`.
- Tests: scenes in `scripts/scenes/*.ron`, scene tests in
  `apps/cli/tests/games/scenes/`.
- The viewer: `apps/cli/examples/look.rs`, driven by the skill's
  scripts.