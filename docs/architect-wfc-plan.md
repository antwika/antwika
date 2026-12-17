# The architect plans by wave function collapse: implementation plan

Status: built behind the plan's `weigh` setting (D-332 to D-335);
the ladder is still the default. Written 2026-12-12 against `ff56995`
(D-322). The owner's answers (2026-12-12) are in section 12; what was
built, and where it differs from this plan, in section 13.

## 1. What changes, and why

Today the architect (`packages/games/colony/crates/plan/src/plan.rs`, `Survey::next`)
walks a fixed ladder: a well if parched, else a bed if short of beds,
else a supply, else a room for a bay, else a corridor to ore, else a way
down, and so on. The first rung that has something to do wins. Each rung
is careful (it weighs places by the maps, D-245/D-246, keeps doorways
free, D-197, keeps the floor joined), but which thing is built next is
scripted.

The new architect:

1. **Weighs options, not rungs.** Each spell of drafting it lists what
   the colony needs (demands), draws several layouts that would answer
   each one, prices every layout, and picks the best value for what the
   colony can afford.
2. **Draws layouts with wave function collapse (WFC).** Tiles are
   modules with rules for what may stand beside what. The solver fills
   a region of the colony with modules that fit together and with the
   rock, floor, built things and marks already there. Its choices are
   biased by the maps (traffic, needs, distance fields) and by ore and
   fog.
3. **Spends a budget.** The colony allocates stone blocks and coins for
   building. Every layout's cost is its blocks plus the wages for the
   work to dig, haul and build it. Nothing over budget is marked.
4. **Grows and revises.** The plan is never drawn whole and frozen. Each
   spell re-solves around what exists, adds what is worth it, and may
   withdraw, move or take apart what no longer is, at a cost that keeps
   it from flip-flopping.
5. **Plans digging too.** Rock to dig is a module like any other: dug
   for ore, for stone the budget needs, for room for planned things, and
   to see into fog.

What stays: marks as the plan's output (`Mark` kinds 0–9), the builders,
miners, stockers and taking apart that carry marks out, the maps system,
the distance fields (`maps::Fields`, kept between ticks), and the
drafting rhythm (`DRAFT_WORK`, `LOOK_EVERY`, `Plan.wants`).

## 2. Shape of the solution

```mermaid
flowchart LR
  subgraph Survey[Survey: as today, plus budget]
    ground[rock, floor, fog, ore, built, marks]
    maps[traffic + need maps, distance fields]
    books[beds, rooms, wants, coffer, blocks]
  end
  Survey --> demands[1. Demands: what is lacking, and what it is worth]
  demands --> propose[2. Proposals: WFC solves in candidate regions]
  Survey --> propose
  propose --> price[3. Price: blocks + wages, against value]
  price --> choose[4. Choose: best value within budget, with hysteresis]
  choose --> marks[Marks spawned / withdrawn / taken apart]
```

All four stages are pure functions over the `Survey`, tested on their
own. The kernel only gathers the survey (as it does now), runs them when
a spell of drafting is done, and writes the commands.

New code, all in `packages/games/colony/crates/plan/src/`:

| File | What |
| --- | --- |
| `layout/mod.rs` | Modules, sockets, the rules table, loaded from data |
| `layout/solve.rs` | The WFC solver: domains, propagation, collapse, backtracking |
| `layout/check.rs` | Global checks WFC cannot express: joined floor, stair pairs, reach |
| `architect/demand.rs` | Demands from the survey, each with a value |
| `architect/propose.rs` | Regions and anchors per demand; a solve per candidate; the diff to marks |
| `architect/price.rs` | Costs in blocks and coins; the budget |
| `architect/choose.rs` | The pick: value per cost, must-haves, hysteresis |
| `data/content/layout.ron` | Modules, sockets and patterns (data first, principle 7) |

`plan.rs` keeps the kernel, the survey and the helpers the new stages
reuse (`keeps_joined`, `joined_round`, `reached`, `busiest`'s scoring,
`left_behind`, `supplies_left`, `piles_full`, `most_wanted`).

## 3. Modules and how tiles fit together

### 3.1 The module set

