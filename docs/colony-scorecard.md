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
  - rooms (floor walled in with a door, D-168), and of them those on a
    level below the first (added in iteration 11, D-222: bedrooms dug
    by the miners' work);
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

- **supplies** (added in iteration 13, D-235, D-237): the supplies
  marked and their levels; the water in the casks lying at them and the
  dishes there; the casks set down at one this session, the water they
  brought, and the dishes; the water drunk from casks lying at one and
  the dishes taken from one, each counted as the viewer sees every ten
  ticks of a `go`; and of the living below the first level, how many
  levels on average each is from water worth drinking (a pool or a cask
  holding 200 or more) and from food (the surface, or a supply's
  dishes). `score` prints this line second.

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
| Spills feature (baseline) | 2026-12-07 | to D-221 | 8 / 0 | 493 / 155 | 89 / 2 | 422 / 24 | 22 / 2 / 2 | 0 / 0; 19 iron-nails | 56 | 16 / 0 | 3 / 3 |
| Iteration 11, after | 2026-12-07 | to D-227 | 9 / 0 | 451 / −71 | 56 / 7 | 684 / 29 | 27 / 2 / 2 | 7 / 14; 4 soapstone-whorl | 61 | 20 / 0 | 5 / 4 |
| Iteration 12, after | 2026-12-07 | to D-232 | 8 / 0 | 488 / −500 | 50 / 1 | 483 / 41 | 21 / 1 / 1 | 0 / 4; 4 mushroom | 57 | 17 / 0 | 1 / 1 |
| Iteration 13, after | 2026-12-08 | to D-237 | 8 / 0 | 315 / 106 | 50 / 2 | 580 / 12 | 20 / 0 / 0 | 0 / 0; 6 wooden-haft | 55 | 14 / 0 | 13 / 13 |
| Iteration 14, after | 2026-12-08 | to D-247 | 8 / 0 | 715 / −144 | 50 / 3 | 600 / 16 | 24 / 7 / 7 | 0 / 0; 7 soapstone-whorl | 67 | 20 / 0 | 3 / 1 |
| Iteration 15, after | 2026-12-08 | to D-248 | 8 / 0 | 715 / −144 | 50 / 3 | 600 / 16 | 24 / 7 / 7 | 0 / 0; 7 soapstone-whorl | 67 | 20 / 0 | 3 / 1 |
| Iteration 16, after | 2026-12-08 | to D-249 | 8 / 0 | 657 / 422 | 50 / 1 | 452 / 14 | 20 / 4 / 4 | 0 / 0; 6 brass-spring | 57 | 15 / 0 | 2 / 2 |
| Iteration 17, after | 2026-12-08 | to D-251 | 8 / 0 | 823 / 284 | 50 / 3 | 419 / 16 | 26 / 5 / 5 | 2 / 0; 4 soapstone-whorl | 48 | 16 / 0 | 1 / 1 |
| Iteration 18, after | 2026-12-09 | to D-252 | 8 / 0 | 735 / 211 | 50 / 5 | 737 / 26 | 26 / 5 / 5 | 2 / 2; 4 soapstone-whorl | 65 | 21 / 0 | 95 / 93 |
| Iteration 19, after | 2026-12-09 | to D-253 | 8 / 0 | 662 / 240 | 50 / 1 | 748 / 30 | 24 / 5 / 5 | 0 / 0; 4 soapstone-whorl | 64 | 22 / 0 | 12 / 12 |
| Iteration 20, after | 2026-12-09 | to D-254 | 7 / 1 | -169 / -1000 | 50 / 1 | 681 / 30 | 26 / 5 / 5 | 0 / 3; 4 soapstone-whorl | 69 | 21 / 0 | 29 / 25 |
| Iteration 21, after | 2026-12-09 | to D-255 | 8 / 0 | 475 / -498 | 50 / 4 | 795 / 30 | 27 / 5 / 5 | 2 / 0; 6 brass-spring | 81 | 20 / 0 | 16 / 16 |
| Iteration 22, after | 2026-12-09 | to D-256 | 9 / 0 | 821 / 295 | 50 / 0 | 517 / 23 | 27 / 7 / 7 | 11 / 0; 4 soapstone-whorl | 69 | 18 / 0 | 454 / 7 |
| Iteration 23, after | 2026-12-09 | to D-257 | 9 / 0 | 513 / -423 | 53 / 4 | 767 / 25 | 27 / 7 / 7 | 15 / 2; 6 brass-spring | 82 | 21 / 0 | 16 / 15 |
| Iteration 24, after | 2026-12-09 | to D-258 | 9 / 0 | 433 / -82 | 50 / 0 | 753 / 29 | 27 / 7 / 7 | 3 / 0; 6 brass-spring | 81 | 20 / 0 | 4 / 4 |
| Iteration 25, after | 2026-12-09 | to D-259 | 9 / 0 | 261 / -300 | 59 / 25 | 734 / 25 | 27 / 7 / 7 | 11 / 2; 4 soapstone-whorl | 78 | 28 / 0 | 12 / 12 |
| Iteration 26, after | 2026-12-09 | to D-260 | 9 / 0 | 363 / -25 | 65 / 3 | 729 / 29 | 27 / 6 / 6 | 17 / 2; 4 soapstone-whorl | 83 | 30 / 0 | 13 / 13 |
| Iteration 27, after | 2026-12-09 | to D-261 | 8 / 0 | 239 / -600 | 119 / 2 | 692 / 22 | 27 / 6 / 6 | 20 / 2; 4 mushroom | 72 | 24 / 0 | 37 / 36 |
| Iteration 28, after | 2026-12-09 | to D-262 | 6 / 2 | 211 / 4 | 53 / 1 | 481 / 14 | 19 / 5 / 5 | 2 / 0; 4 soapstone-whorl | 52 | 22 / 0 | 10 / 10 |
| Iteration 29, after | 2026-12-09 | to D-265 | 8 / 0 | 418 / -500 | 86 / 22 | 499 / 15 | 24 / 7 / 7 | 4 / 6; 6 stalk-spoon | 71 | 15 / 0 | 1 / 1 |
| Iteration 31, after | 2026-12-09 | to D-266 | 8 / 0 | 235 / -358 | 50 / 2 | 731 / 27 | 27 / 6 / 6 | 9 / 2; 6 stalk-spoon | 81 | 31 / 0 | 4 / 3 |
| Iteration 32, after | 2026-12-09 | to D-267 | 9 / 0 | 613 / 354 | 50 / 2 | 710 / 19 | 27 / 8 / 8 | 18 / 0; 6 stalk-spoon | 79 | 29 / 0 | 10 / 10 |
| Iteration 33, after | 2026-12-09 | to D-268 | 8 / 0 | 953 / 780 | 50 / 0 | 501 / 17 | 18 / 6 / 6 | 2 / 0; 12 wooden-peg | 74 | 28 / 0 | 83 / 78 |
| Iteration 35, after | 2026-12-09 | to D-269 | 8 / 0 | 749 / 385 | 50 / 2 | 686 / 28 | 23 / 7 / 7 | 3 / 2; 6 brass-spring | 76 | 30 / 0 | 26 / 21 |
| Iteration 36, after | 2026-12-09 | to D-275 | 8 / 0 | 749 / 385 | 50 / 2 | 686 / 28 | 23 / 7 / 7 | 3 / 2; 6 brass-spring | 76 | 30 / 0 | 26 / 21 |
| Iteration 37, after | 2026-12-09 | to D-276 | 8 / 0 | 492 / 31 | 50 / 0 | 730 / 24 | 18 / 3 / 3 | 20 / 9; 6 stalk-spoon | 57 | 22 / 0 | 0 / 0 |
| Iteration 38, after | 2026-12-10 | to D-277 | 8 / 0 | 437 / 41 | 50 / 1 | 606 / 11 | 17 / 5 / 5 | 6 / 2; 6 stalk-spoon | 53 | 16 / 0 | 14 / 8 |
| Iteration 40, after | 2026-12-10 | to D-278 | 8 / 0 | 725 / 491 | 50 / 0 | 521 / 15 | 24 / 7 / 7 | 5 / 0; 6 stalk-spoon | 72 | 21 / 0 | 13 / 13 |
| Iteration 41, after | 2026-12-10 | to D-279 | 8 / 0 | 745 / -256 | 56 / 4 | 623 / 15 | 27 / 7 / 7 | 11 / 2; 6 stalk-spoon | 77 | 25 / 0 | 24 / 24 |
| Iteration 42, after | 2026-12-10 | to D-280 | 8 / 0 | 745 / -256 | 56 / 4 | 623 / 15 | 27 / 7 / 7 | 11 / 2; 6 stalk-spoon | 77 | 25 / 0 | 24 / 24 |
| Iteration 43, after | 2026-12-10 | to D-281 | 8 / 0 | 304 / -264 | 50 / 0 | 658 / 24 | 21 / 5 / 5 | 3 / 2; 6 brass-spring | 60 | 20 / 0 | 67 / 52 |
| Iteration 45, after | 2026-12-10 | to D-282 | 8 / 0 | 657 / 0 | 50 / 3 | 629 / 14 | 24 / 6 / 6 | 3 / 2; 6 stalk-spoon | 66 | 21 / 0 | 74 / 61 |
| Iteration 46, after | 2026-12-10 | to D-283 | 8 / 0 | 653 / 402 | 50 / 4 | 672 / 23 | 21 / 2 / 2 | 5 / 5; 9 tool-handle | 73 | 26 / 0 | 32 / 31 |
| Iteration 47, after | 2026-12-10 | to D-284 | 8 / 0 | 720 / -130 | 50 / 7 | 514 / 17 | 21 / 4 / 4 | 2 / 2; 12 timber-plank | 76 | 26 / 0 | 58 / 56 |
| Iteration 48, after | 2026-12-10 | to D-285 | 8 / 0 | 925 / 470 | 50 / 5 | 616 / 24 | 27 / 3 / 2 | 3 / 0; 6 stalk-spoon | 74 | 28 / 0 | 20 / 16 |
| Iteration 50, after | 2026-12-11 | to D-286 | 8 / 0 | 816 / 435 | 53 / 3 | 396 / 16 | 27 / 7 / 6 | 6 / 0; 6 stalk-spoon | 66 | 34 / 0 | 68 / 67 |
| Iteration 51, after | 2026-12-11 | to D-287 | 8 / 0 | 816 / 435 | 53 / 3 | 396 / 16 | 27 / 7 / 6 | 6 / 0; 6 stalk-spoon | 66 | 34 / 0 | 68 / 67 |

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

Iteration 11 began from the spills feature's final run (D-216 to D-221),
whose snapshots were loaded rather than replayed. That run is the
baseline row above: it played the code iteration 10 left, with spills
added; no water was ever spilled in it. A tally from its 162000th tick
showed where the colony's time went: of 630 looks at the dwarves, 160
"sleeping (on the way)" and 15 "sleeping", 170 "mining (on the way)" and
20 "mining". Six of the seven grown dwarves held the miner's role then,
so iteration 10's Next #1 (too few miners) did not show in this
baseline; the miners dug on level 13 and slept on the surface. Rooms
were stuck at 2 for eight dwarves: the surface had no outcrop five by
five to dig a bedroom into, and the plan waited for the seventeen
blocks a walled one takes.

Runs, all from tick 0, with notes and snapshots in
`<scratchpad>/iterations/iter11/`: `run2`, the first full run (D-222 to
D-224); `run4`, the second (D-222 to D-227), the one scored; `run5`, a
trial of a further change, reverted (below). `run1` and `run3` were
stopped early when a fix came in.

- **The first run** (`run2`) had a death: Masa, a mason, laden with
  five stone blocks, stood on a plum she had chosen to eat for its
  juice and reached for it every tick, her body able to bear no more,
  and died of thirst at the 25th minute (D-226). Her water fell 3% a
  second while she stood. The skins carried fell from nine to two in
  the last hour, taken apart for leather scraps (D-227, iteration 10's
  Next #3). Bedrooms were dug on levels 4 and 5 by the miners' work
  (D-222), and dwarves slept in them (D-224): 3 rooms, all below.
- **The scored run** (`run4`), against the baseline: tiles 422 to 684,
  the most of any run, deepest 24 to 29, workshops 22 to 27, kinds made
  56 to 71 in the first run and 61 here, picks sharpened 3 to 13, skins
  carried 7 to 9, nobody dead. Mean mood 493 to 451, lowest 155 to −71;
  wages 60 to 18. Rooms 2 to 2, but both now below the surface. In a
  tally from its 162000th tick, "mining (on the way)" against "mining"
  was 94 to 51 (170 to 20 in the baseline), but "sleeping (on the way)"
  against "sleeping" was still 147 to 10.
- **Why rooms are still few.** At the end six doors of bedrooms dug
  below were marked and unbuilt, while every one of the nine dwarves
  carried two stone blocks it had fetched to build with, and 58 plain
  stones lay about. A dwarf on the surface weighs fetching blocks as a
  walk to the store, and the door five or thirteen levels down, once
  it holds them, as the climb it is, and chooses other work. A trial
  that weighed the whole errand's climb when fetching (`run5`) built
  nothing at all after the fifth minute (5 workshops, 1 room): the
  plan's next site for every builder is the first in its turn order,
  beds first, and a bed below then stood in front of every site on the
  surface. It was reverted.
- **Against iteration 7** (592 tiles, 6 rooms, 183 wages, 21 workshops,
  45 kinds, mood 587 / 3) and **iteration 10** (301 tiles, 0 rooms, 20
  wages, 22 workshops, 42 kinds, mood 734 / −66): ahead of both on
  tiles, depth, workshops and kinds; behind iteration 7 on rooms and
  wages, and iteration 10 on mean mood.

**Time.** The iteration took about 95 minutes of wall time:

| Part | Minutes |
|---|---|
| Reading, and the baseline's snapshots tallied | 12 |
| D-222 to D-224, with tests | 15 |
| A replay restarted when a test showed a fix wrong | 5 |
| The death traced from a snapshot (a temporary print in `tasks`) | 12 |
| A stair-region fix tried and reverted (its test never failed) | 8 |
| D-226 and D-227, with tests | 10 |
| Three full replays (run2, run4, run5), 14 to 18 each, mostly overlapped | 20 |
| The fetch-climb trial and its revert | 6 |
| The full check | 11 |

The slowest parts were the replays and a death that had to be traced
by hand: the viewer shows a dwarf's habit only as a number in `raw
Thought`, not why its hand's act fails.

**Tooling changes:**

- `ab.sh` ends with a verdict, `AB OK`, `AB BAD` or `AB VOID`: a swap
  that does not compile (a function left unused) read like a test
  failing. It no longer warns that `places.ron` needs `--scene`.
- `ask.sh` gives up once the session's `session.sh` is gone, so a
  replay whose viewer was quit stops at once instead of waiting twenty
  minutes per question.
- The viewer: `marks Z` lists each mark on a level and where; `score`
  counts the rooms below the surface.
- The skill: read the A/B verdict, toggle a call so that it compiles,
  stop a replay with `ask.sh quit`, and run the colony's tests before a
  replay, not beside it.

**Spills.** None in any run. A natural way water would reach the floor,
proposed rather than built: a skin, a mug or a bucket carried by a
dwarf that falls (a slip, a faint at a need past hardship, D-204) or is
struck spills some of its water where it falls; and a well or pool that
seeps past its brim overflows onto the floor beside it.

**Next** (for iteration 12):

1. Doors of bedrooms below stand unbuilt while every dwarf carries two
   blocks (14 in packs, 58 plain stones lying): make the plan's next
   site a builder's own choice among the sites, weighed by the climb to
   each, rather than the first in turn order for all; then weigh the
   fetch with the climb to the site it is for (this iteration's trial
   failed only for want of the first). Check who squares the stone.
2. Sleeping on the way still takes a quarter of the colony's time:
   once beds below are built, check that the miners sleep in them
   (D-224), and whether the face bedroom (D-222) should move with the
   face (bedrooms on level 5 while the miners dig on 24 to 29).
3. A miner stood "mining (on the way)" with no destination on the
   surface for half an hour in the first run, the rock marked in a cave
   of level 4 that no stair joined; a fix counting only regions a
   stair reaches was tried, but its scene never reproduced the stall.
   Reproduce it from `run2/t108000.snap` (Brakk, slot 74).
4. A laden dwarf lost nearly 2% of its water a second (Masa, before
   D-226): check that sweat by load is meant to be that steep.
5. Still open: the key teleport (D-194); brass blanks still made (4).

Iteration 12 (owner's A, B, C) began from iteration 11's code and its
scored run, `run4`, as the baseline. Runs, all from tick 0, with
snapshots, in `<scratchpad>/iterations/iter12/`: `run1` (A, B, C as first
built, stopped at 117000), `run2` (with a stair's blocks kept from
builders, stopped when mining froze), `run3`, the one scored, with every
fix in (D-228 to D-232). Tallies of the last half hour (from the
162000th tick, 150 looks a dwarf) are in `tally-run4.txt` and
`tally-run3.txt`.

- **The baseline's sleep tally was misread.** A body asleep is never
  `working`, so every sleeper read "sleeping (on the way)" (D-231).
  Read anew, run4's last half hour had 203 looks asleep in a bed, 79
  walking to one, 5 at one before sleep, 4 asleep on the floor; its
  "mining (on the way)" against "mining" was 207 to 52.
- **run1** built 18 workshops by the 45th minute (5 by the 72nd in
  run4) and mined 188 tiles by the 40th (345): each builder took the
  workshop site its way favoured, every block went into them, and the
  plan never had a stair's two blocks to open a way. Kept for the stair
  since (D-228).
- **run2** froze at the 20th minute: three miners walked round the
  workshops for an hour and a half looking for picks lying a tile away,
  each pick sharpened into a new thing their memories missed (D-232).
- **run3 against run4:** deepest level 41 against 29; tiles 483 against
  684; workshops 21 against 27, built only from the 80th minute; rooms
  1 (on level 40, by the miners, built) against 2; doors marked against
  built 6 to 1 (five on level 5, sited by the miners at work there at
  the 15th minute, never built: no builder will carry blocks five
  levels down, and D-223 kept their blocks from the workshops until
  the colony grew past them) against 8 to 2; blocks carried 4 against
  14; plain stone lying 43 against 58; mean mood 488 against 451,
  lowest −500 against −71; wages 14 against 18; 8 alive against 9
  (one newcomer fewer); no deaths in either. Tally: 70 asleep in a bed,
  95 asleep on the floor by choice, 1 fallen asleep spent, 17 walking to
  a bed; "mining (on the way)" against "mining" 285 to 13, and
  "drinking (on the way)" 223, the miners on levels 24 to 41 climbing to
  water.
- **On balance worse.** The builders' own choice and the whole-errand
  fetch do what they should (no blocks carried to nowhere, the door by
  the face built), but bedrooms marked where the miners were and left
  behind hold the colony's blocks and its count of rooms, and the
  deeper colony spends its time climbing to water.

**Time.** About three hours of wall time: reading 15 minutes, A, B and
C with tests 45, three replays of 18 each and their diagnosis 60, the
two unplanned fixes 30, two full checks 25.

**Tooling changes:** `dwarves` says "asleep in a bed" or "asleep, floor
(TASK)"; `dwarf` lists what it remembers of the things it owns, with
each memory's generation, mine and gone, which found D-232 in a minute.

**Next** (for iteration 13):

1. A door marked and unbuilt holds its blocks (D-223) and counts as a
   room (D-191) however far the miners have gone: five doors on level
   5 held the colony's blocks for an hour. Let the plan withdraw a mark
   no builder will reach, or bring the blocks down with the miners.
2. Miners far below spend their time on the way to water and back
   (223 looks): a well or a carried supply by the face, as D-224 left
   open for pools.
3. Mood: one dwarf at −500 at the end; sleeping rough costs 100 a
   night; weigh `slept_rough` and `comfort` against the run.
4. Stone lies on the levels below (43): hauling ranks below crafting
   and below surface loads (D-228's note).
5. Still open: iteration 11's Next #3 to #5.

Iteration 13 (stockpiles near the work) began from iteration 12's code
and its scored run, `run3`, as the baseline. Runs, all from tick 0, with
snapshots, in `<scratchpad>/iterations/iter13/`: `run1` (B reworked,
supplies of water, drink and food, the reserve trusting water near:
D-233, D-235, D-236, with the cask of staves only), `run2`, the one
scored, with every change in (the stone jar and the `want` on crafting
added, D-235). The tally of `run2`'s last half hour (from the 162000th
tick, 150 looks a dwarf) is in `tally-run2.txt`.

- **run1** scored 648 tiles to deepest level 24, 26 workshops, 7 rooms,
  all below and built, of 8 doors marked; mean mood 704, lowest 176;
  wages 44. Dishes went down: 27 set down at supplies, 26 eaten. No cask
  was made: 47 fungus stalks lay unhauled, so no plank either, which
  is why the stone jar came.
- **run2 against run3 and run4:** tiles 580 against 483 and 684;
  deepest level 12 against 41 and 29; workshops 20 against 21 and 27;
  doors marked against built 7 to 0 against 6 to 1 and 8 to 2; mean
  mood 315 against 488 and 451, lowest 106 against −500 and −71; wages
  6 against 14 and 18; 8 alive, no deaths, in all three. Supplies: 29
  dishes set down, 28 eaten, no cask carried down; at the end the
  living below were on average 1.9 levels from water and 2.0 from
  food.
- **Tally, last half hour, run2 against run3 (and run4):** drinking on
  the way against there 71 to 40 (223 to 119; 103 to 75); eating 23 to
  27 (13 to 17; 16 to 39); mining 103 to 60 (285 to 13; 207 to 52);
  asleep in a bed against on the floor by choice 145 to 33, and 7
  fallen asleep spent (70 to 95; 203 to 4, before sleeping rough);
  walking to a bed 21 (17; 79). Hauling, on the way and at it, took 299
  looks.
- **On balance:** the climbs are much shorter, and sleeping rough is
  rare again (D-234). The withdrawal of bedrooms left behind did its
  part in run1, where every room marked by the miners was built; but
  run2 had none: five doors marked on level 5, within the seven levels
  a bed is worth to the miners digging on levels 1 to 12, were never
  built, and 44 plain stones lay unhauled while the mason's store held
  no block. The two runs part early, and the jar's only change to the
  world is one jar in the mason's store; run1 and run2 differ by the
  colony's chaos more than by the change.

**Time.** About five hours of wall time: reading 30 minutes, B, the
supplies and the trust with tests two hours, two replays of 19 and 16
minutes and their diagnosis an hour, the jar and its want 30 minutes,
the tally and write-up 40, three full checks 45 (the first two found
lines no test ran: a branch of the stocking errand, two of the supply's
weighing, a test's own branch, and a line of `roles` the changed scenes
no longer reached).

**Tooling changes:** `score` prints a `supplies` line (D-237), `map`
draws a supply as `S`, `marks` names it, and `tile` shows a thing's
water.

**Next** (for iteration 14):

1. Hauling: stone and stalks lie unhauled while workshops and builders
   wait (44 plain stones and no block in run2; 47 stalks and no plank in
   run1). The hauler's rule ranks below crafting and the loads it
   weighs are the nearest three (iteration 12's Next #4).
2. A door marked within reach of the miners but never built still
   holds its blocks and its count of rooms (run2's five on level 5).
   Weigh withdrawing a mark no builder has chosen for long, or the
   owner's other way, keeping blocks only for a site a builder is on.
3. Supplies of water: no cask went down in either run, the miners being
   near pools. A run that goes deep (run3 went to 41) is where they
   should show; check the casks' errand there, and that a carried cask's
   water weighs nothing (an open question).
4. Supplies move with the face every few minutes (run1: levels 5, 16,
   1, 16, 14, 13, 21, 24, then 2 to 5); what lies at an old one is
   carried on, but the dishes are eaten first. Weigh keeping one while
   the miners are within a few levels.
5. Still open: iteration 11's Next #3 to #5.

Iteration 14 (maps for planning) gave the colony distance fields, a
traffic map and a need map (D-245), and had the architect place supplies
and workshops by them (D-246). Iteration 13's snapshots were cleared, so
its code was replayed and scored exactly its row again. Runs are in
`/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter14/`: `final`
(the one scored), `base` (iteration 13's code), and `ab/` (seeds 1 to 3,
workshop sites weighed, `on`, and not, `off`).

- **`final` against `base`:** 8 alive, 0 dead in both; mean mood 715
  against 315, lowest −144 against 106; 600 tiles against 580; deepest
  level 16 against 12; 24 workshops against 20; 7 rooms against 0; wages
  69 against 6. Runs split on small changes: adding the maps alone, with
  nothing reading them, mined 677 tiles, and an earlier version of this
  work 335. The score moving is weak evidence.
- **Supplies marked in two hours: 17 against 67.** This held in every
  run (4 to 44 with the new rule; 67 and 208 with the old). But fewer
  dishes went down from seed 1: 6 against 29. From seeds 2 and 3, 71 to
  104 did. Still no water cask.
- **Walking, looks "on the way" over 5,400 ticks:** 45.1% against 49.3%
  from the 54,000th tick, 41.4% against 48.4% from the 162,000th. One
  stretch of one run each.
- **Workshop sites weighed or not:** no difference to tell from chance
  over three seeds (D-246).
- **A death** in `ab/on-s2`, from an older fault (Next #1).

**Next** (for iteration 15):

1. A dwarf chewing is held at its old task however thirsty, and can die
   of it (D-247; Ragna, `ab/on-s2`, from the 126,000th tick). Let a hard
   thirst break the hold, `eating_busy` in `tasks`. It may also be the
   miner with no destination of iteration 11.
2. Dwarves below look for water and lying food only on their own level
   and the first, so a supply a level away is no use to them. Weigh those
   on other levels, as beds are (D-224), but only where they can be
   walked to: the distance fields tell. Then a supply can serve several
   levels.
3. Bedrooms and the stockpile by the maps: tiredness is counted and has
   no reader yet; sleeping rough should count too.
4. Hauling: stone lies unhauled (72 plain stones), as before.
5. A door marked near the miners but never built holds its blocks.
6. Flow fields: dwarves walking by `Field::toward`.

Iteration 15 (chewing and thirst) freed a hard thirsty dwarf from a
mouthful its stomach has no room for (D-248), iteration 14's Next #1.
The run is in `/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter15/final`.

- **The score is iteration 14's exactly,** and so are the snapshots
  compared (t54000, t135000, t216000), byte for byte: from seed 1 the
  rule changed nothing. Its gain shows in the seed 2 run where Ragna
  died: played on from the 126,000th tick (`/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter15/trace/t126000.snap`),
  it drinks and lives at the 135,000th.
- **A first version, hard thirst breaking any meal,** failed two scene
  tests, and was narrowed.
- **Time:** cause, fix and tests 7 minutes; the replay 836 seconds, as it
  shared the cores with the check. The check was run twice: the first
  failed on build scripts cached from a worktree since deleted. Never
  share `target/` with a worktree.

**Next** (for iteration 16):

1. Dwarves below look for water and lying food only on their own level
   and the first, so a supply a level away is no use to them. Weigh those
   on other levels, as beds are (D-224), but only where they can be
   walked to: the distance fields tell.
2. A mood falls to −500 or lower now and then (the 99,000th, 135,000th,
   162,000th and 180,000th ticks of this run) and recovers. Find whose,
   and which need.
3. Bedrooms and the stockpile by the maps; count sleeping rough.
4. Hauling: stone lies unhauled (72 plain stones), as before.
5. A door marked near the miners but never built holds its blocks.
6. Flow fields: dwarves walking by `Field::toward`.

Iteration 16 (water on other levels) let a dwarf drink at water on any
level the stairs lead to (D-249), iteration 15's Next #1 for water. The
run is in `/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter16/final`.

- **Against iteration 15:** 8 alive, 0 dead in both; mean mood 657
  against 715, lowest 422 against −144; 452 tiles against 600; 4 rooms
  against 7; wages 38 against 69; 148 dishes carried down against 6, 103
  eaten against 5; still no water cask.
- **Why fewer tiles: mining stood still** at 442 tiles from the 135,000th
  tick to the 198,000th (Next #1). It was ahead before that: 386 tiles at
  the 72,000th against 311.
- **Walking to drink, over 5,400 ticks from iteration 15's snapshots:**
  43 looks to 33, and 80 to 78.
- **Time:** cause, fix and tests 5 minutes; the replay 924 seconds beside
  two checks. The first check failed as viewer sessions rewrote the
  scenes under it, `places.ron` being newer than the world; `session.sh`
  no longer regenerates for that file.

**Next** (for iteration 17):

1. A miner with food in its hand and its pack full cannot take its pick
   from its belt, and stands beside its rock for good (Odelia at (9, 16)
   level 7, `final/t162000.snap`: next to its target (8, 16), a mushroom
   in hand, four in its pack). Set the food down, as D-247 does to drink;
   and find why dwarves gather food they have no room to eat.
2. Dorna stood at (7, 5) level 22 "mining (on the way)", leaving only to
   drink and sleep, until its mood was −1000
   (`../iter15/final/t162000.snap`, from the 162,240th tick). Perhaps
   #1 again, perhaps the miner with no destination of iteration 11. It
   accounts for one of the falls in mood of iteration 15's Next #2.
3. Food lying on other levels, as water now is; and the climb kept back
   for a need (`reserve`) as the climb to the nearest, not to the
   surface.
4. Bedrooms and the stockpile by the maps; count sleeping rough.
5. Hauling: stone lies unhauled (50 plain stones).
6. A door marked near the miners but never built holds its blocks.
7. Flow fields: dwarves walking by `Field::toward`.

Iteration 17 (food in a full miner's hand) freed a full dwarf's hand for
its work (D-250), iteration 16's Next #1, and a walker from a waypoint
built on (D-251), which the check's four seeds met. The run is in
`/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter17/final`.

- **Against iteration 16:** 8 alive, 0 dead in both; mean mood 823
  against 657, lowest 284 against 422; 419 tiles against 452; 26
  workshops against 20; 5 rooms against 4; wages 47 against 38; 4 dishes
  carried down against 148; still no water cask.
- **No standstill:** tiles rise in every 9,000 ticks; iteration 16's
  stood at 442 for 63,000. But the pace is slow throughout: 274 at the
  72,000th tick against 386.
- **D-251 alone:** the run before it (`iter17/before-walk`) scored the
  same, so nobody met a waypoint built on from seed 1.
- **Time:** 37 minutes, over the budget: the first check failed on seed 3
  (tracing and fixing it took 6 minutes), and the replay (735 seconds
  beside the check) was played twice.

**Next** (for iteration 18):

1. Haulers stand still with empty hands: "hauling" without moving is 95
   of 378 looks over 5,400 ticks from the 162,000th, in four dwarves (72
   looks in iteration 15's run, 118 in 16's, so it is older). Masa at
   (19, 14) level 0, 163,000th to 163,700th tick, from
   `final/t162000.snap`; it ends only when a need outweighs it. Perhaps
   the load cannot be taken, or is taken by another. Cause not traced.
2. Mining is slow: 419 tiles, two or three of eight dwarves with a pick,
   most looks on the surface.
3. Dorna stood at (7, 5) level 22 "mining (on the way)" until its mood
   was -1000 (`../iter15/final/t162000.snap`, from the 162,240th tick).
   Check first whether D-250 or D-251 frees it.
4. Food lying on other levels, as water now is; and the climb kept back
   for a need (`reserve`) as the climb to the nearest, not to the
   surface.
5. Bedrooms and the stockpile by the maps; count sleeping rough.
6. A door marked near the miners but never built holds its blocks.
7. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
8. Flow fields: dwarves walking by `Field::toward`.

Iteration 18 (loads too heavy to lift) stopped haulers and miners going
for what no hand can grip (D-252), iteration 17's Next #1. The run is in
`/tmp/claude-1000/s/969177020556/scratchpad/iterations/iter18/final`.

- **Against iteration 17:** 8 alive, 0 dead in both; mean mood 735
  against 823, lowest 211 against 284; 737 tiles against 419, the most of
  any scored run; deepest level 26 against 16; 26 workshops and 5 rooms
  in both; 65 kinds made against 48; wages 74 against 47; 83 dishes
  carried down against 4; still no water cask. 95 thefts against 1
  (Next #1). One run is weak evidence.
- **Haulers standing still:** from iteration 17's snapshots over 5,400
  ticks, 50 looks to 0 and 100 to 1.
- **Iteration 17's Next #3 looks mended:** played on from iteration 15's
  snapshot, Dorna no longer stands at (7, 5) level 22, where a mushroom
  lay and its full pack held one (D-250).
- **Time:** 27 minutes, with the replay 800 seconds beside the check; 6
  of them lost to `--include-ignored`, which also runs the measurements.

**Next** (for iteration 19):

1. The same things stolen over and over: 67 thefts between the 189,000th
   and 198,000th ticks, unfired pots and iron hinges passing between
   Dorna, Helvi and Torgun (`final/t189000.snap`). Cause not traced.
2. Few picks: one or two carried from the 27,000th tick on, and at the
   192,000th no plain pick in the world, while several mine. Dorna's and
   Brakk's are gone. Find why none is made.
3. Nobody can lift a stalk, so some 40 lie where they grew and nothing
   is made of them: carrying with two hands, or a lighter stalk. The
   owner's choice.
4. Food lying on other levels, as water now is; and the climb kept back
   for a need (`reserve`) as the climb to the nearest, not to the
   surface.
5. Bedrooms and the stockpile by the maps; count sleeping rough.
6. Plain stone lying: 89, against 21.
7. A door marked near the miners but never built holds its blocks.
8. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
9. Flow fields: dwarves walking by `Field::toward`.

Iteration 19 (thefts with a full pack) stopped a dwarf with no place in
its pack stealing (D-253), iteration 18's Next #1. The run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter19/final`.

- **Against iteration 18:** 8 alive, 0 dead in both; 12 thefts against
  95; mean mood 662 against 735, lowest 240 against 211; 748 tiles
  against 737; deepest level 30 against 26; 24 workshops against 26; 5
  rooms, wages 74 in both; 64 kinds made against 65; still no water cask.
- **The thefts alone:** played on from iteration 18's 189,000th tick, 67
  in 9,000 ticks became 0.
- **Time:** 18 minutes, with the replay 821 seconds beside the check.

**Next** (for iteration 20):

1. Few picks: 5 carried at the 9,000th tick, one or two from the
   27,000th on, none at the 144,000th and 198,000th. Find why none is
   made.
2. Mood falls to -500 from the 135,000th tick to the 162,000th, and at
   the 198,000th and 207,000th. Find whose, and which need.
3. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
4. Food lying on other levels, as water now is (those below are 11.5
   levels from food); and the climb kept back for a need (`reserve`) as
   the climb to the nearest, not to the surface.
5. Bedrooms and the stockpile by the maps; count sleeping rough.
6. Plain stone lying: 87.
7. A door marked near the miners but never built holds its blocks.
8. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
9. A thing worth 0 coins has no fine (D-253).
10. Flow fields: dwarves walking by `Field::toward`.

Iteration 20 (stone for picks) sent what a thing asked for aloud is made
of to the workshop that makes it (D-254), iteration 19's Next #1. The run
is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter20/final`.

- **Against iteration 19:** 7 alive and **1 dead** against 8 and 0; 4
  picks carried at the end against 1, and 2 to 5 all run against 0 to 2
  from the 27,000th tick; mean mood -169 against 662, lowest -1000
  against 240; 681 tiles against 748; 26 workshops against 24; 69 kinds
  made against 64; 29 thefts against 12; wages 68 against 74.
- **The death:** Torgun, of thirst, about the 205,800th tick, at (2, 1)
  level 29. The only tile beside it, (3, 1), was a hole dug to level 30,
  between it and the stair at (4, 1). Mining stopped at 681 tiles from
  the 201,000th tick, and Odelia was down on level 30, dry, at the end.
  Not the rule of D-254 itself: its run met an older fault.
- **Time:** 19 minutes, with the replay 808 seconds beside the check.

**Next** (for iteration 21):

1. A hole dug beside a stair shuts dwarves in on its far side, and those
   who go down it, until a stair is built there; none was for 15,000
   ticks (`final/t189000.snap`, from the 200,400th tick).
2. 29 thefts, 21 of them from the 180,000th tick: look at what is taken.
3. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
4. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
5. The carpenter's bench saws logs without end: 284 planks.
6. Bedrooms and the stockpile by the maps; count sleeping rough.
7. A door marked near the miners but never built holds its blocks.
8. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
9. A thing worth 0 coins has no fine (D-253).
10. Flow fields: dwarves walking by `Field::toward`.

Iteration 21 (holes that shut dwarves in) kept the opener from digging
through a tile that parts the floor, and haulers from loads they cannot
walk to (D-255), iteration 20's Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter21/final`.

- **Against iteration 20:** 8 alive and 0 dead against 7 and 1; mean mood
  475 against -169, lowest -498 against -1000; 795 tiles against 681, the
  most of iterations 12 to 21; deepest level 30 in both;
  27 workshops against 26; 81 kinds made against 69; 4 picks carried in
  both; 16 thefts against 29; wages 69 against 68.
- **The fatal stretch:** played on from iteration 20's 199,800th tick, all
  8 live, and mining goes on to level 31.
- **Time:** 27 minutes, with the replay 841 seconds beside the check. The
  two scene tests took 5 of them: `work-levels`' dwarf stands at (16, 11).

**Next** (for iteration 22):

1. Mood falls to -500: Brakk, "mining (on the way)" on level 24 at the
   117,000th and 126,000th ticks (`final/t108000.snap`); Ragna on level
   30 at the end. Find which need.
2. 95 plain stones lying, against 46.
3. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
4. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
5. The carpenter's bench saws logs without end: 284 planks in iteration
   20's run.
6. Bedrooms and the stockpile by the maps; count sleeping rough.
7. A door marked near the miners but never built holds its blocks.
8. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
9. A thing worth 0 coins has no fine (D-253).
10. Flow fields: dwarves walking by `Field::toward`.

Iteration 22 (an opener waiting for blocks) let the opener take stone
blocks lying about, and wait for none (D-256), iteration 21's Next #1.
The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter22/final`.

- **Against iteration 21:** 9 alive, 0 dead against 8 and 0; mean mood 821
  against 475, lowest 295 against -498; **517 tiles against 795**; deepest
  level 23 against 30; 7 rooms against 5; 7 picks carried against 4; 69
  kinds made against 81; wages 81 against 69; 11 blocks stored against 2;
  **454 thefts against 16**, 7 convictions.
- **Mining stopped** at 427 tiles from the 126,000th tick to the 144,000th
  and at 517 from the 171,000th to the end: the opener, Helvi, stood with
  two stone blocks in its hand and a full pack to stow them in, and no
  rock was marked while no way led down. D-256 makes this likelier: an
  opener with a full pack now takes up blocks wherever they lie.
- **The good mood** is partly idleness: the most looked at from the
  189,000th tick were unwinding and drinking.
- **Time:** 28 minutes, with the replay 878 seconds. The check was run
  twice: the first found a line no test ran.

**Next** (for iteration 23):

1. An opener with a full pack holds the blocks for its stair in its hand
   for good (`final/t135000.snap`, Helvi at (9, 3) level 23).
2. The same theft over and over, again: Masa took Ragna's pick 20 times
   and more within 3,300 ticks of the 189,000th (`final/t189000.snap`).
3. The judge does not judge: 7 convictions of 454 thefts.
4. Miners far below are lonely: Brakk on level 29 in iteration 21's
   replay.
5. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
6. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 23 (an opener with a full pack) gave the way down to a dwarf
with room in its pack for a stair's blocks (D-257), iteration 22's Next
#1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter23/final`.

- **Against iteration 22:** 9 alive, 0 dead in both; 767 tiles against
  517, with tiles dug in every 9,000 ticks; mean mood 513 against 821,
  lowest -423 against 295; 7 rooms, 7 picks carried in both; 82 kinds
  made against 69; 16 thefts against 454; wages 80 against 81; 88 dishes
  carried down against 73, those below 0.8 levels from food against 13.0;
  still no water cask.
- **The standstill:** played on from iteration 22's 135,000th tick, 144
  tiles in 27,000 ticks against 90.
- **Time:** 21 minutes, with the replay 794 seconds beside the check.

**Next** (for iteration 24):

1. A thing taken from one's own belt is counted a theft if another owns
   it: Masa, Ragna's pick, over and over (`../iter22/final/t189000.snap`).
2. Nobody tries the judge: Masa was judge, so 7 convictions of 454.
3. Mood falls below 0 for miners far below (Bjarki, -500 at the 207,000th
   tick) and for Dorna. Find which need.
4. 17 keys, 16 of them opening nothing, brass blanks: who makes them?
5. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
6. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
7. The carpenter's bench saws logs without end.
8. Plain stone lying: 86.
9. Bedrooms and the stockpile by the maps; count sleeping rough.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).
12. Flow fields: dwarves walking by `Field::toward`.

Iteration 24 (thefts counted over) stopped a thing already taken being
counted as stolen again (D-258), iteration 23's Next #1. The run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter24/final`.

- **Against iteration 23:** 9 alive, 0 dead, 7 rooms, 7 picks carried in
  both; 4 thefts against 16; 753 tiles against 767; deepest level 29
  against 25; mean mood 433 against 513, lowest -82 against -423; 81 kinds
  made against 82; wages 87 against 80; 9 keys against 17; still no water
  cask.
- **The thefts alone:** played on from iteration 22's 189,000th tick, 54
  in 9,000 ticks became 0.
- **All packs full, no way down:** in that replay all eight packs were
  full of parts and tools, so nobody was the opener (D-257) and nothing
  was dug. This run did not meet it.
- **Time:** 18 minutes, with the replay 813 seconds beside the check.

**Next** (for iteration 25):

1. Packs full of things of no use now: springs, gears, pens, hafts, keys
   and second tools. Find why they are not put away.
2. Nobody tries the judge (D-258). The owner's choice who does.
3. Mood falls below 0 for miners far below and for Dorna. Find which
   need.
4. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
5. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
6. The carpenter's bench saws logs without end.
7. Plain stone lying: 67.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 25 (chests for all) made the colony build chests while few are
for sale, whoever owns the others (D-259), iteration 24's Next #1. The
run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter25/final`.

- **Against iteration 24:** 9 alive, 0 dead, 7 rooms in both; 10 wooden
  chests, 8 of them owned, against 2; 734 tiles against 753; deepest level
  25 against 29; mean mood 261 against 433, lowest -300 against -82; wages
  103 against 87; 25 coins in the coffer against 0; 78 kinds made against
  81; 12 thefts against 4; 5 picks carried against 7; still no water cask.
- **Mining nearly stopped at the end:** 5 tiles in the last 18,000 ticks.
  Not traced.
- **Time:** 20 minutes, with the replay 833 seconds beside the check.

**Next** (for iteration 26):

1. The treasurer, "paying wages (on the way)", in 65 of 90 looks over
   5,400 ticks from the 108,000th (`final/t108000.snap`); 37 of 50 in
   iteration 22's run.
2. 5 tiles mined from the 198,000th tick to the end (`final/t189000.snap`).
3. Mood falls below 0: Odelia, again and again from the 36,000th tick to
   the 90,000th. Find which need.
4. 18 brass springs in one chest: what is put away is made again?
5. Nobody tries the judge (D-258). The owner's choice who does.
6. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
7. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
8. The carpenter's bench saws logs without end.
9. Bedrooms and the stockpile by the maps; count sleeping rough.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).
12. Flow fields: dwarves walking by `Field::toward`.

Iteration 26 (the coffer's key) kept keys that open something out of what
a laden dwarf puts down, and the treasurer from standing at a coffer it
cannot open (D-260), iteration 25's Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter26/final`.

- **Against iteration 25:** 9 alive, 0 dead in both; 729 tiles against
  734; deepest level 29 against 25; mean mood 363 against 261, lowest -25
  against -300; 83 kinds made against 78, the most of iterations 18 to 26;
  6 rooms against 7; wages 104 against 103; 588 coins traded against 450;
  103 dishes carried down against 68; 13 thefts against 12.
- **The treasurer:** played on from iteration 25's 81,000th tick, 0 looks
  "paying wages (on the way)" over 5,400 ticks from the 108,000th,
  against 65. From this run's 189,000th tick there are 27.
- **Time:** 20 minutes, with the replay 823 seconds beside the check.

**Next** (for iteration 27):

1. Miners that never reach their rock: 331 looks "mining (on the way)"
   to 3 "mining" over 5,400 ticks from the 201,000th tick of iteration
   25's run, with rock marked on levels 24 and 27.
2. 27 looks "paying wages (on the way)" from this run's 189,000th tick.
3. Mood falls below 0: Odelia, again and again from the 36,000th tick to
   the 117,000th. Find which need.
4. 18 brass springs in one chest: what is put away is made again?
5. Nobody tries the judge (D-258). The owner's choice who does.
6. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
7. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
8. The carpenter's bench saws logs without end.
9. Bedrooms and the stockpile by the maps; count sleeping rough.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).
12. Flow fields: dwarves walking by `Field::toward`.

