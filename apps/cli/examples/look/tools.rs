//! Tools to develop with (D-530): a snapshot played on under changed
//! schemas, minds and content; a field changed by hand; one dwarf followed.

use super::{Look, Words};
use antwika_domain::command::Command;
use antwika_domain::schema::FieldKind;
use antwika_domain::storage::SparseSet;
use antwika_domain::world::World;
use std::collections::BTreeMap;

/// The components each entity of a mind has one of: all of them replaced.
const MINDS: [&str; 5] = ["Rule", "Habit", "Branch", "Op", "Sense"];
/// Those each entity of the content has one of, each matched by its number.
const CONTENT: [&str; 3] = ["Kind", "Recipe", "Blueprint"];

/// `old` with the schemas, the systems, the minds and the content of
/// `fresh`, a world just composed: columns move over by name, field by
/// field, a new one empty; and what was done, told.
pub fn graft(old: &World, fresh: &World) -> Result<(World, String), String> {
    let mut changed = Vec::new();
    let mut sets = Vec::new();
    for schema in fresh.schemas() {
        let had = old
            .component_id(&schema.name)
            .and_then(|id| Some((&old.schemas()[id as usize], old.set(id)?)));
        let Some((was, set)) = had else {
            changed.push(format!("+{}", schema.name));
            sets.push(SparseSet::new(schema.words()));
            continue;
        };
        if was == schema {
            sets.push(set.clone());
            continue;
        }
        changed.push(format!("~{}", schema.name));
        let mut values = Vec::new();
        for words in set.values().chunks(was.words().max(1) as usize) {
            for field in &schema.fields {
                let width = field.kind.words() as usize;
                let from = was
                    .field(&field.name)
                    .filter(|(_, had)| had.words() as usize == width)
                    .map(|(at, _)| at as usize);
                match from {
                    Some(at) => values.extend_from_slice(&words[at..at + width]),
                    None if field.kind == FieldKind::Entity => values.extend([u32::MAX, 0]),
                    None => values.extend(std::iter::repeat_n(0, width)),
                }
            }
        }
        let set = SparseSet::from_parts(schema.words(), set.slots().to_vec(), values);
        sets.push(set.map_err(|error| format!("{}: {error:?}", schema.name))?);
    }
    let mut world = World::from_parts(
        old.tick(),
        old.seed(),
        fresh.schemas().to_vec(),
        old.entities().clone(),
        sets,
        fresh.systems().to_vec(),
        Vec::new(),
    )
    .map_err(|error| format!("{error:?}"))?;
    let of = |world: &World, name: &str| -> Vec<(u32, Vec<u32>)> {
        let set = world.component_id(name).and_then(|id| world.set(id));
        set.map_or(Vec::new(), |set| {
            let slots = set.slots().iter().copied();
            slots
                .map(|slot| (slot, set.get(slot).unwrap_or_default().to_vec()))
                .collect()
        })
    };
    let parts = |slot: u32| -> Vec<(u32, Vec<u32>)> {
        (0..)
            .zip(fresh.sets())
            .filter_map(|(id, set)| Some((id, set.get(slot)?.to_vec())))
            .collect()
    };
    let mut commands = Vec::new();
    for name in MINDS {
        let gone = of(&world, name).into_iter();
        commands.extend(
            gone.filter_map(|(slot, _)| world.entities().entity_at(slot))
                .map(Command::Despawn),
        );
        let new = of(fresh, name).into_iter();
        commands.extend(new.map(|(slot, _)| Command::Spawn(parts(slot))));
    }
    let mut added = 0;
    for name in CONTENT {
        let there = of(&world, name);
        for (slot, words) in of(fresh, name) {
            let same = there.iter().find(|(_, had)| had[0] == words[0]);
            match same.and_then(|&(at, _)| world.entities().entity_at(at)) {
                Some(entity) => {
                    commands.extend(parts(slot).into_iter().map(|(component, value)| {
                        Command::Insert {
                            entity,
                            component,
                            value,
                        }
                    }))
                }
                None => {
                    added += 1;
                    commands.push(Command::Spawn(parts(slot)));
                }
            }
        }
    }
    world.apply(commands);
    let changed = if changed.is_empty() {
        "no schema changed".to_string()
    } else {
        changed.join(" ")
    };
    Ok((world, format!("{changed}; minds anew; {added} new content")))
}

