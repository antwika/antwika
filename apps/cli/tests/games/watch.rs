//! The colony's black box (D-153): one run of the colony that keeps, for
//! each dwarf, the last of what it did, needed and carried, and prints it
//! the moment the dwarf dies, so that one run tells why each died; and,
//! at the end, what the colony has, built and does. It can save the world
//! at a tick and start from a saved one, to look again at the time that
//! matters without playing up to it. Run it on purpose:
//!
//! `cargo test --release -p antwika-cli --test games watch -- --ignored --nocapture`
//!
//! with `TICKS`, how long, an hour being 216,000; and, each optional:
//! `SEEDS`, the seeds to play side by side, `1,2,3` say (default 1);
//! `EVERY`, the ticks between records (default 60); `KEEP`, how many
//! records it keeps of each dwarf (default 30); `SAVE_AT`, ticks to save
//! the world at, `60000,90000` say, each to `$WATCH_DIR/seed-{seed}-{tick}.world`;
//! `FROM`, a saved world to start from instead.

use super::*;
use antwika_domain::snapshot::{decode, encode};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The names in a list of a RON file, in order: each `(name: "…"` from
/// the line with `start` on to the one with `end`.
fn names(path: &str, start: &str, end: &str) -> Vec<String> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    text.lines()
        .skip_while(|line| !line.contains(start))
        .take_while(|line| !line.contains(end))
        .filter_map(|line| {
            let at = line.find("(name: \"")? + 8;
            Some(line[at..].split('"').next()?.to_string())
        })
        .collect()
}

/// The names the black box prints things by.
struct Names {
    kinds: Vec<String>,
    rules: Vec<String>,
    habits: Vec<String>,
    tasks: Vec<String>,
    roles: Vec<String>,
    workshops: Vec<String>,
}

impl Names {
    fn load() -> Self {
        let content = "../../packages/games/colony/data/content";
        let minds = "../../packages/games/colony/data/minds/dwarf.ron";
        Self {
            kinds: names(&format!("{content}/kinds.ron"), "kinds: [", "\n)"),
            rules: names(minds, "rules: [", "habits: ["),
            habits: names(minds, "habits: [", "\n)"),
            tasks: words("tasks"),
            roles: words("roles"),
            workshops: names(&format!("{content}/workshops.ron"), "workshops: [", "\n)"),
        }
    }

    fn of(list: &[String], at: u32) -> &str {
        list.get(at as usize).map_or("-", String::as_str)
    }
}

/// The colony's world and schedule with the seed `seed`.
fn seeded_colony(seed: u64) -> (World, antwika_use_cases::wiring::Schedule) {
    let path = "games/colony/compositions/colony.ron";
    let composition = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/games/colony/compositions/colony.ron"),
    )
    .unwrap()
    .replacen("seed: 1,", &format!("seed: {seed},"), 1);
    let data = data().with(path, composition.as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    (instance.world, instance.schedule)
}

/// A world's columns, by name, read once a record.
struct Look {
    columns: BTreeMap<&'static str, BTreeMap<u32, Vec<u32>>>,
}

impl Look {
    const COMPONENTS: [&'static str; 21] = [
        "Mind",
        "Energy",
        "Water",
        "Walker",
        "Destination",
        "Thought",
        "Role",
        "Attached",
        "Stack",
        "Kind",
        "Grip",
        "Health",
        "Vital",
        "Workshop",
        "Tree",
        "Calling",
        "Recall",
        "Tile",
        "Edible",
        "Earth",
        "Pool",
    ];

    fn of(world: &World) -> Self {
        Self {
            columns: Self::COMPONENTS
                .iter()
                .map(|&name| (name, values(world, name).into_iter().collect()))
                .collect(),
        }
    }

    fn get(&self, component: &str, slot: u32) -> Option<&Vec<u32>> {
        self.columns.get(component)?.get(&slot)
    }

    fn all(&self, component: &str) -> &BTreeMap<u32, Vec<u32>> {
        &self.columns[component]
    }

