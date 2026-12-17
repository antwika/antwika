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

antwika_abi::reads! {
    /// The components `feel` reads.
    pub struct FeelReads {
        dwarf: crate::Mind,
        species: crate::Species,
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

/// What each now feels for each other: an old regard warmer or colder,
/// written in place, or, for a first time, a new one spawned. Then
/// regards fade, those faded to nothing are forgotten, and a dwarf
/// holding more than its most forgets the weakest.
pub fn regard(
    warming: &BTreeMap<(u32, u32), i32>,
    bonds: &BTreeMap<(u32, u32), (u32, i32)>,
    regards: &mut WriteColumn<'_>,
    thing: impl Fn(u32) -> Entity,
    keeping: Keeping,
) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    // The first regards of each, the strongest first, no more than it
    // holds: those past it would be forgotten as soon as made (D-135).
    let mut first: BTreeMap<u32, Vec<(std::cmp::Reverse<u32>, u32, i32)>> = BTreeMap::new();
    for (&(who, whom), &change) in warming {
        match bonds.get(&(who, whom)) {
            Some(&(slot, held)) => value_mut(regards, slot).into_iter().for_each(|words| {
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
            new.truncate(keeping.most);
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
    let mut held: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for (slot, words) in regards.entries() {
        let mut regard = Regard::read(words);
        if fading {
            regard.warmth = regard.warmth.saturating_sub(regard.warmth.signum());
            regard.write(words);
            if regard.warmth == 0 {
                commands.push(PluginCommand::Despawn(thing(slot)));
                continue;
            }
        }
        held.entry(regard.who.slot)
            .or_default()
            .push((regard.warmth.unsigned_abs(), slot));
    }
    for mut kept in held.into_values().filter(|_| keeping.most > 0) {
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