/// The slot `who` names: a dwarf by its name, or any entity by its slot.
fn slot_of(look: &Look, who: &str) -> Option<u32> {
    who.trim_start_matches('#').parse().ok().or_else(|| {
        let mut dwarves = look.dwarves().into_iter();
        dwarves.find(|&d| look.name(d).eq_ignore_ascii_case(who))
    })
}

/// `poke WHO COMPONENT FIELD VALUE`: a field set by hand, the component
/// given to it, all else none, if it has none; `poke WHO COMPONENT -` takes
/// the component from it.
pub fn poke(world: &mut World, words: &Words, args: &[&str]) -> String {
    let [who, component, rest @ ..] = args else {
        return "poke WHO COMPONENT FIELD VALUE | poke WHO COMPONENT -\n".to_string();
    };
    let look = Look { world, words };
    let entity = slot_of(&look, who).and_then(|slot| world.entities().entity_at(slot));
    let (Some(entity), Some(id)) = (entity, world.component_id(component)) else {
        return format!("no {who}, or no component {component}\n");
    };
    let schema = &world.schemas()[id as usize];
    let command = match rest {
        ["-"] => Command::Remove {
            entity,
            component: id,
        },
        [] => Command::Insert {
            entity,
            component: id,
            value: vec![0; schema.words() as usize],
        },
        [field, value, ..] => {
            let Some((at, _)) = schema.field(field) else {
                return format!("{component} has no field {field}\n");
            };
            let value = match *value {
                "true" => 1,
                "false" => 0,
                value => match value.parse::<i64>() {
                    Ok(value) => value as u32,
                    Err(_) => return format!("{value} is no number\n"),
                },
            };
            let had = world.set(id).and_then(|set| set.get(entity.slot));
            let mut words = had.map_or(vec![0; schema.words() as usize], <[u32]>::to_vec);
            words[at as usize] = value;
            Command::Insert {
                entity,
                component: id,
                value: words,
            }
        }
        [_] => return "a field needs a value\n".to_string(),
    };
    world.apply(vec![command]);
    let look = Look { world, words };
    match look.get(component, entity.slot) {
        Some(now) => format!("  {component} #{}: {now:?}\n", entity.slot),
        None => format!("  #{} has no {component}\n", entity.slot),
    }
}

/// `kill WHO`: a part it cannot live without broken (D-543).
pub fn kill(world: &mut World, words: &Words, who: &str) -> String {
    let look = Look { world, words };
    let Some(slot) = slot_of(&look, who) else {
        return format!("no {who}\n");
    };
    let mut parts = look.parts(slot).into_iter();
    let vital = parts.find(|&part| look.get("Vital", part).is_some());
    vital.map_or(format!("nothing vital on {who}\n"), |part| {
        poke(world, words, &[&part.to_string(), "Health", "amount", "0"])
    })
}

/// What the dwarf `who` is at this tick, in a line, but where it is: told
/// by `follow` each time it changes.
pub fn at_what(look: &Look, who: &str) -> Option<(String, String)> {
    let slot = slot_of(look, who)?;
    let mind = look.get("Mind", slot)?;
    let (x, y, z) = look.walker(slot);
    let thought = look.get("Thought", slot).unwrap_or_default();
    let hands: Vec<String> = look
        .parts(slot)
        .into_iter()
        .filter(|&part| look.get("Hand", part).is_some())
        .map(|hand| {
            let parts = look.column("Attached").into_iter();
            let held: Vec<String> = parts
                .filter(|(_, link)| link[0] == hand && link[2] == 2)
                .map(|(thing, _)| look.thing(thing))
                .collect();
            let grip = look.get("Grip", hand).unwrap_or_default();
            format!(
                "{}{}",
                held.first().map_or("nothing", String::as_str),
                match grip.as_slice() {
                    [0, ..] | [] => String::new(),
                    [act, item, _, into, ..] => format!(" (act {act} on #{item} into #{into})"),
                    _ => String::new(),
                }
            )
        })
        .collect();
    let doing = format!(
        "{}{} | habit {} rule {} | aid #{} | {}",
        if look.alive(slot) {
            Words::of(&look.words.doing, mind[0])
        } else {
            "dead".to_string()
        },
        if mind[1] == 1 { ", at it" } else { "" },
        thought.first().copied().unwrap_or(0).cast_signed(),
        thought.get(1).copied().unwrap_or(0).cast_signed(),
        mind[4].cast_signed(),
        hands.join(" / ")
    );
    Some((doing, format!("{x},{y} L{z}")))
}