A cell of the region holds exactly one module. First set, enough for
everything the plan marks today:

| Module | Means | Becomes |
| --- | --- | --- |
| `rock` | Rock left alone | nothing |
| `rock_kept` | Rock round a room, never dug (today's `kept`) | nothing |
| `dig` | Rock to dig, floor after | `DIG_MARK` |
| `floor` | Open floor, a way through | nothing |
| `corridor` | Floor on a way the plan wants kept open | `DIG_MARK` where rock |
| `wall` | A built wall | `WALL_MARK` |
| `door_n/e/s/w` | A door, opening that way into its room | `DOOR_MARK`, `what` = way |
| `doorstep` | Floor kept free outside a door (D-197) | nothing |
| `room` | A room's inner floor | `DIG_MARK` where rock |
| `bed` | A bed's place, in a room | `BED_MARK` |
| `bay_0` … `bay_8` | The nine tiles of a workshop bay, `bay_4` its middle (D-292) | `SITE_MARK` at `bay_4`, `what` = workshop number |
| `pile` | A stockpile tile | `PILE_MARK` |
| `supply` | A supply | `SUPPLY_MARK` |
| `well` | A well | `WELL_MARK` |
| `stair_down` / `stair_foot` | A stair and the tile below it | `STAIR_MARK` |
| `unknown` | Fog: may be anything once seen | only `dig` may replace it (prospecting) |

The workshop number is not a module: a bay is a bay, and which workshop
goes in it is the proposal's choice (section 5). This keeps the module
count well under 64, so a cell's domain is one `u64` bitmask.

### 3.2 Sockets

Each module has a socket on each of its four sides: `open` (walkable),
`solid` (rock or wall), `door`, `bay_h`/`bay_v` (inside a bay), `room`
(inside a room). `layout.ron` gives a compatibility table: which socket
may face which. Examples:

- `open` faces `open`, `door`, `room` only through a door.
- `bay_k` faces its eight siblings on the right sides only, so a bay is
  always whole and three by three; its outer sides are `open`, so a bay
  is walked through (D-292).
- `room` faces `room`, `bed`, `wall`, `rock_kept` or a `door`; never
  `open`. A room is thus closed but for its door.
- `door_s` has `room` above and `doorstep` below.

From the table the loader builds, per module and direction, the bitmask
of modules allowed beside it (`allowed[module][dir]: u64`). Propagation
is then OR over the neighbour's domain and AND into the cell's: no
search, no allocation.

### 3.3 Patterns

Rooms and bays are best seen as patterns stamped onto cells. Sockets
already force a bay into its 3×3; a bedroom (5×5: 3×3 inside, wall or
kept rock round it, one door) needs a little more, because local rules
cannot count beds or doors. Two tools, both in `layout.ron`:

- **Pre-collapsed anchors.** A proposal places the pattern's middle
  (`bay_4`, or a room's middle) itself; WFC fills around it.
- **Counts checked after.** A bedroom has exactly one door and one
  `bed`; checked in `layout/check.rs`, the solve rejected otherwise.

### 3.4 Between levels

A `stair_down` at `(x, y, z)` needs `stair_foot` at `(x, y, z+1)`. A
solve is on one level; the proposal pins the matching cell on the other
level (both regions solved, the second with the foot pre-collapsed).
Ways down (`Step::Open`) become proposals of this kind.

### 3.5 What the ground fixes

Before solving, each cell's domain is cut down by what is there:

| Ground | Domain |
| --- | --- |
| Built wall, door, bed, well, stair, workshop tile | Only its module |
| Already marked | Only its module (unless the proposal is a revision, section 7) |
| Rock known | `rock`, `rock_kept`, `dig`, and what `dig` makes: `room`, `corridor`, `bay_k`, `bed`, … |
| Floor known | Everything but `rock`, `rock_kept`, `dig` |
| Fog (`Known` unset, D-293) | `unknown` or `dig` |
| Air, solid, the stall's counter (D-138), border | Fixed, `solid` sockets |
| Kept rock round rooms | `rock_kept` |
| Doorways of doors built or marked | `doorstep` |

Cells outside the region are fixed to what is there, so the region's
edge fits the colony.

## 4. The solver

`layout/solve.rs`, pure, integer only (principle 4).

**Input:** a region (a rectangle on one level, at most 16×16), each
cell's domain (`u64`), each cell's weight per module (`u32`, section 6),
the rules table, the anchors to pre-collapse, and a seed.

**Loop:**

1. Propagate from the anchors and the fixed edge (a work queue of
   cells, AC-3 style).
2. Pick the cell to collapse: fewest options first; of those alike, the
   one whose weights are most lopsided (the largest weight over the
   sum, compared as cross-multiplied integers, no logarithms); ties by
   `random_u32(seed, tick, cell, stream)`.
3. Pick its module by weight: `random_u32(...) % sum`, walked over the
   weights in module order.
4. Propagate. A cell left with no option is a contradiction.

**Contradictions:** undo to the last choice (a stack of changed
domains, at most `backtracks` deep, a setting, 64 by default) and ban
the module chosen there. Past that, restart with the next `stream`, at
most `restarts` times (3). With no solution, the candidate is dropped;
another region or anchor is tried; if none solves, the demand waits.

**After:** `layout/check.rs` runs what local rules cannot: the floor
stays joined (`keeps_joined`, `joined_round`), every planned floor tile
is reached from the colony (`reached`), every door opens onto floor,
counts per pattern. A failed check counts as a contradiction and the
solve restarts.

**Determinism:** domains in `Vec<u64>` indexed by cell; modules in data
order; no hash maps; the seed is the world's lineage, the tick, the plan
entity's slot and the attempt number. Same snapshot, same plan, on every
target.

**Cost:** 256 cells × under 64 modules; propagation is bit operations.
With at most about 24 solves a spell (section 5) and a spell every
`DRAFT_WORK` ticks, it should stay far below `think`'s share of a tick.
The `profile` command checks it (phase 4).

## 5. Demands, proposals, and the choice

### 5.1 Demands

`architect/demand.rs` turns the survey into a list of demands, each with
a kind, an urgency and a value in coins over a horizon (`horizon`
ticks, a setting, two paydays by default). The demands generalise the
ladder's rungs; the existing helpers compute most of them:

| Demand | When | Value from |
| --- | --- | --- |
| Bed | `short_of_beds` | A floor for each dwarf is a must-have (section 5.5); beyond that, the mood of a bed priced as section 5.1, and the tired walk on the need map |
| Bedroom | `short_of_rooms` | Rent it would earn (`Polity.rent` × room worth) and the mood of a home |
| Workshop of number N | in `missing`; or moved, as `take_apart`/`expand` | `most_wanted`'s demand: the bids for what it makes (already coins), ×2 for what it makes, ×1 for what feeds it; idle trades (`idle_wants`) |
| The mint, then the smelter | coffer empty (D-172) | Wages that cannot be paid: the work of every dwarf at stake |
| Supply below | needs remembered below (`needs_below`) | The walk it spares the needs, as `supply()` weighs it |
| Well | `parched` | Clean water (D-322): drinking at nature's pools' mood cost |
| Stockpile, or nine tiles more | none on the plan's level, or `piles_full` | Loads lying about; the haul it spares |
| Second stair | heavy crossings between levels (D-276) | Walk spared, as `second_stair` weighs it |
| Ore | known ore on levels reached | The ore's worth (kinds' `worth`) less the walk to it |
| Stone | the blocks chosen proposals lack | The blocks it yields, priced as section 5.4 |
| Prospect | fog next to what is known, no ore known | The expected ore of the strata there (`strata.ron`), discounted |
| Way down | ore on a level not reached | The ore there, less the stair |

Walk is turned into coins by the **wage rate**: the coins the treasury
paid at the last payday over the ticks worked (`treasury::wages_pool`,
the worked ticks in the books). A tick of walk spared is a tick of work
the colony pays for anyway.

**Mood is priced by the work it brings.** A dwarf's `work` drive is
scaled by its mood (`mood_scale` in `data/minds/dwarf.ron`: half as
strong at the worst mood, half as strong again at the best). So a lift
in mood is worth the extra work it buys:

```
value of a mood lift = dwarves lifted × mood points × (wage rate × work ticks over the horizon) / 2000
```

Here 2000 is the mood range that moves the drive from ×0.5 to ×1.5.
This price comes from the game's own rules, not a number to guess, and
it follows them if `mood_scale` changes. `mood_worth` (a setting, 1000
thousandths by default) scales it, for tuning. It is not the only
lever: needs whose lack harms more than mood are must-haves (section
5.5).

### 5.2 Proposals

`architect/propose.rs`, per demand among the top few by urgency × value
(`demands_per_spell`, 4):

1. **Anchors:** the best few places for the demand's middle (`anchors`,
   3), by its field. A workshop: the busiest bay middles, scored by
   `busiest`'s formula (walk spared by the traffic, less the fetch of
   its blocks). A supply: the need map's peaks. A bedroom: rock near the
   miners at work (D-229), or near the beds, away from the busiest
   tiles. Ore: the nearest known ore. A prospect: the fog's edge.