    /// The body `slot` is part of or carried by, at the root of what it
    /// is attached to.
    fn root(&self, mut slot: u32) -> u32 {
        for _ in 0..12 {
            match self.get("Attached", slot) {
                Some(link) if !(link[0] == 0 && link[2] == 0) && link[0] != slot => slot = link[0],
                _ => break,
            }
        }
        slot
    }

    /// The dwarves dead: those with a vital part broken.
    fn dead(&self) -> BTreeSet<u32> {
        self.all("Vital")
            .keys()
            .filter(|&&part| {
                self.get("Health", part)
                    .is_some_and(|health| health[0] == 0)
            })
            .map(|&part| self.root(part))
            .collect()
    }
}

/// One line of a dwarf's record.
fn record(look: &Look, names: &Names, dwarf: u32, tick: u64) -> String {
    let get = |component: &str| look.get(component, dwarf).cloned().unwrap_or_default();
    let (task, energy, water) = (get("Mind"), get("Energy"), get("Water"));
    let (walker, target, thought) = (get("Walker"), get("Destination"), get("Thought"));
    let weights: BTreeMap<u32, u32> = look
        .all("Kind")
        .values()
        .map(|kind| (kind[0], kind[1]))
        .collect();
    let mut grams = 0;
    let mut carried: BTreeMap<String, u32> = BTreeMap::new();
    for (&thing, stack) in look.all("Stack") {
        if thing != dwarf && look.root(thing) == dwarf {
            grams += weights.get(&stack[0]).copied().unwrap_or(0) * stack[1];
            *carried
                .entry(Names::of(&names.kinds, stack[0]).to_string())
                .or_default() += stack[1];
        }
    }
    let gripping: Vec<String> = look
        .all("Grip")
        .iter()
        .filter(|(part, grip)| grip[0] != 0 && look.root(**part) == dwarf)
        .map(|(_, grip)| {
            let what = look
                .get("Stack", grip[1])
                .map_or("?", |stack| Names::of(&names.kinds, stack[0]));
            format!(
                "{} {what}",
                ["", "take", "put"].get(grip[0] as usize).unwrap_or(&"?")
            )
        })
        .collect();
    let at = |x: u32, y: u32, z: u32| format!("({},{},{})", x as i32, y as i32, z as i32);
    // Food: a thing with energy of its own, ripe at half of it.
    // Food: a thing of a kind that is edible, ripe at half its energy.
    let edible: BTreeSet<u32> = look
        .all("Kind")
        .iter()
        .filter(|(slot, _)| look.get("Edible", **slot).is_some())
        .map(|(_, kind)| kind[0])
        .collect();
    let ripe = |thing: u32| {
        let kind = look.get("Stack", thing)?[0];
        let energy = look.get("Energy", thing)?;
        edible
            .contains(&kind)
            .then_some(energy[0] * 2 >= energy[1] && energy[1] > 0)
    };
    let known: Vec<bool> = look
        .all("Recall")
        .values()
        .filter(|memory| memory[0] == dwarf && memory[11] == 0)
        .filter(|memory| look.get("Stack", memory[2]).is_some())
        .filter_map(|memory| ripe(memory[2]))
        .collect();
    let lying: Vec<bool> = look
        .all("Stack")
        .keys()
        .filter(|&&thing| look.root(thing) == thing)
        .filter(|&&thing| {
            look.get("Tile", thing)
                .is_some_and(|tile| tile[2] == walker[6])
        })
        .filter_map(|&thing| ripe(thing))
        .collect();
    format!(
        "{tick:>6} {:<10}{} e{:<5}w{:<5}at {} to {}{} | {} {} > {} {} | {} | knows {} food ({} ripe), {} ripe of {} lie on its level | {:.1}kg {:?}{}",
        Names::of(&names.tasks, task[0]),
        if task[1] == 1 { "*" } else { " " },
        energy[0],
        water[0],
        at(walker[0], walker[1], walker[6]),
        at(target[0], target[1], target[3]),
        if target[2] == 1 { "" } else { " (unset)" },
        Names::of(&names.rules, thought[1]),
        thought[2] as i32,
        Names::of(&names.rules, thought[3]),
        thought[4] as i32,
        Names::of(&names.habits, thought[0]),
        known.len(),
        known.iter().filter(|&&r| r).count(),
        lying.iter().filter(|&&r| r).count(),
        lying.len(),
        f64::from(grams) / 1000.0,
        carried,
        if gripping.is_empty() {
            String::new()
        } else {
            format!(" gripping {gripping:?}")
        },
    )
}

