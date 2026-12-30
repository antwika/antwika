---
name: colony-iteration
description: One short iteration of improving the dwarf colony game, on one focus, cheap steps that fail early first. Read the briefing and the last run's Next; confirm the cause from a snapshot with a probe; tune settings live without rebuilding, variants in parallel (sweep.sh); play the best on; then narrow tests, whole runs on a few seeds, and the full check last. Report each step's PASS or FAIL in the chat. Use when the user asks to iterate on, playtest, or improve the colony, or asks for "another iteration".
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
  (rules, habits, senses) go in `data/minds`. Weights, rates and
  thresholds are settings: in `data/tuning.ron` when more than one system
  reads them, else in the system's own in `compositions/colony.ron`; a
  mind's weight is a setting named in `vocabulary.ron`. Code reads them
  with `tuning::tuned`, and holds no magic numbers: `cargo xtask
  check-numbers` fails on one (D-390).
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

**Without a rebuild.** The viewer's `set KEY VALUE` changes a setting
of the composition on the running colony, everywhere it is named, and
recomposes the systems; at tick 0 `set seed N` plays another colony.
**A change to code or minds is seen in a minute with `try.sh`** (D-530):

```sh
cargo build --release -p antwika-cli --example look
.claude/skills/colony-iteration/scripts/try.sh target/colony-runs/OLD/t108000.snap \
  'go 900' 'follow Dorna 300' 'fields Loss' 'dwarves'
```

It plays an old snapshot on under the schemas, minds and content of today
(`graft`; a plain `load` keeps the minds the snapshot was saved with, so a
changed `dwarf.ron` never shows), answers each question, and quits. Keep the
last round's snapshots of late ticks for it: an event at tick 126,000 is a
minute away, not an hour. `poke WHO COMPONENT FIELD VALUE` brings about what
seldom happens; `follow NAME N` tells what a dwarf does, change by change, in
place of a throwaway test. To watch a scene test's world, run the test with
`DUMP=FILE`, then `WORLD=FILE try.sh - ...`.

**Situations, tapes and the watch** (D-543), so that a change is seen at once
and a run lost is lost early:

- `scripts/situations.sh` lists colonies kept at a moment worth having;
  `situations.sh make [NAME...]` plays them anew (a minute or two, side by
  side), after `scripts/worlds.py` makes another ground. Each is a line of
  viewer commands in the script: add those a feature needs, and keep them.
- `guard on|DIR` stops `go` and `until` at the first sign of trouble (one dead,
  stuck, dry, starved, hanging in the air, most idle, many on a tile, misery);
  the signs and how long each lasts are in `look/watch.rs`: when a run is lost to
  something it did not see, add that sign. `until 27` plays till a note of
  that number is written, `until COMPONENT.FIELD=VALUE` till it is so.
- `tape FILE` keeps the run, a frame a minute of play, some 100 KB each;
  `at TICK FILE` goes to any tick; `versus N` plays on against the tape and
  tells where the two part, `as on the tape` for a change that changes nothing.
- `branch N CHANGE [; CHANGE]` (`set` or `poke`) plays the next N ticks as they
  are and changed, each with four different lucks: a line marked `more than
  luck` is an effect, any other is none to speak of. Give it 3,000 ticks or
  more: in fewer, luck has hardly shown. The colony stays put.
- `scripts/seeds.sh NAME [UNTIL]` plays two worlds whole, watched and on tape,
  into `target/colony-runs/NAME1`, `NAME5`; `SEEDS="1 2 3 4 5 6 7"` once at the
  end; `seeds.sh stop NAME` ends them. `try.sh RUN/run.tape@TICK ...` goes back.

**What a colony looks like, told** (D-541): copy a snapshot to
`DIR/snapshot.bin`, then `target/release/antwika-desktop --composition
packages/games/colony/compositions/colony.ron --load DIR --screenshot
DIR/tv.png --show 120,10` prints two minutes of the channel's script and
draws a picture each ten seconds. Read it: what goes wrong in a colony is
heard there too.

