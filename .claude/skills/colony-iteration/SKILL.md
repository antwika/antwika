---
name: colony-iteration
description: One iteration of improving the dwarf colony game. Play it for two in-game hours through the look viewer and note issues; fix the bugs found; redesign systems that would work better another way; tighten the tests so each checks one behaviour; propose and make item and recipe changes; advance the higher-level systems (society, politics and leadership, task management, digging down, architecture for needs and beauty, technology); revise how the colony's quality is scored; improve the development tooling so the next iteration is faster; then run the full check. Use when the user asks to iterate on, playtest, or improve the colony, or asks for "another iteration".
argument-hint: "[focus, e.g. 'politics' or 'digging down'; defaults to all steps]"
---

# Colony iteration

One pass over the colony game (`packages/games/colony`): play it, find
what is wrong or weak, fix and improve it, and leave it measurably
better. Do every step in order. An argument narrows steps 3, 5 and 6 to a
focus; the other steps always run.

Work on the user's checkout. Don't commit, push or open pull requests
unless the user asks.

## Ground rules

These are the owner's standing preferences. Every change in this skill
follows them.

- **No arbitrary caps.** Limits come from the world (bodies, rooms,
  weight, what is there), never a number picked to stop a runaway.
- **Data and settings over code.** Kinds, recipes, workshops, builds,
  strata and creatures go in `data/content` and `data/creatures`. Minds
  (rules, habits, senses) go in `data/minds`. Rates go in
  `compositions/colony.ron` settings. Code reads them; it doesn't hold
  magic numbers.
- **Physical, not magic.** Things move by hands and haulers, and coins
  are real stacks. A system that teleports things needs a reason
  written in its decision.
- **Choices from the dwarves.** Prefer what follows from a dwarf's own
  temper, nature, needs and interests (votes as the middle want, offices
  by regard) over fixed policy.
- **Document every decision.** Add a `### D-<next>` entry to
  `docs/decisions.md`, before `## Open questions`, with Decision, Why and
  Consequence. Update module docs and the `data/schemas/*.ron` comments
  you touch.
- **Regenerate.** After changing content, minds, schemas or scenes, run
  `python3 scripts/worlds.py`, and `python3 scripts/tileset.py` if a kind
  or workshop has a new look.
- **Focused tests.** Each behaviour gets a scene test in
  `apps/cli/tests/games/scenes/` (scenes in `scripts/scenes/*.ron`), or a
  unit test. Use `Scene::play_with(ticks, &["system"])` to run only the
  systems involved, and A/B variants that change one thing. Avoid long
  multi-seed runs.

## Tools

The look viewer, `apps/cli/examples/look.rs`, holds the live colony and
answers commands. Drive it with the scripts in this skill's `scripts/`
folder, using a working directory in the session scratchpad:

```sh
S=<scratchpad>/colony
.claude/skills/colony-iteration/scripts/session.sh $S   # in the background
.claude/skills/colony-iteration/scripts/ask.sh $S go 1800
.claude/skills/colony-iteration/scripts/ask.sh $S dwarves
.claude/skills/colony-iteration/scripts/ask.sh $S quit
```

To play on unattended, run `scripts/play.sh $S [UNTIL] [STEP] [SNAP]` in
the background once the session answers: it plays to tick UNTIL (216000)
in steps of STEP ticks (9000), logs `go`, `dwarves` and `colony` after
each to `$S/log.txt` and a one-line `score` to `$S/scores.txt`, saves
`$S/tTICK.snap` every SNAP ticks (27000, fifteen minutes), and writes
`$S/score.txt` at the end. `load` a snapshot first to play on from it.
Read `scores.txt` to see when a metric turned, then look closer from
the snapshot before it.

`scripts/replay.sh $S [SNAPSHOT|-] [UNTIL]` does a whole run in one
background command: it starts the session, loads the snapshot if given,
plays on with `play.sh`, quits, and writes how long it took to
`$S/time.txt`.