/// What the colony has, built and does at the end.
fn summary(look: &Look, names: &Names, dead: &BTreeSet<u32>) -> String {
    let mut lines = Vec::new();
    let living: Vec<u32> = look
        .all("Mind")
        .keys()
        .copied()
        .filter(|d| !dead.contains(d))
        .collect();
    lines.push(format!(
        "dwarves {} living, {} dead",
        living.len(),
        dead.len()
    ));
    let deepest = living
        .iter()
        .filter_map(|&d| look.get("Walker", d).map(|walker| walker[6] as i32))
        .max();
    lines.push(format!("deepest living dwarf {deepest:?}"));
    let built: Vec<&str> = look
        .all("Workshop")
        .values()
        .map(|w| Names::of(&names.workshops, w[0]))
        .collect();
    lines.push(format!("workshops {built:?}"));
    for &d in &living {
        let held = look.get("Role", d).map_or(0, |role| role[0]);
        let roles: Vec<&str> = (0..32)
            .filter(|bit| held & (1 << bit) != 0)
            .map(|bit| Names::of(&names.roles, bit))
            .collect();
        lines.push(format!("  dwarf {d}: {roles:?}"));
    }
    let callings: Vec<String> = look
        .all("Calling")
        .values()
        .filter(|c| c[1] + c[2] + c[4] > 0)
        .map(|c| {
            format!(
                "{} work {} shops {} time {} jobs {}",
                Names::of(&names.roles, c[0]),
                c[1],
                c[2],
                c[3],
                c[4]
            )
        })
        .collect();
    lines.push(format!("callings {callings:#?}"));
    // Where the colony's energy is (D-79): in the earth, its dwarves,
    // the food on each level, ripe or growing.
    let earth: u32 = look
        .all("Energy")
        .iter()
        .filter(|(slot, _)| look.get("Earth", **slot).is_some())
        .map(|(_, e)| e[0])
        .sum();
    let dwarves: u32 = look
        .all("Mind")
        .keys()
        .filter_map(|d| look.get("Energy", *d))
        .map(|e| e[0])
        .sum();
    let mut food: BTreeMap<i32, (u32, u32)> = BTreeMap::new();
    for (&thing, stack) in look.all("Stack") {
        let (Some(energy), Some(tile)) = (look.get("Energy", thing), look.get("Tile", thing))
        else {
            continue;
        };
        if look.get("Mind", look.root(thing)).is_some() || stack.is_empty() {
            continue;
        }
        let level = food.entry(tile[2] as i32).or_default();
        level.0 += energy[0];
        level.1 += 1;
    }
    lines.push(format!(
        "energy: earth {earth}, dwarves {dwarves}, things by level (energy, count) {food:?}"
    ));
    let earth_water: u32 = look
        .all("Water")
        .iter()
        .filter(|(slot, _)| look.get("Earth", **slot).is_some())
        .map(|(_, w)| w[0])
        .sum();
    let dwarf_water: u32 = look
        .all("Mind")
        .keys()
        .filter_map(|d| look.get("Water", *d))
        .map(|w| w[0])
        .sum();
    let pools: Vec<u32> = look
        .all("Pool")
        .keys()
        .filter(|p| look.get("Tile", **p).is_some_and(|t| t[2] == 0))
        .filter_map(|p| look.get("Water", *p))
        .map(|w| w[0])
        .collect();
    lines.push(format!(
        "water: earth {earth_water}, dwarves {dwarf_water}, surface pools {pools:?}"
    ));
    let trees = look.all("Tree").values().filter(|t| t[0] == 2).count();
    lines.push(format!("trees {} ({trees} grown)", look.all("Tree").len()));
    let mut census: BTreeMap<u32, u32> = BTreeMap::new();
    for stack in look.all("Stack").values() {
        *census.entry(stack[0]).or_default() += stack[1];
    }
    let census: Vec<String> = census
        .into_iter()
        .map(|(kind, count)| format!("{} {count}", Names::of(&names.kinds, kind)))
        .collect();
    lines.push(format!("things {}", census.join(", ")));
    lines.join("\n")
}

