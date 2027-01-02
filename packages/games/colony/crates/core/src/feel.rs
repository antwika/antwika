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

/// What a body sees of the level it is on: no farther than `range` tiles,
/// corners too, with neither rock nor anything solid between.
pub struct Sight {
    terrain: std::sync::Arc<Terrain>,
    range: u32,
}

impl Sight {
    /// Sight over the ground of `ground`: its chunks, solid things, tiles,
    /// sizes and air; with no chunks, over open ground as wide and high as
    /// `bounds`.
    pub fn new(
        frame: u64,
        (chunks, solids, tiles, sizes, air): (
            ColumnRef<'_>,
            ColumnRef<'_>,
            ColumnRef<'_>,
            ColumnRef<'_>,
            ColumnRef<'_>,
        ),
        bounds: (i32, i32),
        range: u32,
    ) -> Self {
        let terrain = if chunks.slots.is_empty() {
            let open = Terrain::new(chunks, solids.slots, tiles, sizes, &[], Some(bounds));
            std::sync::Arc::new(open)
        } else {
            Terrain::sensed(frame, chunks, solids.slots, tiles, sizes, air)
        };
        Self { terrain, range }
    }

    /// Whether one at `from` sees `to`.
    pub fn sees(&self, from: Spot, to: Spot) -> bool {
        from.2 == to.2
            && from.0.abs_diff(to.0).max(from.1.abs_diff(to.1)) <= self.range
            && self.terrain.sees(from, to)
    }

    /// Whether a body can stand at `at`: it is open, and there is a floor.
    pub fn floor(&self, at: Spot) -> bool {
        self.terrain.open(at) && !self.terrain.air(at)
    }

    /// Whether a body can be at `at`.
    pub fn open(&self, at: Spot) -> bool {
        self.terrain.open(at)
    }
}

/// What lies about that a dwarf minds or delights in: the columns it is
/// told from.
pub struct Lying<'a> {
    pub stack: ColumnRef<'a>,
    pub tile: ColumnRef<'a>,
    pub decor: ColumnRef<'a>,
    pub mark: ColumnRef<'a>,
    pub recipe: ColumnRef<'a>,
    pub stows: ColumnRef<'a>,
    pub bed: ColumnRef<'a>,
    pub door: ColumnRef<'a>,
    pub wall: ColumnRef<'a>,
}

