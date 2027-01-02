#!/bin/bash
# Plays variants of the colony side by side from one snapshot, each with
# its own settings, without a rebuild (`set` in the viewer), and prints
# a table of how each fares every STEP ticks. Variants are LABEL or
# LABEL:KEY=VALUE,KEY=VALUE; the first is usually the baseline, `base`.
#
# Usage: sweep.sh SNAPSHOT TICKS STEP VARIANT... [-- PROBE...]
#   PROBE: more viewer commands run at each step for every variant
#   (`dwarf Brakk`, `colony`), their answers kept in OUT/LABEL.log.
# Env: OUT, where each variant's log goes (default: a fresh folder under
#   the snapshot's); BUILD=0 to skip the release build.
#
# It prints, per step, a row per variant: tick, alive, dead, mean mood,
# lowest mood, lonely, thefts. A variant whose dwarves die shows it in
# `dead` at the step it happened: compare against `base`.
set -e
SNAP=${1:?a snapshot}; TICKS=${2:?ticks to play}; STEP=${3:?ticks a step}
shift 3
VARIANTS=(); PROBES=()
while [ $# -gt 0 ]; do
  if [ "$1" = -- ]; then shift; PROBES=("$@"); break; fi
  VARIANTS+=("$1"); shift
done
[ ${#VARIANTS[@]} -gt 0 ] || { echo "no variants" >&2; exit 2; }
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
OUT=${OUT:-$(dirname "$SNAP")/sweep-$(date +%H%M%S)}
mkdir -p "$OUT"
cd "$ROOT"
[ "${BUILD:-1}" = 0 ] || cargo build --release -q -p antwika-cli --example look >&2
for variant in "${VARIANTS[@]}"; do
  label=${variant%%:*}
  {
    echo "load $SNAP"
    if [[ $variant == *:* ]]; then
      IFS=, read -ra sets <<< "${variant#*:}"
      for kv in "${sets[@]}"; do echo "set ${kv%%=*} ${kv#*=}"; done
    fi
    for ((t = STEP; t <= TICKS; t += STEP)); do
      echo "go $STEP"; echo "score"
      for probe in "${PROBES[@]}"; do echo "$probe"; done
    done
    echo quit
  } | "${CARGO_TARGET_DIR:-./target}"/release/examples/look > "$OUT/$label.log" 2>&1 &
done
wait
# A refused setting is a failed variant, not a quiet baseline.
failed=0
for variant in "${VARIANTS[@]}"; do
  label=${variant%%:*}
  if grep -q "no setting\|not a whole number\|panicked" "$OUT/$label.log"; then
    echo "FAIL $label: $(grep -m1 "no setting\|not a whole number\|panicked" "$OUT/$label.log")"
    failed=1
  fi
done
printf "%-14s %7s %5s %4s %5s %6s %6s %6s\n" variant tick alive dead mean lowest lonely thefts
for variant in "${VARIANTS[@]}"; do
  label=${variant%%:*}
  awk -v label="$label" '
    /^tick [0-9]+ / { tick = $2 }
    /^  population:/ { alive = $2; dead = $4 }
    /^  wellbeing:/ { mean = $4; low = $6; lonely = $7; sub(",", "", mean); sub(";", "", low) }
    /^  order:/ { thefts = $2 }
    /^> score/ { pending = 1 }
    /^»$/ && pending {
      printf "%-14s %7s %5s %4s %5s %6s %6s %6s\n", label, tick, alive, dead, mean, low, lonely, thefts
      pending = 0
    }
  ' "$OUT/$label.log"
done | sort -k2,2n -k1,1 -s
echo "logs in $OUT"
exit $failed
