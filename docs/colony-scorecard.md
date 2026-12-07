# Colony scorecard

How a run of the colony is scored, and the runs scored so far. Each
iteration of the `colony-iteration` skill plays the colony from its world
file (`packages/games/colony/data/world.ron`, seed 1) for two in-game
hours, 216000 ticks, and scores it with the look viewer's `score`
command (`apps/cli/examples/look.rs`).

## Metrics

Each is computed by `score` exactly as stated.

- **population:** dwarves alive, and dead (every body with a mind that
  is a dwarf, alive or not); newcomers, the dwarves there are beyond
  those at tick 0, come or born (added in iteration 2); and children,
  the living with a Youth.
- **tools** (added in iteration 2, D-180): the living that carry a
  pick, any kind that digs, in hand, belt or pack, worn or not; and
  (added in iteration 7, D-201) the picks sharpened with coal and the
  things mended with a bar, each a job a dwarf finished at a recipe that
  mends, as the viewer sees every ten ticks of a `go`. Since iteration 9
  (D-209) a sharpening is a job whose second making is a stone (D-203);
  before, only coal counted, so iteration 8's "2 things mended" were
  probably sharpenings. Since iteration 10 (D-214), also the living that
  carry a waterskin, in hand, belt or pack: a dwarf without one drinks
  only at pools.
- **wellbeing:** the mean of the living dwarves' moods, and the lowest
  (−1000 to 1000); and the lonely, the living whose company has run
  down below a tenth of its most, past hardship (added in iteration 6,
  D-196).