impl Lying<'_> {
    fn at(&self, slot: u32) -> Option<Spot> {
        let tile = Tile::read(self.tile.get(slot)?);
        Some((tile.x, tile.y, tile.z))
    }

    fn loose<'l>(&'l self, links: &'l Links) -> impl Iterator<Item = u32> + 'l {
        let slots = self.stack.slots.iter().copied();
        slots.filter(|&item| links.of(item).is_some_and(|link| link.how == LOOSE))
    }

    /// The decor lying, standing and hanging about: where, and how
    /// beautiful (D-137).
    pub fn beauty(&self, links: &Links, catalogue: &Catalogue<'_>) -> Vec<(Spot, i32)> {
        self.loose(links)
            .filter_map(|item| {
                let kind = catalogue.entity(catalogue.kind(item)?)?;
                let beauty = Decor::read(self.decor.get(kind)?).beauty;
                Some((self.at(item)?, i32::try_from(beauty).unwrap_or(0)))
            })
            .collect()
    }

    /// The kinds that are made: stone, ore, logs and the like lie where
    /// they are dug and felled, as rubble does in a mine.
    pub fn made(&self) -> BTreeSet<u32> {
        tasks::entries(self.recipe)
            .map(|(_, words)| Recipe::read(words).makes)
            .collect()
    }

    /// Things made lying about (D-422): where, and whether on a stockpile;
    /// not decor, a floor's slab, nor a bed, a door or a wall, which lie
    /// where they stand, nor food, which grows where it lies.
    pub fn clutter(&self, links: &Links, catalogue: &Catalogue<'_>) -> Vec<(Spot, bool)> {
        let piles: BTreeSet<Spot> = tasks::entries(self.mark)
            .filter(|(_, words)| Mark::read(words).kind == PILE_MARK)
            .filter_map(|(slot, _)| self.at(slot))
            .collect();
        let made = self.made();
        // What is packed in a bin or a barrel on a stockpile is no clutter,
        // nor is that (D-493).
        let packed: BTreeSet<Spot> = tasks::entries(self.stack)
            .filter(|(_, words)| {
                let kind = catalogue.entity(Stack::read(words).kind);
                kind.is_some_and(|kind| self.stows.get(kind).is_some())
            })
            .filter_map(|(slot, _)| self.at(slot))
            .filter(|at| piles.contains(at))
            .collect();
        self.loose(links)
            .filter(|&item| {
                self.bed.get(item).is_none()
                    && self.door.get(item).is_none()
                    && self.wall.get(item).is_none()
                    && !catalogue.is(item, content::kinds::SMOOTHED_WALL)
                    && !catalogue.is(item, content::kinds::STONE_FLOOR)
                    // Food grows where it lies, and is eaten there.
                    && !catalogue.edible(item)
                    && catalogue.kind(item).is_some_and(|kind| made.contains(&kind))
                    && catalogue
                        .kind(item)
                        .and_then(|kind| catalogue.entity(kind))
                        .is_none_or(|kind| self.decor.get(kind).is_none())
            })
            .filter_map(|item| self.at(item))
            .filter(|at| !packed.contains(at))
            .map(|at| (at, piles.contains(&at)))
            .collect()
    }
}

/// How the wealth of others weighs on one (D-578): how much it sinks its mood
/// each time it looks about, with nothing of its own beside plenty; the least it
/// must lack to mind; and by how much it cools to whoever has the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Envy {
    pub sinks: i32,
    pub least: i64,
    pub cools: i32,
}

impl Envy {
    /// How far one with `own` stands below one with `most`, in thousandths of
    /// that, if it is far enough to mind.
    #[must_use]
    pub fn lacks(&self, own: i64, most: i64) -> Option<i32> {
        let lacks = most.saturating_sub(own);
        let share = lacks.saturating_mul(1000).checked_div(most.max(1))?;
        (lacks >= self.least).then(|| i32::try_from(share).unwrap_or(1000))
    }

    /// What lacking `share` does to the mood of one that cares so much for
    /// others, `care`: the less it does, the more it minds.
    #[must_use]
    pub fn stings(&self, share: i32, care: u32) -> i32 {
        let minds = 1500_i32.saturating_sub(i32::try_from(care.min(1000)).unwrap_or(1000));
        let sinks = self
            .sinks
            .saturating_mul(share)
            .checked_div(1000)
            .unwrap_or(0);
        sinks.saturating_mul(minds).checked_div(1000).unwrap_or(0)
    }
}

antwika_abi::reads! {
    /// The components `feel` reads.
    pub struct FeelReads {
        dwarf: crate::Mind,
        species: crate::Species,
        stows: crate::Stows,
        size: crate::Size,
        air: crate::Air,
        fitted: crate::Fitted,
        lie: crate::Lie,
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
        buried: crate::Buried,
        loss: crate::Loss,
        beast: crate::Beast,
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
        smell: crate::Smell,
        light: crate::Light,
        crafting: crate::Crafting,
        blood: crate::Blood,
        witness: crate::Witness,
        fighter: crate::Fighter,
        account: crate::Account,
        worth: crate::Worth,
        room: crate::Room,
        youth: crate::Youth,
        shaken: crate::Shaken,
    }
}

