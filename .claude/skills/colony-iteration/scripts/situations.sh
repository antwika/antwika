#!/bin/bash
# Colonies at a moment worth having at hand (D-543), so that a change is seen
# in seconds and not after an hour of play: `situations.sh make [NAME...]`
# plays them anew, side by side, into target/situations/NAME.snap; with no
# argument, the list. `try.sh target/situations/NAME.snap 'go 900' ...` plays
# on from one, today's minds and content in it (`graft`). Only the ground is
# as it was: make them again when the world's own making changes
# (scripts/worlds.py); one older than that is marked.
#
# Each is NAME | what it is | the viewer's commands that bring it about.
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=$ROOT/target/situations
all() { cat <<'S'
camp|the founders at work, ten minutes in|set seed 1;go 9000
cavern|the first cavern just found, its creatures out|set seed 1;until 27 60000;go 5
stalker|a gloom stalker on a dwarf|set seed 5;until 28 60000
dead-below|one the others know is dead, five levels under them all|set seed 1;go 9000;kill Snorri;go 60;poke Snorri Walker x 24;poke Snorri Walker y 11;poke Snorri Walker z 5;go 1
grown|a colony of an hour and a half|set seed 1;go 81000
S
}
if [ "$1" != make ]; then
  all | while IFS='|' read -r name what _; do
    file=$OUT/$name.snap; state="not made"
    if [ -e "$file" ]; then
      state="ready"
      [ "$ROOT/scripts/worlds.py" -nt "$file" ] && state="old ground"
    fi
    printf '%-12s %-11s %s\n' "$name" "$state" "$what"
  done
  exit 0
fi
shift
mkdir -p "$OUT"
cd "$ROOT" || exit 1
[ "${BUILD:-1}" = 0 ] || cargo build --release -q -p antwika-cli --example look || exit 1
[ $# -gt 0 ] || mapfile -t wanted < <(all | cut -d'|' -f1)
[ $# -eq 0 ] || wanted=("$@")
for name in "${wanted[@]}"; do
  how=$(all | grep "^$name|" | cut -d'|' -f3)
  [ -n "$how" ] || { echo "no situation $name" >&2; continue; }
  { tr ';' '\n' <<< "$how"; echo "save $OUT/$name.snap"; echo quit; } |
    "${CARGO_TARGET_DIR:-./target}"/release/examples/look > "$OUT/$name.log" 2>&1 &
done
wait
for name in "${wanted[@]}"; do
  if grep -q "^saved" "$OUT/$name.log" 2>/dev/null; then echo "$name: $(grep '^saved' "$OUT/$name.log")"
  else echo "FAIL $name: see $OUT/$name.log"; fi
done
