#!/bin/bash
# Which of the lines this branch changes no test runs, in a minute rather
# than at the end of the full check (D-530). `cover.sh [FILTER...]` runs the
# colony crates' own tests and the scene tests a FILTER names (all of them,
# five minutes, with none), and lists the changed lines nothing ran.
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)" || exit 1
OUT=target/cover.lcov
crates=$(ls packages/games/colony/crates | sed 's/^/-p colony-/')
cargo llvm-cov clean --workspace > /dev/null 2>&1
# shellcheck disable=SC2086
cargo llvm-cov --no-report --ignore-run-fail $crates -p common-systems -p game-colony > target/cover.log 2>&1
cargo llvm-cov --no-report --ignore-run-fail -p antwika-cli --test games -- "$@" >> target/cover.log 2>&1
grep -E '^error\[|FAILED$' target/cover.log | head -20
cargo llvm-cov report --lcov --output-path "$OUT" 2>> target/cover.log
python3 -I - "$OUT" <<'P'
import re, subprocess, sys
git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True).stdout
root = git("rev-parse", "--show-toplevel").strip()
base = git("merge-base", "origin/main", "HEAD").strip()
changed, at = {}, None
for line in git("diff", "-U0", base, "--", "*.rs").splitlines():
    if line.startswith("+++ b/"):
        at = line[6:]
    elif m := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line):
        first, many = int(m[1]), int(m[2] or 1)
        changed.setdefault(at, set()).update(range(first, first + many))
for new in git("ls-files", "-o", "--exclude-standard", "*.rs").split():
    changed[new] = set(range(1, 100000))
missed, at = {}, None
for line in open(sys.argv[1]):
    if line.startswith("SF:"):
        at = line[3:].strip().removeprefix(root + "/")
    elif line.startswith("DA:") and at in changed:
        number, count = line[3:].split(",")[:2]
        if int(count) == 0 and int(number) in changed[at]:
            missed.setdefault(at, []).append(int(number))
for file, lines in sorted(missed.items()):
    runs, start = [], lines[0]
    for a, b in zip(lines, lines[1:] + [None]):
        if b != a + 1:
            runs.append(f"{start}-{a}" if a > start else f"{a}")
            start = b
    print(f"{file}: {', '.join(runs)}")
print("every changed line is run" if not missed else f"{sum(map(len, missed.values()))} lines no test ran")
P
