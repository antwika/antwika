#!/bin/bash
# One whole unattended run: builds and starts a session in DIR, loads
# SNAPSHOT if given, plays on with play.sh to tick UNTIL, and quits the
# session. Run it in the background; read DIR/scores.txt as it grows, and
# DIR/score.txt at the end. DIR/time.txt says how long it took.
# Usage: replay.sh DIR [SNAPSHOT|-] [UNTIL=216000]
DIR=${1:?the session directory}
SNAP=${2:--}
UNTIL=${3:-216000}
HERE="$(dirname "$0")"
mkdir -p "$DIR"
start=$(date +%s)
rm -f "$DIR/look.out"
"$HERE/session.sh" "$DIR" 2> "$DIR/build.log" &
# The session empties its files as it starts: ask only once it has.
for _ in $(seq 1 6000); do [ -e "$DIR/look.out" ] && break; sleep 0.1; done
"$HERE/ask.sh" "$DIR" time > /dev/null
if [ "$SNAP" != - ]; then
  "$HERE/ask.sh" "$DIR" load "$SNAP"
fi
"$HERE/play.sh" "$DIR" "$UNTIL"
"$HERE/ask.sh" "$DIR" quit
wait
echo "$(( $(date +%s) - start )) seconds" > "$DIR/time.txt"