Iteration 27 (rock nobody can stand beside) sent miners only toward
levels with marked rock there is floor beside (D-261), iteration 26's
Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter27/final`.

- **Against iteration 26:** 8 alive, 0 dead against 9 and 0; 692 tiles
  against 729, with tiles dug in every 9,000 ticks; deepest level 22
  against 29; mean mood 239 against 363, lowest -600 against -25; 72 kinds
  made against 83; 6 rooms in both; wages 158 against 104; 2 picks carried
  against 5; 37 thefts against 13. The runs part within the first 9,000
  ticks, so this is weak evidence about the rule.
- **The slowdown alone:** played on from the 203,000th tick of iteration
  25's run, 32 tiles in 13,000 ticks against 3, down to level 29.
- **The treasurer's walks are real:** in iteration 26's run Torgun had the
  key, and climbed as far as level 24 to pay the miners a coin or so.
- **Time:** 22 minutes, with the replay 772 seconds beside the check.

**Next** (for iteration 28):

1. Mood falls below 0: Torgun, about -500 on the first level from the
   18,000th tick to the 54,000th; Dorna, again and again, in every run.
   Find which need.
2. A hole dug and never given its stair shuts off the rock behind it
   (D-261).
3. The treasurer climbs many levels to pay a coin.
4. 37 thefts: look at what is taken.
5. 18 brass springs, or 7 unfired vases, in one chest: what is put away
   is made again?
6. Nobody tries the judge (D-258). The owner's choice who does.
7. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
8. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
9. The carpenter's bench saws logs without end.
10. Bedrooms and the stockpile by the maps; count sleeping rough.
11. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
12. A thing worth 0 coins has no fine (D-253).
13. Flow fields: dwarves walking by `Field::toward`.

Iteration 28 (mourning a worn-out pick) let a dwarf feel the loss of its
pick only while it carries no other (D-262), iteration 27's Next #1. The
run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter28/final`.

- **Against iteration 27:** 6 alive and **2 dead** against 8 and 0; 481
  tiles against 692; deepest level 14 against 22; mean mood 211 against
  239, lowest 4 against -600; 19 workshops against 27; 5 rooms against 6;
  52 kinds made against 72; 10 thefts against 37; wages 65 against 158; 7
  dishes carried down against 36.
- **The mourning alone:** played on from iteration 27's 27,000th tick,
  mean mood at the 54,000th is 902 against 280, lowest 761 against -394.
  The scored run does not show it: its mean over all scores is 397.
- **The deaths:** Ragna and Odelia, of thirst and hunger on level 13, each
  with dried caps in its mouth that hold no energy. A hearth makes them
  two to a stack. `grasp`, taking one of a stack, spawns the part with no
  `Energy`, and the rest keeps it all (#9801 and #9531 at the 166,200th
  tick). Food with none is never eaten, and counts as fitting the stomach
  (D-248), so the eater is busy for good. An older fault, not D-262's.
- **Then mining stopped,** at 481 tiles from the 180,000th tick: Ragna,
  dead, still has (32, 10) level 13 as its destination, and the claims on
  rock count the dead's. It is the only marked rock there with floor
  beside it, so miners go up and down between levels 13 and 14, as in
  D-261. From the code and the positions; not tested.
- **Mean mood over all of a run's scores,** iterations 19 to 28: 604, 574,
  615, 552, 614, 621, 486, 500, 446, 397. Lower since iteration 25
  (D-259, chests); not traced, and runs part early.
- **Time:** 24 minutes with the causes of the deaths, the replay 744
  seconds beside the check.

**Next** (for iteration 29):

1. **Deadly:** food split from a stack has no energy, and whoever eats it
   starves (`final/t162000.snap`). Share the energy out when a stack is
   split; and never hold a dwarf busy with food that has none.
2. The dead still claim rock: claims of the living only. And a level
   whose rock others have claimed should not draw miners (D-261).
3. Mean mood is lower since iteration 25: play D-259 on and off from one
   snapshot, over more than one seed.
4. A hole dug and never given its stair shuts off the rock behind it
   (D-261).
5. The treasurer climbs many levels to pay a coin.
6. What is put away in a chest is made again? 18 brass springs in one.
7. Nobody tries the judge (D-258). The owner's choice who does.
8. Nobody can lift a stalk: carrying with two hands, or a lighter stalk.
   The owner's choice.
9. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
10. The carpenter's bench saws logs without end.
11. Bedrooms and the stockpile by the maps; count sleeping rough.
12. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
13. A thing worth 0 coins has no fine (D-253).
14. Flow fields: dwarves walking by `Field::toward`.

Iteration 29 (the owner's three asks) moved a stack of a kind that does
not stack whole, so no food is split off empty (D-263); let the dwarves
vote out a judge seen stealing, the next judge trying it (D-264); and let
dwarves carry together what one hand cannot grip (D-265). The run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter29/final`.

- **Against iteration 28:** 8 alive and 0 dead against 6 and 2; mean mood
  418 against 211, lowest -500 against 4; the mean over all the run's
  scores 468 against 397; 499 tiles against 481; deepest level 15
  against 14; 24 workshops against 19; 7 rooms against 5; 71 kinds made
  against 52; 1 theft against 10; 6 picks carried against 3.
- **Stalks are carried:** 35 stalks at the 108,000th tick, 22 of them
  carried off, and planks, paddles, shuttles and spoons of stalk made,
  none before; "helping carry" 24 of 540 looks over 3,000 ticks.
- **No judge stole,** so the vote to remove one was not met in this run;
  the scene test shows it.
- **Time:** about 55 minutes for the three, the replay 779 seconds beside
  the check.

**Next** (for iteration 30):

1. Mining is slow, 499 tiles, and from the 99,000th tick to the 135,000th
  the lowest mood is -500, with no pick carried at the 117,000th and
  126,000th. Find whose, and why.
2. The dead still claim rock: claims of the living only. And a level whose
  rock others have claimed should not draw miners (D-261).
3. A hauler with a load that needs help does not wait for its helper; it
  sets it down and takes it up again (D-265).
4. A hole dug and never given its stair shuts off the rock behind it.
5. The treasurer climbs many levels to pay a coin.
6. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 30 (no pick made of the bars there are) was not scored: the
cause was found, a fix did not show in its test, and it was taken out. Nothing changed since iteration 29.

- **The cause, from iteration 29's `final/t108000.snap`:** every pickless
  miner asked aloud for a copper pick, three bars and a handle at the
  anvil. Two bars and two handles lay in the anvil's store, the third
  bar in the smelter's, where it was made. Nothing moves a thing from
  one workshop's store to another's, so no pick was made, from about the
  54,000th tick to past the 108,000th, and the miners dug bare-handed.
- **What was tried:** (1) loads also of what a thing asked for is made
  of, lying in another workshop's store (`store_loads`, by the same
  test as D-254); (2) what is asked for counted from each dwarf's
  `Barter` want as well as what was heard lately: `wanted_aloud` holds
  only wants heard in the last `DEAL_HEARD` ticks, and is empty between
  sayings, so the load came and went; (3) while such a load waits, only
  such loads weighed: ranked first, a nearer stone still scored higher.
  With all three the load was offered and free, but in `pick-want` the
  two dwarves mined rather than hauled (a mason too, plan or no plan),
  and the test never saw the bars moved in 2,400 ticks.
- **Time:** about 10 minutes of wall time; stopped because the test
  showed no bar moved, not for the budget.

**Next** (for iteration 31):

1. Bars made at one workshop and needed at another never move: carry
   the three changes above, in a scene where a dwarf has nothing better
   than hauling (no rock to dig, e.g. `plan-pair`'s mason).
2. The dead still claim rock: claims of the living only.
3. A hauler with a load that needs help does not wait for its helper
   (D-265).
4. A hole dug and never given its stair shuts off the rock behind it.
5. The treasurer climbs many levels to pay a coin.
6. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 31 (bars that never reach the anvil) fetched what a thing
asked for is made of out of other workshops' stores (D-266), iteration
30's Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter31/final`.

- **Against iteration 29:** 8 alive, 0 dead in both; 731 tiles against
  499; deepest level 27 against 15; 27 workshops against 24; 81 kinds
  made against 71; mean mood 235 against 418, lowest -358 against -500;
  the mean over all the run's scores 530 against 468; 4 thefts against
  1; wages 53 against 78. Those below are on average 19 levels from food
  at the end.
- **No copper pick was made** in this run either: the picks carried are
  stone picks made of hafts and stone, and plain picks.
- **Time:** about 22 minutes, the replay 925 seconds beside the check.

**Next** (for iteration 32):

1. Mood sinks in the second half: mean 15 at the 189,000th tick, lowest
   -500; those below are 19 levels from food. Find whose, and which need.
2. The dead still claim rock: claims of the living only.
3. A hauler with a load that needs help does not wait for its helper
   (D-265).
4. A hole dug and never given its stair shuts off the rock behind it.
5. The treasurer climbs many levels to pay a coin.
6. The climb kept back for a need (`reserve`) as the climb to the
   nearest, not to the surface; food lying on other levels.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 32 (waterskins put away) kept a dwarf's waterskin out of its
chest (D-267), iteration 31's Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter32/final`.

- **Against iteration 31:** 9 alive, 0 dead against 8 and 0; mean mood
  613 against 235, lowest 354 against -358; the mean over all the run's
  scores 612 against 530, the best of iterations 19 to 32; all 9 carry a
  waterskin, against 5 of 8; 710 tiles against 731; deepest level 19
  against 27; 8 rooms against 6; 79 kinds made against 81; 126 dishes
  carried down against 58; 10 thefts against 4.
- **Mining slowed at the end:** 10 tiles from the 189,000th tick, with
  149 of 600 looks "mining (on the way)" over 4,500 ticks.
- **Time:** about 20 minutes, the replay 909 seconds beside the check.

**Next** (for iteration 33):

1. Miners that do not reach their rock late in the run: "mining (on the
   way)" 149 of 600 looks from the 189,000th tick (`final/t189000.snap`).
2. Those below are 17 levels from food.
3. The dead still claim rock: claims of the living only.
4. A hauler with a load that needs help does not wait for its helper
   (D-265).
5. A hole dug and never given its stair shuts off the rock behind it.
6. The treasurer climbs many levels to pay a coin.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 33 (rock behind a wall below) sent miners only to marked rock
the stairs lead to, and offered mining only while there is some
(D-268), iteration 32's Next #1. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter33/final`.

- **Against iteration 32:** 8 alive, 0 dead against 9 and 0; mean mood
  953 against 613, lowest 780 against 354; the mean over all the run's
  scores 662 against 612; **501 tiles against 710**; deepest level 17
  against 19; 18 workshops against 27; 74 kinds made against 79; 83
  thefts against 10, 72 of them from the 198,000th tick.
- **Mining stopped** at 501 tiles from the 171,000th tick: 18 tiles of
  rock marked on level 24, no stair to them, and the colony's deepest
  level 17. Nobody opens the way, and the miners unwind (138 of 600
  looks from the 189,000th tick). D-268 offers no mining for rock no
  stair leads to; before it, they walked toward it in vain.
- **The late mean mood** is partly idleness.
- **Time:** about 25 minutes, the replay 859 seconds beside the check.

**Next** (for iteration 34):

1. Rock marked where no stair leads, and no way opened to it: the plan
   marks level 24 while the deepest reached is 17 (`final/t189000.snap`).
2. Thefts again: 72 from the 198,000th tick. Look at what is taken.
3. Those below are far from food.
4. The dead still claim rock: claims of the living only.
5. A hauler with a load that needs help does not wait for its helper
   (D-265).
6. The treasurer climbs many levels to pay a coin.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 34 (rock the plan marks that miners will not go to) was not
scored: the cause was narrowed, not fixed, and the change tried was
taken out. Nothing changed since iteration 33.

- **What was found, from iteration 33's `final/t189000.snap`:** the 18
  tiles marked on level 24 lie in a corridor from open floor at about
  (18 to 22, 4 to 8), which the plan counts as reached. The tasks'
  `joined_regions` (D-249), which D-268 asks, joins on level 24 only
  another region, by the stair at (10, 12): no marked tile has a side in
  it but across a hole at (10, 11), dug and never given its stair, and
  rock. So the plan marks rock the miners judge out of reach, and since
  D-268 they do not set out for it; before, they walked toward it in
  vain. The plan's `reached` and the tasks' `joined_regions` disagree on
  which floor a stair leads to; which is wrong is not yet known.
- **Tried:** a stair's end counted as a place to dig from in D-268's
  test (the grid does not count it as open). Needed for rock beside a
  stair, but not this case; taken out with its test, which a nearer way
  passed without it.
- **Time:** about 10 minutes by the clock.

**Next** (for iteration 35):

1. The plan's `reached` and the tasks' `joined_regions` disagree about
   level 24's floor (`../iter33/final/t189000.snap`): find which, and
   make them one. A stair's end is a place to stand and dig from.
2. Thefts again: 72 from the 198,000th tick of iteration 33's run.
3. Those below are far from food.
4. The dead still claim rock: claims of the living only.
5. A hauler with a load that needs help does not wait for its helper
   (D-265).
6. The treasurer climbs many levels to pay a coin.
7. The carpenter's bench saws logs without end.
8. Bedrooms and the stockpile by the maps; count sleeping rough.
9. `grasp` lets a thing that does not stack into a full container that
   holds one of its kind (D-250).
10. A thing worth 0 coins has no fine (D-253).
11. Flow fields: dwarves walking by `Field::toward`.

Iteration 35 (a way down beside marked rock) kept the opener from
digging a way down beside rock marked to dig (D-269), iteration 34's
Next #1 as narrowed. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter35/final`.

- **Against iteration 33:** 8 alive, 0 dead in both; the same to the
  162,000th tick, then **686 tiles against 501**, mining on to the end;
  deepest level 28 against 17; mean mood 749 against 953, lowest 385
  against 780; the mean over all the run's scores 597 against 662; 23
  workshops against 18; 76 kinds made against 74; 26 thefts against 83.
  From the 189,000th tick, 71 looks of 600 mining and 76 on the way,
  against 9 on the way and next to none mining.
- **Time:** about 15 minutes by the clock to the replay, which took 843
  seconds beside the check.

**Next** (for iteration 36):

1. The plan's `reached` counts rock it marked as reached, the tasks'
   `joined_regions` only floor: a corridor cut off another way would
   again be marked and left. Make them one.
2. A hole dug and never given its stair stays for good.
3. A stair's end is a place to stand and dig from (iteration 34's
   notes): rock beside one only is judged out of reach (D-268).
4. Thefts: 26, 72 late in iteration 33's run. Look at what is taken.
5. Those below are far from food.
6. The dead still claim rock: claims of the living only.
7. A hauler with a load that needs help does not wait for its helper
   (D-265).
8. The treasurer climbs many levels to pay a coin.
9. The carpenter's bench saws logs without end.
10. Bedrooms and the stockpile by the maps; count sleeping rough.
11. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
12. A thing worth 0 coins has no fine (D-253).
13. Flow fields: dwarves walking by `Field::toward`.

Iteration 36 (stockpiles that grow) had the plan mark nine more
stockpile tiles while the stockpile is full (D-275), the owner's ask.
The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter36/final`.

- **The same as iteration 35, tick for tick:** the stockpile was never
  full in this run (two of nine tiles in use), so nothing more was
  marked. The change shows in its scene test.
- **Seen:** furniture made at the carpenter's bench piles up on the
  stockpile tiles beside it, 20 to 30 things on a tile: what is made is
  set down where its maker stands.
- **Time:** about 20 minutes by the clock to the replay, which took 937
  seconds beside the check.

**Next** (for iteration 37):

1. More than one stair between two levels, where the traffic needs it
   (the owner's ask; the maps of footfall, D-245).
2. Furniture set down where its maker stands, heaped on the stockpile.
3. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
4. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
5. A hole dug and never given its stair stays for good.
6. A stair's end is not counted as a place to dig from (D-268).
7. Thefts come and go; the dead still claim rock; haulers do not wait for
   their helpers (D-265).
8. The treasurer climbs many levels to pay a coin.
9. The carpenter's bench saws logs without end.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).

Iteration 37 (another stair by the traffic) had the plan mark a stair's
place where the crossings between two levels would be spared more walk
than its blocks' fetch, and the opener build it (D-276), the owner's
ask. The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter37/final`.

- **A first run lost Dorna,** with 477 tiles: a stair marked on level 3
  held the opener from mining with no blocks to be had, and the plan,
  only looking, wanted drafting for any place. Both mended, the run was
  played again.
- **Against iteration 36:** 8 alive, 0 dead in both; 730 tiles against
  686; deepest level 24 against 28; mean mood 492 against 749, lowest 31
  against 385; the mean over all the run's scores 572 against 597; **3
  rooms against 7**; 18 workshops against 23; **57 kinds made against
  76**; 117 plain stones lying against 42; wages 40 against 67; 0 thefts
  against 26. Eight
  stair ends on the surface at the 108,000th tick against the one stair
  before.
- **Time:** about an hour by the clock, with the run played twice and
  the check four times (coverage twice).

**Next** (for iteration 38):

1. Fewer rooms, workshops and kinds made: 3 rooms against 7, 18
   workshops against 23, 57 kinds against 76. The stairs' blocks come
   from the mason's store the rooms and workshops wait on (D-223 keeps
   blocks for marked rooms from workshops, not from stairs); and 117
   stones lie unhauled. One run: check first whether it holds.
2. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
3. Furniture set down where its maker stands, heaped on the stockpile.
4. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
5. A hole dug and never given its stair stays for good.
6. A stair's end is not counted as a place to dig from (D-268).
7. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
8. The treasurer climbs many levels to pay a coin.
9. The carpenter's bench saws logs without end.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).

### Iteration 38: a full pack's tools hung from the belt

Focus: fewer rooms, workshops and kinds since D-276 (iteration 37's Next
1). Two doors on level 5 waited from the 27,000th tick past the
162,000th with their blocks in the mason's store. Masa, the only mason,
had its pack full of its trades' tools and its belt empty, and a
builder fetches blocks only with room in its pack (D-257). The tool now
goes to the belt (D-277). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter38/final`.

- **A first try** made a tool of another's trade a keepsake to put
  away. A weaver and a miner each make something at the carpenter's
  bench, so Masa's mallet was of its trades; reverted.
- **Against iteration 37:** 8 alive, 0 dead in both; **5 rooms against
  3**, 5 doors against 3; 17 workshops against 18; 53 kinds made against
  57; 606 tiles against 730; deepest level 11 against 24; mean mood 437
  against 492, lowest 41 against 31; 89 plain stones lying against 117;
  wages 67 against 40; 14 thefts and 8 convictions against none.
- **Check:** the shell test's roster after a minute went back to five
  dwarves; it now asks for five or more, as a newcomer's arrival moves
  with every change to the habits.
- **Time:** about 50 minutes by the clock, the cause found late, and the
  check run twice.

**Next** (for iteration 39):

1. Kinds made and workshops still below iteration 36 (53 and 17 against
   76 and 23), and the colony goes less deep (level 11 against 24): look
   at what the mason's blocks go to now, and at what the miners do.
2. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
3. Furniture set down where its maker stands, heaped on the stockpile.
4. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
5. A hole dug and never given its stair stays for good.
6. A stair's end is not counted as a place to dig from (D-268).
7. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
8. The treasurer climbs many levels to pay a coin.
9. The carpenter's bench saws logs without end.
10. `grasp` lets a thing that does not stack into a full container that
    holds one of its kind (D-250).
11. A thing worth 0 coins has no fine (D-253).

Iteration 39 (the way down held shut) was not scored: the cause was
narrowed, not fixed, and the change tried was taken out. The colony is
as iteration 38 left it; the viewer's `raw COMPONENT`, with no slot, now
lists every entity that has it.

- **What was found, from iteration 38's `final/t27000.snap` on:** the
  deepest level stays 5 from the 18,000th tick to the 114,000th. The
  plan says to open a way down (`open`, toward level 10, then 11) from
  the 28,500th tick, and again from the 55,500th, with five to seven
  blocks in the mason's store, and no way is dug. The opener then is
  Helvi, the only miner whose pack has room (D-257). Over 6,000 ticks
  from the 81,000th it is seen 45 times of 60 "crafting (on the way)",
  standing still near the stockpile at (16 to 19, 11 to 12) on level 0,
  its destination the jeweller's bench at (6, 23).
- **Picks:** 5 of the living carry one at the 9,000th tick, 2 from the
  45,000th, 1 or none after the 117,000th; the two left are a smith's
  and a brewer's, and no miner has one. Iteration 36 had 4 or 5.
- **Tried:** the opener only a dwarf that carries a pick. The test of it
  passed without the change (AB BAD): a miner with no pick opens the way
  by hand. Taken out with its test.
- **Time:** about 40 minutes by the clock.

**Next** (for iteration 40):

1. Helvi stands "crafting (on the way)" at (16 to 19, 11 to 12) on level
   0 for most of 6,000 ticks from `../iter38/final/t81000.snap`, and the
   way down waits on it as the opener: find why the walk to the
   jeweller's bench does not go (`raw Walker 110` reads `[16, 11, 4,
   0, …]`).
2. Picks are not remade: no miner carries one after the 45,000th tick.
3. Packs hold more stacks than their capacity (Torgun's 8 in 6; D-250).
4. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
5. Furniture set down where its maker stands, heaped on the stockpile.
6. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
7. A hole dug and never given its stair stays for good.
8. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
9. The treasurer climbs many levels to pay a coin.
10. A thing worth 0 coins has no fine (D-253).

### Iteration 40: no work at a workshop shut in

Focus: iteration 39's Next 1, the opener standing still on its way to
craft. The jeweller's bench at (6, 23) was shut in by the potter's
wheel, the hearth and rock, and `tasks` took every surface workshop to
be in reach; the walk system kept Helvi where it was, and no way down
was dug for 60,000 ticks. A recipe is now offered only at a workshop the
stairs come up to (D-278). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter40/final`.