/// How often dwarves are on one tile (D-651): of all ticks, those in which two
/// or more living ones are, awake; all of them standing, or one on its way; and
/// what those who stood so were at.
#[derive(Default)]
pub struct Stacks {
    ticks: u64,
    shared: u64,
    standing: u64,
    walking: u64,
    dwarves: u64,
    stood_on: u64,
    walked_on: u64,
    at: BTreeMap<String, u64>,
    tiles: BTreeMap<(i32, i32, i32), u64>,
    /// The steps made aside, those of them back to the tile the last was from,
    /// and of each dwarf that tile.
    asides: u64,
    back: u64,
    from: BTreeMap<u32, (i32, i32, i32)>,
}

impl Stacks {
    pub fn look(&mut self, look: &Look) {
        let mut on: BTreeMap<(i32, i32, i32), Vec<(u32, bool)>> = BTreeMap::new();
        for dwarf in look.dwarves().into_iter().filter(|&d| look.alive(d)) {
            if look.get("Rest", dwarf).is_some_and(|rest| rest[2] == 1) {
                continue;
            }
            self.dwarves += 1;
            let to = look.get("Destination", dwarf).unwrap_or_default();
            if let [x, y, 0, z, _, 1] = to[..] {
                let to = (x as i32, y as i32, z as i32);
                let at = look.walker(dwarf);
                if to != at {
                    self.asides += 1;
                    self.back += u64::from(self.from.insert(dwarf, at) == Some(to));
                }
            }
            // Mid-step, or with one just taken.
            let walks = look
                .get("Walker", dwarf)
                .is_some_and(|w| w[3] > 0 || w[7] == 1);
            on.entry(look.walker(dwarf))
                .or_default()
                .push((dwarf, walks));
        }
        self.ticks += 1;
        let (mut still, mut moving) = (false, false);
        for (tile, who) in on.into_iter().filter(|(_, who)| who.len() > 1) {
            let stand: Vec<u32> = who.iter().filter(|it| !it.1).map(|it| it.0).collect();
            if stand.len() > 1 {
                still = true;
                self.stood_on += stand.len() as u64;
                let mut doing: Vec<String> = stand
                    .iter()
                    .filter_map(|&d| look.get("Mind", d))
                    .map(|mind| {
                        let at = if mind[1] == 1 { "" } else { " (not at it)" };
                        format!("{}{at}", Words::of(&look.words.doing, mind[0]))
                    })
                    .collect();
                doing.sort();
                *self.at.entry(doing.join(" + ")).or_default() += 1;
                *self.tiles.entry(tile).or_default() += 1;
            } else {
                moving = true;
                self.walked_on += who.len() as u64;
            }
        }
        self.shared += u64::from(still || moving);
        self.standing += u64::from(still);
        self.walking += u64::from(moving);
    }

    pub fn told(&self) -> String {
        let share = |part: u64, of: u64| part as f64 * 100.0 / of.max(1) as f64;
        let mut out = format!(
            "of {} ticks, two or more on a tile in {:.1}%: standing {:.1}%, one walking {:.1}%\n\
             of each dwarf's time awake: {:.2}% standing on a tile with another standing, \
             {:.2}% passing\n",
            self.ticks,
            share(self.shared, self.ticks),
            share(self.standing, self.ticks),
            share(self.walking, self.ticks),
            share(self.stood_on, self.dwarves),
            share(self.walked_on, self.dwarves),
        );
        out.push_str(&format!(
            "{} steps aside, {} of them back to where the last was from\n",
            self.asides, self.back
        ));
        let mut most: Vec<_> = self.at.iter().collect();
        most.sort_by_key(|&(_, count)| std::cmp::Reverse(*count));
        for (doing, count) in most.into_iter().take(16) {
            out.push_str(&format!("  {count:>6} {doing}\n"));
        }
        let mut most: Vec<_> = self.tiles.iter().collect();
        most.sort_by_key(|&(_, count)| std::cmp::Reverse(*count));
        for ((x, y, z), count) in most.into_iter().take(6) {
            out.push_str(&format!("  {count:>6} at {x},{y} level {z}\n"));
        }
        out
    }
}