/// The colony from `seed`, or from the saved world `from`, for `ticks`,
/// with its black box; what it printed.
fn watch(seed: u64, from: Option<&[u8]>, ticks: u64) -> String {
    let env = |key: &str, default: u64| {
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let (every, keep) = (env("EVERY", 60).max(1), env("KEEP", 30) as usize);
    let save_at: BTreeSet<u64> = std::env::var("SAVE_AT")
        .unwrap_or_default()
        .split(',')
        .filter_map(|tick| tick.trim().parse().ok())
        .collect();
    let dir =
        std::env::var("WATCH_DIR").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    let names = Names::load();
    let (mut world, schedule) = seeded_colony(seed);
    if let Some(bytes) = from {
        world = decode(bytes).unwrap();
    }
    let start = world.tick();
    let mut out = vec![format!("== seed {seed}, from tick {start}")];
    let mut history: BTreeMap<u32, VecDeque<String>> = BTreeMap::new();
    let mut dead = Look::of(&world).dead();
    let mut done = 0;
    while done < ticks {
        let step = every.min(ticks - done);
        world = run(world, &schedule, vec![], step);
        done += step;
        let tick = world.tick();
        if save_at.contains(&tick) {
            let path = format!("{dir}/seed-{seed}-{tick}.world");
            std::fs::write(&path, encode(&world)).unwrap();
            out.push(format!("saved {path}"));
        }
        let look = Look::of(&world);
        for &dwarf in look.all("Mind").keys().filter(|d| !dead.contains(d)) {
            let lines = history.entry(dwarf).or_default();
            lines.push_back(record(&look, &names, dwarf, tick));
            while lines.len() > keep {
                lines.pop_front();
            }
        }
        for dwarf in look.dead().difference(&dead) {
            out.push(format!(
                "-- dwarf {dwarf} died by tick {tick}; its last records:"
            ));
            out.extend(history.remove(dwarf).unwrap_or_default());
        }
        dead = look.dead();
    }
    if std::env::var("ALL").is_ok() {
        for (dwarf, lines) in &history {
            out.push(format!("-- dwarf {dwarf}, living:"));
            out.extend(lines.iter().cloned());
        }
    }
    out.push(summary(&Look::of(&world), &names, &dead));
    // Every word of every component, so that a change meant to change no
    // behaviour can be shown to (D-156).
    let sum = world.sets().iter().fold(0_u64, |sum, set| {
        set.slots()
            .iter()
            .chain(set.values())
            .fold(sum, |sum, &word| {
                sum.wrapping_mul(31).wrapping_add(u64::from(word))
            })
    });
    out.push(format!("checksum {sum:016x} at tick {}", world.tick()));
    out.join("\n")
}

#[test]
#[ignore = "a tool: run it on purpose (see the module)"]
fn watch_the_colony() {
    // Only on purpose: with TICKS set.
    if std::env::var("TICKS").is_err() {
        return;
    }
    let ticks = std::env::var("TICKS")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(216_000);
    let from = std::env::var("FROM")
        .ok()
        .map(|path| std::fs::read(path).unwrap());
    let seeds: Vec<u64> = std::env::var("SEEDS")
        .unwrap_or_else(|_| "1".into())
        .split(',')
        .filter_map(|seed| seed.trim().parse().ok())
        .collect();
    let runs: Vec<_> = seeds
        .into_iter()
        .map(|seed| {
            let from = from.clone();
            std::thread::spawn(move || watch(seed, from.as_deref(), ticks))
        })
        .collect();
    for run in runs {
        eprintln!("{}", run.join().unwrap());
    }
}
