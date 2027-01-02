#!/bin/bash
# Finds the tick a run panics at (a broken conservation count, say): from
# SNAPSHOT it plays in steps of 100 ticks, saving before each, until the
# viewer panics; then from the last save in steps of 1. It leaves
# DIR/before.snap, the world one tick before the panic, to `load` and
# look at, and prints the panic. Build the viewer first (session.sh
# does). Usage: panic.sh DIR SNAPSHOT
DIR=${1:?a working directory}; SNAP=${2:?a snapshot}
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
run() { # STEP FROM: play from FROM in steps of STEP until the panic
  local S="$DIR/s$1"
  mkdir -p "$S"; : > "$S/look.in"; : > "$S/look.out"
  (cd "$ROOT" && tail -n +1 -f "$S/look.in" | "${CARGO_TARGET_DIR:-./target}"/release/examples/look > "$S/look.out" 2>&1 &)
  until grep -q ready "$S/look.out"; do sleep 0.2; done
  "$HERE/ask.sh" "$S" load "$2" > /dev/null
  for _ in $(seq 1 1000); do
    "$HERE/ask.sh" "$S" save "$DIR/before.snap" > /dev/null
    "$HERE/ask.sh" "$S" go "$1" > /dev/null 2>&1 || break
  done
  pkill -f "tail -n \+1 -f $S/look.in"
}
mkdir -p "$DIR"
run 100 "$SNAP"
cp "$DIR/before.snap" "$DIR/coarse.snap"; cp "$DIR/before.snap.look" "$DIR/coarse.snap.look"
run 1 "$DIR/coarse.snap"
grep -m1 -A1 'panicked at' "$DIR/s1/look.out"
grep -a 'saved tick' "$DIR/s1/look.out" | tail -1