`scripts/ab.sh FILE OLD NEW [--scene NAME] [--worlds] -- TEST ARGS`
checks that a test fails without its fix: it swaps OLD for NEW in FILE,
runs `cargo test` with the arguments, restores FILE and runs the tests
again. It touches the file it restores. A file put back from a copy
keeps the copy's older time, and cargo then keeps the binary built
without the fix; this cost iteration 9 a confusing half hour. Minds,
content and scenes reach the tests only through the worlds
`scripts/worlds.py` compiles: when FILE is one of them, pass `--scene
NAME` (a second per scene) or `--worlds` (a minute) so that each swap
is recompiled. Without it the test reads the old world and "passes
without its fix"; that is how iteration 9 lost its reserve fix.

`scripts/tally.sh $S [TICKS] [STEP]` plays on and counts what each
dwarf is seen doing every STEP ticks: the quickest way to see where the
colony's time goes. Many "mining (on the way)" and few "mining" is a
dwarf that never reaches its rock.

`session.sh` regenerates the worlds itself, before it builds, when a
mind, content, creature, schema or scene file is newer than
`data/world.ron`, so that a run never plays a stale mind (D-212).

Stop a session with `ask.sh $S quit` before starting another; never
`pkill -f` a pattern that appears in your own command line, as it kills
your shell. For the same reason, never wait with `until ! pgrep -f
PATTERN`: the loop's own command line matches, so it never ends. To wait
for a background command, let its completion notify you, or wait on the
file it writes last.

Commands: `go N` (30 ticks a second, 1800 a minute, 216000 two hours),
`time`, `dwarves`, `dwarf NAME`, `map [Z [X Y W H]]`, `tile X Y [Z]`,
`rooms`, `colony`, `crimes`, `find KIND` (each thing's slot, where it
is, and its water), `made` (the kinds recipes make that there are now),
`marks`, `score`, `raw COMPONENT
SLOT` (a component's words, in its schema's field order), `save FILE`
and `load FILE` (the whole world as a snapshot, see below), plus whatever
earlier iterations added. If you need to see something the viewer can't show, add
a command to `look.rs` (step 7 often does). The viewer is an example, not
part of the build's coverage, but it must still pass clippy.

### Saving time

A two-hour replay and the full check are the slow parts of an iteration.
Spend them only where they tell you something new.

- **The previous final run is your baseline.** The colony is
  deterministic: a replay of unchanged code scores exactly the last
  scorecard row. If nothing has changed since that row was scored, don't
  replay it to score it again. Take its numbers, its **Next** list and its
  notes as step 1's starting point.
- **Save snapshots, replay from them.** While playing, `save` the world
  to the scratchpad every 15 minutes of play and just before anything
  you will want to look at again (`save $S/t54000.snap`). After a fix,
  rebuild, start a fresh session, `load` the snapshot nearest before the
  problem, and play on from there. A snapshot holds the world's state,
  not the code, so it plays on with the new code. It won't load if the
  fix changed a component's fields (a schema, or `worlds.py`'s output);
  then replay from the start. Nor does a snapshot take up a change to
  the minds: their rules, senses and habits are entities of the world,
  so a snapshot plays the minds it was saved with (D-212). After a
  change to `data/minds`, replay from tick 0, or from a snapshot saved
  since. Something that went wrong long before the
  snapshot needs a replay from earlier, so check that the state you load
  isn't already the one the fix prevents.
- **What things cost.** A two-hour replay takes 15 to 20 minutes of
  wall time; `scripts/worlds.py` about 70 seconds (one scene, `worlds.py
  scene NAME`, a second); a release build of the viewer about 10 seconds; one scene
  test file under 20 seconds; the full check about 10 minutes. Play
  replays with `play.sh` in the background and do other work meanwhile
  (decision entries, reading code).
- **A/B a fix by toggling it, not by copying the tree.** To see whether
  a test fails without its fix, or what a run does without a rule,
  disable the one line (`false &&`, `true ||`) in place with `ab.sh`,
  which runs the test and restores it. Whole copies of the repository for bisection each
  build from scratch (minutes each) and drift from the checkout. To
  bisect a run, play each variant from the same snapshot, not from tick
  0, when the variants agree up to it.
- **Where the time goes: tally it.** `tally.sh` over a few thousand
  ticks from a snapshot shows in ten seconds what a score line can't: a
  task the dwarves set out for and never reach, or a climb taken too
  often.