antwika_abi::writes! {
    /// The components `feel` writes.
    pub struct FeelWrites {
        mood: crate::Mood,
        stride: crate::Stride,
        regard: crate::Regard,
        shove: crate::Shove,
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

/// How a dwarf goes about (D-604), `hurries` if what it is at cannot wait, of the mood
/// `level`: a very happy one skips along for a spell now and then, as `roll` has it,
/// and a child whenever it is glad.
#[must_use]
pub fn stride(hurries: bool, level: i32, child: bool, roll: u32) -> Stride {
    let skips = if child {
        level >= 200 && roll % 10 < 6
    } else {
        level >= 700 && roll % 10 < 3
    };
    let (how, share) = match (hurries, skips) {
        (true, _) => (1, 70),
        (_, true) => (2, 80),
        _ => (0, 100),
    };
    Stride {
        how,
        share,
        until: 0,
    }
}

/// How one that sits on the ground is (D-604).
pub const SITS: u32 = 3;

/// How one that nurses what hurts is, on the ground (D-612).
pub const NURSES: u32 = 4;

/// For how many ticks one nurses what hurts, of a blow of `harm` just now, or of a
/// fight that is over, by its `wounds`, a deep one three: long enough to be seen, and
/// the longer the worse it is. None, for next to nothing.
#[must_use]
pub fn nurses(harm: u32, fought: bool, wounds: u32, roll: u32) -> Option<u32> {
    let more = roll % 40;
    if fought {
        let long = 130_u32.saturating_add(wounds.saturating_mul(45));
        return Some(long.min(600).saturating_add(more));
    }
    (harm >= 4).then(|| {
        let long = 40_u32.saturating_add(harm.saturating_mul(10));
        long.min(260).saturating_add(more)
    })
}

/// What a fight that one is shaken by, `it`, does to its mood, `mood`, at `now` (D-658):
/// a blow as it is over, and then it draws it down, but no lower than two fifths as far
/// as it is shaken.
#[must_use]
pub fn troubles(it: &Shaken, mood: i32, now: u32) -> i32 {
    let depth = i32::try_from(it.depth).unwrap_or(0);
    if now.wrapping_sub(it.since) == 1 {
        return depth.checked_div(-4).unwrap_or(0);
    }
    let least = depth.saturating_mul(2).checked_div(-5).unwrap_or(0);
    if now.is_multiple_of(8) && mood > least {
        depth.checked_div(-300).unwrap_or(0).saturating_sub(1)
    } else {
        0
    }
}

/// How shaken one must be to sleep badly for it.
pub const SLEEPLESS: u32 = 300;

/// For how many ticks one sits down now: one that fell or was pushed over, a moment;
/// one with nothing at hand that is weary, or by the draw `roll`, for a breather.
#[must_use]
pub fn sits(fell: bool, free: bool, weary: bool, roll: u32) -> Option<u32> {
    if fell {
        return Some(24_u32.saturating_add(roll % 20));
    }
    let breather = free && roll % 100 < if weary { 35 } else { 8 };
    breather.then(|| 60_u32.saturating_add((roll >> 8) % 90))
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
    /// The same for an ill regard (D-522): grudges are let go of sooner
    /// than friends are forgotten.
    pub forgive: u64,
    pub most: usize,
    pub tick: u64,
    /// The warmth past which one is a friend, and the cold past which one
    /// hates another, each noted as it is crossed (D-424).
    pub friend: i32,
    pub hate: i32,
    /// How many turns, good or ill, make a feeling last twice as long
    /// (D-552); none, at 0.
    pub deep: u32,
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
    sided: &BTreeMap<(u32, u32), Entity>,
) -> Vec<PluginCommand> {
    let mut commands = Vec::new();
    let now = u32::try_from(keeping.tick & u64::from(u32::MAX)).unwrap_or(0);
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
                bond::marked(&mut regard);
                // Whose side it first took against that one (D-552).
                if let Some(&friend) = sided.get(&(who, whom))
                    && held >= 0
                    && regard.warmth < 0
                {
                    regard.through = friend;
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
                    since: now,
                    best: warmth.max(0),
                    worst: warmth.min(0),
                    through: sided.get(&(who, whom)).copied().unwrap_or(Entity::NONE),
                    ..Regard::default()
                }
                .to_words(),
            )])
        }));
    }
    let due = |every: u64| every > 0 && keeping.tick.is_multiple_of(every);
    let (cooling, forgiving) = (due(keeping.fade), due(keeping.forgive));
    let fading = cooling || forgiving;
    if fading {
        for (slot, words) in regards.entries() {
            let mut regard = Regard::read(words);
            if !(if regard.warmth < 0 {
                forgiving
            } else {
                cooling
            }) {
                continue;
            }
            // What was done over and over is let go of half as fast (D-552).
            let every = if regard.warmth < 0 {
                keeping.forgive
            } else {
                keeping.fade
            };
            let odd = keeping
                .tick
                .checked_div(every)
                .is_some_and(|times| times % 2 == 1);
            if odd && bond::lasts(&regard, keeping.deep) {
                continue;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fight_goes_on_troubling_one_but_only_so_far() {
        let it = Shaken {
            depth: 600,
            since: 99,
            ..Shaken::default()
        };
        assert_eq!(troubles(&it, 0, 100), -150);
        assert_eq!(troubles(&it, 0, 104), -3);
        assert_eq!(troubles(&it, 0, 105), 0);
        assert_eq!(troubles(&it, -240, 104), 0);
        assert_eq!(troubles(&Shaken { depth: 90, ..it }, 0, 104), -1);
    }

    #[test]
    fn one_runs_if_it_must_and_skips_if_it_is_very_happy() {
        let how = |hurries, level, child| -> BTreeSet<u32> {
            let all = (0..10).map(|roll| stride(hurries, level, child, roll).how);
            all.collect()
        };
        assert_eq!(how(true, 900, false), BTreeSet::from([1]));
        assert_eq!(how(false, 900, false), BTreeSet::from([0, 2]));
        assert_eq!(how(false, 300, false), BTreeSet::from([0]));
        assert_eq!(how(false, 300, true), BTreeSet::from([0, 2]));
        assert!(stride(true, 0, false, 0).share < stride(false, 900, false, 0).share);
    }

    #[test]
    fn one_hurt_nurses_it_the_longer_the_worse_it_is() {
        assert_eq!(nurses(2, false, 0, 5), None);
        assert!(nurses(5, false, 0, 5) < nurses(20, false, 0, 5));
        assert!(nurses(5, false, 0, 5) < nurses(0, true, 0, 5));
        assert!(nurses(0, true, 1, 5) < nurses(0, true, 6, 5));
        assert!(nurses(900, true, 99, 39).unwrap() < 700);
    }

    #[test]
    fn one_sits_down_when_it_falls_and_now_and_then_for_a_breather() {
        assert!((0..100).all(|roll| sits(true, false, false, roll).is_some()));
        assert!((0..100).all(|roll| sits(false, false, true, roll).is_none()));
        let many = |weary| (0..100).filter(move |&it| sits(false, true, weary, it).is_some());
        assert_eq!((many(false).count(), many(true).count()), (8, 35));
    }

    #[test]
    fn one_with_little_beside_one_with_much_minds_it_and_the_careless_the_more() {
        // D-578.
        let envy = Envy {
            sinks: -10,
            least: 6,
            cools: -2,
        };
        assert_eq!(envy.lacks(5, 10), None, "near enough");
        assert_eq!(envy.lacks(20, 10), None, "it is the richer");
        assert_eq!(envy.lacks(10, 40), Some(750));
        assert_eq!(envy.lacks(0, 40), Some(1000));
        assert_eq!((envy.stings(1000, 0), envy.stings(1000, 1000)), (-15, -5));
        assert!(envy.stings(750, 500) > envy.stings(1000, 500));
    }
}
