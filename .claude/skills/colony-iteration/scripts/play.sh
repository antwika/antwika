#!/bin/bash
# Plays a running colony session on to a tick, in steps, unattended.
# After each step it appends `go`'s change list, `dwarves` and `colony` to
# DIR/log.txt, and a one-line `score` to DIR/scores.txt; every SNAP ticks
# it saves a snapshot, DIR/tTICK.snap. At the end it writes `score` to
# DIR/score.txt.
# Usage: play.sh DIR [UNTIL=216000] [STEP=9000] [SNAP=27000]
# Env: STOP_DEAD=N stops the run, failing, once more than N have died:
# a variant that kills is not played out (iteration 141's colony was
# dead by the 72,000th tick and played on to the 216,000th).
# The run is kept on DIR/run.tape, a frame a minute of play, so that any tick
# can be gone back to (`at`, D-543); and it is watched: at the first sign of
# trouble (one dead, stuck, dry, starved, hanging in the air, most idle, many
# on one tile, misery) it stops, DIR/stopped.txt saying why, the world kept.
# GUARD=note writes the signs there and plays on; GUARD=0 looks for none.
# Start the session first (session.sh DIR, in the background), and `load`
# a snapshot into it to play on from there.
DIR=${1:?the session directory}
UNTIL=${2:-216000}
STEP=${3:-9000}
SNAP=${4:-27000}
ASK="$(dirname "$0")/ask.sh"
tick() { "$ASK" "$DIR" time | grep -o 'tick [0-9]*' | grep -o '[0-9]*'; }
GUARD=${GUARD:-1}
rm -f "$DIR/stopped.txt"
"$ASK" "$DIR" tape "$DIR/run.tape" > /dev/null
[ "$GUARD" = 0 ] || "$ASK" "$DIR" guard "$DIR" > /dev/null
now=$(tick)
while [ "${now:-0}" -lt "$UNTIL" ]; do
  # To the next whole step, also after a stop in the middle of one.
  n=$(( STEP - now % STEP )); [ $(( now + n )) -le "$UNTIL" ] || n=$(( UNTIL - now ))
  {
    echo "== tick $now + $n"
    "$ASK" "$DIR" go "$n" > "$DIR/went.txt" || { echo "the viewer stopped" >&2; exit 1; }
    cat "$DIR/went.txt"
    "$ASK" "$DIR" dwarves
    "$ASK" "$DIR" colony
  } >> "$DIR/log.txt" || exit 1
  now=$(tick)
  line="$now $("$ASK" "$DIR" score | tr -s ' \n' ' ')"
  echo "$line" >> "$DIR/scores.txt"
  dead=$(echo "$line" | grep -o '[0-9]* dead' | grep -o '[0-9]*')
  if [ -n "$STOP_DEAD" ] && [ "${dead:-0}" -gt "$STOP_DEAD" ]; then
    echo "STOP: $dead dead by tick $now" | tee "$DIR/stopped.txt" >&2
    "$ASK" "$DIR" score > "$DIR/score.txt"
    exit 3
  fi
  if grep -q '^  STOP' "$DIR/went.txt"; then
    grep '^  STOP' "$DIR/went.txt" | sed "s/^/tick $now:/" | tee -a "$DIR/stopped.txt" >&2
    if [ "$GUARD" != note ]; then
      "$ASK" "$DIR" score > "$DIR/score.txt"
      exit 3
    fi
  fi
  if [ $(( now % SNAP )) -eq 0 ]; then
    "$ASK" "$DIR" save "$DIR/t$now.snap" > /dev/null
  fi
done
"$ASK" "$DIR" score > "$DIR/score.txt"
cat "$DIR/score.txt"
