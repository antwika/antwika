#!/bin/bash
# Whole runs of a few worlds side by side, each watched and on tape (D-543).
# Two worlds while building; the wide net, SEEDS="1 2 3 4 5 6 7", once at the
# end. A run in trouble stops and says why; the others play on.
# Usage: seeds.sh NAME [UNTIL=54000]    then target/colony-runs/NAME$seed/
#        seeds.sh stop NAME             ends those of that name
# Env: SEEDS (default "1 5"), GUARD and STOP_DEAD as play.sh, SETS more
# settings, BUILD=0 to play the viewer already built.
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
RUNS=$ROOT/target/colony-runs
if [ "$1" = stop ]; then
  for file in "$RUNS/${2:?a name}"*/pid; do
    [ -e "$file" ] || continue
    pid=$(cat "$file"); rm -f "$file"
    # The run and all it started, by its session, never by a pattern.
    pkill -s "$pid" 2>/dev/null
    echo "stopped $(basename "$(dirname "$file")")"
  done
  exit 0
fi
NAME=${1:?a name}; UNTIL=${2:-54000}; SEEDS=${SEEDS:-1 5}
cd "$ROOT" || exit 1
[ "${BUILD:-1}" = 0 ] || cargo build --release -q -p antwika-cli --example look || exit 1
for seed in $SEEDS; do
  DIR=$RUNS/$NAME$seed
  rm -rf "$DIR"; mkdir -p "$DIR"
  BUILD=0 SETS="seed=$seed${SETS:+,$SETS}" setsid "$HERE/replay.sh" "$DIR" - "$UNTIL" > "$DIR/run.log" 2>&1 &
  echo $! > "$DIR/pid"
done
wait
for seed in $SEEDS; do
  DIR=$RUNS/$NAME$seed; rm -f "$DIR/pid"
  tail -1 "$DIR/scores.txt" | sed 's/ >.*population: \([^;]*\);.*mean mood \([-0-9]*\), lowest \([-0-9]*\).*growth: \([0-9]* tiles mined\), \(deepest level [0-9]*\).* \([0-9]* rooms\).*/ \1, mood \2, lowest \3, \4, \5, \6/' | cut -c1-150 | sed "s/^/seed $seed: tick /"
  [ -s "$DIR/stopped.txt" ] && sed 's/^/        /' "$DIR/stopped.txt"
done
true
