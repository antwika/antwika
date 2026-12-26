//! Feelings (D-82, D-100): how each dwarf's mood moves, what it comes to
//! feel for the others, and the shoves of the miserable (D-95). `tasks`
//! decides what each does from the mood and regard `feel` left the tick
//! before; `feel` takes what each saw, heard, was given and did.

use super::*;

/// A dwarf's care counts from none to this, in its temper: one who cares
/// this much minds clutter in full (D-422). Not tuning: the unit a temper
/// is counted in.
pub const MIND_CARE: u32 = 1000;

/// Thousandths, how far apart two tempers' traits are is counted in
/// (D-425). Not tuning: a unit numbers are counted in.
pub const THOUSANDTHS: u64 = 1000;

/// Whether `at` is in the dark (D-427): below the surface, out of the
/// light of every torch of `torchlight`, each where it is and how far it
/// lights.
pub fn dark_at(torchlight: &[(Spot, u32)], (x, y, z): Spot) -> bool {
    z > 0
        && !torchlight
            .iter()
            .any(|&((tx, ty, tz), radius)| tz == z && tx.abs_diff(x).max(ty.abs_diff(y)) <= radius)
}

/// The torches burning (D-427, D-428), of the columns of torches, lights
/// and tiles: where each is, and how far it lights.
pub fn torchlight(
    (torches, lights, tiles): (ColumnRef<'_>, ColumnRef<'_>, ColumnRef<'_>),
) -> Vec<(Spot, u32)> {
    torches
        .slots
        .iter()
        .filter_map(|&torch| {
            let tile = Tile::read(tiles.get(torch)?);
            let light = Light::read(lights.get(torch)?);
            (light.fuel > 0).then_some(((tile.x, tile.y, tile.z), light.radius))
        })
        .collect()
}

antwika_abi::reads! {
    /// The components `feel` reads.
    pub struct FeelReads {
        dwarf: crate::Mind,
        species: crate::Species,
        stows: crate::Stows,
        walker: crate::Walker,
        solid: crate::Solid,
        tile: crate::Tile,
        chunk: crate::Chunk,
        energy: crate::Energy,
        water: crate::Water,
        rest: crate::Rest,
        temper: crate::Temper,
        chatter: crate::Chatter,
        stomach: crate::Stomach,
        attached: crate::Attached,
        mouth: crate::Mouth,
        hand: crate::Hand,
        health: crate::Health,
        vital: crate::Vital,
        heard: crate::Heard,
        deed: crate::Deed,
        kind: crate::Kind,
        stack: crate::Stack,
        recall: crate::Recall,
        edible: crate::Edible,
        digs: crate::Digs,
        note: crate::Note,
        cheer: crate::Cheer,
        decor: crate::Decor,
        pastime: crate::Pastime,
        nature: crate::Nature,
        garb: crate::Garb,
        sole: crate::Sole,
        film: crate::Film,
        pool: crate::Pool,
        drink: crate::Drink,
        mark: crate::Mark,
        bed: crate::Bed,
        door: crate::Door,
        wall: crate::Wall,
        recipe: crate::Recipe,
        owner: crate::Owner,
        natures: crate::Natures,
        wound: crate::Wound,
        torch: crate::Torch,
        light: crate::Light,
        crafting: crate::Crafting,
        blood: crate::Blood,
        account: crate::Account,
    }
}

antwika_abi::writes! {
    /// The components `feel` writes.
    pub struct FeelWrites {
        mood: crate::Mood,
        regard: crate::Regard,
        shove: crate::Shove,
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

/// What a dwarf comes to feel in a tick: its mood, the changes in what
/// it feels for others, what it notes, and whom it shoves.
pub struct Felt {
    pub mood: Mood,
    pub warms: Vec<((u32, u32), i32)>,
    pub noted: Vec<Note>,
    pub shove: Option<(u32, Shove)>,
    /// Its stomach, and the harm nature's food and water did it (D-340).
    pub upset: Option<(u32, u32)>,
    /// The part of another it struck, and the harm (D-423).
    pub blow: Option<(u32, u32)>,
    /// A thing it broke (D-423).
    pub broke: Option<u32>,
}

/// How regards are kept (D-101): the ticks one takes to fade a point
/// back toward nothing, the most a dwarf holds, each unlimited at 0, and
/// the tick.
#[derive(Clone, Copy)]
pub struct Keeping {
    pub fade: u64,
    pub most: usize,
    pub tick: u64,
    /// The warmth past which one is a friend, and the cold past which one
    /// hates another, each noted as it is crossed (D-424).
    pub friend: i32,
    pub hate: i32,
}

/// What each feels for each other, by who feels it (D-455): each one's
/// regards in a row of a table, in order of whom they are for, the row
/// found at once and searched by halves. Before, a map of every regard
/// in the colony was built each tick, an entry at a time.
#[derive(Debug, Default, Clone)]
pub struct Bonds {
    /// Where each one's regards begin in `rows`; one more than the slots.
    starts: Vec<u32>,
    /// Whom each regard is for, its slot and its warmth.
    rows: Vec<(u32, u32, i32)>,
}

impl Bonds {
    /// The regards `(slot, who, whom, warmth)`, in slot order; of two of
    /// one for another, the later counts.
    pub fn of(regards: &[(u32, u32, u32, i32)]) -> Self {
        let at = |slot: u32| usize::try_from(slot).unwrap_or(usize::MAX);
        let size = regards
            .iter()
            .map(|&(_, who, ..)| at(who).saturating_add(1))
            .max()
            .unwrap_or(0);
        let mut counts = vec![0_u32; size.saturating_add(1)];
        for &(_, who, ..) in regards {
            counts[at(who).saturating_add(1)] = counts[at(who).saturating_add(1)].saturating_add(1);
        }
        for who in 1..counts.len() {
            counts[who] = counts[who].saturating_add(counts[who.saturating_sub(1)]);
        }
        let mut next = counts.clone();
        let mut filed = vec![(0_u32, 0_u32, 0_i32); regards.len()];
        for &(slot, who, whom, warmth) in regards {
            filed[at(next[at(who)])] = (whom, slot, warmth);
            next[at(who)] = next[at(who)].saturating_add(1);
        }
        // Each row in order of whom, the last of two for one kept.
        let mut starts = Vec::with_capacity(counts.len());
        let mut rows: Vec<(u32, u32, i32)> = Vec::with_capacity(filed.len());
        for ends in counts.windows(2) {
            starts.push(u32::try_from(rows.len()).unwrap_or(u32::MAX));
            let row = &mut filed[at(ends[0])..at(ends[1])];
            row.sort_by_key(|&(whom, ..)| whom);
            for (place, &regard) in row.iter().enumerate() {
                let last = row
                    .get(place.saturating_add(1))
                    .is_none_or(|next| next.0 != regard.0);
                rows.extend(last.then_some(regard));
            }
        }
        starts.push(u32::try_from(rows.len()).unwrap_or(u32::MAX));
        Self { starts, rows }
    }

    /// The regards of `who`: whom each is for, its slot and its warmth,
    /// in order of whom.
    pub fn held(&self, who: u32) -> &[(u32, u32, i32)] {
        let at = usize::try_from(who).unwrap_or(usize::MAX);
        let ends = self
            .starts
            .get(at)
            .zip(self.starts.get(at.saturating_add(1)));
        ends.and_then(|(&from, &to)| {
            self.rows
                .get(usize::try_from(from).ok()?..usize::try_from(to).ok()?)
        })
        .unwrap_or(&[])
    }

    /// The regard of `who` for `whom`: its slot and its warmth.
    pub fn get(&self, who: u32, whom: u32) -> Option<(u32, i32)> {
        let held = self.held(who);
        let at = held
            .binary_search_by_key(&whom, |&(other, ..)| other)
            .ok()?;
        held.get(at).map(|&(_, slot, warmth)| (slot, warmth))
    }
}

/// The changes of warmth `(who, whom)`, each pair once, in order, its
/// changes added up in the order they came (D-455): sorted and summed,
/// where a map took each change as it came, an entry at a time.
pub fn summed(mut changes: Vec<((u32, u32), i32)>) -> Vec<((u32, u32), i32)> {
    changes.sort_by_key(|&(key, _)| key);
    let mut sums: Vec<((u32, u32), i32)> = Vec::with_capacity(changes.len());
    for (key, change) in changes {
        match sums.last_mut().filter(|last| last.0 == key) {
            Some(last) => last.1 = last.1.saturating_add(change),
            None => sums.push((key, change)),
        }
    }
    sums
}

/// How many of the `new` regards, strongest first, are among the `most`
/// strongest of them and those `held`, strongest first: a held one comes
/// before a new one as strong (D-455).
pub fn kept_of_new(held: &[u32], new: &[(std::cmp::Reverse<u32>, u32, i32)], most: usize) -> usize {
    let (mut from_held, mut from_new) = (0_usize, 0_usize);
    while from_held.saturating_add(from_new) < most {
        let stronger = match (held.get(from_held), new.get(from_new)) {
            (Some(&held), Some(new)) => new.0.0 > held,
            (None, Some(_)) => true,
            (_, None) => break,
        };
        if stronger {
            from_new = from_new.saturating_add(1);
        } else {
            from_held = from_held.saturating_add(1);
        }
    }
    from_new
}

/// What each now feels for each other: an old regard warmer or colder,
/// written in place, or, for a first time, a new one spawned. Then
/// regards fade, those faded to nothing are forgotten, and a dwarf
/// holding more than its most forgets the weakest.
pub fn regard(
    warming: &[((u32, u32), i32)],
    bonds: &Bonds,
    regards: &mut WriteColumn<'_>,
    thing: impl Fn(u32) -> Entity,
    keeping: Keeping,
) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    // The first regards of each, the strongest first, no more than it
    // holds: those past it would be forgotten as soon as made (D-135).
    let mut first: BTreeMap<u32, Vec<(std::cmp::Reverse<u32>, u32, i32)>> = BTreeMap::new();
    for &((who, whom), change) in warming {
        match bonds.get(who, whom) {
            Some((slot, held)) => value_mut(regards, slot).into_iter().for_each(|words| {
                let mut regard = Regard::read(words);
                regard.warmth = mind::warmed(held, change);
                // A friend made, or one come to be hated, noted (D-424).
                let when = u32::try_from(keeping.tick & u64::from(u32::MAX)).unwrap_or(0);
                let crossed = if held < keeping.friend && regard.warmth >= keeping.friend {
                    Some(chronicle::BEFRIENDED)
                } else if held > keeping.hate && regard.warmth <= keeping.hate {
                    Some(chronicle::HATED)
                } else {
                    None
                };
                if let Some(what) = crossed {
                    commands.push(PluginCommand::Spawn(vec![(
                        FeelWrites::note,
                        note(thing(who), what, thing(whom), when, 0).to_words(),
                    )]));
                }
                regard.write(words);
            }),
            None => {
                let warmth = mind::warmed(0, change);
                first.entry(who).or_default().push((
                    std::cmp::Reverse(warmth.unsigned_abs()),
                    whom,
                    warmth,
                ));
            }
        }
    }
    for (who, mut new) in first {
        if keeping.most > 0 {
            new.sort_unstable();
            // Nor one that the regards it holds would crowd out (D-455): of
            // those it holds and the new, the strongest are kept, one held
            // before a new one as strong. A dwarf holding its most among
            // strangers made a regard for each it heard, and forgot it
            // the tick after, tick after tick.
            let mut held: Vec<u32> = bonds
                .held(who)
                .iter()
                .map(|&(.., warmth)| warmth.unsigned_abs())
                .collect();
            held.sort_unstable_by(|a, b| b.cmp(a));
            new.truncate(kept_of_new(&held, &new, keeping.most));
        }
        commands.extend(new.into_iter().map(|(_, whom, warmth)| {
            PluginCommand::Spawn(vec![(
                FeelWrites::regard,
                Regard {
                    who: thing(who),
                    whom: thing(whom),
                    warmth,
                }
                .to_words(),
            )])
        }));
    }
    let fading = keeping.fade > 0 && keeping.tick.is_multiple_of(keeping.fade);
    if fading {
        for (slot, words) in regards.entries() {
            let mut regard = Regard::read(words);
            regard.warmth = regard.warmth.saturating_sub(regard.warmth.signum());
            regard.write(words);
            if regard.warmth == 0 {
                commands.push(PluginCommand::Despawn(thing(slot)));
            }
        }
    }
    // Only one holding more than its most is looked at closer (D-455):
    // the regards counted by who holds them, where before each was filed
    // under its holder every tick.
    let by_holder = common_components::grouped::Grouped::by(regards.values, Regard::WORDS, |row| {
        Regard::read(row).who.slot
    });
    for (_, rows) in by_holder.over(keeping.most).filter(|_| keeping.most > 0) {
        let mut kept: Vec<(u32, u32)> = rows
            .iter()
            .filter_map(|&row| {
                let at = usize::try_from(row).ok()?;
                let from = at.checked_mul(Regard::WORDS)?;
                let words = regards.values.get(from..from.checked_add(Regard::WORDS)?)?;
                let warmth = Regard::read(words).warmth;
                // One faded to nothing is forgotten already.
                (!(fading && warmth == 0))
                    .then(|| Some((warmth.unsigned_abs(), *regards.slots.get(at)?)))
                    .flatten()
            })
            .collect();
        kept.sort_unstable();
        let over = kept.len().saturating_sub(keeping.most);
        commands.extend(
            kept.into_iter()
                .take(over)
                .map(|(_, slot)| PluginCommand::Despawn(thing(slot))),
        );
    }
    commands
}
