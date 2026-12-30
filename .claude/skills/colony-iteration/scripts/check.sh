#!/bin/bash
# The checks for what this branch changes, in minutes, and the lines of it no
# test runs (D-543): in place of the full check while building. The full one
# is CI's, or `cargo xtask check` once at the very end.
# Usage: check.sh [SCENE...]   only the scene tests whose names have one of
#                              these in them; without, all, if the colony's
#                              own crates or data changed
#        check.sh fast [SCENE...]   no coverage: fmt, clippy, tests
# Env: BASE, what it is changed from (default: where the branch left main).
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 1
FAST=0; [ "$1" = fast ] && { FAST=1; shift; }
LOG=target/check-part.log; : > "$LOG"; bad=0
export BASE=${BASE:-$(git merge-base origin/main HEAD)}
changed=$( { git diff --name-only "$BASE"; git ls-files -o --exclude-standard; } | sort -u)
step() {
  local name=$1 began=$SECONDS; shift
  if "$@" >> "$LOG" 2>&1; then echo "PASS $name ($((SECONDS - began))s)"
  else echo "FAIL $name ($((SECONDS - began))s)"; bad=1; fi
}
has() { grep -qE "$1" <<< "$changed"; }
[ -n "$changed" ] || { echo "nothing changed since main"; exit 0; }
step fmt cargo fmt --all --check
step numbers cargo xtask check-numbers
has '\.rs$|boundaries\.ron|Cargo' && step boundaries cargo xtask check-boundaries
has 'data/art|appearance\.ron|scripts/(art|tileset)' && step art cargo xtask check-art
has '\.rs$|Cargo' && step clippy cargo clippy --workspace --all-targets -- -D warnings
# The packages of the files changed: the nearest Cargo.toml above each.
packages=$(while read -r file; do
  dir=$(dirname "$file")
  while [ "$dir" != . ] && [ ! -e "$dir/Cargo.toml" ]; do dir=$(dirname "$dir"); done
  [ "$dir" != . ] && sed -n 's/^name = "\(.*\)"/\1/p' "$dir/Cargo.toml" | head -1
done <<< "$(grep '\.rs$' <<< "$changed")" | sort -u)
colony=0; has '^packages/games/|^scripts/(worlds|scenes)|^apps/cli/tests/games' && colony=1
# What the colony's data says is told by the wiki, the shell and the phone.
if has '^packages/games/colony/(data|compositions)'; then
  packages=$(printf '%s\nxtask\nantwika-shell\nantwika-web\n' "$packages" | sort -u)
fi
# The apps draw with the shell: a picture too small for it failed in CI alone.
if grep -qE '^antwika-(shell|render-wgpu|gui)$' <<< "$packages"; then
  packages=$(printf '%s\nantwika-desktop\nantwika-web\n' "$packages" | sort -u)
fi
packages=$(grep -v '^antwika-cli$' <<< "$packages" | sed '/^$/d')
[ -z "$DISPLAY$WAYLAND_DISPLAY" ] || export ANTWIKA_DISPLAY_TESTS=1
if [ "$FAST" = 1 ]; then run=(cargo test); else
  cargo llvm-cov clean --workspace > /dev/null 2>&1
  run=(cargo llvm-cov --no-report)
fi
# shellcheck disable=SC2046
[ -z "$packages" ] || step "tests: $(tr '\n' ' ' <<< "$packages")" "${run[@]}" --no-fail-fast $(sed 's/^/-p /' <<< "$packages")
[ "$colony" = 0 ] || step "scenes ${*:-(all)}" "${run[@]}" --no-fail-fast -p antwika-cli --test games -- "$@"
grep -E '^error|FAILED$|signal:' "$LOG" | cut -c1-200 | sort -u | head -30
grep -A4 'panicked at' "$LOG" | cut -c1-240 | head -60
if [ "$FAST" = 0 ] && [ -n "$packages$([ "$colony" = 1 ] && echo colony)" ]; then
  if ! cargo llvm-cov report --lcov --output-path target/cover.lcov >> "$LOG" 2>&1; then
    echo "FAIL coverage report"; bad=1
  else
    python3 -I "$(dirname "$0")/missed.py" target/cover.lcov || bad=1
  fi
fi
[ "$bad" = 0 ] && echo "ALL PASS" || echo "NOT PASSED: $LOG"
exit "$bad"