`scripts/t.sh [FILTER]` runs the scene tests told in short, `t.sh again` only
what failed. `scripts/check.sh [SCENE...]` checks what this branch changes:
fmt, clippy, the lints its files call for, the tests of the changed crates and
the scenes named (all, with none), and the changed lines no test runs;
`check.sh fast` without the coverage. Run neither beside seeds: they share the
cores, and each takes three times as long.

`scripts/sweep.sh SNAP TICKS STEP VARIANT... [-- PROBE...]` plays
variants (`label:KEY=V,KEY=W`) side by side from a snapshot, one viewer
each, and prints a table per step (tick, alive, dead, mean mood, lowest,
lonely, thefts); four variants of 6,000 ticks take about 20 seconds.
Probes are viewer commands run at each step, their answers in the logs.

`scripts/replay.sh $S [SNAPSHOT|-] [UNTIL]` does a whole run in one
background command: it starts the session, loads the snapshot if given,
plays on with `play.sh`, quits, and writes how long it took to
`$S/time.txt`. `SETS="KEY=V,..."` sets settings after the start or load
(`SETS=seed=2` another colony), `BUILD=0` skips the build (parallel runs
share one), `STOP_DEAD=N` stops the run once more than N have died.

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
`data/world.ron`, so that a run never plays a stale mind (D-212), under a
lock (`target/worlds.lock`), so that runs started side by side take
turns: the first regenerates, the others find the worlds fresh.

To stop a background `replay.sh` early (a fix came in mid-run), `ask.sh
$S quit` first, then stop the task: `ask.sh` gives up once the session
is gone. Stop a session with `ask.sh $S quit` before starting another; never
`pkill -f` a pattern that appears in your own command line, as it kills
your shell. For the same reason, never wait with `until ! pgrep -f
PATTERN`: the loop's own command line matches, so it never ends. To wait
for a background command, let its completion notify you, or wait on the
file it writes last.

**The page's frames.** `scripts/web-frames.js URL TARGET [SECS]` drives
the web build in a headless browser: it fast-forwards to tick TARGET and
counts the frames of SECS seconds at the normal pace, how many a second
and how many took over 20, 33 and 50 ms (D-462). Build and serve first
(`cargo xtask web --release`, `cargo xtask serve --port 8097`), and
run it alone: on a busy machine every frame is long.

