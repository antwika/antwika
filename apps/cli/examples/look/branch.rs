//! One moment played on twice (D-543), as it was and with something changed,
//! side by side: where the two part, and how each fares after. A small change
//! moves all later chance too, so each is played with other luck besides: a
//! difference no larger than luck makes is none.

use super::{Look, Words};
use antwika_domain::world::World;
use antwika_use_cases::tick::run_ticks;
use antwika_use_cases::wiring::Schedule;
use std::collections::BTreeSet;

/// How many times each side is played with other luck.
const LUCKS: u64 = 3;
/// The fewest ticks in which luck has had its say: in fewer all fare nearly
/// alike whatever their luck, and any change looks like more than that.
const TELLS: u64 = 3000;
/// How many dwarves are told of where the two part, at most.
const TOLD: usize = 6;
/// What a note is of that says nothing of how a colony fares: hurt a little,
/// a tile mined.
const COMMON: [u32; 2] = [1, 5];

/// `world` with the seed `seed`.
fn seeded(world: &World, seed: u64) -> World {
    World::from_parts(
        world.tick(),
        seed,
        world.schemas().to_vec(),
        world.entities().clone(),
        world.sets().to_vec(),
        world.systems().to_vec(),
        Vec::new(),
    )
    .expect("the same world")
}

/// How a colony fares: alive, its mean and its lowest mood, and the tiles it
/// has mined.
fn fares(look: &Look) -> [i64; 4] {
    let alive: Vec<u32> = look
        .dwarves()
        .into_iter()
        .filter(|&dwarf| look.alive(dwarf))
        .collect();
    let moods: Vec<i64> = alive
        .iter()
        .filter_map(|&dwarf| look.get("Mood", dwarf))
        .map(|mood| i64::from(mood[0].cast_signed()))
        .collect();
    let many = i64::try_from(alive.len()).unwrap_or(0);
    let mined = look.column("Colony").first().map_or(0, |(_, it)| it[0]);
    [
        many,
        moods.iter().sum::<i64>() / many.max(1),
        moods.iter().copied().min().unwrap_or(0),
        i64::from(mined),
    ]
}

/// What each dwarf is at and where, for telling two worlds apart.
pub fn at_it(look: &Look) -> Vec<(u32, String)> {
    look.dwarves()
        .into_iter()
        .filter(|&dwarf| look.alive(dwarf))
        .map(|dwarf| {
            let (x, y, z) = look.walker(dwarf);
            let task = look.get("Mind", dwarf).map_or(0, |mind| mind[0]);
            let doing = Words::of(&look.words.doing, task);
            (dwarf, format!("{doing} at {x},{y} L{z}"))
        })
        .collect()
}

/// The dwarves not alike in `a` and `b`, a line each.
pub fn apart(a: &Look, b: &Look) -> Vec<(u32, String)> {
    let (one, other) = (at_it(a), at_it(b));
    let mut slots: Vec<u32> = one.iter().chain(&other).map(|&(slot, _)| slot).collect();
    slots.sort_unstable();
    slots.dedup();
    let of = |all: &[(u32, String)], slot| {
        let found = all.iter().find(|&&(at, _)| at == slot);
        found.map_or("not there".to_string(), |(_, told)| told.clone())
    };
    slots
        .into_iter()
        .map(|slot| (slot, of(&one, slot), of(&other, slot)))
        .filter(|(_, one, other)| one != other)
        .map(|(slot, one, other)| (slot, format!("{}: {one} | {other}", a.name(slot))))
        .collect()
}

/// What has happened by the notes of `look` since `from`: to whom, and what.
fn happened(look: &Look, from: u64) -> BTreeSet<(String, u32)> {
    look.column("Note")
        .into_iter()
        .filter(|(_, note)| u64::from(note[5]) >= from && !COMMON.contains(&note[2]))
        .map(|(_, note)| (look.name(note[0]), note[2]))
        .collect()
}

/// A world and the systems it is played by.
pub type Side<'a> = (&'a World, &'a Schedule);

/// `a` and `b` played on `ticks`, and what became of them.
pub fn compare(a: Side, b: Side, ticks: u64, words: &Words, whats: &[String]) -> String {
    let from = a.0.tick();
    let (mut one, mut other) = (a.0.clone(), b.0.clone());
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut out = String::from("where they part, as it was | changed:\n");
    // Close at first, tick by tick, till enough of them are told of.
    let mut left = ticks;
    while left > 0 {
        let run = if seen.len() < TOLD { 1 } else { left };
        one = run_ticks(one, a.1, None, run).expect("it runs");
        other = run_ticks(other, b.1, None, run).expect("the change runs");
        left -= run;
        for (slot, told) in apart(&Look::of(&one, words), &Look::of(&other, words)) {
            if seen.len() < TOLD && seen.insert(slot) {
                out.push_str(&format!("  tick {}: {told}\n", one.tick()));
            }
        }
    }
    if seen.is_empty() {
        out.push_str("  nowhere: every dwarf does the same all the while\n");
    }
    let (before, after) = (
        happened(&Look::of(&one, words), from),
        happened(&Look::of(&other, words), from),
    );
    let what = |&(ref who, what): &(String, u32)| {
        let told = whats.get(what as usize).cloned();
        format!("{who} {}", told.unwrap_or_else(|| format!("note {what}")))
    };
    for (label, only) in [
        ("only as it was", before.difference(&after)),
        ("only changed", after.difference(&before)),
    ] {
        let told: Vec<String> = only.map(what).take(8).collect();
        if !told.is_empty() {
            out.push_str(&format!("{label}: {}\n", told.join("; ")));
        }
    }
    // Each with other luck too, all at once.
    let lucky = |side: Side<'_>| -> Vec<[i64; 4]> {
        std::thread::scope(|scope| {
            let runs: Vec<_> = (1..=LUCKS)
                .map(|luck| {
                    let world = seeded(side.0, side.0.seed().wrapping_add(luck * 7919));
                    scope.spawn(move || {
                        let world = run_ticks(world, side.1, None, ticks).expect("it runs");
                        fares(&Look::of(&world, words))
                    })
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        })
    };
    let mut sides = [lucky(a), lucky(b)];
    sides[0].insert(0, fares(&Look::of(&one, words)));
    sides[1].insert(0, fares(&Look::of(&other, words)));
    out.push_str(&format!(
        "after {ticks} ticks, the mean of {} and their least to most:\n",
        LUCKS + 1
    ));
    let names = ["alive", "mean mood", "lowest mood", "tiles mined"];
    for (at, name) in names.into_iter().enumerate() {
        let [one, other] = [0, 1].map(|side: usize| {
            let values: Vec<i64> = sides[side].iter().map(|run| run[at]).collect();
            let mean = values.iter().sum::<i64>() / i64::try_from(values.len()).unwrap_or(1);
            let least = values.iter().copied().min().unwrap_or(0);
            (mean, least, values.into_iter().max().unwrap_or(0))
        });
        // More than luck: the two do not overlap.
        let more = ticks >= TELLS && (one.2 < other.1 || other.2 < one.1);
        out.push_str(&format!(
            "  {name:<12} {:>6} ({} to {}) | {:>6} ({} to {}){}\n",
            one.0,
            one.1,
            one.2,
            other.0,
            other.1,
            other.2,
            if more { "  <- more than luck" } else { "" }
        ));
    }
    if ticks < TELLS {
        out.push_str(&format!(
            "too short to tell an effect from luck: {TELLS} ticks or more\n"
        ));
    }
    out
}