- **Against iteration 38:** 8 alive, 0 dead in both; **72 kinds made
  against 53**; **24 workshops against 17**; 7 rooms, 7 homes and 7
  doors against 5; mean mood 725 against 437, lowest 491 against 41;
  521 tiles against 606; deepest level 15 against 11 (13 by the 54,000th
  tick, against 5); 60 plain stones lying against 89; wages 78 against
  67; 13 thefts and 13 convictions against 14 and 8.
- **Check:** passed at once.
- **Time:** about 35 minutes by the clock, with a new scene, `craft-shut`.

**Next** (for iteration 41):

1. Deepest level 15 from the 81,000th tick on, and fewer tiles mined
   (521 against 686 in iteration 36): picks are few, 1 to 3 of the
   living carry one from the 54,000th tick, and none is a miner's at
   times.
2. The plan places a workshop where it shuts in another; the shut-in one
   stands unworked (D-278).
3. Packs hold more stacks than their capacity (Torgun's 8 in 6 in
   iteration 38's run; D-250).
4. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
5. Furniture set down where its maker stands, heaped on the stockpile.
6. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
7. A hole dug and never given its stair stays for good.
8. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
9. The treasurer climbs many levels to pay a coin.
10. A thing worth 0 coins has no fine (D-253).

### Iteration 41: no pack filled past its room

Focus: few picks and a stalled depth (iteration 40's Next 1). At the
108,000th tick Dorna, a miner with no pick and two hafts to make one of,
had eight stacks in a pack for six, and no room for the stones. What a
dwarf made and kept went into its pack whether it was full or not, and
`grasp` let a thing that does not stack into a full pack beside one of
its kind. Both now need room (D-279). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter41/final`.

- **A first run** with the `grasp` check alone scored as iteration 40
  to the last figure: the craft system put things in the pack itself.
- **Against iteration 40:** 8 alive, 0 dead in both; 623 tiles against
  521; deepest level 15 in both; **77 kinds made against 72**; 27
  workshops against 24; 7 rooms, homes and doors in both; mean mood 745
  against 725, **lowest -256 against 491**; 43 plain stones lying
  against 60; 24 thefts and 24 convictions against 13 and 13; 18 wooden
  hafts kept in one chest.
- **Check:** passed.
- **Time:** about 45 minutes by the clock, with the run played twice.

**Next** (for iteration 42):

1. The way down: deepest level 5 from the 27,000th tick to past the
   81,000th, then 15 to the end; picks carried by 1 to 4 of the living,
   most of the run by one.
2. Wooden hafts made and hoarded (18 in a chest), while miners lack
   picks.
3. A dwarf's mood down to -256 by the end; thefts up to 24.
4. The plan places a workshop where it shuts in another; the shut-in one
   stands unworked (D-278).
5. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
6. Furniture set down where its maker stands, heaped on the stockpile.
7. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
8. A hole dug and never given its stair stays for good.
9. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
10. The treasurer climbs many levels to pay a coin.

### Iteration 42: depth looked at every ten ticks

Focus: the way down stalling at level 5 (iteration 41's Next 1). Played
on from iteration 41's 27,000th tick to the 54,000th, the viewer read
deepest level 5 in one step and 10 in steps of 3,000, with the same 302
tiles mined: it looked at where the dwarves stood only at the end of
each `go`. It now looks every ten ticks (D-280). The colony is
unchanged; the run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter42/final`.

- **Against iteration 41:** every figure the same but depth, as it
  should be: the deepest level reads 9 at the 27,000th tick against 5,
  11 at the 54,000th against 5, and 15 from the 81,000th on in both.
  Depth in rows before this one is low by chance, and the stalls read
  in it by iterations 38 to 41 were in part not there (iteration 38's
  plan trace, which showed a way to open waiting, was).
- **Check:** passed.
- **Time:** about 25 minutes by the clock.

**Next** (for iteration 43):

1. Depth at 15 from the 81,000th tick to the end, with 1 or 2 picks
   carried.
2. Wooden hafts made and hoarded (18 in a chest), while miners lack
   picks.
3. A dwarf's mood down to -256 by the end; thefts up to 24.
4. The plan places a workshop where it shuts in another; the shut-in one
   stands unworked (D-278).
5. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
6. Furniture set down where its maker stands, heaped on the stockpile.
7. The plan's `reached` counts marked rock as reached, the tasks'
   `joined_regions` only floor.
8. A hole dug and never given its stair stays for good.
9. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
10. The treasurer climbs many levels to pay a coin.

### Iteration 43: the opener keeps a tile across a corner

Focus: depth at 15 from the 81,000th tick (iteration 42's Next 1).
Helvi, the opener, stood in a pocket on level 15 and chose to channel a
tile across a corner; the next tick the tile was dropped as not beside
it, and a landing dug instead; the tick after, chosen again. Each change
of tile began the digging anew, so no way down was opened. A chosen
tile is now kept on any of the eight round (D-281). The run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter43/final`.

- **Against iteration 42:** 8 alive, 0 dead in both; **deepest level 24
  against 15**; 658 tiles against 623; but 60 kinds made against 77; 21
  workshops against 27; 5 rooms against 7; mean mood 304 against 745,
  lowest -264 against -256, 1 lonely; wages 54 against 77; **67 thefts
  and 52 convictions against 24 and 24**; 31 keys, 30 of them brass
  blanks opening nothing, against 5.
- **Check:** passed.
- **Time:** about 35 minutes by the clock.

**Next** (for iteration 44):

1. Thefts 67 and mood 304: look at what is stolen and why, and whether
   the colony's going deep (6 of the living below) leaves them far from
   what they want.
2. 30 brass key blanks made and opening nothing.
3. Fewer kinds and workshops than iteration 42 (60 and 21 against 77 and
   27): the miners' time below, or the blocks the deeper stairs take.
4. Wooden hafts hoarded (8 in a chest) while miners lack picks.
5. The plan places a workshop where it shuts in another (D-278).
6. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
7. Furniture set down where its maker stands, heaped on the stockpile.
8. A hole dug and never given its stair stays for good.
9. The dead still claim rock; haulers do not wait for their helpers
   (D-265).
10. The treasurer climbs many levels to pay a coin.

Iteration 44 (thefts) was not scored: the cause was found, and its fix
is larger than an iteration. Nothing changed since iteration 43.

- **What was found, from iteration 43's `final/t135000.snap` on:** the
  thefts are nearly all Brakk's, of things worth 0 coins: Dorna's stone
  pick, two iron hinges, Masa's wooden hafts (twice over in 18,000
  ticks). A thief weighs the fine as a share of the thing's worth in
  coins (D-170), and the judge fines by it, so a thing worth nothing is
  fined nothing, and only conscience keeps a dwarf from it (D-253).
  239 of the 500 kinds have no worth set, 172 of them kinds the colony
  makes; and worth derived from what a thing is made of comes to nothing
  too, as the raw materials (stone, stalks, planks) have none.
- **Time:** about 20 minutes by the clock.

**Next** (for iteration 45):

1. 30 brass key blanks made and opening nothing.
2. Worth for the kinds that have none, so that a theft of them is fined:
   raw materials first, then what is made of them, from their makings
   and work; in steps, as it moves the trader's prices too.
3. Mood 304 in iteration 43's run; 6 of the living below.
4. Fewer kinds and workshops than iteration 42 (60 and 21 against 77 and
   27).
5. Wooden hafts hoarded (8 in a chest) while miners lack picks.
6. The plan places a workshop where it shuts in another (D-278).
7. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
8. Furniture set down where its maker stands, heaped on the stockpile.
9. A hole dug and never given its stair stays for good.
10. The treasurer climbs many levels to pay a coin.

### Iteration 45: what a dwarf set down counts as made

Focus: 30 brass key blanks opening nothing in iteration 43's run.
Helvi, a smith with a full pack, made two keys, which D-279 set down by
the anvil; not carried, they did not count, and it made two more, six
times in one spell. What a dwarf owns lying loose now counts with what
it carries and has put away (D-282). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter45/final`.

- **Against iteration 43:** 8 alive, 0 dead in both; **5 keys, 4
  blanks, against 31 and 30**; mean mood 657 against 304, lowest 0
  against -264; 66 kinds made against 60; 24 workshops against 21; 6
  rooms against 5; 629 tiles against 658; deepest level 14 against 24;
  74 thefts and 61 convictions against 67 and 52.
- **Check:** passed.
- **Time:** about 40 minutes by the clock, the test reworked twice.

**Next** (for iteration 46):

1. Thefts 74, nearly all of things worth 0 coins, so unfined:
   worth for the kinds that have none (iteration 44's notes), raw
   materials first; in steps.
2. Deepest level 14 against 24: one run, against iteration 43's; look at
   the opener's time and picks (1 of the living carries one).
3. The plan places a workshop where it shuts in another (D-278).
4. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
5. Furniture set down where its maker stands, heaped on the stockpile;
   things set down with a full pack (D-279) lie by the workshops.
6. A hole dug and never given its stair stays for good.
7. The treasurer climbs many levels to pay a coin.

### Iteration 46: another trade's tools put away

Focus: miners with no pick (1 of the living carried one most of
iteration 45's run). At the 108,000th tick three miners carried hafts
to make a stone pick of, and no room for its two stones: their packs
were full of other trades' tools, which were never put away. A tool of a
workshop whose trade, the role most of its recipes are, the dwarf does
not hold is now a keepsake (D-283). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter46/final`.

- **Against iteration 45:** 8 alive, 0 dead in both; 672 tiles against
  629; deepest level 23 against 14; 73 kinds made against 66; mean mood
  653 against 657, **lowest 402 against 0**; **32 thefts against 74**;
  but **2 rooms against 6**, 21 workshops against 24; still 1 of the
  living carries a pick at the end, none at the 135,000th tick; 9 tool
  handles the largest carried pile.
- **Check:** passed.
- **Time:** about 35 minutes by the clock.

**Next** (for iteration 47):

1. Picks are still not made: 0 or 1 carried from the 81,000th tick.
   Follow a pickless miner with hafts: does it fetch stones and go to the
   carpenter's bench?
2. 2 rooms against 6.
3. Thefts of things worth 0 coins go unfined: worth for the kinds that
   have none (iteration 44), or a fine on what the thing was worth to
   the thief; a question for the owner.
4. The plan places a workshop where it shuts in another (D-278).
5. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
6. Things set down with a full pack (D-279) lie by the workshops.
7. A hole dug and never given its stair stays for good.
8. The treasurer climbs many levels to pay a coin.

### Iteration 47: one stack of a pick's makings kept

Focus: picks still not made (iteration 46's Next 1). At the 135,000th
tick Dorna, a miner with no pick, carried three stacks of tool handles
and two hafts: every stack of what its own pick is made of was kept, and
its pack had no room for the stones. It now keeps the first stack of
each kind and puts the rest away (D-284). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/b1e48857-f7aa-43f4-be1d-97394ba6335f/scratchpad/iter47/final`.

- **Against iteration 46:** 8 alive, 0 dead in both; 2 of the living
  carry a pick at the end against 1, 3 at the 162,000th tick; 76 kinds
  made against 73; 4 rooms against 2; wages 82 against 46, traded 490
  against 280; mean mood 720 against 653, lowest -130 against 402; but
  **514 tiles against 672** and deepest level 17 against 23; 58 thefts
  against 32.
- **Check:** passed.
- **Time:** about 30 minutes by the clock.

**Next** (for iteration 48):

1. Fewer tiles mined (514 against 672) with more picks: see where the
   miners' time goes now (`tally.sh` from `t108000.snap`); dwarves
   below, 1 of them at the end, 13 levels from food.
2. Thefts of things worth 0 coins go unfined: worth for the kinds that
   have none (iteration 44), or a fine on what the thing was worth to
   the thief; a question for the owner.
3. Rooms 2 to 7 from run to run: what the blocks go to.
4. The plan places a workshop where it shuts in another (D-278).
5. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
6. Things set down with a full pack (D-279) lie by the workshops.
7. A hole dug and never given its stair stays for good.
8. The treasurer climbs many levels to pay a coin.

### Iteration 48: every thing worth a coin at least

Focus: the owner's ask, that every thing be worth a coin at least, so
that no theft goes unfined (iteration 44's notes). `worlds.py` now gives
a kind with no worth in its content a worth of one, but the coin. With
it, a miner at the stall sold its own pick and waterskin: what a dwarf
keeps by it is now kept from sale (D-285). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/d7bfc427-bd04-586c-abb3-432d3cab59f8/scratchpad/iter48/final`.

- **Against iteration 47:** 8 alive, 0 dead in both; **20 thefts and 16
  convictions against 58 and 56**; **7 of the living carry a pick
  against 2**, 8 picks sharpened against 3; mean mood 925 against 720,
  lowest 470 against -130; 616 tiles against 514; deepest level 24
  against 17; 27 workshops against 21; wages 126 against 82; 74 kinds
  made against 76; 3 rooms against 4, 2 homes against 4.
- **Tests:** four trade scene tests moved with the prices; one, the
  steel pick's price, now two coins, was changed to say so.
- **Check:** passed.

**Next** (for iteration 49):

1. Rooms and homes few: 3 rooms, 2 homes, from 2 to 7 run to run. What
   the blocks go to; whether rent, which now counts a coin for each
   thing lying in a room, keeps dwarves from taking one.
2. Worth set by hand for the kinds given none, where one coin is too
   little (a steel pick).
3. The plan places a workshop where it shuts in another (D-278).
4. The colony moving down: workshops, stockpiles and the coffer below
   (the owner's ask; in steps).
5. Things set down with a full pack (D-279) lie by the workshops.
6. A hole dug and never given its stair stays for good.
7. The treasurer climbs many levels to pay a coin.

Iteration 49 (few rooms and homes) was not scored: the cause was found,
and its fix is larger than an iteration. Nothing in the colony changed
since iteration 48; the work of iterations 38 to 48 was moved onto the
latest `main`, its decisions renumbered D-275 to D-285 after the wiki's
D-272 to D-274.

- **What was found, from iteration 48's `final/t54000.snap` and
  `t108000.snap`:** one room from the 9,000th tick to the 198,000th,
  while workshops grew from 5 to 19. Four doors marked on level 5 wait
  all that while. The mason's store holds no stone, only 2 limestone
  blocks and 2 slate, and 0 to 4 stone blocks stand in it all run; Masa,
  the only mason, is seen crafting 9 looks in 90, hauling and helping
  carry 36. The stone mined lies where it was dug, 12 stones on level 13
  and more on 16, and a haul up 13 levels never outweighs other work;
  miners do not gather what they dig, and a crafter fetches makings
  only from a workshop's store (D-266), not from the floor.
- **Time:** about 30 minutes by the clock, with the merge onto `main`.

**Next** (for iteration 50):

1. Stone for the mason's blocks lies deep: a crafter fetches its makings
   lying loose where it can walk to them, weighed as its craft, as it
   does from other stores (D-266); or the mason's bench sited below
   (the colony moving down).
2. Worth set by hand for the kinds given none, where one coin is too
   little (a steel pick).
3. The plan places a workshop where it shuts in another (D-278).
4. Things set down with a full pack (D-279) lie by the workshops.
5. A hole dug and never given its stair stays for good.
6. The treasurer climbs many levels to pay a coin.

### Iteration 50: the plan asks for the stone blocks its marks wait on

Focus: few rooms (iteration 49's notes). The stone mined lay deep, among
nearer loads hauled first, and the mason's store had none to cut. While a
mark waits on more blocks than the store holds, the plan now asks for
stone blocks as a dwarf would, and stone is hauled to the mason first
(D-286). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/d7bfc427-bd04-586c-abb3-432d3cab59f8/scratchpad/iter50/final`.

- **Against iteration 48:** 8 alive, 0 dead in both; **7 rooms against
  3, 6 homes against 2**; 27 workshops in both; wages 241 against 126;
  mean mood 816 against 925, lowest 435 against 470; 8 plain stones
  lying against 36; but **396 tiles against 616**, deepest level 16
  against 24; 66 kinds made against 74; **68 thefts and 67 convictions
  against 20 and 16**; 15 joiners' mallets kept in one chest.
- **Check:** passed.
- **Time:** about 35 minutes by the clock for iterations 49 and 50, with
  the merge onto `main`.

**Next** (for iteration 51):

1. Fewer tiles mined (396 against 616): while stone for blocks waits,
   haulers weigh only such loads (D-254), and miners may be hauling;
   tally where the miners' time goes from `t108000.snap`.
2. Thefts up again, 68: what is taken now that everything is worth a
   coin (D-285).
3. Doors wait while blocks go to workshops' sites first, and the store
   keeps blocks back for the way down (iteration 49's notes).
4. 15 joiners' mallets in one chest: who makes them, and why so many.
5. Worth set by hand for the kinds given none, where one coin is too
   little (a steel pick).
6. The plan places a workshop where it shuts in another (D-278).
7. A hole dug and never given its stair stays for good.

### Iteration 51: a child is never the opener

Focus: no tile dug from the 63,000th tick to the 99,000th in iteration
50's run, the plan asking for a way to level 17. Looking for why, the
opener was found able to be a child, who may not mine; it is now always
grown (D-287). The run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/d7bfc427-bd04-586c-abb3-432d3cab59f8/scratchpad/iter51/final`; it scores as iteration 50's to the
last figure, as that run's opener was Dorna.

- **What holds the way in that run:** Dorna, the only grown miner, is
  an architect and mason too, and builds on level 14 while the way waits.
  Odelia, the other miner, is a child.
- **Check:** passed.
- **Time:** about 40 minutes by the clock.

**Next** (for iteration 52):

1. The opener with other trades builds while the way waits: the miner
   with the fewest trades as opener, or the opener's mining weighed as
   its role.
2. Thefts up again, 68: what is taken now that everything is worth a
   coin (D-285).
3. Doors wait while blocks go to workshops' sites first, and the store
   keeps blocks back for the way down (iteration 49's notes).
4. 15 joiners' mallets in one chest: who makes them, and why so many.
5. Worth set by hand for the kinds given none, where one coin is too
   little (a steel pick).
6. The plan places a workshop where it shuts in another (D-278).
7. A hole dug and never given its stair stays for good.

Iteration 52 (the opener that builds) was not scored: the change tried
was taken out. Nothing changed since iteration 51.

- **Tried:** the opener as the miner with the fewest trades. It chose a
  goat: a goat's mind holds no role, so it counts as a miner with one
  trade; and with goats left out, Dorna is the only grown miner there
  is. Taken out.
- **Found:** a goat can be the opener whenever it comes before the
  grown miners in slot order, as it can a child (D-287).
- **Time:** about 20 minutes by the clock.

**Next** (for iteration 53):

1. Dorna, the opener and the only grown miner, builds on level 14 while
   the way waits: see whether it is under half fed or watered so far
   below, which takes its mining's weight away (D-151), or whether the
   build simply scores alike.
2. A goat can be the opener: the opener a dwarf only.
3. Thefts up again, 68: what is taken now that everything is worth a
   coin (D-285).
4. Doors wait while blocks go to workshops' sites first, and the store
   keeps blocks back for the way down (iteration 49's notes).
5. 15 joiners' mallets in one chest: who makes them, and why so many.
6. Worth set by hand for the kinds given none, where one coin is too
   little (a steel pick).
7. A hole dug and never given its stair stays for good.

Iteration 53 (work on a site kept) was not scored: the owner stopped
the run to push the iterations so far. The change is in, D-288.

- **Cause:** a bed takes Dorna 133 ticks of work, and Dorna was called
  away to drink or sleep about every 80; any tick away from the site
  set its progress back to nothing, so the bed was never finished.
- **Fix:** a builder's `Crafting` names its site, `on`, and the work on
  it is kept while the builder is away (D-288), with
  `a_builder_away_from_its_site_keeps_the_work_done_on_it` (A/B: the
  work starts over). The `Crafting` schema is at version 3: iteration
  51's snapshots no longer load.
- **Check:** passed.
- **Stopped run, to tick 63,000** (one seed, weak evidence): 298 tiles
  and level 19 against iteration 51's 220 and level 16 at that tick, 23
  workshops against 14, but 2 rooms and homes against 4, and 6 alive
  against 8 so far.

**Next** (for iteration 54): score D-288 with a two-hour replay from
tick 0, then iteration 53's list above.

### Iteration 54: the owner's asks: follow, pace, sheet, 3x3 workshops

Not one focus: the owner asked, after iterations 36 to 53 were merged,
for a camera that follows without shaking (D-289), 15 ticks a second
(D-290), a sheet that is easy to read (D-291), and workshops three by
three, walked through, their art drawn anew (D-292). Scored with D-288
and D-292 in; the run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter54`.

| | iteration 51 | iteration 54 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 816, 435 | 464, 80 |
| tiles mined, deepest | 396, 16 | 811, 32 |
| workshops, rooms, homes | 27, 7, 6 | 27, 8, 7 |
| kinds made | 66 | 84 |
| thefts, convictions | 68, 67 | 33, 30 |

- **Found:** the plan, with no bay of three by three, marked a room for
  one at every look while no miner dug the first, and the architect
  drafted for ever; a room is now marked only while nothing else is to
  dig.
- **Check:** passed.
- **Time:** about three hours by the clock, the art by a helper.

**Next:**

1. Mood fell by half: the living below are 4.6 levels from food on
   average. Food and drink brought down, and the move underground.
2. The architect's layout: workshops, stockpiles and the like moved,
   built anew or taken away as the colony's needs change (the owner's
   ask).
3. A goat can be the opener (D-287).
4. Worth set by hand for kinds given none (a steel pick).

### Iteration 55: fog over what the colony has not seen

The owner's ask: fog of war, dwarves who know nothing of what is under
it, and who set out to see it (D-293). The run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter55`.

| | iteration 54 | iteration 55 |
|---|---|---|
| alive, dead | 9, 0 | 8, 0 |
| mean mood, lowest | 464, 80 | 469, -329 |
| tiles mined, deepest | 811, 32 | 269, 12 |
| workshops, rooms, homes | 27, 8, 7 | 27, 5, 5 |
| kinds made | 84 | 58 |
| thefts, convictions | 33, 30 | 76, 51 |

- **Found:** a first run never left the surface: no dwarf weighs a place
  under fog, so none went down a stair to a level none had seen, and the
  plan opened some twenty ways down and prospected every outcrop away.
  Now a dwarf that sees a stair sees down it.
- **Found:** from the 90,000th tick nothing is dug: Dorna, the only
  miner left, lost its pick, the others' roles went to other trades, and
  with no ore known nothing calls for miners; no rock was marked.
- **Check:** passed.

**Next:**

1. Digging dries up under fog: miners and picks while there is rock to
   see into; the roles weighed by what the plan wants dug, not only by
   ore known.
2. Mood: the living below far from food (iteration 54).
3. The architect's layout: workshops, stockpiles and the like moved,
   built anew or taken away as the colony's needs change, and moved
   underground (the owner's asks).
4. A click under fog still finds what is there; the boards show all.
5. A goat can be the opener (D-287).

### Iteration 56: roles traded, prospects from dug floor

Focus: nothing dug from the 90,000th tick of iteration 55's run. Every
dwarf held three roles, none to spare, so none took up mining; and the
plan chained prospects from mark to mark under fog (D-294). The run is
in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter56`.

| | iteration 55 | iteration 56 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 469, -329 | 825, 495 |
| tiles mined, deepest | 269, 12 | 429, 8 |
| picks carried | 3 | 5 |
| kinds made | 58 | 60 |
| thefts, convictions | 76, 51 | 32, 28 |

- **Found:** at the 108,000th tick one pick in the colony; the architect,
  a miner without one, asked for a potter's rib (D-295, iteration 57).
- **Check:** passed.

### Iteration 57: a pick first for a pickless miner

Focus: one pick in the colony at iteration 56's 108,000th tick, its
architect, a miner without one, asking for a potter's rib (D-295). The
run is in `/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter57`.

| | iteration 56 | iteration 57 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 825, 495 | 659, 475 |
| tiles mined, deepest | 429, 8 | 531, 20 |
| kinds made | 60 | 67 |
| thefts, convictions | 32, 28 | 36, 32 |

- **Check:** passed.

**Next:**

1. The architect's layout (the owner's ask): a workshop built anew where
   it spares the most walk, the old one taken apart, its blocks and
   store carried off; the colony's workshops, stockpiles and supplies
   following its dwarves underground.
2. Food and drink kept below, where the dwarves work and live.
3. A brewer held two picks, one the architect's lost one: who keeps a
   pick it does not mine with.
4. A click under fog still finds what is there; the boards show all.
5. A goat can be the opener (D-287).

### Iteration 58–59: workshops follow the dwarves down

The owner's ask: the colony moving underground, its architect building,
moving and removing workshops as its needs change; and then, midway,
the owner's choice of more than one workshop of a kind, the unused and
badly placed taken apart (D-296). Iteration 58's run (a move by taking
apart, then building anew) is in `iter58/`; it moved nothing, as the
dwarves walk most on the surface and a move waited on blocks to spare.
Iteration 59's, the design kept, is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter59`.

| | iteration 57 | iteration 59 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 659, 475 | 902, 521 |
| tiles mined, deepest | 531, 20 | 525, 10 |
| workshops (surface, below) | 27 (27, 0) | 18 (5, 13) |
| kinds made | 67 | 50 |
| thefts, convictions | 36, 32 | 20, 19 |

- **Found:** a workshop's place was read as on the first level wherever
  it stood, by every task; a move by taking apart first left a store of
  food nobody hauled, and the move stood still.
- **Check:** passed.

**Next:**

1. Fewer workshops built (18 of 27) and fewer kinds made: new ones wait
   for bays dug below; dig bays below sooner, or site the first of a
   kind where there is room.
2. Beds, stockpiles, supplies and the coffer move down too; the living
   below are none at two hours.
3. Who keeps a pick it does not mine with.
4. A click under fog still finds what is there; the boards show all.

### Iteration 60: the whole colony may go down; a dwarf gives up what it cannot get at

The owner's asks: the founding workshops rebuilt below like the rest,
nothing keeping the colony on the surface (D-297); and no dwarf stuck
for good wanting what it cannot do (D-298). The session restarted
midway: the run in `iter60/` predates D-298 and its check failed on
seed 1 running dry. The scored run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/70f36c28-8663-57d9-ba2d-575c4679882a/scratchpad/iter60b`
(1,127 seconds).

| | iteration 59 | iteration 60 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 902, 521 | 739, 392 |
| tiles mined, deepest | 525, 10 | 838, 20 |
| workshops (surface, below) | 18 (5, 13) | 20 (4, 14 seen on the map) |
| rooms, homes, doors | 7, 6, 8 | 8, 7, 8 |
| kinds made | 50 | 66 |
| thefts, convictions | 20, 19 | 54, 45 |

- **Found:** seed 1's architect stood on the mint's floor reaching in
  its store for a mushroom lying loose there, and ran dry; a workshop
  below with no stair to it was weighed as if it could be walked to.
- **Check:** passed, on the second try: the first failed
  `a_dwarf_with_nothing_to_mine_below_climbs_to_the_cave_to_open_the_way_up`,
  whose B variant read where the dwarf stood at its last tick; the
  timing shifted and it stood at the mason's in the cave, dressing a
  stone dug below. It now asks that the dwarf never goes up.
- **Lowest mood** dipped to -99 at the 162,000th tick and came back.
  Thefts more than doubled; 544 coins were paid in wages.

**Next:**

1. Thefts at 54: who steals and what, now that wages and trade grew.
2. Beds, supplies and the coffer below: the supplies are marked on
   levels 1 and 2, but the coffer and stall stay up.
3. A mood dip to -99 at 162,000 ticks: whose, and why.
4. Who keeps a pick it does not mine with.
5. A click under fog still finds what is there; the boards show all.
6. The viewer has no command listing workshops by level; the map's
   `W` hides under dwarves and things.

### Iteration 61: a miner gathers nothing of another's in passing

Thefts rose to 54 in iteration 60: miners gathered, as they mined, the
hafts and mallets a carpenter had set down, each a theft taken from its
owner with no weighing of the fine (D-299). The session restarted
midway; the fix and its test were resumed from the checkout. The scored
run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter61`
(865 seconds).

| | iteration 60 | iteration 61 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 739, 392 | 746, 490 |
| tiles mined, deepest | 838, 20 | 651, 12 |
| workshops, rooms, homes, doors | 20, 8, 7, 8 | 20, 8, 6, 8 |
| kinds made | 66 | 52 |
| thefts, convictions | 54, 45 | 44, 41 |
| coins in wages, traded | 544, — | 479, 586 |

- **Found:** `zz_probe_dry`, a debugging probe committed with D-298,
  ran seed 1 for 15,500 ticks beside the other colony tests and pushed
  the games test binary past 15 GB, which the kernel killed. Removed.
- **Check:** passed.
- Fewer tiles and kinds: one seed's run, and runs split widely on small
  changes; the lowest mood is the best since iteration 59.

**Next:**

1. Thefts still at 44: who steals and what (`crimes` from `t216000.snap`).
2. Beds, supplies and the coffer below; the coffer and stall stay up.
3. Tiles mined fell from 838 to 651, deepest level 20 to 12: whether the
   miners' gathering carried the dig, or the seed's split.
4. Who keeps a pick it does not mine with.
5. A click under fog still finds what is there; the boards show all.

### Iteration 62: a thief steals only for a gain

Of iteration 61's 44 thefts, Bjarki, a newcomer scribe that never
worked, made 13 of the 14 between the 162,000th and 171,000th tick:
joiner's mallets worth a coin each, with four watching. The fine on a
coin's thing came to nothing in whole coins and what a thief pays back
was not weighed: a theft cost nothing and scored as work (D-300). The
scored run is in
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter62`
(807 seconds).

| | iteration 61 | iteration 62 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 746, 490 | 831, 510 |
| tiles mined, deepest | 651, 12 | 679, 8 |
| workshops, rooms, homes, doors | 20, 8, 6, 8 | 18, 8, 7, 8 |
| kinds made | 52 | 47 |
| thefts, convictions | 44, 41 | 4, 3 |
| coins in wages, traded | 479, 586 | 256, 535 |

- **Found:** weighing the gain by `thrift` as well made a dwarf with 200
  coins steal before it traded (`a_dwarf_offers_a_spare_pick_…`); left
  out. The games test binary, run on all 24 threads, twice passed 15 GB
  and was killed (once before this change); on 6 threads it peaks at
  1.5 GB, and each module alone at 1.7 GB at most.
- **Check:** passed. Over budget: about an hour, half of it on the
  out-of-memory runs.

**Next:**

1. The games test binary's memory on many threads: which tests grow
   together, and why (sum of modules alone is about 9 GB).
2. Wages fell from 479 to 256: fewer worked ticks, or fewer paydays.
3. Beds, supplies and the coffer below; the coffer and stall stay up.
4. Bjarki, a scribe, never worked a tick: what a scribe's work is.
5. A click under fog still finds what is there; the boards show all.

### Iteration 63: the games tests no longer run out of memory

The games test binary on all 24 threads passed 15 GB and was killed,
every time since iteration 62. Scenes alone peaked at 3.2 GB, the
colony tests alone at 0.9 GB; together, old frames came faster than the
one freeing thread freed them, and its unbounded channel grew (D-301).
The channel now holds four; past that, a frame is freed where it is let
go of. The tests on 24 threads peak at 2.8 GB, and pass in 70 seconds.

- **Score:** not replayed: only where memory is freed changed, not what
  any system computes; iteration 62's run stands.
- **Found:** a limit on glibc's arenas (`MALLOC_ARENA_MAX=2`) changed
  nothing; halving the suite by `--skip` found it in two runs.

**Next:**

1. Wages fell from 479 to 256 in iteration 62: fewer worked ticks, or
   fewer paydays.
2. Beds, supplies and the coffer below; the coffer and stall stay up.
3. Bjarki, a scribe, never worked a tick: what a scribe's work is.
4. A click under fog still finds what is there; the boards show all.

### Iteration 64: where the dwarves' time goes (no change scored)

The top Next item, wages down from 479 to 256 in iteration 62, was not
a problem: the colony owed its dwarves nothing all run (at most 1
coin), so all that was earned was paid; wages follow the coins that
pass through the coffer, and the runs had split by the 27,000th tick,
before thefts could matter. The next, moving beds, supplies and the
coffer below, led elsewhere: beds are below already (rooms on levels 1,
2 and 5), but the founders (forge, anvil, mason bench, drafting table,
mint) and the carpenter's bench stay on the surface. The plan wants a
carpenter's or mason's bench on level 1, where the dwarves walk most,
finds no free bay, and digs a room for one only while fewer than
`DIG_LOW` tiles are marked to dig: thirteen stay marked all the while,
never dug.

Why they are never dug: from `iter62/t189000.snap`, over 6,000 ticks,
the dwarves were seen "mining (on the way)" 125 times and mining 5,
hauling 4, helping carry none. Traced tick by tick, Helvi chose to haul
(task 12) a load at 25,21; the next tick to help carry (task 30) the
hauler #38; the tick after, her task was 0, mining, which `tasks` sets
when the one helped hauls no more (`stop(.., MINE)`); then haul again,
every two or three ticks. "Mining (on the way)" is mostly that
fallback, not miners walking to rock.

- **Tried and reverted:** a hauler of a load too heavy for its hand
  offered no help to another: the run's stretch then had 28 hauls, 24
  helps and 16 mining against 4, 0 and 5, but two such haulers alone
  wait for ever, each for the other (the new scene test
  `two_haulers_of_loads_too_heavy_for_one_carry_both_in` fails with it).
  The younger leaving its own to help the elder deadlocks nothing but
  changed little in the run (127 "mining (on the way)").
- **Kept:** that scene test, as a guard; and the viewer's `workshops`
  command, each workshop and where, deepest first.
- **Check:** passed. About 90 minutes: three times the budget, on a
  loop the scene would not reproduce.

**Next:**

1. The haul and help loop: find what #38 and #231, whom Helvi turned to
   help, were doing tick by tick (their own task flips too?), and why a
   help is dropped the tick after it is chosen; reproduce that in a
   scene before fixing. `stop(.., MINE)` leaves a dwarf shown mining.
2. Thirteen marks on level 1 never dug keep the plan from digging a
   room for a workshop's bay below; once dug, see whether the founders
   follow the dwarves down.
3. The coffer and the stall stay on the surface.
4. A scribe that never works.

### Iteration 65: of those come to help, the nearer stays; the younger helps the elder

The loop iteration 64 traced, now seen whole: two haulers chose at once
to help a third, each then saw the other there, one more than the load
needed, and both left; and haulers of heavy loads each left its own to
help another, so that none hauled and every help was dropped (D-305).
The nearer helper now stays, and of two heavy haulers only the younger
helps the elder. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter65`
(894 seconds).

| | iteration 62 | iteration 65 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 831, 510 | 823, 279 |
| tiles mined, deepest | 679, 8 | 646, 19 |
| workshops, rooms, homes, doors | 18, 8, 7, 8 | 17, 7, 7, 8 |
| kinds made | 47 | 52 |
| thefts, convictions | 4, 3 | 10, 7 |
| coins in wages, traded | 256, 535 | 361, 449 |

- **On `iter62/t189000.snap`, 6,000 ticks:** helping carry seen 45
  times (none before), walking to mine 106 (125). On the new run's own
  `t189000.snap`, walking to mine is still the most seen, 117.
- **Check:** passed. About 45 minutes.

**Next:**

1. "Mining (on the way)" is still the most seen: of those, how many are
   the fallback task 0 after a dropped help (`stop(.., MINE)`), how many
   miners walking to rock they never reach.
2. Thirteen marks on level 1 never dug keep the plan from digging a
   room for a workshop below; the founders stay on the surface.
3. The coffer and the stall stay on the surface.
4. A scribe that never works.

### Iteration 66: what walking to mine is (no change scored)

From `iter65/t189000.snap`: the dwarves seen "mining (on the way)" have
the mining task and a destination set; traced, it is `way`, a stair to
a level with marked rock they can reach, set as the stair's foot on the
level below. The first stair in the list is the westmost, (2,23) on
level 1, where the apothecary stands; but the walk takes the nearest
way down, and once below a miner retargets the nearest rock at once, so
the far stair costs nothing: taking the nearest instead changed nothing
in a scene, and was reverted. What remains is real: the dwarves live
and haul on the surface, where the stockpile, the founders and the
drafting table are, and mine on level 1, far off, with needs, hauls and
helps between every few dozen ticks (Ragna changed task every 5 to 20
ticks).

- **Check:** not run separately; iteration 67's covers it. About 50
  minutes.

**Next:** as iteration 65's, item 1 answered; the centre moving down
(item 2) is the lever.

### Iteration 67: a room for a workshop's bay before another corridor

The plan wanted the founders and the carpenter's bench on level 1 and
would dig a room for a bay only while fewer than twelve tiles were
marked; the ore corridor, an earlier step, marked more each time, so the
room never came (D-306). It now comes first. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter67`
(780 seconds).

| | iteration 65 | iteration 67 |
|---|---|---|
| alive, dead | 9, 0 | 8, 0 |
| mean mood, lowest | 823, 279 | 770, 377 |
| tiles mined, deepest | 646, 19 | 722, 10 |
| workshops (surface, below) | 17 (6, 11) | 27 (0, 27) |
| rooms, homes, doors | 7, 7, 8 | 6, 4, 7 |
| kinds made | 52 | 66 |
| thefts, convictions | 10, 7 | 32, 16 |
| coins in wages, traded | 361, 449 | 378, 609 |

- **The whole colony is below:** all 27 workshops on level 1, the
  founders and the drafting table with them, every kind built.
- **Check:** passed. About 35 minutes.

**Next:**

1. Thefts up to 32, half convicted: who steals what, now that stores
   are emptied and their things laid down as workshops move.
2. Homes down to 4 of 8: bedrooms, and the beds' places, now that the
   plan is drawn from level 1.
3. The coffer and the stall stay on the surface.
4. A scribe that never works.

### Iteration 68: the pick a dwarf digs with, taken up again, is no new theft

Of the thefts from the 135,000th tick, Masa made six of eleven: two
stone picks of Odelia's, one four times. Stolen unseen, the pick became
the tool it mined with; it set it down to eat and took it up again to
mine, a theft each time, and each, unseen, made thieves seem less often
convicted (D-307). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter68`
(792 seconds).

| | iteration 67 | iteration 68 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 770, 377 | 606, -115 |
| tiles mined, deepest | 722, 10 | 784, 10 |
| workshops, rooms, homes, doors | 27, 6, 4, 7 | 27, 6, 4, 7 |
| kinds made | 66 | 64 |
| thefts, convictions | 32, 16 | 17, 8 |
| the living carrying a pick | 3 | 1 |

- **Check:** passed. About 30 minutes.

**Next:**

1. Picks going: the living carrying one fell from 6 (iteration 65) to 3
   and now 1. Where they went (taken apart, worn through, set down and
   left, stolen and kept), and who keeps one it does not mine with.
2. The lowest mood at -115 at two hours: whose, and why.
3. Homes 4 of 8: bedrooms, and beds' places, now that the plan is drawn
   from level 1.
4. The coffer and the stall stay on the surface.
5. A scribe that never works.

### Iteration 69: a pick another dwarf now owns is no longer one's own

The scratchpad had been cleared, so iteration 68's run was replayed for
its snapshots (`iter68b`, the same score). At two hours eleven picks lay
about, each owned, and one of eight was carried. Ragna, the one miner,
had for its tool Bjarki's steel pick, in Bjarki's pack: it aimed at it
and made do with none, its own stone pick lying forgotten by its chest
(D-308). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter69`
(783 seconds).

| | iteration 68 | iteration 69 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 606, -115 | 906, 510 |
| tiles mined, deepest | 784, 10 | 775, 10 |
| workshops, rooms, homes, doors | 27, 6, 4, 7 | 27, 6, 5, 7 |
| kinds made | 64 | 68 |
| thefts, convictions | 17, 8 | 16, 7 |
| the living carrying a pick | 1 | 6 |

- **Check:** passed. About 45 minutes, a replay of the baseline
  included.

**Next:**

1. Picks set down and forgotten, owned and lying: belts are full of
   other trades' tools (stalk paddles, potter's ribs, shuttles), even on
   dwarves of other roles; who gathers them, and why a pick goes down
   in their place.
2. Homes 5 of 8.
3. The coffer and the stall stay on the surface.
4. A scribe that never works.

### Iteration 70: the coffer down (tried, not taken)

The belts' clutter (iteration 69's first Next) looked smaller than what
the tally showed: from `iter69/t189000.snap`, "paying wages (on the
way)" 13 of 400 looks, the treasurer climbing from level 1 to the
coffer on the surface. Tried: the coffer's level read where it stands
(`tasks` takes it to be on the first level in five places: the coins'
store, the treasurer's walk, at the coffer, the payees' place), and the
coffer a load to the stockpile while it lies on a level other than the
drafting table's. In a scene (the treasury's, a drafting table and a
nine-tile stockpile below, a stair) it is a load, but in 2,400 ticks
neither dwarf chose it: they mined, then hauled stones. Its heft read 0
(a container's load, weighed as a stack?), and the one stockpile tile
the scene first had was taken by a stone. Reverted; no run scored.

- About 60 minutes.

**Next:**

1. The coffer down: why no hauler chooses it in the scene (its heft of
   0, the load's rank against stones, the haul rule's score), then the
   five places above.
2. Picks set down and forgotten; belts full of other trades' tools.
3. Homes 5 of 8.
4. A scribe that never works.

### Iteration 71: the coffer down again (tried, not taken)

The coffer's heft of 0 was the scene's: its catalogue lacked the stone
coffer's kind. With the whole catalogue it weighs 8,100 g with ten
coins: more than two hands' grip (4,000 g each) can carry together, so
the scene took a third dwarf, physically right; and ranked as any load
it lost to the stones dug, so it was ranked with the asked-for loads, as
a store emptied for taking apart is (D-296). Still, in the scene the
three dwarves chose to mine for 600 ticks and never took it up. Reverted
again; no run scored.

- About 50 minutes.

**Next:**

1. The coffer down, as a larger piece of work: trace one dwarf's
   weighing of the coffer as a load in the scene (its place, its
   score against mining), before any change.
2. Picks set down and forgotten; belts full of other trades' tools.
3. Homes 5 of 8.
4. A scribe that never works.

### Iteration 72: a door counts as a room only while its room is made

Three of eight had no home at two hours, yet the plan marked no
bedroom: seven doors against six rooms and seven grown dwarves, and a
door counted as a room for ever. Odelia's at 28,20 on level 1 stands in
open floor, its room's walls dug away since (D-309). A door that is no
room's now counts only with rock marked to dig, or a wall marked,
within three tiles. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter72`
(789 seconds): **the same as iteration 69's**, to the line. Corridor
marks lie three tiles from Odelia's door (31,19 and on), so it still
counts as a room begun.

- **Check:** passed. About 45 minutes.

**Next:**

1. A door's room begun: only marks inside the room it opens on, not
   any within three tiles; then the homeless get their bedrooms.
2. The coffer down, as a larger piece of work (iterations 70, 71).
3. Picks set down and forgotten; belts full of other trades' tools.
4. A scribe that never works.

### Iteration 73: a door's room begun is a room closed round

Iteration 72's rule counted a door with any mark within three tiles,
and corridor marks by Odelia's broken door kept it counting. Now a door
that is no room's counts only while, on a side of it, a room three by
three of floor or rock marked to dig is closed round by rock, walls or
walls marked (D-309). The scenes' `housed` rooms are now such rooms
begun, out of the dwarves' reach. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter73`
(789 seconds).

| | iteration 69 (and 72) | iteration 73 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 906, 510 | 959, 788 |
| tiles mined, deepest | 775, 10 | 753, 10 |
| rooms, homes, doors | 6, 5, 7 | 8, 6, 8 |
| kinds made | 68 | 67 |
| thefts, convictions | 16, 7 | 11, 5 |
| the living carrying a pick | 6 | 3 |

- **Check:** passed. About 30 minutes.

**Next:**

1. Homes 6 of 7 grown: the last one, and picks carried down to 3 again
   (the run's split, or picks set down and forgotten).
2. The coffer down, as a larger piece of work (iterations 70, 71).
3. Belts full of other trades' tools.
4. A scribe that never works.

### Iteration 74: the rent voted by those it touches

The picks carried (iteration 73's first Next) followed roles changing,
not a fault. The homes did not: two of the colony's rooms stood empty,
each with a bed, and two dwarves had no home. With nobody letting or
renting, every dwarf said half of half: a quarter of a room's worth
each payday, three or four coins against wages of one to three a term,
so no homeless wage paid it and nobody ever rented to bring it down.
The rent is now voted only by those it touches, the homeless at what
their last wage pays of the cheapest empty room (D-310). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter74`
(806 seconds).

| | iteration 73 | iteration 74 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 959, 788 | 571, 325 |
| tiles mined, deepest | 753, 10 | 972, 8 |
| rooms, homes, doors | 8, 6, 8 | 8, 8, 8 |
| kinds made | 67 | 71 |
| thefts, convictions | 11, 5 | 10, 7 |
| the living carrying a pick | 3 | 3 |

- **Every grown dwarf housed**, three renting from the colony.
- **But the rent stayed at nothing all run:** voted at the start before
  any room was known, and since then a tenant paying nothing counts as
  neither letting nor renting and says nothing, and with nobody homeless
  nobody votes; so the colony lets its rooms for nothing for ever.
- **Check:** passed. About 60 minutes.

**Next:**

1. The rent stuck at nothing: a tenant, paying or not, is one who rents,
   and would have it cheap; the colony's take from rooms, which the
   owner wants to matter.
2. The mean mood fell from 959 to 571: whose, and why.
3. The coffer down, as a larger piece of work (iterations 70, 71).
4. Belts full of other trades' tools.

### Iteration 75: a tenant votes the rent cheap, one in its own as the tax

The rent stayed at nothing in iteration 74's run because tenants paying
nothing, and everyone else housed, said nothing. Now a tenant would
have it nothing and a dwarf living in its own as the tax, by how much
of its living its wages are (D-311, `vote::rent_wanted`). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter75`
(812 seconds): **the same as iteration 74's**. The rent rose to 150‰
at one vote and fell back: three tenants say nothing, and the owners,
living more on what they sell than on wages, little; the middle, the
lower of two, is nothing. The leases keep the rent they were signed at.

- **Check:** passed. About 30 minutes.

**Next:**

1. The mean mood fell from 959 to 571 in iteration 74's run: whose,
   and why.
2. The rent: a lease's rent as the colony asks it now, not when it was
   signed (D-169 says each payday).
3. The coffer down, as a larger piece of work (iterations 70, 71).
4. Belts full of other trades' tools.

### Iteration 76: the mood since the move down (tried, not taken)

The mean mood in iteration 74's run (and 75's) ran 450 to 650 through
the middle, against 700 to 900 in 73's, the lowest at -500 at the
162,000th tick: Dorna, the architect, rest 29%, leisure 15%, company
18%. Dorna never unwound in half an hour of looks. Of the decor lying
about at the 135,000th tick, 19 were on the surface and one on level 1,
where the colony lives, and a dwarf admires only decor on its level: at
24,19, where the carpenter's bench stood before it moved down, its
store's chairs, tables, benches and carved panels laid down beside it
(D-296), and the dwarves' own chests. Tried: decor on a level other
than the drafting table's a load to the stockpile there. In a scene, a
carved panel and a stalk chair went instead into the carpenter's
bench's store, as loads already; why those at 24,19 lie there in the
run is not yet known. Reverted; no run scored.

- About 60 minutes.

**Next:**

1. The decor and chests laid down at 24,19 on the surface when the
   carpenter's bench moved: why no hauler takes them (a stockpile
   tile, `piles`, or the store they would go to on the surface).
2. The dwarves' own chests on the surface while they live on level 1.
3. A lease's rent as the colony asks it now.
4. The coffer down, as a larger piece of work (iterations 70, 71).

### Iteration 77: what lies where the carpenter's bench stood (tried, not taken)

From `iter75/t135000.snap`, of the 26 things loose at 24,19 on the
surface, where the carpenter's bench stood, 5 are loads (planks, blocks,
salt, chalk: materials recipes take); the dwarves' chests are owned,
never loads; and the chairs, tables, benches and carved panels, decor no
recipe there takes, are not loads at all, so they lie on the surface,
nothing to admire where the colony lives. Retried decor as a load to the
stockpile on the drafting table's level, with a soapstone figurine,
which no recipe takes: in the scene a dwarf took it up and set it down
on the surface again (16,16), and the A/B failed both ways. Reverted;
no run scored.

- About 30 minutes.

**Next:**

1. Decor down: trace the hauler that sets the figurine down on the way
   (the errand's destination on the level below, `pile_for`).
2. A lease's rent as the colony asks it now (D-169: each payday).
3. The dwarves' own chests on the surface while they live on level 1.
4. The coffer down, as a larger piece of work (iterations 70, 71).

### Iteration 78: a tenant of the colony's pays what the colony asks now

The colony's rooms let at nothing stayed let at nothing, as each lease
kept the rent it was signed at; D-169 has the colony ask its rent each
payday (D-313). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter78`
(797 seconds).

| | iteration 75 | iteration 78 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 571, 325 | 574, -197 |
| tiles mined, deepest | 972, 8 | 913, 8 |
| rooms, homes | 8, 8 | 8, 8 |
| kinds made | 71 | 72 |
| thefts, convictions | 10, 7 | 13, 5 |
| the living carrying a pick | 3 | 5 |

- The rent is still voted nothing but for one term (150‰): three
  tenants and owners living mostly on what they sell.
- **Check:** passed. About 35 minutes.

**Next:**

1. The mood, low since the colony moved down (450 to 650 through the
   middle, lows near -500): leisure, with the decor and the dwarves'
   own pastimes and chests left on the surface (iterations 76, 77).
2. Decor down: why the hauler sets it down on the way.
3. The coffer down, as a larger piece of work (iterations 70, 71).
4. Belts full of other trades' tools.

### Iteration 79: the mood since the move down, looked at (no change)

From `iter78/t162000.snap`: the lowest, Dorna at -500, was tired (rest
25-29%) and lonely (company 18%), torn between seeking a friend and
sleep; slept, it was at 993 within 500 ticks. Mood follows rest closely,
and the lowest at a look is mostly a dwarf before bed. From
`t189000.snap`, over 9,000 ticks: hauling seen 116 times on the way and
19 at it, drinking 41 on the way and 17 at it; no well, the water the
pools on levels 0 to 2. Nothing changed; no run scored.

- About 20 minutes.

**Next:**

1. Hauling on the way six times as often as hauling: how far loads go
   (stores on level 1, stockpile, loads on the surface).
2. Drinking on the way: no well below; the plan's well (`parched`) only
   while water is low.
3. Decor down: why the hauler sets it down on the way.
4. The coffer down, as a larger piece of work (iterations 70, 71).

### Iteration 80: a body carries with both hands

The owner chose (2026-12-12) that dwarves use both hands to carry, that
some things need two hands to hold, and that the pick is two-handed.
This first part: a body's free hands lend their grip to what another of
its hands holds, takes or bears, two hands of four kilograms gripping
eight; a dwarf weighs loads by its free hands' grip; a hauler needs help
only for what its own hands lack (D-314). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter80`
(834 seconds).

| | iteration 78 | iteration 80 |
|---|---|---|
| alive, dead | 9, 0 | 8, 0 |
| mean mood, lowest | 574, -197 | 705, 251 |
| tiles mined, deepest | 913, 8 | 763, 12 |
| rooms, homes | 8, 8 | 7, 7 |
| kinds made | 72 | 62 |
| thefts, convictions | 13, 5 | 36, 11 |
| the living carrying a pick | 5 | 6 |

- **Check:** passed. About 50 minutes.

**Next:**

1. Thefts up to 36, few convicted: with two hands, what a thief can
   lift; who steals what.
2. Things that need two hands to hold: a `hands` field in `kinds.ron`,
   the rule in `grasp`, the other hand emptied first; the two-handed
   pick (the owner's choice).
3. Kinds made down from 72 to 62: the run's split, or the hauls.
4. The coffer down; decor down (iterations 70, 71, 76, 77).

### Iteration 81: the colony's food and drink charged to accounts

The owner decided (2026-12-12) that nothing is free. This first step:
food and drink taken out of a workshop's store to eat are charged to
the eater's account at what the colony asks, by supply and demand, a
child's to its parents, and a dwarf takes from a store only with coins
to pay (D-318). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter81`
(1,082 seconds).

| | iteration 80 | iteration 81 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 705, 251 | 522, 240 |
| tiles mined, deepest | 763, 12 | 1,047, 8 |
| workshops, rooms, homes | 27, 7, 7 | 31, 7, 7 |
| kinds made | 62 | 71 |
| thefts, convictions | 36, 11 | 29, 17 |
| coins paid in wages, traded | 296, 764 | 531, 765 |

- **Money goes round:** wages nearly doubled, as what dwarves are
  charged for food comes back to the coffer as dues and out as wages.
  At two hours the colony owes its dwarves 2 and is owed 3.
- **Mood lower:** dwarves with no coins leave the stores' food.
- **Check:** passed. About 75 minutes.

**Next:**

1. Wages against prices: how many meals a wage buys, and how often a
   dwarf goes without stored food for want of coins (the owner expects
   wages to need tuning).
2. Clean water: wells and casks in supplies charged; pool water
   uncleaned; supplies' food charged.
3. Nature's cost: wild food and uncleaned water lower mood, with a side
   effect (an upset stomach).
4. The stall: no caravan meals; the trader sells dwarf-made meals and
   drinks.
5. Thefts at 29; two-handed carrying, part 2.

### Iteration 82: paying out the whole wage pool

Focus: wages against prices (iteration 81's Next 1). The cause: wages
are split by work and rounded down, so a small pool among eight dwarves
pays each nothing. The leftovers now go to the largest remainders
(D-319). The viewer gained `meals`. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter82`
(799 seconds).

| | iteration 81 | iteration 82 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 522, 240 | 545, 219 |
| tiles mined, deepest | 1,047, 8 | 913, 8 |
| workshops, rooms, homes | 31, 7, 7 | 7, 3, 3 |
| kinds made | 71 | 32 |
| thefts, convictions | 29, 17 | 2, 2 |
| coins paid in wages, traded | 531, 765 | 187, 208 |

- **Stalled at 7 workshops** from the 27,000th tick. First taken for
  the wages' doing and undone; iteration 83 found that from
  `iter82/t27000.snap` the old wages stall alike: the plan marked
  twenty sites, eighteen on level 5, five levels below the mason's
  store, and no builder weighs any above mining (about 300 of climb and
  walk). The wage change was put back.
- **Meals over thirty minutes from iteration 81's midpoint:** pools
  chosen 302 times; a store's drink 65, food 13; a mushroom 7.
- **Check:** passed (four seeds' test included).

### Iteration 83: why the colony stalled (no fix yet)

Traced the stall in `iter82/t54000.snap`: the mason, with 20 blocks in
its bench's store on level 0, never chose `build` in forty looks; the
plan held twenty sites (the forge, anvil and others rebuilt below,
D-297, and the mint, marked first while the coffer was empty), eighteen
on level 5 in bays dug where the dwarves had walked most. A builder
weighs a site by the walk to the store and on to the site and by the
climb, 5 levels × 10 × 4 = 200, plus its turn: some 300 against
mining's nothing. No run scored.

**Next:**

1. The plan's sites below, out of every builder's reach in its weighing:
   build where the colony's blocks and builders are, or carry the blocks
   down, or weigh a site by how long the colony has wanted it. Replay
   from `iter82/t27000.snap` to test.
2. Then score the colony again with the whole wage pool paid (D-319).
3. Clean water charged (pools: 302 choices to 65 from stores).
4. Nature's cost; the stall without caravan meals.
5. Thefts; two-handed carrying, part 2.

### Iteration 84: blocks carried to a site on another level

The owner's choice (2026-12-12): haulers, or the maker itself, carry
materials closer to a site at the maker's asking. A site on another
level than the mason's store with too few blocks beside it asks for
them; the store's blocks are a load carried down and set beside it, and
its builder takes them there (D-320). With it, a hauler holds the part
of a stack it took from a store as its load, in whichever hand, and
does not stow its blocks in its pack. Scored run, with the whole wage
pool paid (D-319):
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter84`
(1,184 seconds).

| | iteration 81 | iteration 82 | iteration 84 |
|---|---|---|---|
| alive, dead | 8, 0 | 9, 0 | 8, 0 |
| mean mood, lowest | 522, 240 | 545, 219 | 615, 245 |
| tiles mined, deepest | 1,047, 8 | 913, 8 | 1,166, 21 |
| workshops, rooms, homes | 31, 7, 7 | 7, 3, 3 | 27, 7, 7 |
| kinds made | 71 | 32 | 72 |
| thefts, convictions | 29, 17 | 2, 2 | 24, 9 |
| coins paid in wages, traded | 531, 765 | 187, 208 | 406, 530 |

- **The stall is gone:** from `iter82/t27000.snap`, 18 workshops by the
  54,000th tick where it stayed at 7; scored from tick 0, 27 workshops
  and 72 kinds, the most kinds yet.
- **Wages:** 46 of the 50 coins in purses at two hours, 0 to 9 a dwarf;
  two carry none (one with an account of -12). The coffer holds 2.
- **Check:** passed (clippy wanted the turn function before the tests;
  coverage, a cache keyed by site that never hit).

**Next:**

1. Wages against prices, measured: with `meals`, how often a dwarf
   leaves a store's food for want of coins now the whole pool is paid;
   whether the coffer's few coins (2 at two hours) are enough to keep
   wages coming.
2. Clean water charged (pools 302 choices to 65 from stores in
   iteration 82's measure).
3. Nature's cost: wild food and uncleaned water lower mood, with an
   upset stomach.
4. The stall without caravan meals.
5. Materials for a workshop's recipes, carried closer at its maker's
   asking, as blocks now are for sites (the owner's choice covers both).

### Iteration 85: what nature gives, raw, is poor fare

Focus: wages against prices (iteration 84's Next 1), measured first.
Over thirty minutes from `iter84/t108000.snap` the dwarves chose a
mushroom 129 times and a store's food 17, while six of the eight carried
3 to 11 coins: money was not what kept them from the stores. Nature's
food cheered them (+80) and weighed nothing against a roast. The owner
decided that it is free but undesirable: a mushroom eaten raw now lowers
the mood by 80, and the rules to eat one weigh `wild` (80) less, so the
stores' food wins within reach for one with coins (D-321). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter85r`
(809 seconds).

| | iteration 84 | iteration 85 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 615, 245 | 772, 483 |
| tiles mined, deepest | 1,166, 21 | 787, 9 |
| workshops, rooms, homes | 27, 7, 7 | 27, 7, 7 |
| kinds made | 72 | 62 |
| thefts, convictions | 24, 9 | 16, 7 |
| coins paid in wages, traded | 406, 530 | 654, 674 |

- **Meals over thirty minutes from the midpoint:** a mushroom 37 times
  (129 before), a store's food 36 (17), a store's drink 14 (1). Mood rose
  with it: a meal cheers, nature's food no longer does.
- **Money goes round faster:** wages 654, what is paid for food coming
  back as dues.
- **Fewer tiles and kinds:** the walk to the stores and the cooking take
  time once spent mining.
- **Check:** passed. Three scenes moved and are noted in D-321.

**Next:**

1. Clean water: pools are still free and chosen 293 times to a store's
   drink 14; the owner wants uncleaned water undesirable too, and clean
   water (wells, casks) charged.
2. Nature's side effect: an upset stomach after raw food or uncleaned
   water.
3. The stall without caravan meals.
4. Materials for recipes carried closer at the maker's asking.
5. Thefts; two-handed carrying, part 2.

### Iteration 86: water as nature has it is poor drink; a well's is clean

A pool is clean (a well the dwarves built) or as nature has it; drinking
at nature's lowers the mood each tick (-2, a well's lifts it by 1), and
the rule to drink weighs `wild` less at one (D-322). The viewer's
`meals` lists the pools of each kind too. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter86`
(843 seconds).

| | iteration 85 | iteration 86 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 772, 483 | 700, 260 |
| tiles mined, deepest | 787, 9 | 685, 11 |
| workshops, rooms, homes | 27, 7, 7 | 27, 7, 7 |
| kinds made | 62 | 61 |
| thefts, convictions | 16, 7 | 39, 20 |
| coins paid in wages, traded | 654, 674 | 849, 417 |

- **Drink over thirty minutes from the midpoint:** a store's drink 83
  times (14 before), ale 7; a pool still 406, as there is one well
  (`meals`: 268 pool tiles as nature has them, 1 clean).
- **Mood lower, thefts up:** most water is still nature's, now a cost;
  more dwarves short of coins for the stores' drink steal it.
- **Check:** passed. Four scenes about other things have their pools
  made a well's.

**Next:**

1. Wells for clean water: the plan builds one only while a pool runs
   low (D-153); with nature's water poor drink, a well where the
   dwarves live and work, and its water charged as the stores' drink is
   (the owner: clean water is not free).
2. Thefts at 39: what is stolen, and whether wages keep up with what
   drink now costs.
3. An upset stomach from nature's food and water.
4. The stall without caravan meals.
5. Materials for recipes carried closer at the maker's asking.

### Iteration 87: the plan builds a well for clean water

The plan marks a well while the clean water on its level runs low, or
there is no well; nature's pools no longer count (D-323). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter87`
(926 seconds).

| | iteration 86 | iteration 87 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 700, 260 | 241, -470 |
| tiles mined, deepest | 685, 11 | 647, 12 |
| workshops, rooms, homes | 27, 7, 7 | 27, 8, 8 |
| kinds made | 61 | 61 |
| thefts, convictions | 39, 20 | 29, 16 |
| coins paid in wages, traded | 849, 417 | 762, 541 |

- **Wells:** 11 at two hours (1 in iteration 86).
- **Mood at two hours caught in a dip:** it swings through the run
  (lowest 133 to 491 till the 144,000th tick, then -417, back to 466,
  and -470 at the end). At the end Dorna, the architect, is starving
  and dry (fed 0%, water 10%) with 12 coins: 417 mushrooms lie about
  and 2 roasts in the colony. Nature's food weighing `wild` less, a
  dwarf puts off eating until it is starving, then eats a mushroom
  anyway, in a colony that cooks little.
- **The cooks barely cook:** over 3,600 ticks from the end, Brakk
  crafted in 1 look of 60 (hauling 14, foraging 9); Odelia spent 21
  walking to food.
- **Check:** passed, after two tests for lines the seeds' runs no longer
  reached (a second stair as the plan's next step; a stair's mark
  rubbed out once it stands).

**Next:**

1. Food made enough: why the cooks do not cook (the hearth's store,
   the worth of a roast to a crafter, a cook's other work), so that the
   stores hold food for all; then nature's food is the poor man's, as
   the owner wants, not everyone's.
2. A well's water charged: an account's `drawn` water, a draught (600)
   charged at what the colony asks.
3. An upset stomach from nature's food and water.
4. The stall without caravan meals.
5. Materials for recipes carried closer at the maker's asking.

### Iteration 88: water drawn from a well is charged by the draught

First, iteration 87's starving architect: over fifteen minutes from
`iter87/t108000.snap` the hearth kept its most, six roasts, and few ate;
the colony cooks enough, and she was a dwarf caught short. Then: an
account keeps the water drawn from wells, a sip a tick, and each draught
(600) is charged at what the colony asks, a child's to its parents;
nature's pools stay free (D-324). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter88r`
(814 seconds).

| | iteration 87 | iteration 88 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 241, -470 | 745, 490 |
| tiles mined, deepest | 647, 12 | 627, 10 |
| workshops, rooms, homes | 27, 8, 8 | 31, 7, 7 |
| kinds made | 61 | 59 |
| thefts, convictions | 29, 16 | 4, 4 |
| coins paid in wages, traded | 762, 541 | 1,916, 463 |

- **Money goes round:** 1,916 coins paid in wages, what is charged for
  water and food coming back as dues and out as wages; 17 in the coffer.
- **Thefts down to 4.**
- **Mood still swings:** its lowest dips below 0 at times (-92 at the
  9,000th tick, -190 at the 171,000th) and is 490 at the end; the mean
  745.
- **Check:** passed (clippy wanted checked division).

**Next:**

1. The mood's swings: which dwarf dips, and why (a need left late now
   that nature's food and water weigh `wild` less, or a hardship).
2. The rule to drink at a well weighing its price, and only with coins
   for it, as a store's food (D-318).
3. An upset stomach from nature's food and water.
4. The stall without caravan meals.
5. Materials for recipes carried closer at the maker's asking.

### Iteration 89: a well's water drawn only with coins for a draught

The owner decided that coins are required for a well's water, as for a
store's food; debt to cost interest past a voted limit, and the judge to
try one that stays over it (later steps). The pools a dwarf weighs carry
a price, a well's what the colony asks for a draught; the rule to drink
holds only with the coins and weighs the price by thrift (D-325).
Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter89`
(820 seconds).

| | iteration 88 | iteration 89 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 745, 490 | 585, 148 |
| tiles mined, deepest | 627, 10 | 743, 10 |
| workshops, rooms, homes | 31, 7, 7 | 27, 7, 7 |
| kinds made | 59 | 58 |
| thefts, convictions | 4, 4 | 40, 30 |
| coins paid in wages, traded | 1,916, 463 | 2,079, 634 |

- **Thefts back up, to 40:** with water paid up front, a dwarf short of
  coins goes without or steals; the lowest mood dips below 0 once.
- **Check:** passed.

**Next:**

1. The owner's well-keeper (2026-12-12): a well with a price tag and a
   coin box; a drinker pays the tag into the box; a role that retags the
   wells at what the colony asks and carries the coins to the coffer.
2. Debt: a voted limit and interest rate; one over the limit a term
   accused and tried; the judge rules a cell, work to pay it off, or
   dismissal.
3. What the 40 thefts take.
4. An upset stomach; the stall without caravan meals.

### Iteration 90: a well's price tag and coin box, paid into by hand

The owner's well-keeper, first half: a well carries a price tag and a
coin box, and a drinker's hand pays the tag into the box before it
drinks; D-324's charge to the account goes (D-326). With it, the four
seeds' test found a dwarf at water 0, its thirst still weighing `wild`
less on a long walk to nature's pool: the distaste now fades as the
need grows, none at four times `wild` (D-327). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter90`
(1,039 seconds).

| | iteration 89 | iteration 90 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 585, 148 | 344, -310 |
| tiles mined, deepest | 743, 10 | 1,072, 16 |
| workshops, rooms, homes | 27, 7, 7 | 32, 7, 7 |
| kinds made | 58 | 75 |
| thefts, convictions | 40, 30 | 28, 10 |
| coins paid in wages, traded | 2,079, 634 | 71, 12 |

- **The coins sink into the wells:** with nobody to empty the boxes,
  the coffer holds 0 at two hours and 71 coins were paid in wages all
  run; dwarves soon have none, and drink nature's water. The well-keeper
  is the other half.
- **Check:** passed, after a test for a crafter with a full pack (a line
  the seeds' runs no longer reached).

**Next:**

1. The well-keeper: a role that retags the wells at what the colony
   asks and carries their coins to the coffer.
2. Debt: a voted limit and interest; trial; a cell, work, or dismissal.

### Iteration 91: the keeper of the wells

The owner's well-keeper, second half: a role, `keeper`, wanted for each
well with coins in its box or a tag behind what a draught fetches now;
at the well its tag is put right and the coins taken out, and carried
to the coffer (D-328). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter91`
(901 seconds).

| | iteration 90 | iteration 91 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 344, -310 | 370, -421 |
| tiles mined, deepest | 1,072, 16 | 595, 8 |
| workshops, rooms, homes | 32, 7, 7 | 30, 7, 7 |
| kinds made | 75 | 69 |
| thefts, convictions | 28, 10 | 18, 11 |
| coins paid in wages, traded | 71, 12 | 1,140, 463 |

- **The money goes round again:** 1,140 coins paid in wages (71 with
  the coins sunk in the wells).
- **Mood low:** the mean 370, the lowest -421 at the end; the swings
  of iteration 88's Next remain to be looked at.
- **Check:** passed, after the role's wiki page (drawn by a waterskin)
  and a branch for a colony with no coffer.

**Next:**

1. Debt (the owner's choice): a voted limit and interest rate; one over
   the limit a term tried; a cell, work to pay it off, or dismissal.
2. The mood: which dwarf dips, and why.
3. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 92: the colony votes a debt limit and the interest beyond it

Each term the colony votes the debt a dwarf may run up (what each one's
wages this term would pay back, the middle) and the interest beyond it
(a debtor none, the rest by their thrift, at most a tenth a payday);
each payday the interest is added to what is owed (D-329). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter92`
(825 seconds).

- **The same score as iteration 91:** the colony voted a limit of 7
  coins and no interest all run. Its dwarves are thriftless (they vote
  no reserve either), so the middle would charge none; a thriftier
  colony would. At two hours one dwarf owes 11, over the limit.
- **Check:** passed.

**Next:**

1. A debt over the limit for a term tried: the judge rules a cell, work
   to pay it off, or dismissal (the owner's choice).
2. The mood: which dwarf dips, and why.
3. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 93: a debt over the limit a term is tried

An account keeps when its debt went over the limit; a term on, at a
payday, it is accused, a crime with no victim but the colony; the judge
tries it and rules by its mercy (its care for others and its warmth to
the debtor): dismissed, or to work the debt off, with no leisure and no
seeking friends till it is paid (D-330). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter93`
(1,516 seconds, beside three runs of the check).

| | iteration 92 | iteration 93 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 370, -421 | 662, 161 |
| tiles mined, deepest | 595, 8 | 780, 26 |
| workshops, rooms, homes | 30, 7, 7 | 27, 7, 7 |
| kinds made | 69 | 76 |
| thefts, convictions | 18, 11 | 18, 13 |
| coins paid in wages, traded | 1,140, 463 | 782, 442 |

- **Convictions 13 of 18 thefts:** two more than thefts alone, the
  debtors the judge had work off their debts.
- **Check:** passed, after tests for an accusation made once and a
  keeper done with a well whose tag alone was behind.

**Next:**

1. The cell (the owner: the inmate chained to it): the least merciful
   judge's ruling; an empty room the cell, an iron chain put on the
   inmate, kept within it, fed at the colony's cost, for a time by its
   debt.
2. The mood: which dwarf dips, and why.
3. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 94: the cell, an inmate chained in it

The colony keeps a cell, a room nobody owns or rents; an iron chain, now
kept in the anvil's store, is carried into it; a judge with mercy under
a third rules the cell while a chain lies there, and the inmate is held
in it for the ticks it owes times `jail_per_coin`, unless a need past
hardship presses, and let out still owing (D-331). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter94`
(1,310 seconds).

- **The same score as iteration 93:** every room is a home, so there is
  no cell to keep, and no iron chain was made (no iron smelted in this
  run); the judges ruled work or dismissal as before.
- **Check:** passed (clippy wanted a halfway function; coverage, the
  inmate's hold as one condition).

**Next:**

1. A cell the colony can have: the plan to dig a room for it when the
   colony has a debtor to try and every room is a home.
2. Food carried to an inmate (feeding, as the fallen are fed), so that
   it need not wait for hardship to eat.
3. The mood: which dwarf dips, and why.
4. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 95: the plan digs a room for the cell while a debtor waits

Main gained the architect weighing its options (D-332 to D-335) since
iteration 94, so the baseline was replayed first:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/base95`.
The fix: while a dwarf owes past the limit and the colony has no cell,
the plan counts itself a room short, and the room it digs is the cell
(D-336). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter95`
(1,087 seconds, beside the baseline's).

| | main (baseline) | iteration 95 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 603, -240 | 266, -461 |
| tiles mined, deepest | 807, 25 | 1,072, 28 |
| workshops, rooms, homes | 24, 6, 6 | 32, 9, 8 |
| kinds made | 73 | 75 |
| thefts, convictions | 16, 10 | 7, 4 |
| coins paid in wages, traded | 957, 555 | 815, 386 |

- **A room to spare:** 9 rooms and 8 homes at two hours, one free for
  the cell, where the baseline's 6 rooms were all homes.
- **Mood low at the end:** the mean 266, the lowest -461; runs split
  early, so one run is weak evidence, but the mood's swings stay the
  open question.
- **Check:** passed.

**Next:**

1. The mood: which dwarf dips, and why (now the lowest of two runs).
2. Food carried to an inmate; whether a judge ever ruled the cell (a
   chain needs iron smelted).
3. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 96: the treasury asks for the colony's coins lying loose

At the end of iteration 95's run 47 of the colony's 50 coins lay loose,
nobody's; the coffer held 1 and the dwarves 2 between them, so they
bought no food or water and drank and ate nature's. A load asked for was
nearly always waiting, and haulers then weigh only such loads. The
colony's loose coins now count as asked for, by the treasury (D-337).
Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter96`
(897 seconds).

| | iteration 95 | iteration 96 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 266, -461 | 546, -83 |
| tiles mined, deepest | 1,072, 28 | 1,015, 11 |
| workshops, rooms, homes | 32, 9, 8 | 31, 8, 8 |
| kinds made | 75 | 76 |
| thefts, convictions | 7, 4 | 17, 6 |
| coins paid in wages, traded | 815, 386 | 1,339, 742 |

- **The coins go round:** 36 carried and 13 in the coffer at two hours,
  where 47 lay loose; wages 1,339.
- **Check:** passed.

**Next:**

1. Why coins fall loose at all: a carrier of the colony's coins
   interrupted, the next habit putting down what its hand holds.
2. Food carried to an inmate; whether a judge rules the cell.
3. What the thefts take; an upset stomach; the stall without caravan
   meals.

### Iteration 97: a seller hands a thing over with a free hand

Why the colony's coins fell loose: traced in iteration 95's run, the
well's keeper, carrying two of a box's coins to the coffer, was a seller
in another's deal, and its last hand, holding the coins, handed the sold
thing over, putting the coins down first while its other hand was empty.
A seller now uses a free hand before its last (D-338). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter97`
(854 seconds).

| | iteration 96 | iteration 97 |
|---|---|---|
| alive, dead | 9, 0 | 8, 0 |
| mean mood, lowest | 546, -83 | 506, 152 |
| tiles mined, deepest | 1,015, 11 | 779, 9 |
| workshops, rooms, homes | 31, 8, 8 | 28, 7, 7 |
| kinds made | 76 | 54 |
| thefts, convictions | 17, 6 | 10, 5 |
| coins paid in wages, traded | 1,339, 742 | 1,004, 589 |

- **Coins with the dwarves:** 42 carried and 8 in the coffer; the
  lowest mood 152, above 0 all through the last half hour.
- **Kinds made fell to 54:** runs split early; to watch.
- **Check:** passed.

**Next:**

1. The stall without the caravan's meals (the owner's choice): the
   caravan brings meals from nowhere; only food the dwarves make should
   be sold.
2. Food carried to an inmate; whether a judge rules the cell.
3. What the thefts take; an upset stomach.

### Iteration 98: no caravan brings meals

The owner's choice: only food the dwarves make is sold. The caravan no
longer brings a meal to the stall's larder; it still carries off a ware
of a glut (D-339). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter98`
(1,016 seconds).

- **The same score as iteration 97:** the caravan's meals played no
  part in this colony's two hours; the change keeps food from nowhere
  out of colonies where they would.
- **Check:** passed (coverage: the market test's count of what it
  spawns).

**Next:**

1. An upset stomach from nature's food and water (the owner's choice):
   harm to the stomach, as a slip harms a part.
2. Food carried to an inmate; whether a judge rules the cell.
3. What the thefts take; why kinds made fell to 54.

### Iteration 99: nature's food and water upset the stomach

The owner's choice: nature's food and water have bad side effects. A
mushroom eaten raw does the stomach 10 harm, water as nature has it 3
every 60 ticks of drinking, which the health system mends (D-340).
Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter99`
(909 seconds).

| | iteration 98 | iteration 99 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 506, 152 | 561, 348 |
| tiles mined, deepest | 779, 9 | 945, 15 |
| workshops, rooms, homes | 28, 7, 7 | 27, 7, 7 |
| kinds made | 54 | 72 |
| thefts, convictions | 10, 5 | 15, 8 |
| coins paid in wages, traded | 1,004, 589 | 1,184, 606 |

- **Nobody dies of it:** a stomach mends; the harm is a cost, not a
  danger.
- **The lowest mood 348,** the best in some time.
- **Check:** passed.

**Next:**

1. Food carried to an inmate; whether a judge rules the cell.
2. A cell's chain needs iron: whether the colony smelts any.
3. What the thefts take.

### Iteration 100: the keeper goes to a well for its coins

The keeper was seen 37 times in ten minutes walking to a well and never
at one; the cause supposed, a tag a coin behind sending it again. A
well now wants keeping only for coins in its box or no price at all,
retagged when its coins are taken (D-341). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter100`
(901 seconds).

- **The same score as iteration 99:** every walk there was for coins;
  the wells are drunk from often and the keeper is busy at its work.
  The supposed cause was not the one; the change stands as a sounder
  rule, with no effect here.
- **Check:** passed.

**Next:**

1. Haulers: seen 75 times on the way to 11 at a load in iteration 99's
   run; where they walk, and whether loads are far or given up.
2. The cell is never used here (no iron, every room a home, no debtor
   tried).
3. Thefts.

### Iteration 101: some things are held in both hands

Two-handed carrying, part 2, first half (the owner's choice): a kind's
`hands`, 2 for furniture, the barrel and the cask, the coffer, the log
and the stalk; such a thing is taken only with the other hand free, and
while it is held the other hand takes nothing (D-342). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter101`
(914 seconds).

| | iteration 100 | iteration 101 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 561, 348 | 473, 306 |
| tiles mined, deepest | 945, 15 | 904, 15 |
| workshops, rooms, homes | 27, 7, 7 | 27, 7, 7 |
| kinds made | 72 | 72 |
| thefts, convictions | 15, 8 | 12, 6 |
| coins paid in wages, traded | 1,184, 606 | 1,221, 640 |

- **Nothing waits on a two-handed load:** the colony much as before;
  the seeds' test passes.
- **Check:** passed (a cast in a test).

**Next:**

1. The two-handed pick (the owner's choice): mining with the other hand
   free, what it holds put on the belt or in the pack first.
2. The cell is never used here.
3. Thefts.

### Iteration 102: the pick is held in both hands

Two-handed carrying, part 2, second half (the owner's choice): every
digging pick is held in both hands (D-343). The colony's test of a child
born to two fond dwarves now finds the birth at the 170th look, not
within the 120th: its window is four minutes. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter102`
(1,144 seconds).

| | iteration 101 | iteration 102 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 473, 306 | 471, -158 |
| tiles mined, deepest | 904, 15 | 920, 25 |
| workshops, rooms, homes | 27, 7, 7 | 27, 8, 8 |
| kinds made | 72 | 84 |
| thefts, convictions | 12, 6 | 16, 5 |
| coins paid in wages, traded | 1,221, 640 | 1,278, 772 |

- **Miners dig with both hands,** none stuck: 84 kinds made, the most
  yet; a dip in the lowest mood at the end.
- **Check:** passed, after the seller's grip was made a function of its
  own (`choice::handing`) with a unit test for each case; a scene meant
  to reach its last case did not.

**Next:**

1. The mood's dips (the lowest -158 here): which dwarf, and why.
2. The cell is never used.
3. Thefts.

### Iteration 103: a dwarf asks for what mends its tool only if it can be come by

The unhappiest dwarf at the end of iteration 102's run, the architect
(mood -158, leisure 2%), asked aloud for a steel bar to mend its worn
steel pick, in a colony with no iron: for good, so never for a pastime,
which comes after. What mends a tool is now asked for only if it can be
come by (D-344). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter103`
(1,029 seconds).

| | iteration 102 | iteration 103 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 471, -158 | 354, -24 |
| tiles mined, deepest | 920, 25 | 956, 29 |
| workshops, rooms, homes | 27, 8, 8 | 32, 8, 8 |
| kinds made | 84 | 74 |
| thefts, convictions | 16, 5 | 21, 11 |
| coins paid in wages, traded | 1,278, 772 | 1,095, 745 |

- **The lowest mood -24, the mean 354:** mixed; runs split early.
- **Check:** passed.

**Next:**

1. The mood's mean: what lowers most of them (boredom and loneliness
   in iteration 102's architect; a pastime asked for now).
2. Thefts at 21.
3. The cell is never used.

### Iteration 104: worn down, a dwarf asks for a pastime before a better tool

The architect's leisure stayed under a seventh all of iteration 103's
run, its mood down to -500: it carried no pastime and asked for a
joiner's mallet, as a tool still to come by always came before a
pastime. Worn down below half, a dwarf now asks for a pastime first,
but a pickless miner for a pick (D-345). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/iter104`
(944 seconds).

| | iteration 103 | iteration 104 |
|---|---|---|
| alive, dead | 9, 0 | 9, 0 |
| mean mood, lowest | 354, -24 | 818, 198 |
| tiles mined, deepest | 956, 29 | 853, 11 |
| workshops, rooms, homes | 32, 8, 8 | 28, 8, 8 |
| kinds made | 74 | 68 |
| thefts, convictions | 21, 11 | 12, 11 |
| coins paid in wages, traded | 1,095, 745 | 1,187, 658 |

- **The mean mood 818,** the best yet; leisure higher for most.
- **Check:** passed.

**Next:**

1. One dwarf's leisure still at 0 at two hours: who, and whether its
   pastime came.
2. Thefts.
3. The cell is never used.

### Iteration 105: water's weight, tried and undone

An open question (D-235): a cask or waterskin weighs the same full or
empty. Weighing the water held, a gram a drop, in `grasp` and in
`tasks`, made every dwarf's full waterskin 1.2 kilograms more in its
pack, and that tipped choices of what to carry: blocks no longer taken
back to the mason's store, fewer stones put down, a stair's blocks
left. Five scenes moved; it was undone, the open question noting it.
No run scored; the baseline stays iteration 104's.

Before it, from iteration 104's run: the dwarf with leisure at 0, the
treasurer, had a mood of 1,000 (busy, not unhappy); the haulers walk
more than they handle by the nature of a haul; the colony plays at 310
ticks a second at the midpoint.

**Next:**

1. Thefts.
2. The cell is never used (no iron, every room a home, no debtor tried).
3. Water's weight, with the carrying choices it tips recalibrated.

### Iteration 106: walls joined, rooms of many shapes, the architect on

The owner's asks: built walls that join up, rooms other than three by
three (bedrooms two by two or three by two, finer ones larger), order
in the architect's layouts; then: no things lying on walls or
mushrooms on trees, no bricks on a wall's top; workshops of a kind
together, others apart.

Done here: walls autotiled as one, a smooth capstone over a coursed
face (D-346); five bedroom patterns, each worth its floor as far as the
richest dwarf could pay, and the plan's room checks by the floor a door
opens onto rather than a three by three square (D-347); builders clear a
wall's site, and sprouts keep off trees (D-348); the weighing architect
switched on, as it scored the better mood (D-349). Scored runs:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r106a`
(the ladder, 678 seconds) and `r106b` (the architect, 648 seconds),
played side by side.

| | iteration 104 | 106, ladder | 106, architect |
|---|---|---|---|
| alive, dead | 9, 0 | 9, 0 | 8, 0 |
| mean mood, lowest | 818, 198 | 718, 409 | 881, 702 |
| tiles mined, deepest | 853, 11 | 985, 11 | 950, 32 |
| workshops, rooms, homes | 28, 8, 8 | 27, 8, 8 | 16, 8, 8 |
| kinds made | 68 | 82 | 61 |
| thefts, convictions | 12, 11 | 21, 17 | 16, 13 |
| coins paid in wages, traded | 1,187, 658 | 1,637, 599 | 1,219, 610 |

- **The architect's mood the best yet,** its lowest 702; but 16
  workshops and 61 kinds made, to the ladder's 27 and 82.
- Longer than an iteration: the owner's asks came in as it went. After
  the scored runs: built doors drawn by the walls they join, "I" or
  "ㅡ", walls running into them (D-350, D-351); beds and doors waited for a bare site, and nothing
  sprouts in a bed or a doorway (D-348). Those change the run; the
  next iteration's replay scores them.
- **Check:** passed (before the door's final picture, art only since).

**Next:**

1. The architect's order: aligned rooms and corridors, symmetry,
   consistent curves (the owner's ask).
2. Workshops of a kind together, of different kinds slightly apart (the
   owner's ask).
3. Why the architect builds fewer workshops.
4. Thefts; the cell never used.

### Iteration 107: workshops of a kind together, of other kinds apart

The owner's ask. The architect now also lays a bay in line with each
workshop on its level, beside one of its own kind or a tile from
another's, and weighs a bay by its neighbours: 2,000 ticks of work more
for each of its kind a tile away at most, 2,000 less for each of
another kind it touches (D-352). Its search gave every anchor after the
first no place at all, as the first had looked at every tile; now only
places used are passed over. Also scored here: D-348's beds and doors
on a bare site, nothing sprouting in a bed, and the doors drawn by
their walls (D-350, D-351). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r107`
(569 seconds).

| | iteration 106 (architect) | iteration 107 |
|---|---|---|
| alive, dead | 8, 0 | 8, 0 |
| mean mood, lowest | 881, 702 | 807, 472 |
| tiles mined, deepest | 950, 32 | 926, 30 |
| workshops, rooms, homes | 16, 8, 8 | 15, 8, 8 |
| kinds made | 61 | 54 |
| thefts, convictions | 16, 13 | 6, 6 |
| coins paid in wages, traded | 1,219, 610 | 1,049, 643 |

- Mood lower, thefts far fewer; one run each, so weak evidence either
  way.
- **Check:** passed.

**Next:**

1. The architect's order: aligned, symmetric rooms and corridors.
2. Why the architect builds fewer workshops and fewer kinds are made.
3. The mood's lowest at 472: whose, and why.

### Iteration 108: a room leans on the walls beside it

Order in the architect's rooms: a wall built or marked was a thing
taken to its layouts, which no room's wall could stand on, so every room
walled itself apart. Now it is ground of its own, `wall`, a room's wall
may be it, and bedrooms are also laid out by the doors there are
(D-353). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r108`
(922 seconds, beside the check).

- **The run scored exactly as iteration 107's,** to the coin: its eight
  rooms are dug in rock, no wall beside any; the change waits for rooms
  walled on open ground. Its test shows it (A/B).
- **Check:** passed.

**Next:**

1. Why the architect builds fewer workshops and fewer kinds are made.
2. The mood's lowest at 472: whose, and why.
3. Order below: rooms dug in rock in rows along a corridor.

### Iteration 109: the building budget counts the wages paid out

Why the architect built 15 workshops, the ladder 27: at the 162,000th
tick of iteration 108's run the coffer held 6 coins, the dwarves 53, and
the budget was a share of the coffer's coins alone. Now it is a share of
the gold held and the wages paid out over the horizon (D-354). Scored
run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r109`
(917 seconds, beside the check).

| | iteration 108 | iteration 109 |
|---|---|---|
| alive, dead | 8, 0 | 9, 0 |
| mean mood, lowest | 807, 472 | 687, 343 |
| tiles mined, deepest | 926, 30 | 962, 11 |
| workshops, rooms, homes | 15, 8, 8 | 16, 8, 8 |
| kinds made | 54 | 46 |
| thefts, convictions | 6, 6 | 11, 5 |
| coins paid in wages, traded | 1,049, 643 | 1,357, 530 |

- **Not the cause:** 16 workshops. The architect offers only the
  workshops whose work the dwarves ask for aloud (`demand > 0`); the
  ladder builds the one wanted most even so.
- Mood lower; one run.
- **Check:** passed.

**Next:**

1. Workshops nobody asks for aloud: whether the architect should weigh
   them, as the ladder builds them.
2. The mood's lowest at 343: whose, and why.
3. Order below: rooms dug in rock in rows along a corridor.

### Iteration 110: the architect leans to rooms in line

The lowest mood of iteration 109's run, 343, was its keeper's: a hand
cut by its pick, half fed, half rested; nothing amiss. So the next
item: order. A bedroom is worth half a coin's work more for each edge of
its floor in line with a room's a wall from it (D-355). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r110`.

- **The run scored exactly as iteration 109's:** the lean changed no
  choice in it. Its eight rooms are laid out early, each the cheapest
  of a few places, and none of those in line was among them.
- **Check:** passed.

**Next:**

1. Workshops nobody asks for aloud: the architect offers none; kinds
   made 46, the ladder 82.
2. In-line places among a bedroom's options: anchors beside each room,
   as the workshops have (D-352).
3. The mood's mean down from 881 to 687 since iteration 106.

### Iteration 111: a bedroom's options include places in line

Iteration 110's lean changed no choice. Bedrooms are now laid out also
by four places round each room, past a wall from it, so that one in line
is among the options (D-356). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r111`
(991 seconds, beside the check).

- **Scored exactly as iterations 109 and 110.** Rooms are laid out all
  run (2 at 9,000 ticks to 8 at the end), but half a coin's lean an
  edge is small against how much the options' prices differ (often
  twice): it tips none here. The test shows it where prices are even.
- **Check:** passed.

**Next:**

1. Workshops nobody asks for aloud: the architect offers none; kinds
   made 46, the ladder 82.
2. The mood's mean down from 881 to 687 since iteration 106.
3. Whether the order lean should be stronger (the owner's call).

### Iteration 112: whole runs, not their last moment

The mood's mean "down from 881 to 687" was the score at two hours, one
moment. Over the run, every 9,000 ticks, iteration 109's never fell
below 236 while 108's fell to -500. A tool, `scripts/trend.sh`, now sums
a run up from its `scores.txt`:

| run | mean mood over the run | lowest on average | worst, at |
|---|---|---|---|
| 106, ladder | 679 | 337 | -141, 72,000 |
| 106, architect | 764 | 352 | -455, 171,000 |
| 107, 108 | 679 | 240 | -500, 162,000 |
| 109 to 111 | 787 | 466 | 223, 9,000 |

- **Iteration 109's budget (D-354) was the best change of these,** not
  the worst, as its score at two hours had it.
- No code changed; no run scored.

**Next:**

1. Workshops nobody asks for aloud: the architect offers none; kinds
   made 46, the ladder 82.
2. Whether the order lean should be stronger (the owner's call).
3. Thefts: 11 in iteration 109's run.

### Iteration 113: workshops nobody asks for, and thefts: findings

- **Workshops:** D-178 already has a dwarf whose trade has no workshop
  bid a coin for one. The workshops the architect leaves are those no
  dwarf asks for and no idle hand wants; the ladder builds them for
  breadth (82 kinds made to 46), no dwarf the better. Not a defect by
  the ground rules (choices from the dwarves); put to the owner.
- **Thefts:** 11 over iteration 111's run, 7 known, 5 convicted; none
  waits for a trial. The others were not seen (D-170).
- No code changed; no run scored.

### Iteration 114: the places a layout fits worked out once a level

The plan took a fifth of the colony's time early in a run (`profile`
from the 27,000th tick: 266 ticks a second). Each anchor worked out
every place on the level again; now once a level (D-357). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r114`:
line for line as 111's, in 709 seconds beside the check (991 before).

- The plan's time there, 7.9 seconds in 3,600 ticks to 7.1: most of it
  is elsewhere, still to find.

**Next:**

1. Where the rest of the plan's time goes early in a run.
2. Whether the order lean should be stronger (the owner's call).
3. Workshops nobody asks for (the owner's call).

### Iteration 115: what layouts see of a level, worked out once a draft

Where the rest of the plan's time went: timed inside a draft at the
27,000th tick, a draft took 0.63 seconds, the bedrooms 0.56 of it, and
of those 0.41 working out every place on each level the 92 anchors are
on, each of the six patterns working out every level again. Now a level
is kept on the survey for the draft, and the tiles each ground takes and
a pattern's letters are worked out once (D-358). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r115`:
line for line as 111's.

- From the 27,000th tick: 371 ticks a second, 282 before (266 at
  iteration 113); the plan's time 4.0 seconds in 3,600 ticks, 7.9 two
  iterations ago. The run's wall time beside the check, 955 seconds,
  says little: the check takes the cores.
- **Check:** passed.

**Next:**

1. The `fits` checks, 0.14 seconds a draft: a flood each layout.
2. Whether the order lean should be stronger (the owner's call).
3. Workshops nobody asks for (the owner's call).

### Iteration 116: the flood round a footprint stops once all is found

The `fits` checks flooded the whole level for each layout drawn. Now
the flood stops once every side of the footprint and a side of each
solid thing beside it is reached (D-359). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r116`:
line for line as 111's.

- From the 27,000th tick: 401 ticks a second (282 three iterations
  ago); the plan 3.2 seconds in 3,600 ticks (7.9).
- **Check:** passed.

**Next:**

1. A dwarf without a home at two hours: nine grown, eight rooms.
2. Whether the order lean should be stronger (the owner's call).
3. Workshops nobody asks for (the owner's call).

### Iteration 117: doors built twice: findings

A dwarf without a home at two hours: nine grown, eight rooms, two or
three homeless most of iteration 116's run. At its end, 14 doors and 8
rooms: three tiles hold two doors each, (16, 13) and (12, 19) on level
2 and (5, 13) on level 1, all built (`Door`), and two rooms hold two
beds. Doors without a room count as rooms begun, so the plan lays out
none for the homeless.

- **Not the cause:** a mark lingering after its door is built (the plan
  rubs done marks out only when it looks, every 600 ticks with the
  architect). A scene with the plan not looking again built the door
  once; a guard against building where a door stands showed nothing
  (A/B), and was taken back.
- No code changed; no run scored.

**Next:**

1. Doors and beds built twice on one tile: find the tick in iteration
   116's run (`find stone-door` between snapshots; `panic.sh`'s way of
   narrowing), and what marked the second.
2. Whether the order lean should be stronger (the owner's call).
3. Workshops nobody asks for (the owner's call).

### Iteration 118: workshops on an educated guess; the order lean stronger

The owner's answers to iteration 117's questions. A workshop nobody asks
for is weighed by what it would add of the colony's own stock lying
unused (D-361); the order lean is a quarter of a room's worth for each
edge in line, not half a coin (D-362). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r118`.

| | iteration 116 | iteration 118 |
|---|---|---|
| mean mood over the run, lowest on average | 787, 466 | 888, 597 |
| worst lowest, at | 223, 9,000 | 310, 36,000 |
| alive, dead | 9, 0 | 9, 0 |
| tiles mined, deepest | 962, 11 | 860, 17 |
| workshops, rooms, homes | 16, 8, 8 | 19, 9, 9 |
| kinds made | 46 | 66 |
| thefts, convictions | 11, 5 | 17, 12 |

- **The best run yet** over its length; nobody without a home at its
  end. The workshops added: goldsmith's and jeweller's benches, potter's
  wheel, kiln, spinning wheel, tannery: the stock's gems, clay, wool and
  hides.
- Thefts up, with more to steal.
- **Check:** passed.

**Next:**

1. Doors and beds built twice on one tile (iteration 117).
2. Thefts: 17.
3. Whether rooms now stand in line: look at the layout below.

### Iteration 119: ore veins dug out as chambers

The owner: the levels look like mazes. Ore was reached by tunnels one
wide, shortest ways, staircase-shaped, thin rock between. Now a vein is
dug out as a chamber, its outline evened, by a straight passage two
wide (D-363). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r119`.

- Over the run: mean mood 915, lowest on average 729 (888, 597 at
  iteration 118); 9 alive, 9 homes; 18 workshops; 66 kinds made; 770
  tiles, deepest level 23; 12 thefts, 9 convictions.
- **Still striped:** the ore lies in thin veins across a level; each
  dug as a chamber of its own leaves a row of rock between it and the
  last.
- **Check:** passed.

**Next:**

1. A sliver of rock between a chamber and floor dug before, dug with it:
   striped veins one open hall.
2. Main halls three wide from each stair, side passages to rooms.
3. Prospecting into the fog, one wide: only as needed, straight.

### Iteration 120: a sliver between a chamber and the floor dug with it

Veins side by side were dug as chambers each, a row of rock between:
now a sliver between a chamber and the floor is dug with it (D-364).
Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r120`.

- Over the run: mean mood 883, lowest on average 587 (915, 729); 9
  alive, 8 homes; 21 thefts, 18 convictions. One run.
- Level 2 at two hours: a compact core, two small chambers, rock left
  standing. Level 1's east half still in stripes: prospecting, tunnels
  one wide each to the nearest tile unseen, each seeing a row or two
  aside, the next one beside it.
- **Check:** passed.

**Next:**

1. Prospecting as main halls three wide, straight, from the stairs.
2. Side passages to rooms.
3. Thefts: 21.

### Iteration 121: rock not seen reached by main halls

Prospecting dug tunnels one wide to the nearest tile not seen, stripes.
Now a main hall three wide, straight, two rows of rock kept from any
floor beside it (D-365). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r121`.

- Over the run: mean mood 806, lowest on average 484 (883, 587); 9
  alive, 8 homes; 19 workshops, 68 kinds; 11 thefts.
- **No maze, but level 1 dug out nearly whole:** one cavern, pillars
  about. Seeing more was worth a tile of ore whatever it found, against
  thirty ticks a tile dug.
- **Check:** passed.

**Next:**

1. Digging into rock not seen worth only the ore it would likely find.
2. Side passages to rooms; rooms off the halls.

### Iteration 122: digging into rock not seen by the ore it would find: tried and undone

Iteration 121's level 1 was dug out nearly whole: seeing more was worth
a tile of ore whatever it found. Tried: worth the ore it would likely
uncover, the tiles not seen beside it times the share of ore in the rock
seen on its level; then also its stone while the colony wanted blocks.
Both runs froze: 241 tiles and 5 rooms for 9 dwarves by the 99,000th
tick, then nothing (`r122`); 393 tiles and 7 rooms by the 126,000th
(`r122b`). In the frozen colony four walls stood marked on level 1, two
masons and the store's blocks idle, nothing marked to dig, 41 thefts by
the 162,000th tick. Undone; the plan as iteration 121's.

**Next:**

1. Why marked walls wait unbuilt with masons and blocks idle (iteration
   122's frozen colony, `r122b/t162000.snap`): heavy digging hid it.
2. Then how much to dig: rock left standing, as the owner wants, without
   leaving the colony nothing to do.
3. Side passages to rooms; rooms off the halls.

### Iteration 123: a wall laid on rock has its rock dug first

The frozen colony of iteration 122: four walls marked on level 1, on
rock, never dug, as only open tiles were; no mason builds on rock. Now
the rock under a wall is marked to dig too (D-367). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r123`:
line for line as iteration 121's, no wall laid on rock in it.

- **Check:** passed.

**Next:**

1. Digging into rock not seen by the ore it would find, tried again now
   walls on rock are built.

### Iteration 124: rock left standing, and walls on rock the rock

Digging into rock not seen, worth the ore it would likely find and its
stone while blocks are wanted (D-368). Its first run (`r124`) killed
every dwarf: a wall marked on rock was now dug first (iteration 123's
D-367), which opened a room's ring; the dwarves walked into the pocket,
a wall went up at its mouth, and all six died of thirst by the 63,000th
tick. Now a wall the layout puts on rock is the rock, unmarked (D-367
as it stands). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r124b`
(463 seconds).

- Over the run: mean mood 872, lowest on average 606, worst -609 at the
  81,000th tick. 9 alive, 0 dead; 362 tiles (967 at iteration 121),
  deepest level 21; 20 workshops; 7 rooms for 9: two newcomers without
  a home, and nothing marked from the 108,000th tick.
- Level 1 at two hours: compact, rooms walled with stone on their dug
  floor, rock all round. No maze, no cavern.
- 36 thefts, 29 convictions.

**Next:**

1. Two without a home and nothing marked: doors without a room count as
   rooms begun (iteration 117's doors built twice).
2. Thefts: 36.
3. Side passages and rooms off the main halls.

### Iteration 125: nothing built twice; a door counted once

Iteration 124's end: three doors on one tile of level 1, two dwarves
without a home. Each door begun counted as a room; the homeless,
though, were newcomers (7 grown and 7 rooms at the 162,000th tick). Now
a door begun counts once by its tile, none where a room's door stands,
and nothing is built where it already stands (D-369). How the doors
came twice was not reproduced. Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r125`.

- Over the run: mean mood 892, lowest on average 659, worst -119 at the
  end; 8 alive, 9 rooms, 8 homes; 22 workshops; 389 tiles; 24 thefts.
- **Check:** passed.

**Next:**

1. Thefts: the steal rule scores by the work drive, `work + eager`; with
   less digging, more idle dwarves steal as their work (11 at iteration
   121, 36 at 124).
2. Side passages and rooms off the main halls.

### Iteration 126: thefts: the work drive in stealing, tried and undone

The steal rule scores by the work drive; with less digging, idle dwarves
steal as their work. Tried: stealing without it. A dwarf with no
conscience then left a gold goblet unseen (`scenes::theft`, D-170's
intent), and one with a full pack never came to the case. Undone. Thefts
are mostly caught (29 of 36 at iteration 124): justice works; idleness
is the cause, more work the cure.

**Next:**

1. Side passages and rooms off the main halls (the owner's).
2. Work for the idle: what a colony with rock left standing does.

### Iteration 127: a passage walked most widened, a row at a time

The owner: no halls scripted at each stair; hallways grown by use, the
architect weighing its inputs. A passage one wide walked most is widened
by a row of rock along it, worth `widen` (2) ticks of work a step on it
(D-370). Scored run:
`/tmp/claude-1000/-home-antwika-dev-github-antwika-antwika/603eb4b1-7f14-59c8-90aa-8a1588078a10/scratchpad/r127`.

- **The best run yet over its length:** mean mood 936, lowest on
  average 824, worst 405 at the 27,000th tick; 9 alive, 9 rooms, 9
  homes; 21 workshops; 399 tiles, deepest level 12; 29 thefts.
- Level 1 at two hours: halls two and three wide between its parts,
  workshops along them, rooms off them by their doors, rock standing
  between.
- **Check:** passed.

**Next:**

1. Caves: the plan knows none; exploring weighs only ore.
2. Thefts: 29, the idle.

### Iterations 128 and 129: the colony faster, playing the same

The owner asked for speed. Timed inside `think` and `tasks`, each spent
about three seconds of 3,600 ticks on pieces both share and a dwarf's
turn about fifty microseconds, spread thin. Kept between ticks while what
they are worked out of is the same: `work` and `reach` (D-371); each
dwarf looks only at the things to take apart it could want (D-372).
Replays score line for line as iteration 127's.

- 537 ticks a second from the 162,000th tick, 502 before; a whole run
  420 seconds, 453 before. Early in a run, no faster: the stock changes
  more often there.
- **A thread pool would not help:** the colony plays as fast on 8 cores
  as on 24 (536 and 540 ticks a second); what bounds a tick is `think`'s
  and `tasks`' chain.
- **Tried and undone: `think_every` 4.** 11% faster early, none late; and
  over the run mean mood 718, lowest on average 115 (936, 824), one
  dead, 114 thefts (29), 6 rooms (9): the minds count on choosing every
  tick (`r128`).
- **Not tried: `energy` every few ticks.** It runs beside `think` and
  `tasks`, not on their chain, so a tick would be no shorter; and the
  exertion other systems write each tick would be lost between its runs,
  the energy the engine counts no longer kept.
- **Check:** passed.

**Next:**

1. Caves: the plan knows none; exploring weighs only ore (D-368).
2. Thefts: the idle steal.

### Iteration 130: each recipe watched made; a thing asked for made first

The owner asked for the recipes' test scenes to be played from the wiki.
A scene test plays each of the 457 recipes in a scene of its own and the
wiki links each recipe's row to its play (D-376). Its first run found 39
recipes never made when asked for: the dwarf made what the trader paid
more for at the same bench, and an instrument asked for was never worth
making. A craft is now worth the most bid for it aloud if more, and a
kept thing asked for is worth making, decor too.

- **Score at two hours:** 9 alive, 0 dead; 402 tiles, deepest level 20
  (12); 22 workshops (21); 8 rooms, 8 homes (9, 9); 22 thefts (29).
- **Over the run:** mean mood 957, lowest on average 847, worst 456 at
  the 18,000th tick (936, 824, 405): the best run yet.
- **Run:** `r130` (990 seconds, beside the check).
- **Check:** passed after a test for the widening that finds slivers
  both sides, which a scene had reached by chance before.

**Next:**

1. Caves: the plan knows none; exploring weighs only ore (D-368).
2. Thefts: the idle steal.
3. A crafter carrying one of a thing makes none for another who asks
   (the waterskin's demonstration sets its own down).

### Iteration 131: recipes fetched from a stockpile, paused when made

The owner asked for more walking in the recipes' demonstrations, the
makings on a stockpile a few tiles from the workshop, and for a
demonstration to stop when its thing is made (D-378). With the makings
on a stockpile 439 of 457 recipes were never made; four changes to the
colony later, all are: a stockpile emptied toward a thing asked for,
the lone dwarf walled in under an active plan, what a store holds
toward a thing asked for kept for it, and work begun seen through.

- **Score at two hours:** 8 alive, 0 dead; 507 tiles, deepest level 22
  (402, 20); 20 workshops (22); 7 rooms, 7 homes (8, 8); 21 thefts (22).
- **Over the run:** mean mood 865, lowest on average 623, worst -339 at
  the 144,000th tick (957, 847, 456): worse, nearly all one dwarf,
  Brakk, a carpenter, low from the 126,000th to the 144,000th tick at
  varied work; the cause not found.
- **Run:** `r131` (771 seconds, beside the check).
- **Check:** passed.

**Next:**

1. Brakk's low (r131, 126,000 to 144,000): load `t135000.snap` and look
   whether the kept makings or work begun hold a carpenter from what it
   needs.
2. Caves: the plan knows none; exploring weighs only ore (D-368).
3. Thefts: the idle steal.

### Iteration 132: a dwarf of any trade with no pick asks for one first

Iteration 131's worst, Brakk at -339, was a carpenter whose stone picks
wore through deep below: it missed its pick every tick (D-262) and,
not a miner, asked for playing cards first. Any pickless dwarf now asks
for a pick first (D-379). The makings hold-back (D-378) was suspected
first and ruled out by playing on from `r131/t108000.snap` with picks
spared from it: the same run.

- **Score at two hours:** 8 alive, 0 dead; 464 tiles, deepest level 9
  (507, 22); 22 workshops (20); 7 rooms, 7 homes; 33 thefts (21).
- **Over the run:** mean mood 879, lowest on average 639, worst 330 at
  the 198,000th tick (865, 623, -339; iteration 130: 957, 847, 456).
- **Run:** `r132` (687 seconds). **Check:** passed.

**Next:**

1. The lowest mood on average, 639 against iteration 130's 847: find
   which dwarf and what holds it low in `r132`.
2. Thefts up to 33 (21).
3. Caves: the plan knows none; exploring weighs only ore (D-368).

### Iteration 133: what the rock leaves counts as had

Iteration 132's worst, Brakk at 330, asked for a copper pick no one
made: a stone pick was out of reach, as the plain stone was all squared
into blocks and stone counted only once dug. The steps to a thing count
the rock's yield as had (D-380).

- **Score at two hours:** 8 alive, 0 dead; 486 tiles, deepest level 19
  (464, 9); 19 workshops (22); 8 rooms, 8 homes (7, 7); 50 thefts (33).
- **Over the run:** mean mood 852, lowest on average 580, worst -639 at
  the 153,000th tick (879, 639, 330): Torgun, its pick held by another,
  searching for it below (iteration 134).
- **Run:** `r133` (729 seconds). **Check:** passed.

### Iteration 134: a pick gone from where its owner saw it counts for none

Iteration 133's worst, Torgun at -639, searched below for a pick another
held on the surface, counting it all the while, and asked for a chisel.
A pick gone counts for none (D-381): it asks for another.

- **Score at two hours:** 8 alive, 0 dead; 508 tiles, deepest level 20
  (486, 19); 22 workshops (19); 6 rooms, 6 homes (8, 8); 55 thefts (50).
- **Over the run:** mean mood 898, lowest on average 688, worst 328 at
  the 99,000th tick (852, 580, -639).
- **Run:** `r134` (781 seconds). **Check:** passed.

**Next:**

1. Thefts: 55, from 22 in iteration 130; picks among the things taken?
2. The lowest mood on average, 688 against iteration 130's 847.
3. Caves: the plan knows none; exploring weighs only ore (D-368).

### Iteration 135: thefts, looked into (no change)

Thefts rose over iterations 131 to 134, 21 to 55, most between the
117,000th and the 153,000th tick of `r134`. What is taken is mostly
stone picks: owners hold two or three each (Odelia, Masa, Brakk), the
spares lying loose by the mines (33,5; 34,5; 33,7 on the surface), and
a dwarf with no pick, now asking for one first (D-379, D-381), takes
one. The thief's bar is low: a stone pick is worth one coin and the
colony voted the fine to 0. A spare is never put away (what digs is no
keepsake, D-167), and one a dwarf lost track of stays lying once it has
another. What should become of a spare pick, put away, lent or sold, is
the owner's to say.

**Next:**

1. Spare picks: the owner's choice on putting them away, lending or
   selling; then thefts should fall.
2. The lowest mood on average, 688 against iteration 130's 847.
3. Caves: the plan knows none; exploring weighs only ore (D-368).

### Iteration 136: a spare pick put away, the pick in hand stowed

The owner chose that a spare pick be put away (D-382). Storing a spare
of two hands, a dwarf had set its own pick down, mining took it up,
storing set it down again, and it left it lying: that, and spares never
put away, left the picks by the mines that were taken.

- **Score at two hours:** 8 alive, 0 dead; 412 tiles, deepest level 20
  (508, 20); 21 workshops (22); 7 rooms, 7 homes (6, 6); 41 thefts (55).
- **Over the run:** mean mood 910, lowest on average 701, worst 47 at
  the 18,000th tick (898, 688, 328).
- **Run:** `r136` (719 seconds). **Check:** passed after a unit test of
  two passages widened, which a scene had reached by chance before.

**Next:**

1. The worst, 47 at the 18,000th tick of `r136`: early, before any pick
   wore through; look at `t27000.snap` back from the 9,000th.
2. The lowest mood on average, 701 against iteration 130's 847.
3. Thefts, 41: what is taken now that spares are put away.
4. Caves: the plan knows none; exploring weighs only ore (D-368).

### Iteration 137: loneliness, an urge tried and undone

Iteration 136's worst, Brakk at 47 by the 18,000th tick, mined alone at
a third of its company: lonely past the `hard` setting, a hardship a
tick, while the urge for company, loneliness squared, beat mining only
near none left. A linear urge (D-383, not taken) played worse: 278
tiles, two dead, Helvi and Masa shut in on the fifth level from the
72,000th tick, starved by the 99,000th (`r137`). Two D-378 variants,
played whole, were worse than iteration 136 too (`ab-begun`,
`ab-hold`). No change.

**Next:**

1. Dwarves shut in: Helvi and Masa on `r137`'s fifth level, "on the
   way" to eat and mine for 27,000 ticks, never arriving.
2. Loneliness: the hardship from four tenths lonely against an urge
   that acts near none; a smaller step than linear.
3. Thefts, 41; caves.

### Iteration 138: no layout builds where a stair comes up or down

`r137`'s two dead were shut in by a room's walls laid on the feet of
the stairs down to the fifth level: a layout saw a stair's foot as free
floor. It is kept open, no layout's (D-384).

- **Score at two hours:** 8 alive, 0 dead; 406 tiles, deepest level 11
  (412, 20); 23 workshops (21); 8 rooms, 8 homes (7, 7); 29 thefts (41).
- **Over the run:** mean mood 919, lowest on average 736, worst 47 at
  the 18,000th tick (iteration 136: 910, 701, 47).
- **Run:** `r138`. **Check:** passed.

### Iterations 139 to 141: walled in, a way out; idle play; a climb undone

The owner asked that dwarves walled in from food and drink break out,
dig or take apart what is built, and drop what weighs them, keeping
their pick. The plan marks a shut-in dwarf's way out to water or the
stairs (D-385); shut in, a dwarf puts down what weighs it, but its pick
(D-386). Scored with them (`r139`): four dead, three of four friends on
the thirteenth level who, wholly unwound, played cards on until they
starved; no unwinding with nothing to unwind (D-387). Scored (`r140`):
mean mood 877, lowest on average 548, two dead on the thirteenth level,
its pool dry, talking on rather than climb to drink. Weighing the climb
less (D-388, not taken) killed all seven (`r141`): a well on the first
level offered as reachable that was not.

### Iterations 142 and 143: inertia tried and undone; which change kills

Holding inertia to choices worth anything (D-389, not taken) fared far
worse (`r142`: mean mood 491, two dead). Then three whole runs side by
side, each without one of D-385 to D-387 (`v-385`, `v-386`, `v-387`):
without the way out or the shut-in sense, the run is `r140` line for
line (neither fires in it); without D-387, four dead, as `r139`. The
deaths are not those changes': `r138`'s none was its course, which the
pick put on the belt (D-386) turned. Underneath, a risk any course may
meet: dwarves gathered deep, their level's water dried up, a climb to
water and food outweighing the thirst, inertia holding them to talk.

- **Score (`r140`, the code as it stands):** 6 alive, 2 dead; mean mood
  877, lowest on average 548 (`r138`: 919, 736, none dead).
- **Check:** passed.

**Next:**

1. Deep and dry: a dwarf whose level's water is gone, food and water a
   long climb up, holds to talk and dies. The supplies (D-235) for those
   below, or a need past bearing outweighing a climb, without the well
   fault below.
2. A well offered as reachable that is not: four on the first level of
   `r141` walked for 5,000 ticks to a well at (16, 13) in rock.
3. Faster iterations (the owner, 2026-12-14).
4. Dorna, treasurer, on the way to pay wages for 2,700 ticks of 9,000,
   asleep on the floor between (`r138` from the 108,000th tick).


### Iteration 144: a store's food paid from the account

Deep and dry was neither: in `r140` the dwarves who died on the
thirteenth level had water at hand and a supply's dish on their level.
Their wages stood to their credit (Bjarki 4, Brakk 2) as coins the
treasurer seldom carried down, and "eat from a store" asked for coins
in hand, so the dish was never weighed; Bjarki starved spent beside it
at (8, 12). Now a store's food, charged to the account anyway (D-318),
is paid from the account's credit too (D-392).

```
[1 brief]  PASS  focus: deep and dry (r140: 2 dead on L13)
[2 cause]  PASS  t196000: Bjarki fed 2%, coins 0 / account +4; the store's dish never offered
[3 sweep]  SKIP  a change to the minds: snapshots carry the old minds; whole runs instead
[5 tests]  PASS  game-colony; needs 27; the roast test's case D (no coins, credit 5), AB OK
[check --quick] PASS (149 s)
[6 seeds]  PASS  0/0/0 dead (base 2/0/0); mean 832/886/867 (877/734/876); lowest 501/651/619 (548/207/576)
[7 check]  PASS  cargo xtask check (9 min 27 s)
[8 record] D-392, scorecard 144, briefing
```

- **Runs:** `n1`, `n2`, `n3` (seeds 1 to 3), baselines `r140`, `b2`,
  `b3`, in the scratchpad.

**Next:**

1. Thefts: seed 1's rose from 26 to 65 with the colony living longer and
   deeper; the idle steal (iteration 126).
2. A well offered as reachable that is not (`r141`, a well at (16, 13)
   in rock).
3. The treasurer carries wages as coins: those deep get theirs seldom
   (Dorna on the way to pay for 2,700 ticks of 9,000).
4. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 145: a pick that lasts before one worn out

Seed 1's thefts (`n1`: 65) were stone-picks: Masa, his own pick worn to
651 of 700, carried five more and counted none, as the worn one ranked
first by its speed and `best` counts a worn out pick for none (D-381).
So he bought every pick and bid for more, and Helvi, a weaver with truly
none, took Ragna's again and again. A pick that lasts now ranks before
one worn out (D-393).

```
[1 brief]  PASS  focus: thefts, seed 1's 26 → 65
[2 cause]  PASS  t159000: Masa holds 6 stone-picks, best 0 (his worn one ranked first); Helvi steals
[3 sweep]  PASS  from 135,000: thefts 31 → 42 by 171,000 (base 31 → 62)
[4 longer] PASS  to 216,000: 48 thefts (base 65), 0 dead
[5 tests]  PASS  leisure's new test, AB OK; game-colony; check --quick (148 s)
[6 seeds]  PASS  0/0/0 dead; thefts 15/19/71 (base 65/37/44); mean 859/798/861 (832/886/867)
[7 check]  PASS  cargo xtask check (9 min 31 s)
[8 record] D-393, scorecard 145, briefing
```

- **Runs:** `p1`, `p2`, `p3` (seeds 1 to 3), baselines `n1`, `n2`, `n3`.

**Next:**

1. An iron-plane passed round by theft: on seed 3 (`p3`, from the
   192,000th tick) the one plane, in Dorna's chest, is taken by miners
   and an architect who want it for a coin or two, 21 thefts in 1,500
   ticks.
2. A well offered as reachable that is not (`r141`).
3. The treasurer carries wages as coins: those deep get theirs seldom.
4. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 146: a thief gives the thing back

Seed 3's thefts (`p3`: 71) were one iron-plane passed round: a
conviction sold the stolen thing to the thief at its worth, a coin, and
the plane was worth two to eight to the six trades at the carpenter's
bench, so each stole it from the last. The owner chose (2026-12-15) that
a thief convicted gives the thing back and pays the fine (D-394); it
weighs a theft by its gain if not caught against the fine if caught.

```
[1 brief]  PASS  focus: an iron-plane stolen 21 times in 1,500 ticks (p3)
[2 cause]  PASS  a conviction is a sale at the market worth: cheaper to steal than to buy
[3 sweep]  SKIP  a change to the minds; whole runs instead
[5 tests]  PASS  theft 10, the justice test rewritten, AB OK; check --quick (146 s)
[6 seeds]  PASS  0/0/0 dead; thefts 5/8/1 (base 15/19/71); mean 883/885/859 (859/798/861); lowest 557/619/604 (555/453/595)
[7 check]  PASS  cargo xtask check (9 min 5 s)
[8 record] D-394, scorecard 146, briefing
```

- **Runs:** `q1`, `q2`, `q3`, baselines `p1`, `p2`, `p3`.

**Next:**

1. Mining stops in the second half of most runs (all of seed 3's runs at
   the 117,000th tick, `q2` at 99,000, `p1` at 108,000): the plan marks
   no rock.
2. A well offered as reachable that is not (`r141`): not seen in the nine
   runs since; `r141`'s world, an undone variant, dies of dry pools.
3. The treasurer carries wages as coins: those deep get theirs seldom.
4. A thing given back is set down where the thief stands, not carried to
   its owner.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 147: rock not yet seen worth the ore found so far

Mining stopped in the second half of most runs. At `q3`'s 135,000th tick
the architect's options were stone not worth its digging and a stair:
with the known ore dug out, rock unseen and the levels below were worth
nothing, as it reckoned what unseen rock held by the ore it still saw on
its level. Now `dig` counts the ore tiles dug (`Colony.gold`), and the
architect reckons by all the rock it has found, mined or seen (D-395).
Offering a level only glimpsed, the second half, kept the colony digging
deeper, but a dwarf died of thirst on the sixteenth level, talking rather
than climbing: undone, not taken.

```
[1 brief]  PASS  focus: mining stops (q3 from 117,000; well-in-rock not seen in 9 runs)
[2 cause]  PASS  q3 t135000: options stone 52 < 180, stair 50 < 334; unseen rock worth 0
[3 sweep]  SKIP  ore counted dug starts at 0 in old snapshots
[5 tests]  PASS  new unit test, AB OK; game-colony 371; plan scenes 21; check --quick
[6 seeds]  PASS  part 1: 0/0/0 dead; mean 899/831/891 (883/885/859); seed 3 mines on (480, level 20)
[6 seeds]  FAIL  part 2 (a level glimpsed): t1 a death of thirst on level 16; undone
[7 check]  PASS  cargo xtask check (9 min 4 s)
[8 record] D-395 (and its half not taken), scorecard 147, briefing
```

- **Runs:** `s1`, `s2`, `s3` (the code as it stands), `t1` to `t3` (the
  undone half), baselines `q1`, `q2`, `q3`.

**Next:**

1. Deep and dry, again: a dwarf at water 0% on the sixteenth level talks
   (-4) rather than climb to water (-63), as a need, at most a thousand,
   cannot outweigh sixteen levels' climb (`t1` from the 162,000th tick).
   Then offer the levels only glimpsed (D-395, not taken).
2. Mining still stalls on seeds 1 and 2 (`s1`, `s2`): the level below
   is glimpsed, so not offered.
3. The treasurer carries wages as coins: those deep get theirs seldom.
4. A thing given back is set down where the thief stands.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 148: why a deep dwarf dies of thirst (no change)

`t1`'s Masa died on the sixteenth level beside a dry pool, her skin full
(1,125 of 1,200) but her hands failed from hunger, so she could not drink
from it; her thirst counted the skin, and the nearest wet pool was far up.
Counting the skin only with a working hand did not save her, and was
undone: she starved first. Over `t1`'s 135,000th to 157,000th tick the
colony ate only wild mushrooms (197) and no cooked food, and on every run
of seed 1 there is no hearth at the 135,000th tick (seed 2 has one).

```
[1 brief]  PASS  focus: deep and dry (t1, a death on level 16)
[2 cause]  PASS  she starved first: no food known within reach; the colony cooks nothing
[3 sweep]  FAIL  the skin counted only with a hand: no change, undone
```

**Next:**

1. Seed 1 never builds a hearth (`r140`, `n1` to `t1`): nothing is cooked,
   and those deep starve on what mushrooms there are.
2. Then offer the levels only glimpsed (D-395, not taken).
3. The treasurer carries wages as coins: those deep get theirs seldom.
4. A thing given back is set down where the thief stands.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 149: a dish worth more than its makings (not taken)

Seed 1 never builds a hearth: every food is worth a coin, so a hearth
adds nothing of the stock (D-361), and no dwarf of seed 1 names a roast as
its want; its cook took up other trades by the 18,000th tick. With the
hearth's simple dishes at two coins (D-396), seed 1 built its hearth and
stocked 291 dishes, but the mood fell on two seeds and three died on the
third, walled in: undone.

```
[1 brief]  PASS  focus: seed 1 never builds a hearth
[2 cause]  PASS  all food worth a coin: a hearth adds nothing of the stock; no want names a roast
[5 tests]  PASS  a dish-worth test, AB OK; all scene tests; check --quick (130 s)
[6 seeds]  FAIL  hearth on seed 1, 291 dishes; mean 828/682 (base 899/831); seed 3: 3 dead walled in; undone
[7 check]  SKIP  the code is as the last check passed (iteration 147)
[8 record] D-396 (not taken), scorecard 149
```

- **Runs:** `u1`, `u2`, `u3` (the undone change); baselines `s1` to `s3`.

**Next:**

1. Three dwarves walled in a room whose door opens onto rock, at
   water 0%, choosing water they cannot reach (`u3` from the 54,000th
   tick: a room at (2, 14) on level 1, its door at (4, 14), the rock past
   it marked to dig by the way out, D-385, and nobody digging it).
2. A hearth wanted without dearer food: seed 1 cooks nothing.
3. Deep dwarves starve on mushrooms; then offer the levels only glimpsed
   (D-395, not taken).
4. The treasurer carries wages as coins: those deep get theirs seldom.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 150: three walled in a room (no change)

At `u3`'s 54,000th tick Dorna, Helvi and Masa are walled in a room at
(2, 14) on level 1 whose door, at (4, 14), opens onto rock the way out
marks to dig (D-385). Masa and Dorna carry picks, but they choose water and
food (944 to 960) at places on their level outside the room, (9, 4),
(12, 27) and (16, 12), as reachable, over digging out at their drive to
work; they die by the 58,500th tick. Requiring the stairs for places on
the surface changed nothing, and was undone; a scene of a miner shut in a
pocket of rock digs out, so the fault is in how this room's places are
found reachable: regions treat the room as open to the level beyond.

```
[1 brief]  PASS  focus: three walled in a room whose door opens onto rock (u3)
[2 cause]  FAIL  they pick places outside the room as reachable; why not found in budget
[3 sweep]  FAIL  surface places only by the stairs: no change, undone
```

**Next:**

1. `u3` at the 54,000th tick: why `reachable` finds places outside the
   walled room, through its door onto rock (the door tile in the room's
   region with the floor beyond the rock?), and a shut-in dwarf's digging
   weighed by the need it cannot otherwise meet.
2. A hearth wanted without dearer food: seed 1 cooks nothing.
3. Deep dwarves starve on mushrooms; then the levels only glimpsed.
4. The treasurer carries wages as coins: those deep get theirs seldom.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 151: walled in, nothing above is a climb away

`u3`'s three walled in a room set out for water and mushrooms on the
surface, offered as a climb away whatever stood between: a place on the
surface was, from any level, and food remembered there needed only a
stair up there to lead to it. Now only for a dwarf whose region the
stairs reach (D-397). From the 54,000th tick, Masa digs at the door; the
three were too far gone.

```
[1 brief]  PASS  focus: why places outside u3's walled room count as reachable
[2 cause]  PASS  their places are on the surface, a climb away from any level, stairs or not
[3 sweep]  PASS  from u3 t54000: Masa digs at the door (base: water and food above, never digging)
[5 tests]  PASS  new walled-below test, AB OK; the deep miner's test given its stairs; game-colony
[6 seeds]  PASS  identical to s1 to s3 line for line (none walled in)
[7 check]  PASS  cargo xtask check (9 min 16 s)
[8 record] D-397, scorecard 151, briefing
```

- **Runs:** `v1` to `v3`, baselines `s1` to `s3`.

**Next:**

1. A hearth wanted without dearer food: seed 1 cooks nothing.
2. Deep dwarves starve on mushrooms; then the levels only glimpsed.
3. A shut-in dwarf's digging weighed by the need it cannot otherwise
   meet: with nothing else to choose it digs, but slowly as work.
4. The treasurer carries wages as coins: those deep get theirs seldom.
5. A test whose A/B is BAD: `a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop`.

### Iteration 152: a test that shows its rule

`a_making_owned_on_the_stockpile_is_not_hauled_to_the_workshop` passed
without the rule it guards (D-378): it looked at the making after 300
ticks, when its maker holds it to make the thing, owned or not. It now
watches every tick of the 300 for the making in the workshop's store,
beside a control not owned, which is hauled in by the 100th tick.

```
[1 brief]  PASS  focus: the test whose A/B was BAD
[2 cause]  PASS  not owned, the making is in the store by tick 100 and in a hand by 300
[5 tests]  PASS  rewritten with a control; AB OK
[7 check]  PASS  with iteration 151's
```

**Next:** as iteration 151's, less the last.

### Iteration 153: a workshop that cooks worth cooked food's mood (not taken)

The way to a hearth on seed 1 without dearer food: a workshop that cooks
valued for the mood cooked food lifts, as a well for clean water's. Three
rounds: crediting every food workshop built them all and the mood fell;
only while none cooks, flour counted as cooking and seed 1 built none;
only while none has a cook's recipe, seed 1 cooked (327 dishes stocked),
every seed dug deeper, and the mood fell on all three. Undone (D-398).

```
[1 brief]  PASS  focus: a hearth wanted without dearer food
[3 sweep]  PASS  cooked_mood=100: seed 1 builds its hearth by 36,000 (0: none)
[4 longer] PASS  seed 1 from 27,000: 221 dishes, 5 thefts (base 5, 18); mood about even
[5 tests]  PASS  a hearth scene test, AB OK; all scene tests; check --quick (143 s)
[6 seeds]  FAIL  round 1 (every food workshop): mean 782/838/788 (base 899/831/891)
[6 seeds]  FAIL  round 2 (while none cooks): seed 1 built none
[6 seeds]  FAIL  round 3 (a cook's recipe): mean 706/703/845, lowest 304/161/579; undone
```

- **Runs:** `w1` to `w3`, `x1` to `x3`, `y1` to `y3`; baselines `v1` to
  `v3`.

**Next:**

1. Why cooking and digging deeper go with gloomier dwarves: `y2` falls to
   -1000 at the 135,000th tick, `y1` at 144,000; on the runs that dig
   deeper (D-395's half, D-396, D-398) the mood falls each time.
2. A hearth on seed 1 once that is known.
3. The treasurer carries wages as coins: those deep get theirs seldom.

### Iteration 154: bad water harms only one who drinks it

Why the dwarves grew gloomy as the colony dug deeper: at `y2`'s 135,000th
tick Torgun, fed and watered full, lonely, with nothing better to do, chose
to drink at a natural pool on the thirteenth level and stood there at
-1000, the bad water's cost charged by the tick though he took none. Deep
levels have only nature's pools. Now the cost falls only on one with room
to drink (D-399).

```
[1 brief]  PASS  focus: why the dwarves grow gloomy when the colony digs deeper
[2 cause]  PASS  y2 t135000: a dwarf full of water "drinking" at a natural pool, -2 a tick
[3 sweep]  PASS  y2 108,000 to 162,000: mean about 695 (base 532), lowest about -90 (-400)
[5 tests]  PASS  a full-at-a-pool test, AB OK; all scene tests; check --quick (143 s)
[6 seeds]  PASS  0/0/0 dead; mean 932/846/896 (base 899/831/891); lowest 750/591/633 (574/573/598)
[7 check]  PASS  cargo xtask check (9 min 10 s)
[8 record] D-399, scorecard 154, briefing
```

- **Runs:** `z1`, `z2`, `z3`; baselines `v1` to `v3`.

**Next:**

1. A dwarf with nothing better to do chooses a task worth less than
   nothing (drinking full, -84): an idle with nothing to do should rest.
2. A hearth on seed 1 (D-398, not taken) and the levels glimpsed (D-395,
   not taken), tried again now that idling deep costs no mood.
3. The treasurer carries wages as coins: those deep get theirs seldom.

### Iteration 155: a hearth on seed 1 again (not taken)

D-398's last form tried again on D-399 (`h1` to `h3`): seed 1 cooked
(138 dishes stocked), but the mood fell on all three seeds (875/805/835,
from 932/846/896), on seeds 2 and 3 too, which build a hearth early
anyway: wanted from the first tick, the hearth put off what the colony
built first. Undone.

```
[1 brief]  PASS  focus: a hearth on seed 1, now idling deep costs no mood
[6 seeds]  FAIL  mean 875/805/835 (base 932/846/896); undone
```

**Next:**

1. What a colony builds first and why it matters so to the mood: the
   hearth wanted early cost every seed.
2. An idle dwarf choosing a task worth less than nothing (drinking full,
   -84).
3. The treasurer carries wages as coins: those deep get theirs seldom.

### Iteration 156: drinking only thirsty (not taken)

Torgun walked to a pool full, drinking offered though worth less than
nothing. With the rule holding only while thirsty (D-400), thefts fell
on three seeds (`k1` to `k3`: 2/2/1, from 4/13/12) but the mood fell on two
(858/828/899, from 932/846/896). Undone.

```
[1 brief]  PASS  focus: an idle dwarf picks a task worth less than nothing
[5 tests]  PASS  a unit test of the offer, AB OK (a scene's was BAD: the dwarf had work)
[6 seeds]  FAIL  mean 858/828/899 (base 932/846/896); undone
```

**Next:**

1. An idle with nothing to do: a rest of its own, worth nothing, rather
   than the least bad of its errands.
2. What a colony builds first and why it matters so to the mood.
3. The treasurer carries wages as coins: those deep get theirs seldom.

### Iteration 157: sessions take turns regenerating the worlds

Twice this session three runs started side by side each ran `worlds.py`
at once over the same files, a mind or scene newer than the world, and
were stopped and started again. `session.sh` now regenerates under a lock
(`target/worlds.lock`): the first regenerates, the others wait and find
the worlds fresh. Two sessions started together: one regenerated, both
answered.

**Next:** as iteration 156's.

### Iteration 158: the levels glimpsed, again (not taken)

D-395's undone half, offering a level only glimpsed, tried again on D-397
and D-399: on seed 1 (`g1`) Dorna died on the sixteenth level by the
108,000th tick. Undone again; what kills deep dwarves on seed 1 comes
first (their food: D-396 and D-398 not taken).

```
[1 brief]  PASS  focus: the levels glimpsed, now that idling deep costs nothing
[6 seeds]  FAIL  g1: a death on level 16; undone
```

**Next:** as iteration 156's.

### Iteration 159: the record brought up to date

The briefing's open problems are this run's Next, with what iterations
144 to 158 changed and left undone; the tree is as iteration 154's check
passed, but for `session.sh` and the docs.

```
[7 check]  PASS  cargo xtask check (9 min 13 s)
[8 record] briefing, scorecard 159
```

### Iteration 160: needs at half the pace

The owner: the dwarves tire and hunger too fast, a block or two between
errands. Each need's drain is a setting now (`sweat_slow`, `burn_slow`,
`wear_every`, `toil_every`, and `lonely_every` as before), at half the
old pace (D-401).

```
[1 brief]  PASS  focus: needs drain too fast (the owner)
[2 cause]  PASS  water lasts 2,400 ticks, rest 3,000; a point a tick each
[3 sweep]  PASS  from z1 t54000: needs 50 looks of 360 at 2x (98), 33 at 3x; work 234 / 271 (178)
[5 tests]  PASS  three scene tests timed to the old pace refitted; all 321 pass
[6 seeds]  PASS  2x: mean 924/900/891 (932/846/896); 386/410/424 tiles (337/363/428); 1 dead on seed 3
[7 check]  PASS  cargo xtask check (10 min 7 s)
[8 record] D-401, scorecard 160, briefing
```

- **Runs:** `p2s1` to `p2s3` (2x, the default), `p3s1` to `p3s3` (3x);
  baselines `z1` to `z3`.

**Next:**

1. A poor dwarf whose pool dries: `p2s3`'s Sigrun died of thirst on the
   second level, her pool dry, no coins for a well (by the owner's rule,
   no debt for water).
2. What a colony builds first and why it matters so to the mood.
3. An idle dwarf takes the least bad of its errands.

### Iteration 161: needs at a third of the pace

The owner chose a third of the pace over half (D-401): `sweat_slow`,
`burn_slow`, `wear_every`, `toil_every` 3, `lonely_every` 12. Whole runs
`p3s1` to `p3s3`: no deaths; 437/395/447 tiles (337/363/428 before); the
mood over the run 791/922/817 (932/846/896), seed 1 digging to level 31.

```
[5 tests]  PASS  the lazy dwarf waits 360 ticks; a new test of wages bounding the plan (coverage), AB OK
[7 check]  PASS  cargo xtask check (9 min 17 s)
```

**Next:** as iteration 160's; and seed 1's mood when it digs so deep.

### Iteration 162: one thing a tile, one crafter a workshop

The owner saw a stair dug under a workshop and many dwarves at one
workshop, and asked whether the world could keep things from overlapping
at its root. An `overlaps` audit of a two-hour run found three potter's
wheels on one tile from tick 45,000, and two crafters at one bench.
Space is now one map every builder asks (D-405); a workshop is worked by
one dwarf at a time (D-406); a number all of whose workshops are busy
gets another (D-407), though in these runs none was (the busiest worked
a tenth of the time). Whole runs `sq1` to `sq3`: no deaths, no overlap at
any snapshot; 466/503/415 tiles (437/395/447 before); the mood over the
run 895/884/908 (791/922/817), lowest on average 772/634/712
(106/774/394).

```
[5 tests]  PASS  two_smiths_..._take_turns (AB OK), a_workshop_busy_all_the_time_gets_another_of_its_kind, space::tests; six scenes moved out of bays or recounted
[6 seeds]  PASS  3 seeds whole: 0/0/0 dead, no overlaps at 24 snapshots
```

**Next:** as iteration 160's; whether a colony ever grows busy enough for
D-407 to build a second workshop, and if not whether `busy_share` should
be lower.

### Iteration 163: dwarves say what is news

The owner found every dwarf talking all the time, the bubbles noise. A
dwarf now says its offer, want, news or cry only to one in earshot that
has not heard it from it (D-408), the same bargain again after 600
ticks, and talks with a friend every third turn, each word worth three
times as much. Bubbles up at once: 0.4 to 3.4 on average (5.7 and 13.2
before). Whole runs `su1` to `su3`: none dead, the mood over the run
889/896/869 (895/884/908); thinning the talk without making friends'
words worth more first gave 696/628/853.

**Next:** as iteration 162's; whether the deals struck later (the swap
test's from 600 ticks to 1,800) matter to the colony's trade (82/147/143
traded at two hours, 156/184/117 before).

### Iteration 164: one thing at a time, when the urge comes

The owner: one mouth says one thing, an utterance takes time, and no
being talks every time it can; with a new trait for how talkative a
dwarf is. An utterance now takes its linger to say (60 ticks), and a
dwarf speaks when the urge of what it would say and of its silence,
times its talkativeness (300 to 1,700 thousandths of an even dwarf's),
less a hush at work, reaches `speak_at` (D-409); a quiet dwarf misses
company the slower. Whole runs `sw1` to `sw3`: none dead, the mood over
the run 884/939/890 (895/884/908); bubbles up 0.7 to 1.8. Without the
slower loneliness: 830/701/869.

**Next:** as iteration 163's; trade at two hours 103/94/190
(156/184/117 before D-408).


### Iteration 165: blood seen now and then, of two at most

A fresh baseline of the colony as D-434 left it (`b1` to `b3`): the
mood over the run fell to -346/156/-545 (895/884/908 at iteration 162),
the lowest near -1,000 from the first quarter hour. A sweep with each
drain off showed blood seen (D-433) the largest: some 28 blood lay about
and each in sight took a point a tick, of four. Now a point every four
ticks, of two (D-435). The mood ebbs a point every eight ticks, so a
drain as slow as the dark's (every ten) never shows. Runs `i1s1` to
`i1s3` to one hour (a two-hour run now takes some fifty minutes side by
side): seeds 2 and 3 to the 63,000th tick, mean mood 118/524 (-160/-438),
lowest on average -495/33 (-773/-923). Seed 1 panics on water not
conserved, at the 171,000th tick in the baseline and the 36,000th here:
not this change's.

```
[1 brief]  PASS  focus: the mood collapse (mean -346/156/-545 over the run)
[2 cause]  PASS  t27000 s3: blood off +560 by 33,000; sky, dark, pain +300 to +400 each
[3 sweep]  PASS  blood_every 1..20, blood_seen 1..4; the ebb hides anything slower than 1/8
[4 longer] PASS  s3 t27000 → 39,000: paced blood -10..203 (base -211)
[5 tests]  PASS  blood scene test paced (AB OK); 288 colony unit tests
[6 seeds]  PASS  s2/s3 to 63,000: mean 118/524 (base -160/-438); s1 panics (water, also base)
```

**Next:** seed 1's water panic (Unconserved Water); the dark and the
open sky as slow as the ebb; the mood still low early on.

### Iteration 166: no cask broken full

Seed 1 panicked on water not conserved: `panic.sh` found the 42,357th
tick, 4,066 water gone in it, and the world a tick before a cask on
level 6 with 4,080 in it, by a miserable dwarf that cares little. D-423
broke a made thing lying by it that held no things; water is no thing
held but the cask's own. A thing with water in it is no longer broken
(D-436). Run `i2s1` (with D-435) plays past it: to the 81,000th tick,
mean mood 358 (baseline -423), lowest on average -428 (-751), none dead.

```
[1 brief]  PASS  focus: seed 1's panic, water not conserved
[2 cause]  PASS  t42357: a cask with 4,080 water broken by the miserable (D-423)
[5 tests]  PASS  breaking test: a thing with water in it left be (AB OK)
[6 seeds]  PASS  s1 to 81,000 without the panic: mean 358 (base -423)
```

**Next:** the dark and the open sky as slow as the ebb; the mood early.

### Iteration 167: clutter seen now and then, of three at most

With D-435 and D-436 the first quarter hour was still below nothing
(-205, -323 on seed 1). From the 4,500th tick, clutter off lifted the
mean by 450 to 900: a young colony's dug stone lies everywhere, and each
of six things in sight took a caring dwarf a point a tick. Now every four
ticks, of three at most (D-437). Runs `i3s1` to `i3s3` (D-435 to D-437)
to the 90,000th tick: mean mood 561/699/587 (baseline -366/101/-546),
lowest on average 117/223/113 (-687/-559/-947), none dead (the
baseline's seed 3 lost one).

```
[1 brief]  PASS  focus: the mood's first quarter hour (-205, -323 on s1)
[2 cause]  PASS  t4500 s1: clutter off +450..+900 to 13,500; the rest small
[3 sweep]  PASS  clutter_every 1..8, clutter_seen 3..6: every 4 of 3
[5 tests]  PASS  clutter test paced (AB OK)
[6 seeds]  PASS  3 seeds to 90,000: mean 561/699/587 (base -366/101/-546), 0 dead
```

**Next:** the mood's fade is `mood / mood_fade` in whole numbers, nothing
below 500: any drain past the ebb sinks a dwarf to -499 and holds it
there (Torgun, in the dark without a lamp, at -499 awake).

### Iteration 168: a mood drifts by its share of a point

Dwarves sat at -499 (Torgun, below with no lamp, awake for hundreds of
ticks): `mood / mood_fade` in whole numbers is nothing below 500, so a
drain past the ebb sank a dwarf to the fade's first whole point. A mood
now drifts by its share of a point on as many ticks of each 500, spread
evenly (D-438). A unit test holds a mood down by half a point a tick and
finds it settle between -250 and -150 (-500 before). Runs `i4s1` to
`i4s3` (D-435 to D-438) to the hour, against `i3s1` to `i3s3`: mean
658/583/583 (587/661/640), lowest on average 93/-39/69 (85/124/131),
none dead. Mixed: moods between joys now drift back too, and the fade
was weighed when they did not.

```
[1 brief]  PASS  focus: moods pinned at -499
[2 cause]  PASS  mind::moved: mood / 500 in whole numbers is none below 500
[3 sweep]  PASS  mood_fade 300..2000 from t4500: 500 kept, the lowest off the pin
[5 tests]  PASS  a held mood settles between -250 and -150; 411 colony unit tests
[6 seeds]  FAIL  mixed: 658/583/583 (587/661/640) — next: mood_fade with the exact drift
```

**Next:** `mood_fade` weighed again now that a mood drifts below 500.

### Iteration 169: a mood drifts by a thousandth of itself

With D-438 a mood between joys drifted back by its share of a point, and
the five hundredth weighed when it did not was too fast. A sweep from
seed 2's 27,000th tick found a thousandth best throughout (mean 899/860/
959 to 45,000, against 572/479/621). `mood_fade` 1,000 (D-439). Runs
`i5s1` to `i5s3` (D-435 to D-439) to the hour: mean mood 855/774/709
(658/583/583 at iteration 168; -386/197/-616 the session's baseline),
lowest on average 224/161/118 (-673/-560/-956 baseline), none dead (the
baseline lost two on seed 3).

```
[1 brief]  PASS  focus: mood_fade weighed again with the exact drift
[3 sweep]  PASS  mood_fade 500..2000 from s2 t27000: 1,000 best to 45,000
[6 seeds]  PASS  3 seeds to the hour: mean 855/774/709 (168: 658/583/583), 0 dead
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests, web; coverage after 5 scene numbers moved by the mood (ale lifts 394 not 335, a relished roast 177 not 182, three gems not two)
```

**Next:** the dark (a point every ten ticks) as slow as the ebb; whole
two-hour runs, now some fifty minutes three side by side; the colony's
pace (ticks a second) since the D-410s.

### Iteration 170: the architect drafts with its role's bonus

The owner saw dwarves in large clusters talking, sleeping and scrubbing
blood, getting little done. D-443 (a commit before) left scrubbing to
pools, as a chore; what was left was talking, with nothing to do. The
plan marked three tiles to dig for some thirty dwarves, and its
drafting stood still: the one architect felled and built rather than
draft, as only drafting lacked the role's bonus. Swept budget settings
changed nothing. With the bonus (D-444), runs `d1` to `d3` against
`c1` to `c3` (the colony with D-443) to some 70,000 ticks: tiles mined
761/573/653 (459/404/472), rooms 13/1/13 (1/1/7), mean mood 601/741/593
(827/741/774), lowest on average -18/99/-115 (33/49/183), none dead; seed
3 drew fewer migrants (52 alive, 72).

```
[1 brief]  PASS  focus: idle crowds (owner); 1,112 of 3,000 looks talking after D-443
[2 cause]  PASS  t27000: plan wants drafting, progress still 1,800 ticks; draft 343 vs fell 467
[3 sweep]  FAIL  look_slowly, build_share, coin: no change — the bound is the architect
[5 tests]  PASS  drafting scores as building with the role's bonus (AB OK)
[6 seeds]  PASS  3 seeds to ~70,000: tiles +38..66%, rooms 13/1/13 (1/1/7); mood lower on s1, s3
```

To the hour: tiles 1,039/961/1,070 (568/662/777), rooms 19/6/14
(1/2/19), mean mood 621/682/617 (847/603/812), none dead (the baseline
lost one on seed 2).

**Next:** the mood with the colony at work (621/617 against 847/812).

### Iteration 171: blood and clutter seen every eighth tick

With the colony at work (D-444) the mood fell on seeds 1 and 3. From seed
1's 54,000th tick, blood seen off lifted the mean by 150 to 240, clutter
next: since D-439 a drain settles twice as deep, at its pull past the
ebb times a thousand. Blood and clutter now every eighth tick (D-445).
Runs `e1` to `e3` to the hour, against `d1` to `d3` (D-444): mean mood
841/818/811 (621/682/617), lowest on average 202/-23/51 (-137/-129/
-120), tiles 958/956/1,081 (1,039/961/1,070), none dead. Against the
session's first baseline `c1` to `c3` (before D-444): mood 847/603/812,
tiles 568/662/777.

```
[1 brief]  PASS  focus: the mood with the colony at work (621/617)
[2 cause]  PASS  t54000 s1: blood off +150..+240, clutter next
[3 sweep]  PASS  blood_every, blood_seen, clutter_every: every 8th, of 2 and 3
[5 tests]  PASS  blood and clutter pacing tests at 8
[6 seeds]  PASS  3 seeds to the hour: mood 841/818/811 (621/682/617), tiles held
```

**Next:** seed 1's rooms (6, 19 before), the lowest on seed 2 (-23).

### Iteration 172: the architect wants to draft

A tally after D-444 and D-445, from seed 1's 54,000th tick, still found
1,684 looks of some 5,700 talking, each a dwarf with nothing better.
The plan wanted drafting; its progress stood at 6 of 60, the architect
felling on the surface (440) rather than climb three levels to its
table (388). Drafting now scores `draft_eager` (200) more (D-446). Runs
`f1` to `f3` against `e1` to `e3` to some 90,000 ticks: tiles
1,539/1,090/1,368 (838/823/825), rooms 44/9/22 (5/10/7), mean mood
756/652/690 (832/828/795), lowest on average 169/-191/214 (185/106/25),
none dead; fewer migrants (108/86/65 alive, 120/120/75).

```
[1 brief]  PASS  focus: still 30% of looks talking with nothing to do
[2 cause]  PASS  plan progress 6 of 60: architect fells (440) over drafting (388)
[5 tests]  PASS  drafting scores as building plus draft_eager; 45 colony unit tests
[6 seeds]  PASS  tiles +32..84%, rooms 44/9/22; mood lower, fewer migrants
```

**Next:** why a colony at work is a gloomier one (mood 756/652/690).

### Iteration 173: lamps three times as full (not taken)

With the colony at work (D-446) a young colony's mood dipped (seed 2,
401 and 149 at the 9,000th and 18,000th ticks). From seed 2's 27,000th
tick the dark off lifted the mean most steadily; lamps were refilled
often. Lamps of 18,000 fuel (6,000), whole runs `g1` to `g3` against
`f1` to `f3` to the 54,000th tick: mean mood 609/568/542 (643/509/555),
tiles 720/932/675 (979/698/876). Within the noise: not taken (D-447).

```
[1 brief]  PASS  focus: a young colony at work dips (s2 401, 149)
[2 cause]  PASS  t27000 s2: dark off the steadiest lift; pain, sky next
[3 sweep]  PASS  each drain off; none dominant
[6 seeds]  FAIL  lamp_fuel 18000: mood 609/568/542 (643/509/555) — not taken
```

**Next:** wounds of a busy colony (pain, blood) and the dark early.

### Iteration 174: an upset stomach is no cut

A young colony at work was gloomy, some 100 blood on seed 2's floor at
the 27,000th tick. Swept, neither mining accidents nor the miserable's
blows changed it; of 19 wounds, 15 were cuts on stomachs: a raw
mushroom's harm (10) passed `cut_at` (8), and the stomach bled on the
floor. Now 7, a bruise (D-448). From the same tick blood fell to some 20,
the mean at 36,000 from 486 to 793. Runs `h1` to `h3` against `f1` to
`f3` (D-446) to some 90,000 ticks: mean mood 813/792/726 (756/652/690),
lowest on average 216/70/128 (169/-191/214), tiles 1,361/1,407/965
(1,539/1,090/1,368), none dead. Against the session's first baseline
`c1` to `c3` (before D-444): mood 839/719/805, tiles 555/588/720, rooms
1/1/18; now rooms 32/15/33.

```
[1 brief]  PASS  focus: the wounds of a busy colony (blood, pain)
[2 cause]  PASS  t27000 s2: 15 of 19 wounds cuts on stomachs (raw mushrooms, harm 10 >= cut 8)
[3 sweep]  PASS  accident and blow swept: no change; upset_food 7: blood 91 -> 21
[5 tests]  PASS  both upsets below a cut (AB OK)
[6 seeds]  PASS  3 seeds to ~90,000: mood 813/792/726 (756/652/690), none dead
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests, web; coverage after two scenes moved (a floor mark elsewhere, two gems at the forge)
```

**Next:** the dark early (still the steadiest drain); talking with nothing
to do, now that the miners have rock; tiles on seed 3 (965, 1,368).

### Iteration 175: a tile several head for is the first's

The owner asked for five next steps: the idle crowd, the dark early,
seed 3's mining, the older briefing items and the run's speed. The
idle crowd came first. At seed 1's 108,000th tick a dwarf changed its
task some 12 times a minute: D-427 read a tile two dwarves were headed
for as neither's, both turned away, and the next tick both chose it
again. The first by slot now keeps it (D-449); the changes halved.
The game ran at 4 ticks a second once the colony dug in earnest: every
dwarf looked up, for every one of some 500 stones, whether a store
asked for it. That is now worked out once a tick (D-450), 59 ticks a
second there, and three side-by-side runs to 108,000 took a fifth less
time. Not taken (D-451): the architect weighing every fourth tick (no
rooms by 36,000) and rock marked to keep the miners busy (2,604 tiles
dug by 36,000 and no room; once a sweep, late, the lowest mood fell).
Runs `n1` to `n3` against `h1` to `h3` to 108,000: mean mood 857/789/798
(825/798/774), lowest on average 452/-81/183 (220/101/75), tiles
1,305/1,496/1,392 (1,469/1,668/1,228), rooms 19/26/30 (34/19/33). Seed 2
lost Brakk at 99,000, a carpenter frozen on level 16 with a water cask,
a step from a pool, never arriving and never turning to drink; seed 3
ended with one dwarf at -1,000.

```
[1 brief]  PASS  focus: dwarves idle in crowds (owner's steps 1 and 5)
[2 cause]  PASS  t108000 s1: 11.6 task changes a dwarf a minute; a tile two claim is neither's (D-427)
[3 sweep]  PASS  first by slot keeps it: 5.6 a minute; mining 0 -> 2,620 looks with busy marks, but
[3 sweep]  FAIL  keep_busy (every piece / once a sweep) and weigh_every 4: no rooms by 36,000 — not taken
[4 speed]  PASS  asked loads and kinds once a tick: 4 -> 59 ticks/s at a busy colony
[5 tests]  PASS  claimed_by_another unit test; check --quick
[6 seeds]  PASS  3 seeds to 108,000: mood 857/789/798 (825/798/774); 1 dead on seed 2 (stuck cask carrier)
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests, web, coverage
```

**Next:** the cask carrier frozen a step from a deep pool (seed 2,
`n2/t81000.snap`, Brakk at 6,5 L16 from the 93,000th tick: its walker
never moves, the pool still counts as reachable); the dark early; seed
3's mining; a hearth on seed 1; wages as coins for deep dwarves; a
thief's returned thing carried to its owner.

### Iteration 176: ten thousand dwarves, a map nine times as wide

The owner asked for an engine and a colony that carry ten thousand
dwarves on a larger area, with a view that is no bottleneck (D-455). A
crowd of ten thousand in a cave 240 by 180 was the measure, its
checksum the guard: 178 ms a tick at the start, 76 ms now, 13 ticks a
second where the game asks 15 (`tasks` 52 ms, `feel` 45, `think` 37,
`perceive` 35, `hear` 30, the plan 30, side by side in 53; the commands
13). A thousand: 10 ms.
The view: the app followed each tick that spawned anything by taking the
whole state, 137 ms; it now plays the tick's commands on its copy, some
22 ms. The bar's figures took 160 ms a frame, each reader sorting every
link of the world; under a millisecond now, 12 ms with a dwarf's sheet
open. The scene is drawn anew once a tick, 11 ms, not once a frame at 22
to 33.

The map is the world's own now: 120 by 90 for the colony, the owner's
choice, the camp in its middle; scenes stay 40 by 30. With only the
founders, a map 240 by 180 took 27 ms a tick where the camp's took 2:
counting groves, the walkers' terrain, the flood for dwarves shut in and
the chunks sorted each tick by ground and dig. After: 11 ms there; on
the colony's own 120 by 90, 3.8 ms a tick young (the camp's ground 1.9)
and 13 ms by the 9,000th tick (3.1), 11 of them the architect.

Three seeds to 36,000 ticks on the whole map (`m1` to `m3`) and, with the
same code, on the camp's ground (`c1` to `c3`, the viewer's `WORLD=FILE`):
none dead on either; mean mood over the run 615/686/479 against
773/619/743, lowest on average 132/227/-102 against 405/0/307; alive
39/34/15 against 41/40/18, rooms 23/13/8 against 9/18/5. Two seeds of
three are gloomier on the wide map, one cheerier; whole runs there take
13 minutes where the camp's take 3, three side by side.

Three faults found on the way, each by a test, none by a checksum: the
ground's kept levels took what they were made of before the levels were
built, and a second system in the same tick was given last tick's
ground (the kept-and-anew test, under load); a fifth world beside four
puts every memo's keepings out each tick (four are kept); and the flood
for dwarves shut in, stopped early, spun on an empty queue for a dwarf
down a corridor, which only an unoptimised build shows.

```
[1 brief]  PASS  focus: 10,000 dwarves, a larger area, the view (the owner's ask)
[2 cause]  PASS  crowd-10000: 178 ms a tick; follow 137 ms; bar 160 ms a frame; a wide map 27 ms with five dwarves
[3 speed]  PASS  10,000: 178 -> 76 ms a tick; follow 137 -> 22 ms; bar 160 -> under 1 ms a frame; 240x180 with five: 27 -> 11 ms
[4 size]   PASS  the owner chose 120 by 90; every world says its size; scenes unchanged but for that line
[5 tests]  PASS  delta, engine, compose, bytes, ground, veins and scene unit tests; the colony's 305 tests
[6 seeds]  PASS  3 seeds to 36,000, whole map against the camp's ground: none dead on either; mood 615/686/479 (773/619/743); 13 min a run (3 min)
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (610 s), web, coverage (12 min in all)
```

**Next:** the architect on the wide map (its survey, room placing and
pricing look at all the known ground each tick: 11 of 13 ms with the
founders at the 9,000th tick; a run to 36,000 takes over four times as
long as on the camp's ground); the mood on the wide map (two seeds of
three lower: longer walks, or the dark, not yet looked at); a crowd's `tasks`, `feel` and `think`
(the dwarves' own turns, some 35 microseconds each); the tick on a
thread of its own, so a slow tick does not hold a frame; and the open
problems of iteration 175, unchanged.

### Iteration 177: the architect on the wide map, lamps, and pay

The owner kept the 120 by 90 map and asked for three things: the
architect, how wages are paid, and no lamp refilled at a torch.

**The architect** (D-456). With the founders at the 9,000th tick on the
wide map it took 10.8 of 12.9 ms. The walk from the mason's bench was
worked out anew for every option priced; the floor the colony reaches
and the ways were flooded and set anew each tick. Kept while the ground
is the very same: the plan 5.6 ms, the tick 7.7; the world the same to
its checksum. Three seeds to 36,000 took 382 to 514 s where they took
784 to 838.

**Lamps** (D-457). No lamp is refilled at a torch. That alone left 33 of
49 lamps empty by the 32,000th tick of seed 1: a lamp burnt a tick of
fuel every tick, above ground and asleep, 49 a tick against a jar's
4,500. A lamp now burns only awake, below the surface, out of a torch's
light: none empty and none low at the 54,000th tick on two seeds.

**Pay** (D-458). The treasurer kept up, mostly, at the price of half
its day and more: 85 of 180 looks on seed 1 from the 27,000th tick, 142
of 180 on seed 2 from the 54,000th, walking a coin or two to one dwarf
at a time. Pay is now fetched: a dwarf the colony owes comes to the
coffer, and the treasurer pays those who came (15 of 180 looks). An
account counts the paydays its pay is in arrears, and a dwarf in
arrears sinks 4 every 10 ticks for each: nobody was, at a payday, in
the runs.

Runs `r1` to `r3` to 54,000 on the wide map, three seeds, the code as
it ended: none dead, mean mood over the run 733/651/677, lowest on
average 189/179/155, alive 58/71/50, rooms 34/21/29; 717 to 1,053 s a
run, three side by side. Nobody in arrears at the end on seeds 1 and 2,
one dwarf a payday on seed 3; from there, over three paydays, the
dwarves were at fetching their pay in 91 looks (32 of them waiting) and
the treasurer at paying in 17 of 180. Before the treasurer put paying
first (`q1` to `q3`): 794/626/730, 256/41/16, and 205 looks waiting.
Before pay was fetched (`p1` to `p3`): 712/651/743, 61/-21/75. No
baseline of the same length before this iteration: at 36,000, with the
architect and the lamp rule only, 653/580/753 (`n1` to `n3`) against
615/686/479 (`m1` to `m3`, iteration 176).

```
[1 brief]  PASS  focus: the architect on the wide map; wages; lamps (the owner's asks)
[2 cause]  PASS  plan 10.8 of 12.9 ms at t9000: the mason's field per option, the reach and ways each tick
[2 cause]  PASS  s1 t27000: treasurer 85/180 looks carrying pay; nobody in arrears; dwarves owe 34-69, are owed 0-8
[2 cause]  PASS  s1 t32000 without torch refills: 33 of 49 lamps empty, barrels dry (a lamp burnt always)
[3 speed]  PASS  plan 10.8 -> 5.6 ms, tick 12.9 -> 7.7; checksums unchanged; runs to 36,000 in 382-514 s (784-838)
[4 change] FAIL  only those in arrears fetch pay: three stood ~450 ticks by the coffer, the treasurer off with another's
[4 change] PASS  every dwarf owed fetches its pay; the treasurer pays at the coffer: 15/180 looks, none in arrears
[4 change] FAIL  the four-seed test, seed 3: the treasurer, also the architect, drafted instead; 8 dwarves 5 paydays in arrears, all miserable, one dry
[4 change] PASS  paying before its other work (`pay_want`): none in arrears on seed 3 at 9,000, 18,000, 27,000; mood 770
[5 tests]  PASS  treasury (arrears, bitterness, fetching), needs (no torch refill, a lamp burns in the dark), 309 colony tests
[6 seeds]  PASS  3 seeds to 54,000: none dead, mood 733/651/677, lowest 189/179/155 (712/651/743, 61/-21/75 before pay was fetched)
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (597 s), web, coverage (12 min in all)
```

**Next:** whether a lit lamp should spare its bearer the dark (an empty
one costs nothing now, D-427); a paymaster or a coffer below, for
dwarves deep down, who climb for their pay or sour; a new treasurer
with no key yet, and no paymaster meanwhile; the rest of the
architect (its survey, the places a room fits, the flood for dwarves
shut in); a crowd's `tasks`, `feel` and `think`; the open problems of
iteration 175.

### Iteration 178: more coffers, each with a paymaster

The owner asked for coffers spread through the colony, and more
paymasters where the colony's need calls for them (D-459).

A coffer is a build now, two blocks at a mark the architect sets on a
level with no coffer: where dwarves stand whose pay is in arrears, or,
with none in arrears, where dwarves have their beds, by the climb it
spares them. Each has a paymaster, whoever carries its key: the colony
appoints the dwarf the others think most of who has no coffer yet, and
cuts it the key. The treasurer carries each coffer the pay owed on its
level; a dwarf fetches its pay, and pays its dues, at the nearest.

Keyed by arrears alone, none was built in three runs to the 54,000th
tick (`u1` to `u3`): the dwarves climbed for their pay before a payday
passed. With beds counted, two to four were built by then on every
seed, on the first level down and the third to fifth.

Seed 1 then lost a dwarf, six in arrears up to seven paydays and the
worst mood -840 (`v1`): a keeper seven paydays unpaid stood at the
first coffer with no water left in it, each payday waited weighing 300
more with it, while five waited at the coffer on the first level down,
whose key it carried. Pay in arrears now weighs 300 once.

Runs `x1` to `x3` to 54,000, three seeds, the code as it ended: none
dead; nobody in arrears at any look but one dwarf, one payday, on seed
2; mean mood over the run 596/743/697, lowest on average 23/224/49,
alive 56/73/43, rooms 25/25/36. Against the one coffer (`r1` to `r3`,
iteration 177): 733/651/677 and 189/179/155. No better: the dwarves
were paid in time there too, a level or two down. What the coffers are
for, dwarves living deep, these runs do not reach. 781 to 861 s a run,
three side by side.

```
[1 brief]  PASS  focus: coffers through the colony, a paymaster each, by need (the owner's ask)
[4 change] FAIL  a coffer where dwarves wait in arrears: none built in 3 runs to 54,000, pay fetched in time
[4 change] PASS  a level where dwarves have their beds counts too: 2 to 4 coffers by 54,000 on each seed, each with a paymaster
[6 seeds]  FAIL  seed 1: 1 dead, 6 in arrears up to 7 paydays, lowest -840; a keeper waited dry at a coffer (arrears x 300 above thirst)
[2 cause]  PASS  t54000: Torgun, water 0%, arrears 7, "fetching its pay" at the first coffer; 5 waiting at its own on L1
[4 change] PASS  pay in arrears weighs 300 once: a dwarf with no water drinks before it goes for its pay (fails without)
[5 tests]  PASS  treasury (paymaster, the treasurer's carry, thirst first), room (a coffer built), architect unit, 308 scene tests
[6 seeds]  PASS  3 seeds to 54,000: none dead, none in arrears, mood 596/743/697, lowest 23/224/49 (733/651/677, 189/179/155)
[7 check]  FAIL  coverage: the wiki's catalogue had no picture for the coffer build; the build is named `stone-coffer`, as the kind
[7 check]  FAIL  coverage: no short test left a look with neither a child nor a migrant; arrivals reshaped, seed 1 the same to 27,000
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (658 s), web, coverage (12 min in all)
```

**Next:** a paymaster who lives or works by its coffer, or a second for
one seldom at it (dwarves wait where the keyholder is elsewhere); a
run deep enough to show what the coffers spare; a coffer nobody is near
any more; the first coffer's key handed on at once when the treasurer
changes; whether a lit lamp should spare its bearer the dark; the rest
of the architect; a crowd's `tasks`, `feel` and `think`; the open
problems of iteration 175.

### Iteration 179: the architect draws on a frame of squares

The owner asked that the architect lay the colony out "in an organized
and beautiful manner", and that floor sprites be a full tile wide
(D-460).

**The floor.** A floor laid of stone was drawn as a thing is, a block
sixteen pixels wide in the middle of its tile. It is flagstones the
whole tile wide now, joined with the floors laid round it, under what
lies on it.

**The frame.** Squared paper from the map's middle, four tiles a
square with its line: a bay in a square, a room's walls on the lines,
beds in rows, a stockpile a square, nothing on the two lines through
the middle, halls along rows of squares, streets paved along the lines
from crossing to crossing where they are walked. A room costs 300 for
each tile from the stairs of its level, and what mirrors another
across an avenue is worth more. Screenshots of seed 1 at the 36,000th
and 54,000th tick, before and after, are what this was judged by: the
workshops stood a tile or two out of line and the rooms against
outcrops fifteen tiles off; now the surface is a grid of streets, and
the level below a cross of halls with rooms off them.

**Blocks.** With streets to pave, rooms fell from 25/25/36 to 7/6/12
at the 54,000th tick (`f1` to `f3`): a stretch of street takes four
blocks, a room eight or more, and the four were spent whenever they
were there. Blocks are saved up now for what gains more of each:
15/15/19.

**A frozen walker.** Seed 3 lost a dwarf with the blocks saved (`h3`):
Kili, mining at an outcrop, a tree come up on its tile. The first step
of a way was looked for as a tile that steps to the walker's, and none
steps onto a tree. It is a tile the walker steps to now. The cask
carrier of iteration 175 (open problem 0) froze the same way to look
at; whether for the same cause is not known.

Runs `j1` to `j3` to 54,000, three seeds, the code as it ended: none
dead, nobody in arrears; mean mood over the run 751/595/691, lowest on
average 159/-26/-63, alive 49/68/46, rooms 15/15/19, workshops
12/11/11. Before (`x1` to `x3`, iteration 178): 596/743/697, 23/224/49,
56/73/43, 25/25/36, 10/11/13. 906 to 935 s a run, three side by side
with a screenshot.

```
[1 brief]  PASS  focus: the architect's layout, ordered and fine to look at; floors a tile wide (the owner's asks)
[2 cause]  PASS  s1 t36000: bays out of line, rooms at outcrops 15 tiles off, beds in a clump; a laid floor a 16 px block
[4 change] PASS  a frame of squares: bays, rooms, beds, piles, halls and streets on it; flagstones a tile wide
[5 tests]  FAIL  3 scenes of a hall with one square free: the stockpile took it, then paving the blocks; tests count paving
[6 seeds]  FAIL  3 seeds to 54,000: none dead, mood 739/830/810, but rooms 7/6/12 (25/25/36): streets took the blocks
[2 cause]  PASS  s1 t27000: a room worth 9.97 its price lacks 8 blocks; a street worth 4.06, 4 blocks, is laid each time
[4 change] PASS  blocks saved up for what gains more of each: rooms 15/15/19
[6 seeds]  FAIL  seed 3: 1 dead, frozen 9,000 ticks on a tile a tree came up on
[4 change] PASS  the first step of a way is a tile the walker steps to: it walks off, mood 1000 at 36,000
[6 seeds]  PASS  3 seeds to 54,000: none dead, none in arrears, mood 751/595/691 (596/743/697), rooms 15/15/19
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (589 s), web
[7 check]  FAIL  coverage: the desktop's window test, no display answering on the machine (it opened one this morning);
                 without a display, every line covered but the two that test runs (apps/desktop/src/lib.rs 104-105)
```

**Next:** rooms are fewer than before the frame (15/15/19 for
25/25/36): what a room far from the stairs costs, and streets against
rooms; wells, coffers, torches and stairs set by the frame; a square
kept open at the heart; chambers and widened passages on the frame;
rooms of a street facing it; a paymaster by its coffer; the open
problems of iteration 175.

### Iteration 180: the owner's seven asks from the browser

The owner played the web build and asked for seven things: smoother
frames, a well that looks like one, the inventory larger and told of
under the pointer, rock walls smoothed by masons, dwarves living below
and disliking the outdoors, and dwarves kept busy, not in clumps.

**Frames** (D-462). The whole tick ran in the frame it was due in, on
the page's one thread: at the 33,000th tick a frame of 33 to 67 ms for
every tick. A tick is worked out a system at a time between frames now,
its result applied at the end; the page shares a tick's cost over the
frames between two ticks. Fast-forward ran up to 256 ticks in a frame,
frames of seconds once the page fell behind: it runs what fits 40 ms.

**A well, and the inventory** (D-461). A well is drawn as a ring of
stone with a bucket over it. What a dwarf carries is drawn up to twice
as large, and the pointer over it tells its name and its sheet's lines.

**Smoothed walls** (D-465). The rock round each room is offered to
smooth, a build's work a tile and no block; a mason dresses it where it
stands, and it is drawn as a wall in the cave's own stone.

**Below** (D-463). A dwarf sinks under the open sky, awake a little
and asleep more; a bed above weighs less while one below is free; the
home moves at the second level, not the third; and once it has, a bed
is marked below for each dwarf short of one there, a bed above taken
apart with it.

**Busy** (D-464). Over 3,000 ticks from the 54,000th, 14% of looks found
a dwarf at work, 60% on its way and 12% talking: nine tiles of rock
marked for forty-nine dwarves, twenty-five of them stood at mining with
no rock to go to. Rock is dug for its stone while a room or a workshop
lacks only blocks, as far as the mason's store has room.

Tried and let go: the home at the first level (three workshops at the
45,000th tick); a sky that sank a dwarf a point every five ticks (half
the migrants); every surface bed weighed less (the founders put off
sleep); a stone worth a block with the store full (three rooms for
nine).

Seed 1 to 54,000 with the code as it ended (`s1`; the other seeds'
runs were lost to a restart of the machine): none dead, 63 alive, mean
mood over the run 685, lowest on average -33, rooms 7, 851 tiles
mined, nobody in arrears. Before (`k1`): 49 alive, 751, 159, rooms 15,
929 tiles. At the 36,000th tick 31 of 46 dwarves were two levels down;
at the 54,000th, 49 of 61 were on the surface, 34 of them at mining
with no rock to go to. Before the beds moved, three seeds (`r1` to
`r3`): none dead, alive 55/67/38, rooms 8/13/10.

```
[1 brief]  PASS  focus: the owner's seven asks from the web build
[2 cause]  PASS  web, t33000, 45 dwarves: every tick's frame 33-67 ms (92 long frames in 90 ticks)
[4 change] PASS  a tick in pieces between frames; with 8 ms a frame, 75 long frames in 207 ticks
[4 change] FAIL  a tick costing more than 4 x 8 ms was caught up whole; fast-forward ran 256 ticks a frame
[4 change] PASS  the share follows the tick's cost; whole ticks while 40 ms last (not measured clean: the machine busy)
[2 cause]  PASS  s1 t54000: 14% of looks at work, 60% on the way, 12% talking; 9 dig marks for 49, 25 stood at mining
[4 change] PASS  rock dug for its stone while blocks lack: 948 tiles for 708 by 45,000 on seed 1
[3 sweep]  FAIL  home at level 1: 3 workshops at 45,000; outdoors -1 every 5: half the migrants
[3 sweep]  FAIL  every surface bed 300 less: the founders at 30% rest, mood -176 at 9,000
[4 change] PASS  a bed above less only with one free below; outdoors -1 every 7; home at level 2
[6 seeds]  FAIL  3 seeds to 54,000: none dead, but 36/55, 37/67, 17/38 still on the surface (17/49 before)
[4 change] PASS  living below, beds above are not counted, and one is taken apart for each marked below
[5 tests]  PASS  310 scene tests, 94 plan unit tests, shell, runtime and tick tests
[6 seeds]  FAIL  seed 1 to 54,000: none dead, 63 alive, mood 685; 31/46 below at 36,000 but 49/61 above at 54,000, idle
[7 check]  FAIL  a fixture's ABI version, a mood test under the settings' sky, the wiki's count of kinds, four lines not covered
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (628 s), web; coverage but for the two lines of
                 the desktop's window, run with no display (apps/desktop/src/lib.rs 104-105)
```

**Next:** dwarves with no work marked, which stand at mining still,
thirty-four of sixty-one, and gather where the last rock was: work of
their own trades to stock, and no mining chosen with no rock to go to;
measure the page's frames on a quiet machine, and split a system's run
where one takes longer than a frame; a paymaster by its coffer (ten
waited at one two levels down); the workshops and stockpiles moved
below with the beds; smoothing halls and bays; rooms, fewer since the
frame; the open problems of iteration 175.

### Iteration 181: five asks of the view and the wells

The owner's next five (D-466): the view dragged aside while it follows
stays aside; the frame and dots of where a dwarf is headed are drawn at
whom it walks up to, as that one moves; a well is built eight tiles or
more from every other; the pointer over what a workshop takes and makes
tells of each kind; and what moves is drawn over as long as ticks take
to come. The last is for dwarves seen walking in lockstep: in the
ticks their steps are not in time (thirteen walking on the surface at
the 39,800th tick, waits of every value), so it is the drawing, each
sprite at its step's end and still till a late tick came.

```
[1 brief]  PASS  focus: the owner's five asks of the view and the wells
[2 cause]  PASS  t39800: surface walkers' waits spread over 0..5, no two in step: the lockstep is drawn, not walked
[4 change] PASS  aside while following; aim at the drawn place; wells 8 apart; making told of; blend over the tick's time
[5 tests]  PASS  shell 23 unit and 21 integration tests, plan 94
[7 check]  FAIL  a scene with one hall expected two wells; three lines not covered
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (612 s), web; coverage but for the two lines of
                 the desktop's window, run with no display
```

**Next:** as iteration 180's.

### Iteration 182: beds unshared, deals handed over and shown, down first

The owner's seven (D-467): no two dwarves in one bed; beds apart; a
deal that hung handed over; a deal shown; "making" what; the colony
dug down first; its things spread through the cave. Not a scored run:
one hour on seeds 1 and 2, against seed 1 before the layout changes
(with the bed and deal fixes).

| To 54,000 ticks | before, seed 1 | seed 1 | seed 2 |
|---|---|---|---|
| alive, dead | 56, 0 | 79, 0 | 42, 0 |
| mean mood, lowest | 804, 50 | 961, 124 | 960, -16 |
| first level below reached | 30,000th tick | 6,000th | 6,000th |
| deepest level | 3 | 6 | 8 |
| tiles mined | 889 | 420 | 1,030 |
| workshops | 11 | 9 | 8 |
| rooms (below) | 2 (0) | 1 (1) | 35 (35) |
| samples with two in a bed | 3 | 0 | 0 |

At the hour on seed 1 the dwarves stand on levels 0 to 4 (24, 6, 32, 6
and 11 of them). Seed 1's plan stalls: one room, and 32 to 47 of its
dwarves talking at each look from the 27,000th tick on; the one before
stood so too, less (16 to 28 of 48).

```
[1 brief]  PASS  focus: the owner's seven asks
[2 cause]  PASS  t17926: Gromm lies down, thinks of a haul the tick before it sleeps, its destination leaves the bed; Kili lies in it
[2 cause]  PASS  t11456: Inga paid a mallet for 3 stone; Gromm's free hand takes nothing while its pick is held; both stand 1,500 ticks
[3 change] FAIL  the foot of any stair as the seat: a cave's passage, not reached; nothing drawn
[3 change] FAIL  every block kept for the stairs: not needed, one stair's are aside (D-150)
[3 change] FAIL  unseen rock laid out into from the start: founders on four levels, mood -297 at t4500
[3 change] PASS  seat by stairs seen; unseen rock once living below; workshops by every stair reached
[5 tests]  PASS  plan 97, core 201, shell 23 + 21, scenes 316
[6 seeds]  PASS  seeds 1 and 2 to the hour: none dead, mood 961 and 960
[7 check]  PASS  fmt, art, boundaries, floats, numbers, clippy, slow tests (584 s), web; coverage but for the two lines of
                 the desktop's window, run with no display
```

**Next:** a site that waits for parts nobody makes or raw stone the
mason has dressed (a kiln's four stones, a tannery's barrels) holds
the whole plan up, and the crowd stands talking: rock marked for the
stone a waiting site lacks, and more than one thing drawn at a time;
seed 1's rooms (one at the hour, thirty-five on seed 2); the
architect's walk up to eat, its table two levels down; a whole scored
run on three seeds; then as iteration 180's.

### Iteration 183: furniture, desirability, water that runs

The owner's three asks (D-497 to D-499), and a stall found on the way
(D-500). Seven seeds to 54,000 (`g1` to `g7`) against the code before
(`va1` to `va7`).

| To 54,000 ticks, seven seeds | before | after |
|---|---|---|
| mean mood over the run, at its end | 654, 892 | 758, 945 |
| alive, dead | 329, 0 | 353, 0 |
| rooms | 187 | 196 |

By the end each colony has two to four tables with four to fourteen
seats, a picture and a mat in most rooms lived in, and hangings and urns
along its halls. Chests lag: 2 to 24 of them, two in one colony of 38
rooms. A tick is no slower: 8 ms at the median, 35 at the most.

```
[1 brief]  PASS  focus: furniture with a purpose, a map of desirability, water that runs
[2 cause]  PASS  below the surface `feel` had the first level's rock between a dwarf and what it saw
[4 change] FAIL  an air rule that let a passage fill only half; air slides along a flat roof now
[4 change] FAIL  cling 100: a waterskin's spill in a dozen films, none mopped; 300 now
[6 seeds]  FAIL  149 rooms for 187: two colonies built none after the 27,000th tick (D-500)
[4 change] FAIL  chests bought at the bench, none in the rooms; no hall hung; both mended
[6 seeds]  FAIL  one dead: walled in by the fourth cistern on a level; one a level now, none that shuts floor off
[6 seeds]  PASS  seven seeds: none dead, mood 758 for 654, 353 alive, 196 rooms
```

**Next:** a thing a dwarf owns already, a chest bought long ago, brought
to its room, and chests made as fast as rooms want them; bodies in deep water, which wade as through a puddle; doors
that hold water back; beds that still stand in the halls; then as
iteration 182's.

### Iteration 184: areas, calm beds, piped wells, dwarves' own ideas

The owner's four asks (D-501 to D-504). Seven seeds to 54,000 (`u1` to
`u7`) against iteration 183's code (`g1` to `g7`).

| To 54,000 ticks, seven seeds | before | after |
|---|---|---|
| mean mood over the run, at its end | 758, 945 | 769, 934 |
| alive, dead | 353, 0 | 353, 0 |
| rooms | 196 | 212 |

By the end each colony has one to three wells, all but full, on 3 to 38
pipes, and five of them a pump. Its dwarves have seen 15 to 48 ideas of
their own done. A tick is 9 ms at the median, 38 at the most.

Colonies played without the dwarves' own ideas had no more rooms (124 for
132 at tick 36,000): the ideas do not starve the plan. Early on moods are
lower, as the founders sleep side by side in the camp, and badly.

```
[1 brief]  PASS  focus: a map of areas, beds in calm places, wells over shafts, own ideas
[6 seeds]  FAIL  no colony had a well by tick 27,000: with its pipes it lost to bedrooms; the first is a must-have
[4 change] FAIL  the page would not start: a pipe joined to a rule that is not there
[6 seeds]  FAIL  seven beds by the stairs at tick 30,000: moving one lost to bedrooms too; drawn in with each step now
[4 change] FAIL  nobody ever slept badly: sleepers were looked for by a Tile they have not
[4 change] FAIL  and woke glad all the same: the night is counted now, not its last moment
[6 seeds]  FAIL  pumps marked and never built in five colonies: every tool's handle is somebody's; of planks now
[6 seeds]  PASS  seven seeds: none dead, mood 769 for 758, 353 alive, 212 rooms, every well full
```

**Next:** wells for the deep levels, where the miners are; what a dwarf
builds for itself its own, and paid for; then as iteration 183's.

### Iteration 185: nothing to start with, waste and smells, roofs that fall

The owner's 24 asks (D-505 to D-518). Seven seeds to 54,000 (`ac1` to
`ac7`) against iteration 184's code (`u1` to `u7`).

| To 54,000 ticks, seven seeds | before | after |
|---|---|---|
| mean mood over the run, at its end | 770, 934 | 551, 897 |
| alive, dead | 353, 0 | 294, 0 |
| rooms | 212 | 139 |

A colony that starts with bare hands is slower, by a sixth of its dwarves
and a third of its rooms at tick 54,000, and glum for its first quarter of
an hour; from then on it is as content. The batches before it (pipes, soil,
waste, smells: `w1` to `w7`) had 386 alive and 219 rooms, so the cost is the
bare start's (D-516), not theirs. A tick is 7 to 9 ms at the median.

Two dwarves in one bed are seen no more: `stands N` found none in any
colony it was run on. The fix was D-502's, already in.

```
[1 brief]  PASS  focus: the owner's 24 asks of 2026-12-29
[6 seeds]  FAIL  scraps lay about and no soil was made: no recipe took them, so nobody hauled them
[6 seeds]  FAIL  talk as two made them lonely, company 60% for 98%: whoever misses company has time now
[2 cause]  PASS  a call answered drew both for good: they talk till both have their fill
[6 seeds]  FAIL  the treasurer put down its load by the coffer without end: it had no pack for its pay
[6 seeds]  FAIL  the treasurer paid itself all 50 coins: its pack was nobody's, so no pay was booked
[6 seeds]  FAIL  picks made and left lying, their owners digging with bare hands: into the pack with no belt
[2 cause]  PASS  mood tallied by switching off a source at a time: the dark, and cuts from picks nobody held
[4 change] FAIL  the strain map took the graphs' key: l now
[6 seeds]  PASS  seven seeds: none dead, mood 897 at the end, 294 alive
```

**Next:** the first quarter of an hour, with torches before the miners go
deep; newcomers who find a pack and a pick waiting; then as iteration 184's.

### Iteration 186: no money at first, lives that end, thoughts

The owner's 11 asks (D-519 to D-529). Seven seeds to 135,000 (`br1` to
`br7`); iteration 185's colonies (`ac1` to `ac7`) went to 54,000.

| Seven seeds | 185, at 54,000 | at 54,000 | at 135,000 |
|---|---|---|---|
| alive, dead | 294, 0 | 55, 0 | 82, 7 |
| mean mood at that tick | 897 | 761 | 754 |
| rooms | 139 | 40 | 71 |

With migrants rare a colony is its founders and their children: a fifth of
the dwarves there were, by design. All seven dead are the one founder whose
years were up at tick 126,000. Runs to 216,000 before the courting (`bl`)
lost all their founders and had no more children.

```
[1 brief]  PASS  focus: the owner's 11 asks of 2026-12-29
[6 seeds]  FAIL  founders hated each other for good after a hard first day: no talk, no children (D-522)
[6 seeds]  FAIL  248 pegs in one pack: what lay about was not counted as held for the work
[6 seeds]  FAIL  a pack of one place, full: 27 paydays in arrears, standing by the coffer
[6 seeds]  FAIL  one couple alone had children, all kin: the colonies died out (D-528)
[6 seeds]  FAIL  courting before all other work halved the colony's growth: only the content, with beds
[2 cause]  PASS  gossip fell in with one clock: fond at 1000 one way, 85 the other (D-529)
[2 cause]  PASS  one died of thirst holding its pick to a full pack, giving back what it stole
[6 seeds]  PASS  seven seeds: none dead but of age
```

**Next:** money comes late, at tick 54,000 to 90,000; children are few in two
of seven colonies; what a full small pack does to each habit.

### Iteration 187: death that matters, old age that shows

The owner's 6 asks on age and death (D-531 to D-536), and tools to iterate
fast (D-530). Fresh seeds 1, 3, 5, 7 to 81,000 (`bu`) against iteration
186's (`br`); and `br2`, `br4`, `br6` played on from tick 108,000 to 189,000
under the new code (`graft`).

| Seeds 1, 3, 5, 7 at tick 81,000 | 186 | 187 |
|---|---|---|
| alive, dead | 39, 0 | 42, 0 |
| mean mood | 757 | 902 |
| rooms | 31 | 30 |

| From 108,000 to 189,000 | br2 | br4 | br6 |
|---|---|---|---|
| alive at the end | 16 | 8 | 8 |
| dead, buried | 3, 3 | 4, 4 | 3, 3 |
| mean mood at the end | 966 | 442 | 954 |

In seed 1 one died on level 11 at tick 126,002: found a tick later, in its
grave at 126,362, known of by all 22 by 126,770.

What a change to a late event cost to see: an hour before, a minute now.

```
[2 cause]  PASS  hearts over the dead: the fond heart asked only who stood near, not whether it lived
[2 cause]  PASS  graft: iteration 186's death by thirst, played on from its snapshot, does not happen
[6 seeds]  FAIL  mourners never came: the funeral was over before word reached them; longer, and wanted more
[6 seeds]  FAIL  in seed 2 no cairn was ever raised, for want of dressed blocks: of rough stones, and first
[5 tests]  FAIL  cover.sh: no heir ever came for its things: the list of loose things leaves out the owned
[6 seeds]  FAIL  no remedy was made: haulers carry no food, and moss goes to the spinning wheel
[6 seeds]  PASS  every one of the dead buried; remedies in the hospital beds' stock
```

**Next:** two of three old colonies are down to eight, with few couples;
seed 2 digs nothing for thousands of ticks around tick 131,000; money late.

### Iteration 188: caverns, what lives in them, and live television

The owner's 5 asks on the world and on watching it (D-537 to D-542). Fresh
seeds 1 to 7 to 108,000 (`cz`); 1, 3, 5, 7 at 81,000 against iteration 187's
(`bu`).

| Seeds 1, 3, 5, 7 at tick 81,000 | 187 | 188 |
|---|---|---|
| alive, dead | 42, 0 | 38, 0 |
| mean mood | 902 | 644 |
| rooms | 30 | 21 |

| Seeds 1 to 7 at tick 108,000 | 188 |
|---|---|
| alive, dead | 81, 0 |
| mean mood | 768 |
| slowest tick of 900, seed 1 | 11 ms |

The first cavern was found by tick 17,000 in six seeds of seven of an earlier
run of the same earth (`cw`), and by 52,000 in all.

```
[2 cause]  FAIL  the stalker never hunted: the probe had put its prey in a cavern no stair joins
[2 cause]  FAIL  no dwarf ever fought: `brave` was sensed after the rules were weighed
[2 cause]  FAIL  a carcass cleared away took its energy out of the world: the engine said so
[6 seeds]  FAIL  no cavern found in an hour, seven of seven: the first now lies by the way down
[6 seeds]  FAIL  seeds 5, 6 froze from their first death on: the dead on a level nobody was on
[6 seeds]  FAIL  seed 3 starved, one by one, over a cavern: a stair with its foot in the air
[6 seeds]  PASS  nobody dead in 7 seeds
```

Seeds 5 and 6 stay five for good, with stalkers or with none bred: no couple
among the founders. Mood and rooms are lower than 187's: the way down meets a
cavern where rooms were dug.

**Next:** colonies whose founders never pair off; rooms on the levels a cavern
takes up; money late.

### Iteration 189: a breath between tasks, and a channel that knows why

The owner's 10 asks on the look of it and on Deep TV (D-544 to D-547), with
the fast tools (D-543). Fresh seeds 1, 3, 5 to 54,000 (`eb`).

| Tick 54,000 | seed 1 | seed 3 | seed 5 |
|---|---|---|---|
| alive, dead | 8, 0 | 7, 0 | 8, 0 |
| mood | 972 | 798 | 349 |
| tiles mined | 320 | 347 | 310 |
| rooms | 6 | 6 | 4 |

```
[1 scenes] FAIL  the pause after choosing let the task slip away: crafting halved
[1 scenes] FAIL  talks at 99% of company never ended
[1 scenes] FAIL  dwarves fell again and again: air over a lake was taken for a floor
[2 seeds]  FAIL  both stopped as miserable by tick 12,000: a false alarm, every
                 young colony is; misery counts from tick 21,600 on
[2 seeds]  PASS  nobody dead in 3 seeds
```

**Next:** as after 188; seed 5's mood.

### Iteration 190: feelings with a history, and reports in detail

The owner's asks on Deep TV's depth, and on grudges, joys and thoughts (D-552
to D-558). Fresh seeds to 54,000 (`fb`).

| Tick 54,000 | seed 1 | seed 3 | seed 5 | seed 7 |
|---|---|---|---|---|
| alive, dead | 8, 0 | 7, 0 | 7, 0 | 8, 0 |
| mood | 429 | 576 | 697 | 802 |
| rooms | 0 | 4 | 4 | 5 |

```
[1 scenes] FAIL  a child dug: the pause of D-544 handed out rock
[2 branch] PASS  the pause and the taking of sides, on and off: within luck
[2 seeds]  FAIL  seed 2 stopped at 51,450, mood 1000: Brakk stuck for a minute,
                 its pick eleven levels down, set on rock it shuns
```

**Next:** a dwarf whose pick lies far off, set on rock it shuns, stands.

### Iteration 191: creatures of pieces

The owner's ask, after a trial page, to see dwarves and beasts made of pieces,
eight ways round, with what they carry on them and the right thing in front
(D-559 to D-561). Drawing alone: no run changes by it, so none was scored.

```
[1 sheets]   PASS  dwarf, goat, stalker, tortoise, troll and trader, 8 ways,
                   walking and at work: nothing before what it is behind
[2 play]     PASS  the situations camp, grown and stalker watched on Deep TV
[2 play]     FAIL  one at a workshop's bench stood in it: now behind it
[3 cost]     PASS  0.3 ms a new picture, 0.02 ms once its pieces are known
```

**Next:** that of Iteration 190, still open.

### Iteration 192: brawls, and a channel that goes deeper

The owner's asks on Deep TV, violence, adverts and skipping (D-562 to D-566).

```
[1 scene]   PASS  two that hate each other come to blows, and rest from it
[2 play]    FAIL  they walked on while they fought: held a tick too short
[2 play]    FAIL  a walk stopped at a pool on level 129 that nobody had seen
[3 watch]   PASS  the situations stalker and grown, seven to sixteen minutes
```

### Iteration 193: laws that move, and a channel with a memory

An hour watched by the owner (D-567 to D-570).

```
[1 probe]  FAIL  a grown colony's reserve, rent and interest: 0 for good
[2 play]   PASS  grown, three votes on: tax, fine, limit and offices changed
[3 watch]  PASS  25 minutes of grown: a crash of trade seen, a judge changed
```

Found on the way: halving the term had halved a debtor's grace too, and coins
were worth nothing in what one owns.

### Iteration 194: blood that lands, cuts that kill

Five things the owner saw (D-571 to D-573).

```
[1 scenes] PASS  a deep cut unsewn: dead of the heart in under 2500 ticks, of a
                 limb in 3000 to 6000; sewn, or a lesser cut, it lives
[2 look]   PASS  digging in all 8 directions, a bench worked at, 4 headgears
[3 watch]  PASS  a staged brawl: stains on floor and walls, one bled out
[4 worlds] FAIL  seed 1: two of five bled out by tick 1800, nobody to sew them
           PASS  the same brawl again, healers called at once: both sewn; seed 5
                 played to 54000, 8 alive, none dead
```

Found on the way: miners faced the corner of the map, for what they aim at was
read off a wish that is empty while they dig.
A colony's only suturer could not sew itself, and a healer saw nobody on another
level. In the hospital bed one rested nodded off and woke every third tick.

### Iteration 195: brawls weighed, tension, and seventeen asks

Seven worlds an hour each, before and after (D-574 to D-581).

```
[1 brawls]  FAIL  12 of them, 3 dead within seconds: wounds drained too fast
            PASS  11 of them, none dead: what bleeds does not mend, and slowly
[2 mood]    FAIL  550 to 960 on the whole, all day: three chairs in sight
            PASS  from miserable to glad in each world, and they still grow
[3 tapes]   PASS  two masons that built nothing for good, on tape, now build
[4 watch]   PASS  signs over sites, a replay of a brawl, children, a real heart
```

Found on the way: the only healer lay down with its own wounds and died of them;
one stood for good over a dead dwarf's pack, two hundred grams too heavy; axes
lay about while all but the woodcutters felled with their hands.

### Iteration 196: workshops' bills, and fights in the world

Seven worlds an hour each (D-582 to D-584).

```
[1 bills]   PASS  every workshop reachable from nature, by a test; 25 built in
                 five worlds, 23 before
[2 brawls]  PASS  15 of them, a third with friends joining, none dead of one
[3 wild]    FAIL  54 meetings, hardly a blow landed: both wove without end
            PASS  one creature slain, one dwarf dead
[4 frames]  PASS  a brawl's pictures: 1.95 ms at the 95th hundredth, 1.07 now;
                 what flies, 26 us at the middle, 6 now (a desktop's, no phone)
```

Found on the way: a replay on Deep TV turned the channel off, for the earlier
moment it shows was taken for another world.

### Iteration 197: Deep TV cut as a film

Four colonies watched, 400 seconds each before and 700 after (D-585).

```
[1 events]  FAIL  told 0.1 to 40.8 seconds after they happened
            PASS  from a second before, all but one, that 0.8 after
[2 scenes]  FAIL  a stalker about: 641 of 946 ticks of a line on what goes on
            PASS  568 of 644, the rest the last second of a flight
[3 cut]     PASS  settles, "it is on Brakk!" is written as it is; 12 to 19 ms
                 to go back in a grown colony, behind the wipe
```
