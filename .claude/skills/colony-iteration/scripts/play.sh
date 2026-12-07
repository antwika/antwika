#!/bin/bash
# Plays a running colony session on to a tick, in steps, unattended.
# After each step it appends `go`'s change list, `dwarves` and `colony` to
# DIR/log.txt, and a one-line `score` to DIR/scores.txt; every SNAP ticks
# it saves a snapshot, DIR/tTICK.snap. At the end it writes `score` to
# DIR/score.txt.
# Usage: play.sh DIR [UNTIL=216000] [STEP=9000] [SNAP=27000]
# Start the session first (session.sh DIR, in the background), and `load`
# a snapshot into it to play on from there.
DIR=${1:?the session directory}
UNTIL=${2:-216000}
STEP=${3:-9000}
SNAP=${4:-27000}
ASK="$(dirname "$0")/ask.sh"
tick() { "$ASK" "$DIR" time | grep -o 'tick [0-9]*' | grep -o '[0-9]*'; }
now=$(tick)
while [ "${now:-0}" -lt "$UNTIL" ]; do
  n=$(( UNTIL - now < STEP ? UNTIL - now : STEP ))
  {
    echo "== tick $now + $n"
    "$ASK" "$DIR" go "$n" || { echo "the viewer stopped" >&2; exit 1; }
    "$ASK" "$DIR" dwarves
    "$ASK" "$DIR" colony
  } >> "$DIR/log.txt" || exit 1
  now=$(tick)
  echo "$now $("$ASK" "$DIR" score | tr -s ' \n' ' ')" >> "$DIR/scores.txt"
  if [ $(( now % SNAP )) -eq 0 ]; then
    "$ASK" "$DIR" save "$DIR/t$now.snap" > /dev/null
  fi
done
"$ASK" "$DIR" score > "$DIR/score.txt"
cat "$DIR/score.txt"
