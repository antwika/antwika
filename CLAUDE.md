# Working here

## Iterate fast

The owner's standing guideline (2026-12-30). Build, try, fail and fix in
minutes; whole runs and the full check are for the end. For the colony the
tools are in `.claude/skills/colony-iteration/scripts/` (`D` below), told of in
that skill.

1. **Try it in seconds.** Start from the situation the change is about, not from
   tick 0: `$D/situations.sh` lists colonies ready at a moment (first cavern
   found, a creature attacking, someone dead below, a grown colony), and
   `$D/try.sh target/situations/NAME.snap 'go 900' 'follow Dorna 300'` plays on
   under today's code. Lacks one? Add a line to that script.
2. **Let a run stop itself.** Runs are watched (`guard`): at the first dwarf
   stuck, dry, starved, hanging, dead, or a colony idle or miserable, they stop
   and say so. Never wait for the end of a run to look.
3. **Go back, don't replay.** Every run is on tape: `$D/try.sh
   target/colony-runs/NAME1/run.tape@81000 ...` is any tick, in seconds.
   `branch 3000 set KEY VALUE` plays the same moment as it is and changed, and
   says what is more than luck; `versus 9000` tells where today's code leaves
   the tape.
4. **Two worlds while building** (`$D/seeds.sh NAME`), seven only once, at the
   end (`SEEDS="1 2 3 4 5 6 7"`). Never beside a build or tests: they share the
   cores.
5. **Check what changed**: `$D/check.sh fast SCENE` while building, `$D/check.sh`
   before a push (tests and coverage of the changed crates, and the changed
   lines nothing runs). Write the tests with the code, not after. Leave the full
   `cargo xtask check` (25 minutes) to CI, or run it once at the very end, in
   the background.
6. **Show the owner early**: say when a first version can be played, before
   polishing it. If waiting is all that is left, say so and stop, don't sit.

## Also

- Commit header at most 100 characters, its subject lowercase; body lines at
  most 100. Push only when asked; no force push without the owner's word.
- Decisions go in `docs/decisions.md`; the colony's state in
  `docs/colony-briefing.md`.