Commands: `go N` (15 ticks a second since D-290, 900 a minute; the scored
run is 216000 ticks, called two hours from when it was 30 a second),
`time`, `dropped N` (plays N ticks, counts the tasks taken up and dropped,
and where the time went, D-482), `walks N` (of those on their way, by
task, the ticks held up, the steps back and the turns elsewhere, D-490),
`stands N` (who stands by the coffers and how long, any two in one bed, and
each task's share of the time, D-505),
`dark N` (the time spent in the dark, and
at what, D-483), `furniture` (what is put where as furniture, what waits
for its thing, the cisterns, drains, wells, shafts, valves and pumps with
their water, and the tiles under water, D-497, D-498, D-503), `dwarves`, `dwarf NAME`, `map [Z [X Y W H]]`, `tile X Y [Z]`,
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

## The iteration: cheap and failing early first

The owner wants speed: a handful of tweaks tried in parallel within a
minute, no rebuild and no test suite while tuning, and the full check
only once a change looks good. Each step below is cheaper than the next
and stops the iteration early when it fails.

**Report every step in the chat as it ends**, one line each, so the
owner sees what is going on:

```
[1 brief]  PASS  focus: deep dwarves die of thirst (r140, 2 dead at L13)
[2 cause]  PASS  t189000: pool on L13 dry, climb outweighs thirst (drink 32 < talk 96)
[3 sweep]  FAIL  thirst_climb=500..2000: still 2 dead by 201,000 — trying minds
[3 sweep]  PASS  thirst_climb=1500: 0 dead by 207,000, lowest 610 (base 0 / -1000)
[4 longer] PASS  t189000 → 216,000: 0 dead, mean 912 (base 877)
[5 tests]  PASS  game-colony + 2 focused scene tests (40 s)
[6 seeds]  PASS  3 seeds whole: 0/0/0 dead, mean 901 (base 877/850/889)
[7 check]  PASS  cargo xtask check (9 min)
[8 record] D-390, scorecard 144
```

A FAIL line says what failed and what comes next; three FAILs in a row
on the same step end the iteration with a Next item.

| Step | What | Budget |
|---|---|---|
| 1. Brief | focus from the briefing's Next or the owner | 2 min |
| 2. Cause | the snapshot just before the problem; a probe that shows it | 5 min |
| 3. Sweep | settings changed live, variants in parallel from the snapshot | 1 min a round |
| 4. Longer | the best variant played on from the snapshot, against `base` | 2 min |
| 5. Narrow tests | the focused test and the colony's unit tests | 2 min |
| 6. Seeds | `seeds.sh`, two worlds, watched; seven once at the end | stops at trouble |
| 7. Check | `check.sh`; the full `cargo xtask check` is CI's | 5 min |
| 8. Record | decision, scorecard, briefing, report | 3 min |

### 1. Brief (2 min)

Read `docs/colony-briefing.md` and the scorecard's latest entry and
Next. The focus is the owner's request, else the argument, else the top
Next item. One problem.

### 2. Cause (5 min)

The last scored run is the baseline; don't replay it. Find the moment
the problem shows and the snapshot just before it. Name a **probe**, the
number or line that shows the problem: deaths, the lowest mood, a
dwarf's line (`dwarf NAME`), a count from `score`. Confirm it with one
sweep of `base` alone (`sweep.sh SNAP TICKS STEP base -- "dwarf NAME"`).
State the cause in one sentence with its evidence.

### 3. Sweep (1 minute a round)

What the fix turns on should be a **setting** (data over code): a knob
in `compositions/colony.ron`, read by the code or by the minds. If it is
a constant in code, make it a setting first: one rebuild, then none
while tuning. Sweep it: `sweep.sh SNAP TICKS STEP base a:KEY=V b:KEY=W
...`, five or six variants at once from the snapshot, a few thousand
ticks; read the table, narrow the values, sweep again. A setting the
composition lacks is refused (FAIL), not played as `base`.

A change that is no setting (a rule's shape, a new sense) needs a
rebuild per variant: build once with the change, sweep it against
`base` built before, and keep such rounds few.

### 4. Longer (2 min)

Play the best variant on from the snapshot to the run's end, or 20,000
ticks, beside `base`, with the same sweep, and compare: deaths, the
lowest mood, mean mood, thefts.

### 5. Narrow tests (2 min)

Write the focused test (a scene or unit test, A/B'd with `ab.sh`); run
it, the tests of the module it touches and `cargo test -p game-colony`.
Not the whole scene suite. Before the seeds, `cargo xtask check --quick`
(about two minutes: fmt, art, clippy, the boundaries and floats, every
test but the slow ones) catches what else broke.

### 6. Seeds (stops at trouble)

`seeds.sh NAME` plays two worlds, each stopping at the first sign of trouble,
which is the next thing to fix: `try.sh RUN/run.tape@TICK 'follow NAME 300'`.
Seven worlds once, at the end. Compare with `trend.sh` against the baseline's
runs on the same seeds. One run's number is weak evidence: whole runs part ways
on small changes (iteration 143); `branch` says what is more than luck.

### 7. Check (5 min)

`check.sh`: tests and coverage of what changed. Cover new lines with a focused
test, never an exception in `coverage.ron`. The full `cargo xtask check` takes
25 minutes with coverage: CI's, or once at the very end, in the background.

### 8. Record (3 min)

A `### D-<next>` decision (Decision, Why, Consequence) before `## Open
questions` in `docs/decisions.md`; a tried and undone change too, as
"(not taken)". A scorecard entry: the score against the baseline, the
seeds, the step lines, Next. The briefing: the last scored run and what
this iteration changed. Then the report: the step lines and Next.

### Larger work

Redesigns, new items and recipes, higher-level systems (society,
architecture, technology, expanding downwards), tightening tests,
and new metrics are each an iteration's focus when the run or the user
calls for them, not steps of every iteration. A change too big for one
iteration is split: the first iteration does the part that can be
tested and scored on its own, and leaves the rest in Next.

