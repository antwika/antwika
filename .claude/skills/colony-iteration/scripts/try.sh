#!/bin/bash
# A snapshot played on under today's code, minds and content, and questions
# asked of it: `try.sh SNAPSHOT 'go 900' 'follow Dorna 300' ...` starts a
# session of its own, grafts the snapshot (none, with `-`), asks each in turn
# and quits. TAPE@TICK is any tick of a run kept on tape (D-543). A change to the late game is seen in a minute (D-530).
SNAP=${1:?a snapshot, or -}; shift
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
DIR=$(mktemp -d "$ROOT/target/try.XXXX")
trap '"$HERE/ask.sh" "$DIR" quit; rm -rf "$DIR"' EXIT
BUILD=0 "$HERE/session.sh" "$DIR" > /dev/null 2>&1 &
for _ in $(seq 1 600); do grep -q '^»$' "$DIR/look.out" 2>/dev/null && break; sleep 0.1; done
case $SNAP in
  -) ;;
  *.tape@*) "$HERE/ask.sh" "$DIR" at "${SNAP##*@}" "${SNAP%@*}"; "$HERE/ask.sh" "$DIR" graft - ;;
  *) "$HERE/ask.sh" "$DIR" graft "$SNAP" ;;
esac
for question in "$@"; do "$HERE/ask.sh" "$DIR" "$question"; done
