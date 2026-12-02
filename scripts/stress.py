"""A crowded colony, to see how the engine copes with many dwarves.

    python3 scripts/stress.py 200
    cargo run --release -p antwika-cli -- run \\
        --composition packages/games/colony/compositions/stress.ron --ticks 300

writes a copy of the colony's world with as many dwarves as asked, each a
copy of the first with its parts, purse, pick and coins, spread over the
cavern, and a composition that runs it. Neither file is kept in git.
"""

import pathlib
import re
import sys

COLONY = pathlib.Path("packages/games/colony")


def main():
    count = int(sys.argv[1])
    lines = (COLONY / "data/world.ron").read_text().split("\n")
    first = [line for line in lines if re.search(r'id: "(dwarf-0[-"]|purse-0"|pick-0"|coin-0-)', line)]
    spots = [(x, y) for y in range(11, 19) for x in range(15, 25)]
    copies = []
    for k in range(5, count):
        x, y = spots[k % len(spots)]
        for line in first:
            for old, new in [('"dwarf-0', f'"dwarf-{k}'), ('"purse-0"', f'"purse-{k}"'), ('"pick-0"', f'"pick-{k}"'), ('"coin-0-', f'"coin-{k}-'), ("at: (18, 15)", f"at: ({x}, {y})")]:
                line = line.replace(old, new)
            copies.append(line)
    at = next(i for i, line in enumerate(lines) if '(id: "earth"' in line)
    world = "\n".join(lines[:at] + copies + lines[at:])
    composition = (COLONY / "compositions/colony.ron").read_text()
    composition = composition.replace('world: "../data/world.ron"', 'world: "../data/stress-world.ron"')
    assert "stress-world" in composition
    # Made first, so a mistake leaves no half-written files.
    (COLONY / "data/stress-world.ron").write_text(world)
    (COLONY / "compositions/stress.ron").write_text(composition)


if __name__ == "__main__":
    main()