- **economy:**
  - coins in the world (every coin stack's count, wherever it lies);
  - coins in the colony's coffer;
  - wages paid: the coins the treasury credited as wages at its paydays,
    all told (added in iteration 3, D-186, the `Polity`'s `wages`);
  - coins traded: the coins one dwarf paid another, a price, rent or a
    deal, all told (added in iteration 3, D-186, the `Polity`'s
    `traded`).
- **growth:**
  - tiles mined (the colony's count);
  - the deepest level any dwarf stood on after a `go` step;
  - workshops built;
  - rooms (floor walled in with a door, D-168);
  - homes (rooms with a tenant or an owner);
  - doors and walls built (added in iteration 4, D-191: a room begun
    shows here before it is whole).
- **flow** (added in iteration 1, D-175): resources that should move and
  may not.
  - stone blocks in workshop stores, and in dwarves' packs;
  - the largest stack of one kind (not coins) one dwarf carries, a sign
    of things made without end;
  - the largest pile of one kind in one dwarf's chests, those lying loose
    that it owns (added in iteration 4, D-189);
  - keys, and of them those that open nothing (added in iteration 4,
    iteration 3's Next #3), and of those the brass keys made at the
    anvil that no lock was cut for (added in iteration 5, D-194);
  - plain stone lying loose, of which a stone pick or a block is made
    (added in iteration 5, D-193).
- **technology:** kinds made by some recipe that exist now.
- **beauty:** decor lying loose, and things worn by the living (not
  packs or belts).
- **order:** thefts known, and convictions.
- **spills** (added for D-216 to D-220): the puddles lying on the floor
  and the water in them, every entity with a `Puddle`; the living with
  wet feet, water in the boots they wear (a `Sole`) or on their bare
  feet (a `Film`); and the slips on wet floor seen this session, each a
  chronicle note of a slip, counted as the viewer sees every ten ticks
  of a `go`, and the harm they did, all told. `score` prints this line
  first.

What is missing: time spent in hardship. Add it when a run shows it
matters.

## Runs

| Run | Date | Decisions | Alive / dead | Mood mean / lowest | Coins / coffer | Tiles / deepest | Workshops / rooms / homes | Blocks stored / carried; largest pile | Kinds made | Decor / worn | Thefts / convictions |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Iteration 1, before | 2026-12-07 | to D-174 | 7 / 0 | 793 / 539 | 83 / 3 | 565 / 7 | 7 / 0 / 0 | not measured; 150 wooden-peg (one dwarf) | 22 | 11 / 0 | 2 / 2 |
| Iteration 1, after | 2026-12-07 | to D-179 | 8 / 0 | 323 / −309 | 98 / 1 | 678 / 7 | 13 / 0 / 0 | 1 / 2; 20 iron-nails | 23 | 3 / 0 | 2 / 2 |
| Iteration 2, after | 2026-12-07 | to D-184 | 8 / 0 | 631 / −500 | 95 / 3 | 532 / 9 | 11 / 0 / 0 | 0 / 1; 139 wooden-peg | 23 | 8 / 0 | 0 / 0 |
| Iteration 3, after | 2026-12-07 | to D-188 | 8 / 0 | 740 / 308 | 113 / 2 | 423 / 7 | 13 / 0 / 0 | 1 / 0; 4 timber-plank | 29 | 13 / 0 | 2 / 2 |
| Iteration 4, after | 2026-12-07 | to D-191 | 8 / 0 | 558 / −497 | 113 / 1 | 400 / 6 | 12 / 0 / 0 | 0 / 0; 6 brass-spring | 31 | 13 / 0 | 5 / 5 |
| Iteration 5, after | 2026-12-07 | to D-194 | 7 / 0 | 238 / −500 | 89 / 0 | 392 / 8 | 13 / 4 / 4 | 18 / 2; 20 iron-nails | 27 | 9 / 0 | 2 / 1 |
| Iteration 6, after | 2026-12-07 | to D-197 | 8 / 0 | 669 / 454 | 113 / 1 | 446 / 9 | 11 / 3 / 3 | 23 / 2; 20 iron-nails | 31 | 13 / 0 | 3 / 3 |
| Iteration 7, after | 2026-12-07 | to D-201 | 8 / 0 | 587 / 3 | 134 / 2 | 592 / 11 | 21 / 6 / 6 | 3 / 0; 20 iron-nails | 45 | 17 / 0 | 5 / 3 |
| Iteration 8, after | 2026-12-07 | to D-204 | 7 / 0 | 621 / −403 | 71 / 2 | 343 / 11 | 21 / 0 / 0 | 0 / 0; 6 brass-spring | 48 | 16 / 0 | 0 / 0 |
| Iteration 9, after | 2026-12-07 | to D-210 | 8 / 0 | 360 / 78 | 95 / 0 | 478 / 25 | 16 / 3 / 3 | 0 / 0; 3 limestone | 41 | 16 / 0 | 0 / 0 |
| Iteration 10, after | 2026-12-07 | to D-215 | 8 / 0 | 734 / −66 | 68 / 3 | 301 / 14 | 22 / 0 / 0 | 2 / 0; 4 soapstone-whorl | 42 | 12 / 0 | 4 / 3 |

Iteration 1, compared:

- **Better.** Pegs no longer pile up. Workshops nearly doubled, since
  idle trades now ask for theirs (D-178). There is more digging, and two
  migrants came.
- **Worse.** Mood fell. The lowest, Helvi at −309, was a miner with no
  pick: it wanted one for 21 coins, carried 28, and no one made or sold
  one. Decor fell as blocks went into workshops.
- **Unchanged.** There are still no rooms. Blocks remain scarce (three
  in the whole colony), now spent on the extra workshops.
- **Mid-iteration runs.** Two dwarves died in the iteration's own
  re-runs (D-179). The fixes held: no deaths in the final run.

**Next** (for iteration 2):

1. A miner whose pick wore through or was lost can't get another. The
   colony must be able to make or sell picks from what it has.
2. Still no rooms: the few stone blocks go into workshops first.
3. Decor fell from 11 to 3.
4. The score doesn't count arrivals, births, wages paid or trades.

Iteration 2 began from the same world and code as iteration 1's last
run, and its first run scored exactly that row. Its final run, with
every fix in (D-180 to D-184), also showed 3 newcomers, 1 child, and 1
of the living carrying a pick (the last migrant's own). Compared:

- **Better.** Mood rose from 323 to 631. Decor rose from 3 to 8. A child
  was born. No deaths, though three dwarves died in the iteration's own
  re-runs, each from a fault now fixed (D-181, D-184). Pickless miners
  now ask for a copper pick the colony can make (D-180), where before
  they asked for the architect's own steel pick. Coal now comes up from
  below (D-182).
- **Worse.** Fewer tiles were mined (532, from 678) and fewer workshops
  built (11, from 13), as every founder's pick wore through and none was
  replaced. One dwarf was at −500. Pegs piled up again: 139 and 125 in
  two packs (D-183 stopped one cause only).
- **Unchanged.** Still no rooms and no homes, and almost no stone blocks.
  The coffer still stays near empty.

**Next** (for iteration 3):

1. Still no pick made in two hours. The want is now for a copper pick,
   and coal reaches the surface, but no copper bar was ever there at the
   end: find where the copper ore and bars go (the mint takes the bars
   first, D-172?) and why the smith never works the pick.
2. Wooden pegs pile up in packs, over a hundred to a dwarf, after
   D-175 and D-183. Find what else makes or gathers them.
3. Still no rooms: stone blocks stay scarce (Next #2 of iteration 1).
   Stones lie loose on deep levels; with D-182 they come up only after
   the loads work wants.
4. A buyer paid up is held to a deal while its seller is on its level,
   even when the seller is busy with something else (D-179, D-184).
5. Wages paid and trades made are still not counted by `score`.

Iteration 3 began from iteration 2's last code; its first run was cut
short at 95 minutes (the viewer was stopped by another session's
`quit`, which killed every viewer; `ask.sh` now stops only its own), and
matched iteration 2's run as far as it went. Its final run, with every
fix in (D-185 to D-188), also showed 3 newcomers, 1 child, 1 of the
living carrying a pick, 73 coins paid in wages and 72 traded (neither
counted before). Compared with iteration 2:

- **Better.** No dwarf's mood went below 308 (from −500), and the mean
  rose to 740. Pegs no longer pile up: the largest pile any dwarf
  carries is 4 planks (from 139 pegs, D-185). The mint was built by the
  twentieth minute and ran: 113 coins in the world (from 95), and wages
  were paid. Workshops rose from 11 to 13, kinds made from 23 to 29,
  decor from 8 to 13. No deaths, though two dwarves died in the
  iteration's own second run, each a paid-up buyer whose full pack the
  ware could not go into (D-187).
- **Worse.** Fewer tiles mined (423, from 532) and two levels less deep
  (7, from 9): the manager turned most miners to other trades once the
  workshops were up, and a miner with a full pack now climbs up to
  empty it (D-188). Two thefts, both convicted.
- **Unchanged.** Still no pick made in two hours: every copper bar
  smelted went to the mint, which takes them while the coffer holds
  fewer than sixty, and the coffer is always nearly empty as wages pay
  it out. Still no rooms: room outlines are marked, but blocks lie loose
  in ones and twos on the first level and below, and the mason's store
  holds one.

**Next** (for iteration 4):

1. No pick is made: the mint takes every copper bar while the coffer is
   below sixty, and wages keep it there. Weigh a pick asked for aloud
   (D-142) against minting, or let the coffer's want of coins be what
   the dwarves would vote for, not a fixed sixty (`most`).
2. Still no rooms. Stone blocks lie loose in ones and twos on the first
   level and below; the builders and the plan count only those on the
   first level and in the mason's store (D-173). Find why the room walls
   marked are never built with them.
3. Keys pile up: each new treasurer gets a coffer key cut into its pack,
   full or not, and the old keys, which open nothing, stay where they
   are (four plain keys and a dozen brass keys in the final run).
4. Things made for oneself pile up in chests: Masa kept fourteen wooden
   hafts in its chest. The batch rules (D-175, D-183) count only what is
   carried, not what was put away (D-167).
5. Mining fell with the miners: the manager (D-152) left one miner of
   eight by the end. Check that the colony's calls still ask for miners
   while rock is marked to dig.

Iteration 4 began from iteration 3's last code; its first run scored
exactly iteration 3's final row, as the colony is deterministic. Its
final run, with every fix in (D-189 to D-191), also showed 3 newcomers,
1 child, 1 of the living carrying a pick, 70 coins paid in wages and 74
traded, 0 doors and 0 walls built, 4 brass keys the largest pile kept in
one dwarf's chests (14 wooden hafts before), and 23 keys, 22 of them
opening nothing (all new measures). Compared with iteration 3:

- **Better.** Things made for oneself no longer pile up in chests: a
  dwarf keeps the haft it would make a pick of, and counts what it put
  away (D-189). Kinds made rose from 29 to 31. A door is now built
  whichever way its room lies; before, only a door facing up ever had
  blocks counted for it, which is why no room was ever made (D-191).
  Copper bars asked for aloud are no longer minted (D-190).
- **Worse.** Mood fell (mean 558, from 740), and Odelia, a manager sent
  mining five levels down, ended at −497. Slightly fewer tiles (400, from
  423) and a level less deep. Five thefts, all convicted.
- **Unchanged.** Still no pick made in two hours, and still no room:
  there is no plain stone left anywhere by the end, and no blocks. Every
  founder's pick wears through in the first fifteen minutes (a plain
  pick lasts 1,200 ticks of work, some 27 tiles), every miner then digs
  by hand at 30 hundredths and asks aloud for a copper pick, and copper
  bars never come three at a time. A stone pick (a haft and two plain
  stones) is never made because no plain stone is left lying: one tile of
  rock in four leaves a stone, four in ten of them plain, and the mason
  squares each into a block for the next workshop. In the iteration's
  second run, before D-191, mining stopped altogether at ninety minutes:
  the plan marked walled bedrooms it had no blocks for and no rock to dig.
- **Tried and not kept.** Every tile of rock leaving its stone
  (`stone_odds` 1) broke eleven scene tests tuned to one in four; it was
  put back for the next iteration to weigh with the scenes.

**Next** (for iteration 5):

1. No pick is made, so mining crawls by hand from the fifteenth minute.
   Weigh, with the scenes: how many tiles a pick lasts against what one
   costs (a copper pick of three bars digs some twenty tiles); a stone
   yield that keeps the strata's promise that blocks never run short
   (`stone_odds`, D-150); a stone pick of any stone, not only plain.
2. Still no rooms. With D-191 a walled bedroom waits for its seventeen
   blocks, but the mason's store never holds them: workshops nobody
   works at (paper press, spinning wheel, tailor's table) take the blocks
   first (D-178's coin-a-want for idle trades).
3. Keys pile up: 23 keys at the end, 22 opening nothing. Each new
   treasurer has a coffer key cut from nothing (D-165) and the old ones
   stay; every dwarf also carries two brass keys made at the anvil that
   no lock was cut for.
4. Odelia, the manager, ended at −497 mood, sent mining on level 5 with
   no pick: look at what the manager gives itself.
5. Coins still rose from 98 to 113 between the 75th and 90th minutes,
   so the mint took copper bars though miners wanted copper picks. A
   want counts only if heard in the last 600 ticks (`DEAL_HEARD`); check
   whether the wants lapse while the miners sleep.

Iteration 5 began from iteration 4's last code; its first run scored
exactly iteration 4's final row. Its final run, with every fix in
(D-192 to D-194), also showed 2 newcomers, no child, no living dwarf
carrying a pick, 82 coins paid in wages and 38 traded, 4 doors and 60
walls built, and 13 keys, 12 opening nothing, all 12 of them brass keys
made at the anvil (the one key cut for a lock opens the coffer). Plain
stone lying loose was not yet counted by `score` in that run. Compared
with iteration 4:

- **Better.** The first rooms in five iterations: four walled bedrooms
  on the surface, at 25, 70, 75 and 80 minutes, each owned and lived in
  (D-192, D-193). Stone no longer runs short: 18 blocks in the mason's
  store at the end, where before there were none. Keys cut for locks no
  longer pile up: one, from seven (D-194). Wages paid rose from 70 to
  82. The colony reached a level deeper (8, from 6 seen at the end).
- **Worse.** Mood fell: mean 238, from 558, with two dwarves, the
  architect among them, at −500 on level 5 while fed and rested; the
  cause was not found. One dwarf fewer (one newcomer and the child did
  not come). Kinds made fell from 31 to 27, decor from 13 to 9, coins
  traded from 74 to 38. Mining stalled in the last twenty minutes, 1 to
  8 tiles in five, with 13 tiles marked on level 9.
- **Unchanged.** Still no pick made, and by the end no dwarf carries
  one. With stone everywhere, a pickless carpenter in a scene makes a
  stone pick of its hafts (D-193's chest test), but in the colony the
  mason squares every stone first, and packs are full of whiting and
  pigments. Thirteen workshops are still built in the first fifteen
  minutes, most for wants spoken aloud.
- **Tried and not kept.** A bedroom dug into rock on the level below the
  surface: five were dug in five minutes, but builders build only on
  the first level, so their doors were never built and the mint was
  never built either (D-192). Stone picks of granite, limestone, gneiss,
  sandstone and basalt: no loose stone of any kind was left for them, and
  the run did worse.

**Next** (for iteration 6):

1. Still no pick. A copper pick takes three bars, six copper ore and
   three coal, and lasts 900 ticks of work, some twenty tiles: it never
   pays for itself, and a plain pick is mended only with an iron bar,
   found from level 8. Weigh resharpening at the forge with coal, which
   adds no metal, against pick life; and let a pickless miner keep two
   stones for its own stone pick, as it keeps its haft (D-189).
2. Mood: two dwarves fell to −500 on level 5 with their bodies full;
   find what weighs on dwarves deep down (the manager was at −497 there in
   iteration 4).
3. Builders build only on the first level: a bedroom dug below, which
   costs a door's two blocks and gives stone, cannot be finished. Let
   builders go to a mark on another level, as miners do.
4. Mining stalled in the last twenty minutes with tiles marked on level
   9; and 19 blocks lay in store at 60 minutes with no bedroom marked
   until 70. Check what the plan does in between.
5. Brass keys: every dwarf makes two at the anvil and nothing uses
   them (only an iron lock and a stalk lute take one; which it makes them
   for is not yet confirmed) (iteration 4's Next #3, the half not done). And wants
   spoken aloud lapsing while miners sleep (iteration 4's Next #5) was
   not looked at.

Iteration 6 began from iteration 5's last code; its first run scored
exactly iteration 5's final row. Its final run, with every fix in (D-195
to D-197), also showed 3 newcomers, 1 child, 2 of the living carrying a
pick (a stone pick made, the first pick made in six iterations, and a
migrant's own), 106 coins paid in wages and 232 traded, 3 doors and 45
walls built, 2 plain stones lying, 13 keys, 12 of them brass blanks, and
0 lonely (a new measure). Compared with iteration 5:

- **Better.** No dwarf below 454 mood (from −500), mean 669 (from 238),
  and none lonely: a dwarf no longer grows lonely asleep, and one alone
  below climbs to company (D-196); the −500 was loneliness past hardship,
  a point a tick. One more dwarf (8, a child born), and more tiles mined
  (446, from 392) a level deeper (9). Kinds made rose from 27 to 31,
  decor from 9 to 13, coins traded from 38 to 232, wages from 82 to 106.
- **Worse.** Rooms fell from 4 to 3, and workshops from 13 to 11.
- **Mid-iteration runs.** With dwarves living longer on the surface, the
  plan's walls killed them: in two runs every dwarf died of thirst in one
  minute, the pool walled into a pocket; in a third four died, one walled
  into a wall built as it stepped there and three sealed in a bedroom
  whose door faced another's wall; in a fourth one more died so. Each
  cause is fixed (D-197); the final run had no deaths.
- **Unchanged.** Mining still slows to one to four tiles in three minutes
  in the last half hour, 24 tiles marked on level 10. Brass keys still
  made two to a dwarf for nothing. Picks are sharpened with coal in the
  scene (D-195), but whether any was sharpened in the run was not seen.

**Next** (for iteration 7):

1. Mining slows to a crawl in the last half hour with rock marked deep
   (iteration 5's Next #4): see what the miners on levels 4 to 8 do
   instead, and whether climbing to eat and to company now costs too much.
2. Builders still build only on the first level (iteration 5's Next #3):
   let a builder go to a mark on another level, as a miner does, so that
   a bedroom dug below can be finished.
3. Brass keys: each dwarf makes its own batch for an iron lock whose iron
   bar is far below, as what a colony-wide chain takes is counted per
   dwarf (D-175, D-183). Count what the whole colony holds of a making
   made for the colony's work. And wants spoken aloud lapsing while
   miners sleep was again not looked at.
4. A dwarf busy at an errand it cannot finish (paying wages to one it
   cannot reach) did not stop to drink beside water (D-197).
5. Show in the viewer whether a pick was sharpened (a count of mends and
   sharpenings), to tell whether D-195 works in the colony; and the key
   handed in at a vote is still a teleport (D-194): a handover needs an
   errand for the old holder to bring it to the new, or to the coffer.

Iteration 7 began from iteration 6's last code; its first run scored
iteration 6's final row (deepest level 8, as seen after five-minute
steps, where iteration 6 stepped three). Its final run, with every fix in
(D-198 to D-201), also showed 3 newcomers, 1 child, 2 of the living
carrying a pick, 0 picks sharpened and 0 things mended (a new measure),
183 coins paid in wages and 207 traded, 6 doors and 60 walls built, 6
plain stones lying, 5 keys, 4 of them brass blanks, and 0 lonely.
Rooms falling from 4 to 3 in iteration 6 was not a regression in a rule:
by the hour, D-197's kept doorsteps and marked walls and the trees left
no five by five free on the surface, nor an outcrop to dig into, so the
plan stayed short of rooms and sited only workshops asked for aloud
(D-192), hence 11 workshops. Compared with iteration 6:

- **Better.** Tiles mined rose from 446 to 592, two levels deeper (11):
  deep miners no longer climb to a surface mushroom at seven tenths fed
  (D-198), and mining held at 30 to 47 tiles in five minutes to the
  110th minute, where it had fallen to 1 to 7. Rooms doubled, 3 to 6,
  all lived in, two of them dug on level 1 and built by builders gone
  below (D-199); with the colony no longer short of rooms, workshops rose
  from 11 to 21 and kinds made from 31 to 45. Brass blanks fell from 12
  to 4 (D-200). Decor 13 to 17, coins 113 to 134, wages 106 to 183.
- **Worse.** Mood: mean 587 (from 669), lowest 3, Masa thirsty on level
  7 climbing to the surface pool. Two thefts of five went unconvicted.
  Blocks stored fell from 23 to 3, all of them built into rooms and
  workshops.
- **Unchanged.** No pick was sharpened or mended in two hours: the
  viewer now shows it (D-201). A miner's worn pick is in its own hand,
  and only a smith at the forge sharpens.
- **Mid-iteration runs.** A run with bedrooms below marked whenever the
  surface had too few blocks marked five doors below in twenty minutes;
  each counted as a room begun, so workshops nobody asked for took every
  block and no door was built. The plan now digs below only when the
  surface has no place at all (D-199).

**Next** (for iteration 8):

1. Mining stopped in the last five minutes (+0): Brakk and Ragna stood
   "mining (on the way)" with no destination in a one-tile pocket at the
   foot of a stair on level 11, (8, 13), the rock marked to dig on level
   12 beyond their reach. Find why the mine task keeps them (inertia over
   sleep at 28% rest) with no tile to dig, and why the opener's stair
   foot was left a pocket. Dorna stood so on level 7 for fifteen minutes
   in a mid-iteration run.
2. No pick is ever sharpened (D-195): the worn pick is the miner's, in
   its hand, and only a smith at the forge sharpens. Let a miner take its
   pick to the forge, or hand it to a smith, or sharpen it itself.
3. Thirst below: Masa at 46% water on level 7 climbed to the surface pool
   with mood 3. Check whether the halls' springs below run dry, and
   weigh a bed below for a dwarf on the surface (beds below are offered
   only to a dwarf on their level, D-199).
4. A dwarf busy at an errand it cannot finish does not stop to drink
   (D-197; not reproduced here): a need past hardship should break a
   busy errand. And the key handed in at a vote is still a teleport
   (D-194).
5. Two thefts of five went unconvicted; look at the judge while the
   colony is busier.

Iteration 8 began from iteration 7's last code; its first run scored
exactly iteration 7's final row. Its final run, with every fix in (D-202
to D-204), also showed 2 newcomers, 0 children, 3 of the living carrying
a pick, 0 picks sharpened and 2 things mended, 25 coins paid in wages
and 24 traded, 3 doors and 13 walls built, 1 plain stone lying, 9 keys,
8 of them brass blanks, and 2 lonely. Compared with iteration 7:

- **Better.** The founders keep their picks: in iteration 7 each was
  taken apart at the anvil for its handle within two minutes (D-203),
  and the colony dug by hand for the rest of the run. The first five
  minutes mined 74 tiles, where they mined 36, and three of the living
  carried a pick to the end. Kinds made rose from 45 to 48.
- **Worse.** Rooms fell from 6 to 0 and homes with them, wages from 183
  to 25, coins from 134 to 71, tiles mined from 592 to 343, mining
  stopping for the last half hour (+0). Two miners, Brakk and Odelia,
  stood "mining (on the way)" from about the 95th minute in the pocket
  at the foot of the stair from level 10 on level 11, rock marked to dig
  on level 12 beyond them; Odelia at 2% rest and −403 mood, though her
  intent was to sleep in a bed on the surface. The opener (Dorna) was
  hauling on the surface. No plain stone blocks were left for a stair
  down: the mason's store held 20 limestone blocks, which build no stair.
- **Unchanged.** No pick sharpened: the miners' packs (six stacks) were
  full of the green pigment, whiting and chalk they keep as millers,
  with no room for the stone a sharpening takes (D-203). Brass blanks
  rose from 4 to 8. No theft at all (5 in iteration 7).
- **Mid-iteration runs.** One run with D-202 and the first form of
  D-203 (mining no longer first with a blunt pick and coal to hand) ran
  the same as the first to 20 minutes: no miner ever had coal to hand,
  and every pick was gone by the fifth minute, which led to finding the
  anvil taking them apart.

**Next** (for iteration 9):

1. A miner's intent not carried out: Odelia, at 2% rest in the pocket at
   a stair's foot on level 11, had chosen to sleep (her Intent was task
   3, a bed at (16, 8) on the surface), but her Mind stayed at mining
   with no destination for over twenty minutes. Find what keeps the
   chosen task from taking hold there (a bed unreachable from the
   pocket? the stair up?), and why non-opener miners go down into a
   pocket whose level has no rock they may dig.
2. The way down stops at a level with marks beyond it: the plan marked
   rock on level 12 while stairs reached 11, and the opener hauled on
   the surface. Check that the opener is held to opening while marks lie
   beyond the levels reached, and that a stair can be built of any
   squared stone (20 limestone blocks lay unused while no stone block
   was left), or that the mason squares plain stone for it first.
3. Packs full of kept makings: millers keep pigments and whiting, two
   or three stacks each, and a six-stack pack has no room for the stone
   that would sharpen a pick (D-203), nor for what mining turns up. Let
   what a dwarf keeps for its trade go to its chest or the workshop's
   store, or count the pick's stone before keepsakes.
4. Rooms and homes fell to 0 (6 in iteration 7) with 32 walls marked
   and 13 built: see what the builders wait for (blocks? D-197's
   neighbour rule?).
5. Still open from iteration 7: thirst below and a bed below for a
   surface dwarf (Next #3); the key handed in at a vote is a teleport
   (D-194); thefts unconvicted.

Iteration 9 began from an attempt that was stopped partway. Of its
leftover changes, four were kept, each with a test that fails without it
(D-205 to D-208), and the viewer's count of sharpenings was corrected
(D-209). A fifth change was reverted: it made the climb-back reserve count
only while a need is felt, and its test passed without it. The code had
changed since iteration 8's final run, so the first run here (all the
kept changes, before D-210) was played afresh. It scored worse than
iteration 8: 283 tiles, 0 rooms, 13 workshops, 29 kinds. The way down
stopped at level 14 by the 20th minute. Tracing the opener in that run
found D-210. The final run, with D-205 to D-210, also showed 3
newcomers, 1 child, 4 of the living carrying a pick, 8 picks sharpened
(the first counted since D-203), 88 coins paid in wages and 47 traded,
4 doors and 55 walls built, 7 plain stones lying, and 3 keys, 2 of them
brass blanks. Its notes and snapshots, every 15 minutes, are in
`<scratchpad>/iterations/iter9b/run2`.

**The regression.** The bisection by the stopped attempt found no single
cause, and none was found here either. Two mechanisms were found:

- The opener's livelock at the mason's store (D-210) could only happen
  once picks were kept (D-203). In iteration 8's run Dorna, the opener,
  stood "mining (on the way)" beside the mason's bench from the 65th
  minute on. Iteration 8's code with only D-210 added scored: lowest
  mood 119 (was −403), wages 55 (25), tiles 353 (343), workshops 24,
  rooms still 0.
- What the stores held was not counted (D-205), so limestone blocks
  piled up while no stone blocks were made.

Only all the fixes together bring rooms back: 3 rooms, 55 walls built.

Compared with iteration 8:

- **Better.** Rooms 0 to 3, all lived in; walls built 13 to 55. Wages 25
  to 88, coins 71 to 95. Tiles 343 to 478. Lowest mood −403 to 78. Picks
  are sharpened: 8 in the run.
- **Worse.** Mean mood 621 to 360. Workshops 21 to 16, and kinds made 48
  to 41.
- **Against iteration 7** (592 tiles, 6 rooms, 183 wages, 21 workshops,
  45 kinds), this run is still behind on everything but the lowest mood
  and the depth reached.

Seen in the final run, not fixed:

- Mining slowed to 1 to 7 tiles in five minutes from the 50th minute to
  the 105th, at level 13. At tick 189000 four miners stood "drinking" at
  one pool, at (9, 13) on level 13. This is likely the deep-pool reserve:
  `reserve` scores a pool far below however full the dwarf is. The
  stopped attempt's fix for it was reverted, as its test did not fail
  without it.
- Deepest jumped from 13 to 25 after the 105th minute, when the miners
  went down into a cave on level 24. Mining there picked up (+61 tiles
  in five minutes).

**Time.** The iteration took about 75 minutes of wall time:

| Part | Minutes |
|---|---|
| Reviewing the leftovers, with A/B tests | 10 |
| The first two-hour run (13 of them unattended) | 14 |
| Tracing the livelock from a snapshot | 15 |
| Stale A/B binaries | 5 |
| Final replay, with iteration 8 plus D-210 alongside | 16 |
| The full check | 11 |

The five minutes on stale binaries were lost because restoring a file
with `mv` from its backup gave it an older time, so cargo kept the
binary built without the fix.

**Tooling changes:**

- `scripts/play.sh`: plays a session on in steps, with a log, a
  one-line score per step and a snapshot every 15 minutes.
- `scripts/replay.sh`: one background command for a whole run, from tick
  0 or from a snapshot.
- `scripts/ab.sh`: runs a test without its fix and restores the file
  safely.
- The skill now has costs, toggling instead of copying the tree, how to
  trace a stuck dwarf, and the trap of scene slots shifting.

**Next** (for iteration 10):

1. Miners held at a deep pool: from the 50th minute, four miners stood
   "drinking" at (9, 13) on level 13 while mining stalled. Load
   `run2/t162000.snap` and confirm that `reserve` keeps a full dwarf at
   a pool on its own level. Then gate the reserve on the need, with a
   test that fails without it: the stopped attempt's test did not.
2. Workshops 16 and kinds 41, against 21 and 45 in iteration 7: see
   which workshops are never asked for, and whether rooms now take the
   blocks they would have.
3. The cave on level 24: how the miners got there from level 13, and
   whether it is safe and supplied (water, food, a way back up).
4. Mean mood fell to 360: find which need weighs most at the end.
5. Still open: thirst below and a bed below for a surface dwarf; the
   key handed in at a vote is a teleport (D-194); brass blanks are
   still made (2).

Iteration 10 began from iteration 9's final run, whose snapshots were
loaded rather than replayed. Looking at the four miners "drinking" on
level 13 found a livelock, and then that iteration 9's run had not played
the code as it stood: the stopped attempt's gate on the reserve,
reverted in `dwarf.ron`, was still compiled into `world.ron` and every
scene, so the run and its tests played it (D-212). Once the worlds were
regenerated, the scene test for the reserve failed as it should. Its
first run, with D-211 alone, stopped at tick 180065 on a broken count of
water: a dwarf took apart her own waterskin with water in it (D-214). It
also showed a miner whose pack was full of her own things hauling for
half an hour (D-213). The final run, with D-211 to D-215, also showed 3
newcomers, 1 child, 3 of the living carrying a pick and 6 a waterskin
(counted from its last snapshot with the new `score`), 2 picks
sharpened, 20 coins paid in wages and 294 traded, 7 doors and 15 walls
marked but none built, and 22 plain stones lying. Its notes and
snapshots, every 15 minutes, are in
`<scratchpad>/iterations/iter10/run2`; the stopped first run's are in
`iter10/run1`, and `iter10/last.snap` is the world at tick 180000 of it.

Compared with iteration 9 (whose row played the stale gate):

- **Better.** Mean mood 360 to 734. Workshops 16 to 22, kinds made 41
  to 42. Four thefts and three convictions, where there were none;
  coins traded 47 to 294. In a tally at the 75th minute the dwarves'
  time went mostly to hauling and sleeping; the back-and-forth to the
  pool (180 looks on the way to the rock, 3 at it) did not show.
- **Worse.** Tiles 478 to 301, deepest 25 to 14 (the cave on level 24
  was never reached), rooms 3 to 0, wages 88 to 20, coins 95 to 68,
  lowest mood 78 to −66.
- **Against iteration 7** (592 tiles, 6 rooms, 183 wages, 21 workshops,
  45 kinds, mood 587 / 3): ahead on mean mood and workshops, behind on
  tiles, rooms, wages and kinds.

Why mining fell, from tallies of the final run: from the 60th minute on
only two or three dwarves held the miner's role. The manager (D-152)
gave the rest the trades of 22 workshops: at the end Brakk, Helvi,
Torgun and Masa were smiths, millers, masons and carpenters, hauling on
the surface. The rock marked to dig lies 30 to 60 tiles from the stair
on level 13, so each miner's trips for water and sleep take most of its
time. Rooms stalled for want of stone blocks: 2 in the stores, with 7
doors marked on levels 0 to 4. Run-to-run variation is large: the first
run, which differed only in D-213 and D-214, built 25 workshops and 6
rooms.

The cave on level 24 (iteration 9's Next #3) was checked on iteration
9's snapshot: it has a pool and mushrooms, and a stair down to level 25;
it was supplied. The mood at the end of iteration 9 (Next #4) was low
from rest: three miners there were at 6% to 51% rest, walking up 24
levels to beds on the surface.

**Time.** The iteration took about 85 minutes of wall time:

| Part | Minutes |
|---|---|
| Reading, and the baseline's snapshots: the livelock traced, the stale worlds found | 14 |
| The first run (stopped by the panic at the 100th minute), with D-213 found meanwhile | 20 |
| A test for keeping the drinking skin, not found and reverted | 8 |
| Finding the panic's tick and cause from a snapshot | 5 |
| The final run, with decisions and tooling written meanwhile | 16 |
| The full check | 11 |

The slowest parts were the two replays, and the stale worlds, which cost
iteration 9 its reserve fix and would have made this iteration's A/B
meaningless.

**Tooling changes:**

- `session.sh` regenerates the worlds when a mind, content, creature,
  schema or scene file is newer than `world.ron` (D-212).
- `ab.sh --scene NAME` / `--worlds` recompiles after each swap, and warns
  when the file it toggles is compiled into the worlds.
- `ask.sh` stops and prints the panic when the viewer has panicked, and
  `play.sh` stops with it: a panic no longer leaves a run waiting twenty
  minutes per question.
- `panic.sh DIR SNAPSHOT` finds the tick of a panic and saves the world
  one tick before it (five minutes by hand this time).
- `tally.sh` counts what each dwarf is seen doing over a stretch: it
  showed the livelock in ten seconds (180 "mining (on the way)" to 3
  "mining").
- The viewer: `made` lists the kinds made; `find` gives slots and water;
  `score` counts waterskins carried.
- The skill: snapshots carry the minds (a mind change needs a replay
  from tick 0); how to find a panic; what `worlds.py` costs.

**Next** (for iteration 11):

1. Miners too few: from the 60th minute only two or three of eight held
   the miner's role, while 22 workshops took the rest. See what the
   manager (D-152) weighs, and whether digging (and the blocks rooms
   need) should count as work the colony wants hands for as the
   workshops' trades do.
2. Rooms stalled at 0 with 7 doors marked on levels 0 to 4 and 2 blocks
   stored: the mason's squaring of stone (22 plain stones lay loose)
   doesn't keep up; check who squares stone, and whether a door below
   waits for blocks carried down.
3. A waterskin drunk empty is still taken apart (D-214): Dorna, Helvi
   and Ragna lost theirs in the first run. Keep the skin a dwarf drinks
   from as its pick is kept; the test needs a scene where a tanner wants
   leather scraps enough to take a skin apart.
4. Long walks below: the rock marked on level 13 lay 30 to 60 tiles from
   the stair and its pool, and the beds are on the surface. A bed and
   water nearer the face (a hall's bedroom, D-199, on the level mined)
   would cut the trips.
5. Still open: the key handed in at a vote is a teleport (D-194); a
   dwarf on the surface does not weigh a bed below (D-199).

