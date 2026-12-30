
"""The lines this branch changes that no test ran, by the lcov file given; none
of the files `coverage.ron` excuses, nor of tests and examples."""
import os, re, subprocess, sys
git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True).stdout
root = git("rev-parse", "--show-toplevel").strip()
base = os.environ.get("BASE") or git("merge-base", "origin/main", "HEAD").strip()
changed, at = {}, None
for line in git("diff", "-U0", base, "--", "*.rs").splitlines():
    if line.startswith("+++ b/"):
        at = line[6:]
    elif m := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line):
        first, many = int(m[1]), int(m[2] or 1)
        changed.setdefault(at, set()).update(range(first, first + many))
for new in git("ls-files", "-o", "--exclude-standard", "*.rs").split():
    changed[new] = set(range(1, 100000))
excused = re.findall(r'file: "([^"]+)"', open(f"{root}/coverage.ron").read())
changed = {file: lines for file, lines in changed.items() if file not in excused}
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
sys.exit(bool(missed))