- **A run that stops: find the tick.** When the viewer panics (a broken
  count of a conserved quantity, say), `ask.sh` prints the panic and
  `play.sh` stops. `scripts/panic.sh DIR SNAPSHOT` plays on from the
  last snapshot in steps of 100 and then of 1, and leaves
  `DIR/before.snap`, the world one tick before the panic, to load and
  look at (iteration 10 found the waterskin taken apart, D-214, so in
  five minutes).
- **A dwarf stuck at one task: trace it, don't theorise.** Load the
  snapshot before, `go 1` a dozen times with `dwarf NAME` and `raw
  Destination SLOT` after each, and look for a target that flips between
  two places. If that does not show why, put a temporary `eprintln!` for
  the dwarf's slot in `tasks` (the viewer's stderr goes to `look.out`),
  rebuild (10 seconds), `load` again, and remove it afterwards. The
  `dwarf` command's "chose rule N scoring S; next rule M (T)" gives the
  two best rules' scores; a rule that scores far above its need is
  usually a sense like `reserve` added where nothing sets against it.
- **Scene edits that add an entity shift every slot after it.** In
  scenes whose components hold slot numbers (the `minds-*` scenes), turn
  an entity that is already there into what you need (`with`), rather
  than adding one with `work_add`.
- **Test the colony while working, check everything once.** While
  fixing, run only what the change touches: the scene tests involved,
  `cargo test -p game-colony` and `cargo test -p antwika-cli --test
  games`. Run the full `cargo xtask check` once, at step 9.

## 1. Play for two in-game hours and take notes

- If the previous final run is your baseline (see "Saving time"), don't
  play it through again. Play from tick 0 only far enough, and from its
  snapshots where they still exist, to look closely at the **Next** list
  and at whatever its notes left unexplained. Otherwise:
- Start a fresh session. Play in steps of one to five minutes
  (`go 1800`–`go 9000`), up to tick 216000; `play.sh` does this, with
  snapshots, while you read its log as it grows.
- After each step, run `go`'s change list, `dwarves` and `colony`. Every
  few steps also check the map of the surface and of the deepest level
  reached, the rooms, and `find` for anything piling up or missing.
- When something looks wrong, look closer (`dwarf NAME`, `tile`, `find`)
  before writing it down. Confirm what you think you saw. Don't guess.
- Keep a notes file in the scratchpad: for each finding, the tick, what
  was seen, the evidence, and a guess at the cause. Sort findings into:
  - **bugs** (behaviour that contradicts a decision or common sense);
  - **design weaknesses** (works as written but works badly);
  - **content gaps** (items or recipes missing, useless or unreachable).
