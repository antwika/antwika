---
name: colony-iteration
description: One short iteration (20–30 minutes) of improving the dwarf colony game, on one focus. Read the briefing and the last run's Next list; pick the one problem that matters most, or the owner's request; confirm its cause from the last run's snapshots; fix it with a focused test; then score a two-hour replay and run the full check side by side, record the decision, scorecard row and Next, and report. Use when the user asks to iterate on, playtest, or improve the colony, or asks for "another iteration".
argument-hint: "[focus, e.g. 'rooms' or 'water below'; defaults to the top of the last Next list]"
---

# Colony iteration

One short pass over the colony game (`packages/games/colony`), on **one
focus**: find the cause of one problem, fix it, and measure the colony
after. An iteration takes **20 to 30 minutes of wall time**; the owner
asked for that. Breadth comes from many short iterations, not from one
long one.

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
  or workshop has a new look, or the appearance a new tile. A thing's
  look names a shape drawn by the sprite `look-{shape}` in the sheet
  `data/art/things.png` (D-242), a workshop's one drawn by
  `workshop-{shape}` in `data/art/workshops.png`; a new shape needs a
  cell there, named in the sheet's index (`things.txt`,
  `workshops.txt`), and a new tile a sprite (D-243, D-244): `tileset.py`
  fails on a tile the appearance names that no sprite draws.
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
`data/minds/places.ron` is the exception: `build.rs` compiles it with
the code. Read the last line, the verdict: `AB OK`, `AB BAD` (passes
without the change), or `AB VOID`: the swap did not compile, often a
function left unused when its call is toggled away; toggle the call so
it still compiles (`.filter(|_| false)`), never take it out.

`scripts/trend.sh DIR [DIR...]` sums up whole runs from their
`scores.txt`: the mean mood over the run, the lowest on average, and the
worst and when. Compare runs by it, not by the score at two hours alone:
that is one moment, and the mood swings by hundreds from one to the next
(iteration 112 found a run that ended at 807 had fallen to -500, and
one that ended at 687 never fell below 236).

`scripts/tally.sh $S [TICKS] [STEP]` plays on and counts what each
dwarf is seen doing every STEP ticks: the quickest way to see where the
colony's time goes. Many "mining (on the way)" and few "mining" is a
dwarf that never reaches its rock. A sleeper reads "asleep in a bed"
or "asleep, floor (TASK)": sleeping rough by choice, or fallen asleep
spent on the way to TASK. Before iteration 12 every sleeper read
"sleeping (on the way)", as a body asleep is never `working`, and
iteration 11 took its 147 such looks for dwarves walking to bed.

`session.sh` regenerates the worlds itself, before it builds, when a
mind, content, creature, schema or scene file is newer than
`data/world.ron`, so that a run never plays a stale mind (D-212).

To stop a background `replay.sh` early (a fix came in mid-run), `ask.sh
$S quit` first, then stop the task: `ask.sh` gives up once the session
is gone. Stop a session with `ask.sh $S quit` before starting another; never
`pkill -f` a pattern that appears in your own command line, as it kills
your shell. For the same reason, never wait with `until ! pgrep -f
PATTERN`: the loop's own command line matches, so it never ends. To wait
for a background command, let its completion notify you, or wait on the
file it writes last.

Commands: `go N` (15 ticks a second since D-290, 900 a minute; the scored
run is 216000 ticks, called two hours from when it was 30 a second),
`time`, `dwarves`, `dwarf NAME`, `map [Z [X Y W H]]`, `tile X Y [Z]`,
`rooms`, `colony`, `crimes`, `find KIND` (each thing's slot, where it
is, and its water), `made` (the kinds recipes make that there are now),
`marks [Z]`, `score`, `profile N` (plays N ticks and lists the time
each system took, D-238), `raw COMPONENT
SLOT` (a component's words, in its schema's field order), `save FILE`
and `load FILE` (the whole world as a snapshot, see below), plus whatever
earlier iterations added. If you need to see something the viewer can't show, add
a command to `look.rs`. The viewer is an example, not
part of the build's coverage, but it must still pass clippy.

### Techniques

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
- **What things cost.** A two-hour replay takes about 7 minutes of
  wall time (413 seconds played straight through, a little more under
  `play.sh`), from 10 (D-240: 590 ticks a second at the 54,000th tick,
  467 at the 162,000th; `profile 900` in the viewer shows where the time
  goes); `scripts/worlds.py` about 70 seconds (one scene, `worlds.py
  scene NAME`, a second); a release build of the viewer about 10 seconds; one scene
  test file under 20 seconds; the full check about 10 minutes, nearly
  all of it coverage and the ignored seeds test (96 seconds). Play
  replays with `play.sh` in the background and do other work meanwhile
  (decision entries, reading code).
