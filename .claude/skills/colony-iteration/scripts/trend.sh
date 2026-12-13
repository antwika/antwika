#!/bin/bash
# The whole run, not its last moment: from DIR/scores.txt (play.sh's
# score lines, one each STEP ticks), the mean of the mean moods, the
# worst lowest mood and when, and the mean of the lowest moods. A run's
# score at two hours is one moment; the mood swings by hundreds from one
# to the next (iteration 112 found iteration 108's end 807 over a run
# that fell to -500, and 109's end 687 over one that never fell below
# 236). Usage: trend.sh DIR [DIR...]
for DIR in "$@"; do
  grep -o '^[0-9]* >\|mean mood [0-9-]*, lowest [0-9-]*' "$DIR/scores.txt" | paste - - |
    awk -v dir="$(basename "$DIR")" '{
      tick = $1; mean = $5; sub(",", "", mean); low = $7
      n++; sum += mean; lows += low
      if (n == 1 || low < worst) { worst = low; at = tick }
    } END {
      if (n == 0) { print dir ": no scores"; exit }
      printf "%s: %d lines, mean mood %d over the run, lowest on average %d, worst %d at tick %d\n", dir, n, sum / n, lows / n, worst, at
    }'
done
