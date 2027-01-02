#!/bin/bash
# Starts a colony viewing session (apps/cli/examples/look.rs) that reads
# commands from $DIR/look.in and answers into $DIR/look.out. Run it in the
# background; stop it by sending `quit` with ask.sh.
# Usage: session.sh DIR
set -e
DIR=${1:?a working directory for the session}
ROOT=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
mkdir -p "$DIR"
: > "$DIR/look.in"
: > "$DIR/look.out"
cd "$ROOT"
# The viewer plays data/world.ron, which scripts/worlds.py compiles from
# the minds, content, creatures, schemas and scenes: regenerate it if any
# of them is newer, so that a run never plays a stale mind (iteration 9's
# final run did, with a reverted change still compiled in). Not for
# places.ron, which build.rs compiles with the code: regenerating rewrites
# the scenes under a check running beside (iteration 16's failed so).
# Sessions started side by side (replay.sh runs on several seeds) take
# turns: the first regenerates, the others wait for it and find the worlds
# fresh; before, each ran worlds.py at once over the same files.
D=packages/games/colony/data
mkdir -p target
(
  flock 9
  if [ -n "$(find $D/minds $D/content $D/creatures $D/schemas scripts/worlds.py scripts/scenes \
      -newer $D/world.ron -type f ! -name places.ron 2>/dev/null | head -1)" ]; then
    echo "regenerating the worlds" >&2
    python3 scripts/worlds.py >&2
  fi
) 9> target/worlds.lock
[ "${BUILD:-1}" = 0 ] || cargo build --release -p antwika-cli --example look >&2
tail -n +1 -f "$DIR/look.in" | "${CARGO_TARGET_DIR:-./target}"/release/examples/look > "$DIR/look.out" 2>&1