- **A/B a fix by toggling it, not by copying the tree.** To see whether
  a test fails without its fix, or what a run does without a rule,
  disable the one line (`false &&`, `true ||`) in place with `ab.sh`,
  which runs the test and restores it. Whole copies of the repository for bisection each
  build from scratch (minutes each) and drift from the checkout. To
  bisect a run, play each variant from the same snapshot, not from tick
  0, when the variants agree up to it.
- **Run the colony's tests before the replay, not beside it.** The
  scene tests (a minute) take the cores a replay plays on, and a fix
  they show wrong means the replay must start again: iteration 11 lost
  five minutes of a replay this way.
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
  games`. Run the full `cargo xtask check` once, at step 4.
  For the four-seed test alone, name it: `the_colony_fares_well --
  --include-ignored`. Without a name, `--include-ignored` also runs the
  measurements, for many minutes (iteration 18).

## The iteration, with its time budget

Keep to the budget. A step that runs over stops where it is: write
what you learned in the scorecard's **Next**, and go on to scoring.
An unfinished idea is a fine Next item; an iteration that takes an
hour is not a fine iteration.

| Step | Budget |
|---|---|
| 1. Brief and choose the focus | 2 min |
| 2. Confirm the cause | 5 min |
| 3. Fix it, with a focused test | 10 min |
| 4. Score and check, side by side | the replay's length |
| 5. Record and report | 3 min |

### 1. Brief and choose the focus (2 min)

- Read `docs/colony-briefing.md`: the colony as it stands, the last
  scored run and where its snapshots are, how the systems fit, and
  where things live in the code. Read the scorecard's latest entry and
  its **Next** list. Don't read the decisions log end to end; read the
  few decisions the focus touches (`grep -n "^### D-" docs/decisions.md`
  lists them).
- The focus is the user's request if there is one, else the argument,
  else the top **Next** item. One problem. If the top item turns out
  not to be real, take the next.

### 2. Confirm the cause (5 min)

- The last scored run is the baseline: nothing changed since, so don't
  replay it. `load` its snapshot nearest before the problem and look:
  `tally.sh` for where time goes, `dwarf NAME` and `raw` to trace one
  dwarf, `marks Z`, `find`, `tile`.
- State the cause in one sentence, with the evidence, in your notes. If
  you can't confirm it in five minutes, write down what you found and
  what you'd look at next; that becomes this iteration's Next item, and
  pick a smaller focus or stop.

### 3. Fix it, with a focused test (10 min)

- Reproduce it in the smallest scene, fix the cause, and A/B the test
  with `ab.sh` (read its verdict). Respect the ground rules: data and
  settings over code, the dwarves' choice, physical.
- Run the colony's tests (`cargo test -p game-colony`, `cargo test -p
  antwika-cli --test games`) before step 4, not beside it.
- To see the fix at work, `load` a snapshot from just before the
  problem and play a few minutes on, not from tick 0; but a change to
  `data/minds` needs a run from tick 0 (snapshots carry the minds).

### 4. Score and check, side by side

- Start both in the background at once:
  - `replay.sh $S - 216000`: the two-hour scored run, from tick 0, with
    snapshots for the next iteration;
  - `cargo fmt --all && cargo xtask check` (about 6 minutes: formatting,
    clippy, coverage, the slow tests, the web build). It must exit 0.
- If the check fails, fix what it names and run it again; the replay
  needn't restart unless the fix changes what dwarves do.
- Coverage fails on any line no test runs. Cover new code with a
  focused test, or remove lines that can't be reached. Don't add
  exceptions to `coverage.ron`.
- Don't start a second fix because the replay showed something new:
  that is the next iteration's Next item. Only a death or a panic the
  fix caused is fixed now.

### 5. Record and report (3 min)

- A `### D-<next>` decision for the change (Decision, Why,
  Consequence), before `## Open questions` in `docs/decisions.md`.
- The scorecard (`docs/colony-scorecard.md`): a short entry with the
  run's `score` line against the previous run, the time each step took,
  where the run's notes and snapshots are, and **Next**: the problems
  worth an iteration each, most important first.
- Update `docs/colony-briefing.md`: the last scored run and its
  snapshots, and anything about how the colony works that this
  iteration changed or found.
- If a step was slow for a reason a tool could fix, make that one small
  tooling change if it takes a minute or two, or put it in Next.
- Report to the user in a few lines: the focus, the cause, the fix and
  its test, the score against the last run, the check result, the time
  taken, and Next.

### Larger work

Redesigns, new items and recipes, higher-level systems (society,
architecture, technology, expanding downwards), tightening tests,
and new metrics are each an iteration's focus when the run or the user
calls for them, not steps of every iteration. A change too big for one
iteration is split: the first iteration does the part that can be
tested and scored on its own, and leaves the rest in Next.