- Score the run at the end with the scorecard from step 7 (previous
  iterations' version), and keep the numbers for comparison.

## 2. Fix the bugs

- For each bug, reproduce it in the smallest scene that shows it. Fix
  the cause, not the symptom. Add or adjust a focused test that fails
  before the fix and passes after.
- Check a fix doesn't only work for the tested case. Run the related
  scene tests, `cargo test -p game-colony` and `cargo test -p antwika-cli
  --test games` before moving on. Don't run the full check here.
- To see a fix at work in the colony, `load` the snapshot from just
  before the problem rather than replaying from tick 0.
- Then replay the two hours with the fixes in a fresh session and look
  again, saving snapshots as you go. This replay is the one to score at
  step 7, so play it with every fix in. Fixes change what the dwarves
  do, and new failures show up
  (iteration 1 found two deaths this way). A dwarf stuck on one rule
  scoring 1000 is held by a `busy` clause in `tasks`.

## 3. Redesign what would work better (skip if nothing stands out)

- From the design weaknesses, pick the one or two that hurt the colony
  most. Typical signs:
  - a resource that never moves from where it is made;
  - a dwarf stuck at one task for a long time;
  - a want that can never be met;
  - a system nobody uses because something else always outscores it;
  - pay or mood that is always the same for everyone.
- Write the redesign as a short plan first: what changes, which data,
  which system. Then implement it with tests and a decision entry. If
  there's no clear need, say so and skip this step.

## 4. Tighten the tests

- Look over the tests the iteration touched, and those in the area of
  each fix. Each should check one behaviour:
  - set up only what it needs;
  - run only the systems involved (`play_with`) where it can;
  - change one thing between its A and B cases;
  - assert the specific outcome with a comment saying why.
- Split tests that check several things, remove debug tests and unused
  helpers, and replace waits on long full-colony runs with targeted
  scenes.

## 5. Items and recipes

- Review `data/content/kinds.ron`, `recipes.ron`, `apart.ron`,
  `workshops.ron`, `builds.ron` and `strata.ron` against what the run
  showed:
  - what was never made or never used;
  - what is missing for a chain the colony needs (tools, food, drink,
    comfort, building, beauty, money);
  - what is too cheap or too dear in work or makings;
  - what can't be reached from what the strata provide.
- Write the proposals as a short list. Then make the ones that clearly
  help, hand-designed (not generated), keeping take-apart ways and
  worths consistent.

## 6. Higher-level systems

Make at least one solid step on what most limits a thriving colony
(growing, exploring, advancing technologically), as the run showed it.
Candidates, by area:

- **Society, politics, leadership:** how offices are filled and what they
  do, what the votes decide, how the colony spends its coffer, and how
  newcomers and children join.
- **Task management:** the manager, roles, hauling and building order;
  dwarves working where they're most needed and not stuck or idle.
- **Expanding downwards:** opening the way down, getting what is dug
  below up to where it is used, and safety on deep levels.
- **Architecture:** bedrooms, halls, stores, workshops placed by need,
  rooms that feel good to live in, and decor and beauty in the plan.
- **Technology:** the chain from stone to metal to fine goods, the
  workshops that unlock it, and the colony reaching for the next tier.

Keep each step whole: data, code, tests, decision entry.

## 7. Revise the colony's score

- The scorecard lives in `docs/colony-scorecard.md`: how a run is scored
  and a table of past runs. Create it on the first iteration.
- It measures a thriving colony. Each metric is defined exactly as the
  viewer computes it, ideally in a `score` command in `look.rs`. The
  areas to cover:
  - **population:** alive, deaths, arrivals, births;
  - **wellbeing:** mood spread, hardship time;
  - **economy:** coins minted, wages paid, the coffer, trades;
  - **growth:** tiles dug, deepest level, workshops, rooms, homes;
  - **technology:** highest tier of what is made, distinct kinds made;
  - **beauty:** decor seen, finery worn;
  - **order:** thefts and convictions.
- Score the final run, with every fix in, not the first. Note in the
  entry where its notes and snapshots are, for the next iteration.
- End the scorecard's entry with **Next**: what the next iteration
  should look at first. Start each iteration by reading that list.
- Revise the metrics where this run showed they miss what matters. Add
  this run's numbers (with the date and the iteration's decision
  numbers), and compare with the previous run.

## 8. Make the next iteration faster

- Look back at where this iteration's time went: waiting for replays,
  builds, tests or the check; questions the viewer couldn't answer, so
  you had to dig in code or add debug prints; the same thing done by
  hand again and again; steps that turned out to show nothing new.
- Make at least one change that saves the next iteration real time.
  For example:
  - a viewer command that answers in one step what took several;
  - a script in this skill's `scripts/` folder for a sequence you
    repeated;
  - a faster way to reproduce or bisect a problem;
  - a quicker build or test loop;
  - a debug print turned into a lasting command.
- Revise this skill where it sends you the slow way, or where its
  advice proved wrong. Keep the ground rules as they are; they are the
  owner's.
- Note in the scorecard entry how long the iteration took, which parts
  were slowest, and what you changed to speed them up.

## 9. Run the full check

- Run `cargo fmt --all`, then `cargo xtask check` (formatting, clippy,
  all tests, coverage, the web build). It must exit 0. This is the one
  full check of the iteration; if it fails, fix what it names and run it
  again.
- Coverage fails on any line no test runs. Cover new code with a focused
  test, or remove lines that can't be reached. Don't add exceptions to
  `coverage.ron`.
- If the shell tests fail on a new kind's look, regenerate the tileset.

## 10. Done

Report to the user:

- what the run showed, with the key findings;
- the bugs fixed;
- the redesigns, or why none was needed;
- the test changes;
- the item and recipe changes, and those proposed but not made;
- the higher-level work;
- the scorecard: this run against the last;
- the tooling changes, and the time they should save;
- the check result;
- the decision entries added.

Keep it short and concrete, and say what's left for the next iteration.
