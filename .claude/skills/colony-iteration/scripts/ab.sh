#!/bin/bash
# Runs tests with one change undone, then puts it back: whether a test
# fails without its fix. Replaces OLD (which must occur exactly once) with
# NEW in FILE, runs the cargo test arguments given, and restores FILE,
# touching it so that cargo rebuilds (a file restored with its old time
# leaves cargo's last build, the one without the fix, in place).
#
# Minds, content and scenes are compiled into the worlds by
# scripts/worlds.py, and tests read the compiled worlds, not FILE. With
# --scene NAME (repeatable) it regenerates those scenes after each swap,
# a second each; with --worlds it regenerates everything, about a minute
# each time. Without either, a change to data/ or scripts/ is not seen by
# the tests at all, and the test "passes without its fix" (iteration 9
# lost its reserve fix this way).
#
# Usage: ab.sh FILE OLD NEW [--scene NAME]... [--worlds] -- CARGO TEST ARGS...
# e.g.   ab.sh packages/games/colony/src/plan.rs 'at == top &&' 'true ||' \
#          -- -p game-colony a_cave_below
#        ab.sh packages/games/colony/data/minds/dwarf.ron \
#          '"thirst + thirst_reserve - away' '"thirst + reserve - away' \
#          --scene work-levels -- -p antwika-cli --test games a_miner_deep
FILE=${1:?file}; OLD=${2:?old text}; NEW=${3?new text}; shift 3
SCENES=(); ALL=0
while [ $# -gt 0 ] && [ "$1" != -- ]; do
  case "$1" in
    --scene) SCENES+=("$2"); shift 2 ;;
    --worlds) ALL=1; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
[ "$1" = -- ] && shift
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
regen() {
  if [ $ALL = 1 ]; then
    (cd "$ROOT" && python3 scripts/worlds.py) || exit 3
  fi
  for scene in "${SCENES[@]}"; do
    (cd "$ROOT" && python3 scripts/worlds.py scene "$scene") || exit 3
  done
}
case "$FILE" in
  *data/*|*scripts/*)
    if [ $ALL = 0 ] && [ ${#SCENES[@]} = 0 ]; then
      echo "warning: $FILE is compiled by worlds.py; pass --scene or --worlds" >&2
    fi ;;
esac
BACKUP=$(mktemp)
cp "$FILE" "$BACKUP"
python3 -I -c '
import sys
f, old, new = sys.argv[1:4]
s = open(f).read()
n = s.count(old)
if n != 1:
    sys.exit(f"{old!r} occurs {n} times in {f}")
open(f, "w").write(s.replace(old, new))
' "$FILE" "$OLD" "$NEW" || { rm -f "$BACKUP"; exit 2; }
regen
echo "== without the change (expect a failure):"
cargo test "$@" 2>&1 | grep -E '^test |panicked|^error'
cp "$BACKUP" "$FILE"; rm -f "$BACKUP"; touch "$FILE"
regen
echo "== with it (expect a pass):"
cargo test "$@" 2>&1 | grep -E '^test |panicked|^error'
