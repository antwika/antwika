#!/bin/bash
# The colony's scene tests, told in short: what failed, where and why, and
# no more. `t.sh [FILTER...]` runs those whose names have a filter in them;
# `t.sh again` runs only what failed the last time.
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 1
LOG=target/t.log; FAILS=target/t.fails
if [ "$1" = again ]; then
  [ -s "$FAILS" ] || { echo "nothing failed the last time"; exit 0; }
  mapfile -t names < "$FAILS"
  set -- --exact "${names[@]}"
fi
start=$(date +%s)
cargo test -p antwika-cli --test games --no-fail-fast -- "$@" > "$LOG" 2>&1
grep -E '^error' -A7 "$LOG" | grep -v 'test failed' | head -40
grep -E '^test .* FAILED' "$LOG" | awk '{print $2}' > "$FAILS"
awk '/ panicked at / && !/^note/ {sub(/^thread ./,""); sub(/. \([0-9]+\) panicked at/," at"); print "FAIL " $0; n=4; next} n>0 && !/^note/ && NF {print "     " substr($0,1,220); n--}' "$LOG"
grep '^test result' "$LOG" | sed 's/ 0 ignored; 0 measured;//'
echo "$(( $(date +%s) - start )) s"
[ ! -s "$FAILS" ]