2. **Region:** a rectangle round the anchor reaching back to known
   floor, at most 16×16, so the solve can lay the way there.
3. **Solve** (section 4) with the anchor pre-collapsed, two seeds each
   (`seeds`, 2): at most 4 × 3 × 2 = 24 solves a spell.
4. **Diff:** the solved region against the colony gives the proposal:
   marks to add, marks to withdraw, things to take apart.

Every solution is different because the weights (section 6) and the
seed differ: the architect gets real alternatives, not one answer.

### 5.3 Prices

`architect/price.rs`. A proposal costs:

- **Blocks:** what its walls, doors, beds, wells, stairs and bays take
  (`builds.ron`, `workshops.ron`, the blueprints), priced at the block
  price (below).
- **Labour:** ticks to dig each rock tile (by its stratum's hardness),
  to haul each block from the mason's bench (its distance field), and
  to build; times the wage rate.
- **Revision:** for each mark withdrawn, the work already done on it;
  for each thing taken apart, the work to take it apart and what is
  lost (section 7).

The **block price** is the cheaper of two ways to get a block: the
mason's labour for one, plus the stone, times the wage rate; or what the
trader asks for one. Blocks get a `worth` in `kinds.ron` (the owner's
answer), so the trader buys and sells them. With coins set aside but no
blocks in the store, a proposal may count bought blocks, and the plan
asks the trader for them (the architect's purchase is a new errand
for whoever holds the budget, paid from `Works.coins`).

### 5.4 The budget

A new component `Works` on the plan entity (schema `works.ron`):

| Field | Meaning |
| --- | --- |
| `coins` | Coins set aside for building wages since the last payday |
| `blocks` | Blocks set aside (in the mason's store and loose on the plan's level) |
| `committed_coins`, `committed_blocks` | What marks not yet done are expected to cost |
| `spent` | Coins spent on building, for the scorecard |

At each payday, the society system (the treasury's writer) sets aside a
share of the free gold for building: `Polity.build`, voted like the
reserve (each dwarf's wish, the middle taken; the owner's answer). Until
the vote lands (phase 5), a setting `build_share` stands in for it.
How a dwarf wishes: more the more it lacks (no room, a far workshop for
its trade), less the more thrifty its temper and the more it lives on
its wages. Builders' and miners'
wages for plan work then come out of it. `blocks` is counted as the
survey counts them today (`blocks`, less a stair's while rock lies
below, D-150), and `spare`/`promised` (D-223) become `blocks −
committed_blocks`.

A proposal is affordable while its cost fits in what is set aside less
what is committed. Marking it commits its cost; marks done, or
withdrawn, release theirs.

### 5.5 The choice

`architect/choose.rs`, each spell:

1. **Must-haves first.** A small, fixed list of needs whose lack does
   more than lower mood takes the cheapest proposal that answers it, if
   affordable: a bed for each dwarf (sleep, `rest`), water on a level
   with dwarves but none (thirst, `health`), the mint when wages cannot
   be paid. Only the floor of each: one bed a dwarf, not a bedroom; one
   source of water, not a clean one. All the rest, a home, a clean well,
   a better place, competes by value, mood priced as in section 5.1.
2. **Then by value per cost:** the proposal with the most `(value −
   cost) × 1000 / cost` that fits the budget, greedily, until the budget
   or `marks_per_spell` (one proposal, as today, at first) is reached.
3. **Short of blocks:** if the best proposal is unaffordable for lack
   of blocks, the stone demand gets its value (the blocks it would
   unlock), so the plan digs for stone instead of waiting.
4. **Nothing worth it:** no proposal with value above cost means
   `Step` rests, `Plan.wants` false, and the architect does other work.

`Plan.wants` (the cheap look every `LOOK_EVERY` ticks) becomes: is there
a demand with value above the cheapest possible cost that fits the
budget. No solving on the cheap look, as `scoring: false` today.

## 6. The maps as weights

Each cell's weight per module comes from the survey; all integers, a
base weight from `layout.ron` times a factor, saturating:

| Input | Raises | Lowers |
| --- | --- | --- |
| Traffic (`Footfall.steps`) | `corridor`, `floor`, `bay_k` near it | `room`, `bed`, `wall` on it (no wall across a path) |
| Need map (`thirst`, `hunger`, `tired` and walks) | `supply` (thirst, hunger), `bed`/`room` (tired) | |
| Distance fields (`maps::Fields`) | modules whose place is far from its kind now (a `well` far from water) | the same near one |
| Ore (`Lode`, known) | `dig` on and towards it | `rock_kept` |
| Fog edge | `dig` towards it (prospecting) | |
| The mason's bench | modules taking blocks near it | |
| The stall, the doorways | | everything but `floor`/`doorstep` |

The factors and base weights are settings, so a playtest can tune them
without code. The viewer's `heat [Z]` gains an overlay of the last
spell's chosen layout and its runner-up, for seeing what the architect
weighed (phase 7).

## 7. Growing and revising

The plan is the marks plus what is built; nothing else is kept. Each
spell re-solves round them. This keeps principle 5 (state in components
only): no hidden layout in the kernel.

- **Growth:** new proposals fit round what exists, because built
  things and marks are fixed cells.
- **Withdrawal:** an unbuilt mark whose demand is gone (today's
  `left_behind`, `supplies_left`) is a revision proposal with a negative
  value for keeping it. These two helpers become demand-side checks:
  "is this mark still worth its remaining cost".
- **Moving:** a workshop far from where the dwarves walk (today's
  `take_apart`/`expand`, D-296) becomes a proposal of two parts: a new
  bay where the traffic is and an `APART_MARK` on the old one, priced
  as building the new plus taking apart the old, valued by the walk
  spared.
- **Removal of other built things** (a wall cutting a path, a room
  left behind): `APART_MARK` extended to walls, doors, beds and whole
  rooms (the owner's answer). `apart.rs` and the `apart.ron` recipes
  already take things apart; this needs a `what` for each build kind,
  or a second field on the mark. A room taken apart must have no tenant
  or owner living in it: its `Lease` ends first, and its owner is paid
  its worth from `Works.coins` (property per memory
  `colony-property-design`); priced into the proposal.
- **Hysteresis:** a revision is taken only if its value beats keeping
  things as they are by `stay` (a setting, a share of the cost, say
  half). Each mark records when it was made; a mark younger than
  `settle` ticks is not revised. This stops the plan moving a workshop
  back and forth as the traffic map fades and refills.
- **Grouping:** marks of one proposal share a group, so a bedroom is
  withdrawn whole, never half. `Mark` gets a version 2 with `group: u32`
  (the plan's solve counter) and `made: u32` (the tick, in units of
  `LOOK_EVERY`).

## 8. Dig sites

Digging is part of the layout, not a separate rung:

- **Rock dug for a planned thing:** every `room`, `corridor`, `bay_k`
  or `bed` on rock is a `DIG_MARK`, priced as labour.
- **Ore:** the ore demand's anchor is known ore; WFC lays a corridor of
  `dig` cells from the colony's floor to it and along the vein, as
  `corridor()` does now, valued by the ore's worth.
- **Stone:** with blocks short, a room-shaped dig by the deepest
  stair's foot (as D-150 today), valued by its blocks.
- **Prospecting:** into fog, `unknown` cells may become `dig`; the
  value is the strata's expected ore, so the plan prospects where the
  strata promise most, not just anywhere.
- **Keeping dug rock busy:** `DIG_LOW` (12) stays as a pace: the plan
  proposes no new digging while that much is marked, so miners are not
  flooded; a planned room still comes before another corridor (D-306)
  through its higher value, not a rule.
- **No digging next to marked rock for ways down (D-269), round rooms
  (`rock_kept`), or under the stall:** fixed in the domains.

## 9. State and schemas

| Change | Why |
| --- | --- |
| `Mark` v2: `group`, `made` | Withdraw whole proposals; hysteresis |
| `Plan` v2: `solves` (counter, the seed's stream) | Distinct seeds per spell |
| `Works` (new) on the plan entity | The budget, section 5.4 |
| `Polity` v3: `build` | The voted share for building |
| Kinds: `stone-block` gets a `worth` | The trader buys and sells blocks |
| Settings of the `plan` system | `planner` (`"ladder"` or `"wfc"`), weights, `horizon`, `stay`, `settle`, `backtracks`, `restarts`, `anchors`, `seeds`, `mood_worth`; `build_share` until the vote |

Schema bumps need the usual migration of old snapshots (version fields,
defaults of zero). `scripts/worlds.py` gives the plan entity its
`Works`.

## 10. Phases

Each phase is one or more decisions in `docs/decisions.md`, its scene
tests, and, from phase 4, a two-hour replay scored over three seeds
(runs split widely on small changes, so one seed is weak evidence).

**Phase 0: the baseline.** Add the `planner` setting, `"ladder"` by
default, so both architects run from the same build and are compared on
the same seeds. Score three seeds with the ladder; note tiles, workshops,
rooms, mood, wages and the plan's share of a tick.

**Phase 1: modules and the solver.** `layout.ron`, the loader, the
rules table, `solve.rs` and `check.rs`, pure. Unit tests: a bay comes
out whole; a bedroom is closed but for one door; a door's step stays
floor; a fixed edge is respected; a contradiction backtracks; the same
seed gives the same layout; an unsolvable region gives none. A property
test over random small regions: every solution satisfies every rule.

**Phase 2: demands and prices.** `demand.rs` and `price.rs`, pure,
reusing `most_wanted`, `idle_wants`, `needs_below`, `piles_full`, the
fields. Unit tests per demand, and that walk spared converts by the wage
rate.

**Phase 3: proposals and the choice.** `propose.rs` and `choose.rs`.
The acceptance tests are the existing `plan.rs` tests (the bed by the
first bed, the well by the table once it has the blocks, the site where
it spares the most walk, the bedroom below where the miners work, rooms
before corridors, and the rest), run against the new architect: each
still holds, or is changed on purpose with a decision saying why.
New: given a budget too small, nothing is marked; given two demands,
the better value per cost is chosen; given no blocks, stone is dug.

**Phase 4: wiring.** `Survey::next` calls the new stages when
`planner` is `"wfc"`; `Works` added; the budget counted from the store
and the `build_share` setting standing in for the vote. Scene tests in
`apps/cli/tests/games/scenes/plan.rs` with both planners. Replay three
seeds; compare with phase 0. `profile` the plan's share.

**Phase 5: the budget in the treasury.** The society system sets aside
the share at payday; plan work paid from it; `Polity.build` voted.
Blocks given a `worth`; the trader buys and sells them; the plan buys
blocks with set-aside coins when that is cheaper than the mason's work.
Scenes: an empty coffer stops new marks but the must-haves; a full one
builds faster; dwarves who lack rooms vote a bigger share; with coins
and no blocks, blocks are bought.

**Phase 6: revisions.** `Mark` v2, groups, hysteresis, moves and
removals, `APART_MARK` for walls, doors, beds and rooms. Scenes: a workshop
moves once to where the dwarves walk, and does not move back as the
traffic fades; a bedroom the miners left is withdrawn whole.

**Phase 7: dig sites and prospecting by strata, and the viewer
overlay.** Scenes: the plan prospects towards the stratum with ore;
digs stone when blocks are short; a corridor to ore goes round rooms.

**Phase 8: the ladder retired.** Once three seeds score at least as
well on the scorecard for two iterations running, `"wfc"` becomes the
default and the ladder is removed, with the tests that were only its.

## 11. Risks

- **Plans that look random.** WFC with weak weights scatters things.
  The anchors keep each proposal centred on what it is for; the weights
  from the maps are the main lever. The overlay (phase 7) shows what
  went wrong.
- **Global rules local WFC cannot keep** (joined floor, reach): handled
  by checks after the solve and restarts; if restarts are often needed,
  add the joined check to propagation (a cell that would cut the floor
  loses `wall`/`rock`).
- **Thrashing:** the hysteresis (`stay`, `settle`) and grouping are
  there for it; a scene test watches for it.
- **The value model drifts from play:** all weights in settings, and
  each colony iteration may tune them like any other rule.
- **Speed:** capped solves and regions; the cheap look never solves.

## 12. The owner's answers (2026-12-12)

1. **The building share is voted** by the dwarves, like the reserve
   (`Polity.build`, sections 5.4 and 9; phase 5).
2. **Blocks get a `worth`**, and can be bought from the trader when
   that is cheaper than the mason's work (section 5.3; phase 5).
3. **The architect may take apart walls, doors, beds and rooms**, not
   only workshops (section 7; phase 6).
4. **Mood, suggested (owner undecided):** priced by the extra work a
   better mood brings through `mood_scale` (section 5.1), with a short
   list of must-haves for needs whose lack does more than lower mood
   (section 5.5). If the owner prefers otherwise, only those two
   sections change.

## 13. As built (2026-12-12)

- **Where it lives:** `src/layout.rs` (the solver), `src/plan/architect.rs`
  (options, prices, budget, choice), `data/content/layout.ron` (tiles,
  sockets, patterns), compiled by `build.rs`. Not the `layout/` and
  `architect/` folders of section 2: one file each was enough.
- **The solver is whole, not capped:** a full backtracking search over
  the region (at most its cells deep), so no `backtracks` or `restarts`
  settings. The reach rule runs inside the solve (rock round a layout is
  dug only beside floor the colony reaches), so few solutions are let go
  after.
- **What WFC lays out:** bedrooms and workshops' bays. Corridors, ways
  down, supplies, wells, stairs and stockpiles stay the plan's own
  searches, as options with a worth: a shortest path keeps a corridor
  joined, which local tile rules cannot promise.
- **Candidate places** are ranked by the least their tiles could cost,
  then by nearness, and solved until `anchors` of them fit.
- **No `Works` component:** the budget is worked out each look, from the
  coffer, the voted share (`Polity.build`, D-334) and the wage, less the
  price of the marks not yet done. Nothing new is kept between ticks.
- **No `Mark` v2 (groups, ages):** revisions so far are the ladder's
  withdrawals and moves, and taking apart idle rooms (D-335). Hysteresis
  comes from prices: taking a thing apart costs its work, and gives back
  only its blocks.
- **Walls and floors** (D-333, the owner's addition): built walls may
  stand on rock, rooms' floors may be laid with stone; both are decor,
  and the architect weighs their look.
- **Durable worth over a term:** what a layout brings again and again
  (a home's mood, walk spared) counts over `horizon`, a term (18,000
  ticks); ore counts once. Over two paydays a home never beat a corridor
  to ore.
- **A layout's own stone:** each rock tile it digs leaves a stone, a
  block it does not lack; without that, dug bedrooms waited for blocks
  and the first room came after half an hour of play.
- **First comparison (one seed, tick 54,000):** against the ladder, the
  first room as early (by tick 9,000), mood far higher (974 against
  472), as many workshops and wages, but 2 rooms against 6 and less
  dug (188 tiles against 261). Rooms stall, likely on the budget while
  the coffer is near empty: the next thing to look at.
- **Looks slowly:** every `look_every` ticks (600 while weighing), as the
  owner asked: the plan grows over the colony's life.
- **Not yet:** buying blocks from the trader (needs an errand for the
  treasurer); taking apart owned or rented rooms (needs paying the
  owner); the viewer overlay of the architect's options.
