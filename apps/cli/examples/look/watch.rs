//! What goes wrong in a colony, seen as it begins (D-543): the plain signs
//! that whole runs were lost to. A run stops at the first of them, minutes
//! in, not at its end.

use super::Look;
use std::collections::{BTreeMap, BTreeSet};

/// The ticks between two looks.
pub const LOOK: u64 = 150;
/// How long a sign must last to be one: standing with somewhere to go; out of
/// water; out of food; over nothing; the most of a colony idle; many on one
/// tile; and all of them miserable.
const STUCK: u64 = 1200;
const DRY: u64 = 450;
const STARVED: u64 = 900;
const HANGING: u64 = 150;
const IDLE: u64 = 1200;
const PILED: u64 = 900;
const MISERABLE: u64 = 1800;
/// How many on one tile are many, and how miserable is miserable.
const MANY: usize = 4;
const LOW: i32 = -400;
/// Till when a colony is being founded, with no bed nor pick to begin with: it
/// is miserable then, whatever is right with it.
const FOUNDED: u64 = 21_600;
/// The note a fall leaves, and how many of them, of one dwarf within so long,
/// are a place it falls from again and again.
const FELL: u32 = 2;
const FALLS: usize = 5;
const WITHIN: u64 = 1800;
/// The note a dwarf's death of old age leaves, which is no fault.
const OLD_AGE: u32 = 23;

