#!/bin/bash
# Where the dwarves' time goes: plays a running session on TICKS ticks in
# steps of STEP, looks at `dwarves` after each, and prints how often each
# task was seen, all told and for each dwarf, with the level it was on.
# "mining (on the way)" far above "mining" is a dwarf that never gets to
# its rock (iteration 10 found the reserve livelock so: 180 to 3).
# Usage: tally.sh DIR [TICKS=5400] [STEP=60]
DIR=${1:?the session directory}
TICKS=${2:-5400}
STEP=${3:-60}
ASK="$(dirname "$0")/ask.sh"
OUT=$(mktemp)
for _ in $(seq 1 $(( TICKS / STEP ))); do
  "$ASK" "$DIR" go "$STEP" > /dev/null
  "$ASK" "$DIR" dwarves | grep -v '^>' | awk -F'|' '
    { split($1, a, " "); lv = $1; sub(/.* L/, "L", lv); gsub(/ +$/, "", lv)
      t = $2; gsub(/^ +| +$/, "", t); print a[1] "\t" lv "\t" t }'
done > "$OUT"
echo "== all dwarves, $(( TICKS / STEP )) looks each"
cut -f3 "$OUT" | sort | uniq -c | sort -rn
echo "== by dwarf"
awk -F'\t' '{ c[$1 "\t" $3]++ } END { for (k in c) print c[k] "\t" k }' "$OUT" \
  | sort -t$'\t' -k2,2 -k1,1rn | awk -F'\t' '{ printf "  %-10s %4d  %s\n", $2, $1, $3 }'
echo "== levels seen"
cut -f2 "$OUT" | sort | uniq -c | sort -rn | head -8
rm -f "$OUT"