/// The signs seen now, each since when; those told; and where each dwarf was.
#[derive(Default)]
pub struct Watch {
    since: BTreeMap<(&'static str, u32), u64>,
    told: BTreeSet<(&'static str, u32)>,
    was: BTreeMap<u32, (i32, i32, i32)>,
    dead: Option<BTreeSet<u32>>,
}

impl Watch {
    /// Looks at the colony at `tick`: a line for each sign that has lasted
    /// too long and was not told of before.
    pub fn look(&mut self, look: &Look, tick: u64) -> Vec<String> {
        let everybody = look.dwarves();
        let (alive, dead): (Vec<u32>, Vec<u32>) =
            everybody.into_iter().partition(|&dwarf| look.alive(dwarf));
        let first = |component: &str, slot: u32, at: usize| {
            let words = look.get(component, slot)?;
            words.get(at).copied()
        };
        let air: BTreeSet<(i32, i32, i32)> = tiles_of(look, "Air");
        let stairs: BTreeSet<(i32, i32, i32)> = look
            .column("Stair")
            .into_iter()
            .filter_map(|(slot, _)| look.tile(slot))
            .collect();
        let mut signs: Vec<(&'static str, u32, u64, String)> = Vec::new();
        let (mut idle, mut awake) = (0, 0);
        let mut on: BTreeMap<(i32, i32, i32), Vec<u32>> = BTreeMap::new();
        for &dwarf in &alive {
            let at = look.walker(dwarf);
            let still = self.was.insert(dwarf, at) == Some(at);
            let asleep = first("Rest", dwarf, 2) == Some(1);
            let works = first("Mind", dwarf, 1) == Some(1);
            let heads = look.get("Destination", dwarf);
            let heads = heads.filter(|to| to.get(2) == Some(&1));
            let name = look.name(dwarf);
            let place = format!("{},{} level {}", at.0, at.1, at.2);
            let mut sign = |seen: bool, kind, lasts, told: String| {
                if seen {
                    signs.push((kind, dwarf, lasts, told));
                }
            };
            let there = heads.map(|to| format!("{},{} level {}", to[0], to[1], to[3]));
            sign(
                still && !asleep && !works && there.is_some(),
                "stuck",
                STUCK,
                format!(
                    "{name} stands at {place}, on the way to {}",
                    there.unwrap_or_default()
                ),
            );
            let empty = |component| first(component, dwarf, 0) == Some(0);
            sign(
                empty("Water"),
                "dry",
                DRY,
                format!("{name} at {place} has no water left"),
            );
            sign(
                empty("Energy"),
                "starved",
                STARVED,
                format!("{name} at {place} has no food left"),
            );
            sign(
                still && air.contains(&at) && !stairs.contains(&at),
                "hanging",
                HANGING,
                format!("{name} hangs in the air at {place}"),
            );
            if !asleep {
                awake += 1;
                idle += usize::from(still && !works);
                if still && !works {
                    on.entry(at).or_default().push(dwarf);
                }
            }
        }
        if awake >= 3 && idle * 10 >= awake * 8 {
            let told = format!("{idle} of the {awake} awake stand idle");
            signs.push(("idle", u32::MAX, IDLE, told));
        }
        for (at, who) in on.into_iter().filter(|(_, who)| who.len() >= MANY) {
            let names: Vec<String> = who.iter().map(|&dwarf| look.name(dwarf)).collect();
            let told = format!(
                "{} stand on one tile, {},{} level {}",
                names.join(", "),
                at.0,
                at.1,
                at.2
            );
            signs.push(("piled", who[0], PILED, told));
        }
        let mut fell: BTreeMap<u32, usize> = BTreeMap::new();
        for (_, note) in look.column("Note") {
            if note[2] == FELL && u64::from(note[5]) + WITHIN > tick {
                *fell.entry(note[0]).or_default() += 1;
            }
        }
        for (dwarf, many) in fell.into_iter().filter(|&(_, many)| many >= FALLS) {
            let (x, y, z) = look.walker(dwarf);
            let told = format!(
                "{} fell {many} times, now at {x},{y} level {z}",
                look.name(dwarf)
            );
            signs.push(("falling", dwarf, 0, told));
        }
        let moods: Vec<i32> = alive
            .iter()
            .filter_map(|&dwarf| first("Mood", dwarf, 0))
            .map(u32::cast_signed)
            .collect();
        let mean = moods.iter().sum::<i32>() / i32::try_from(moods.len().max(1)).unwrap_or(1);
        if mean < LOW && tick >= FOUNDED {
            let told = format!("the colony's mood is {mean} on average");
            signs.push(("miserable", u32::MAX, MISERABLE, told));
        }
        let mut out = Vec::new();
        // One newly dead, but of old age, at once.
        let old: BTreeSet<u32> = look
            .column("Note")
            .into_iter()
            .filter(|(_, note)| note[2] == OLD_AGE)
            .map(|(_, note)| note[0])
            .collect();
        let known = self
            .dead
            .get_or_insert_with(|| dead.iter().copied().collect());
        for &dwarf in &dead {
            if known.insert(dwarf) && !old.contains(&dwarf) {
                let (x, y, z) = look.walker(dwarf);
                out.push(format!("{} died at {x},{y} level {z}", look.name(dwarf)));
            }
        }
        // What is seen no more begins anew the next time.
        let seen: BTreeSet<_> = signs.iter().map(|&(kind, who, ..)| (kind, who)).collect();
        self.since.retain(|key, _| seen.contains(key));
        self.told.retain(|key| seen.contains(key));
        for (kind, who, lasts, told) in signs {
            let since = *self.since.entry((kind, who)).or_insert(tick);
            if tick - since >= lasts && self.told.insert((kind, who)) {
                out.push(format!("{kind}: {told}, since tick {since}"));
            }
        }
        out
    }
}

/// The tiles whose bits are set in `component`'s chunks.
fn tiles_of(look: &Look, component: &str) -> BTreeSet<(i32, i32, i32)> {
    let mut tiles = BTreeSet::new();
    for (_, chunk) in look.column(component) {
        let (cx, cy, z) = (chunk[0] as i32, chunk[1] as i32, chunk[2] as i32);
        for (row, bits) in (0..).zip(&chunk[3..]) {
            let set = (0..16).filter(|bit| bits >> bit & 1 == 1);
            tiles.extend(set.map(|bit| (cx * 16 + bit, cy * 16 + row, z)));
        }
    }
    tiles
}
