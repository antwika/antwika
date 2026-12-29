//! How a mind chooses (D-103, D-117, D-131): what weighs in a choice, the
//! places it weighs and their senses, what it chose and why, and the
//! jobs worked out side by side.

use super::*;
use antwika_domain::cores::cores;

/// How much each need weighs, in thousandths (D-103): thirst, hunger
/// and the want of company, from a system's settings `thirst`, `hunger`
/// and `social` (D-390).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Urges {
    pub thirst: i32,
    pub hunger: i32,
    pub social: i32,
    /// The temper of a dwarf with none of its own (D-81).
    pub even: Temper,
}

impl Urges {
    /// The urges `setting` gives, each by the key of its field: the
    /// composition's, none in the code (D-390); `UNTUNED` if one is
    /// missing or out of range.
    pub fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            thirst: get("thirst")?,
            hunger: get("hunger")?,
            social: get("social")?,
            even: crate::mind::even(&setting)?,
        })
    }
}

/// How urgent a need is: the square of how empty the body is of it, in
/// thousandths of full, so a nearly empty body wants it most; weighed.
pub fn urgency(amount: u32, most: u32, weight: i32) -> i32 {
    let empty = i64::from(most.saturating_sub(amount))
        .saturating_mul(1000)
        .checked_div(i64::from(most))
        .unwrap_or(0);
    let wanted = empty
        .saturating_mul(empty)
        .saturating_mul(i64::from(weight))
        .checked_div(1_000_000)
        .unwrap_or(0);
    i32::try_from(wanted).unwrap_or(i32::MAX)
}

/// One thing a dwarf could do now: the task, where, whom it would feed
/// and what it would pay, and how much it wants to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub task: u32,
    pub at: Option<(i32, i32)>,
    /// The level of `at` (D-116).
    pub level: i32,
    pub aid: u32,
    pub price: u32,
    pub score: i32,
    /// The rule that offers it, by number (D-117).
    pub rule: u32,
}

impl Choice {
    /// Work, which needs no place yet; scoring nothing until the tuning's
    /// `work` gives it its score (D-390).
    pub const WORK: Self = Self {
        task: MINE,
        at: None,
        level: 0,
        aid: u32::MAX,
        price: 0,
        score: 0,
        rule: 0,
    };

    /// Whether this is what `doing` is already doing: the same task, the
    /// same patient when feeding, the same place for anything but work;
    /// crafting, the same recipe there too (D-185).
    pub fn same(&self, doing: &Self) -> bool {
        self.task == doing.task
            && match self.task {
                MINE => true,
                FEED | CHAT | DEAL | PAY | STEAL | TRY | OUTFIT | BURY | MOURN | NEWS | SEARCH => {
                    self.aid == doing.aid
                }
                // Building, the same site: fetching for two, the store is
                // the same place (D-228).
                CRAFT | BUILD => {
                    self.aid == doing.aid && self.at == doing.at && self.level == doing.level
                }
                _ => self.at == doing.at && self.level == doing.level,
            }
    }
}

impl Choice {
    /// Whether this is what `doing` took up, wherever that has got to:
    /// one it does something for, or with, may walk on meanwhile (D-482).
    fn still(&self, doing: &Self) -> bool {
        self.same(doing)
            || (self.task == doing.task
                && self.aid == doing.aid
                && matches!(self.task, HEAL | DIAGNOSE | DIRECT | CARRY_HELP))
    }
}

/// What of `choices` a dwarf may turn to from what it is `doing`, which
/// it took up and has not done (D-482): that alone, as long as it can be
/// done, and what is `urgent`. Once it cannot, all.
pub fn committed(
    choices: Vec<Choice>,
    doing: &Choice,
    urgent: impl Fn(&Choice) -> bool,
) -> Vec<Choice> {
    if !choices.iter().any(|choice| choice.still(doing)) {
        return choices;
    }
    choices
        .into_iter()
        .filter(|choice| choice.still(doing) || urgent(choice))
        .collect()
}

/// The choice a dwarf makes: the one it wants most, what it is doing
/// already counting `inertia` more; of equals, the first. With nothing to
/// choose, it works, at the drive to work of a dwarf with no temper of
/// its own (D-81), `work`.
pub fn choose(choices: &[Choice], doing: &Choice, (inertia, work): (i32, i32)) -> Choice {
    choices
        .iter()
        .copied()
        .rev()
        .max_by_key(|choice| {
            choice
                .score
                .saturating_add(if choice.same(doing) { inertia } else { 0 })
        })
        .unwrap_or(Choice {
            score: work,
            ..Choice::WORK
        })
}

/// Asks nothing of a hand.
pub const IDLE: Grip = Grip {
    act: 0,
    item: Entity::NONE,
    into: Entity::NONE,
    count: 0,
};

/// `f` of each of `jobs`, in order, worked out on the machine's spare
/// cores, a run of jobs at a time (D-133, D-135): a run as long as shares
/// the jobs out over every core, up to `SIDE_BY_SIDE`, so that a few
/// dear jobs, a small colony's minds, each go to a core of their own
/// (D-239).
pub fn side_by_side<J: Sync, R: Send>(jobs: &[J], f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    antwika_domain::cores::side_by_side(jobs, run_of(jobs.len(), cores()), f)
}

/// How many of `jobs` a core takes at a time, with `cores` to share
/// them: enough for each core a run, at most `SIDE_BY_SIDE` (D-239).
pub fn run_of(jobs: usize, cores: usize) -> usize {
    jobs.div_ceil(cores.max(1)).clamp(1, SIDE_BY_SIDE)
}

/// The places a dwarf weighs, gathered only while it thinks (D-131):
/// acting, what would be added is never worked out.
pub struct Weighed {
    pub places: Vec<Place>,
    pub open: bool,
}

impl Weighed {
    /// Adds `places`, if it thinks.
    pub fn extend(&mut self, places: impl IntoIterator<Item = Place>) {
        if self.open {
            self.places.extend(places);
        }
    }
}

/// A simple set of places, as `data/minds/places.ron` declares it
/// (D-159): the `set` it fills, the `source` it is found from, only the
/// `nearest` so many if not 0, whether the found thing is what the mind
/// `aims` at, whether it `climbs`, found on every level the colony's
/// stairs join, not only on the first and the mind's own (D-224), the
/// place sensors it fills, and the role whose holder it `suits`.
pub struct Gathered {
    pub set: u32,
    pub source: u32,
    pub nearest: usize,
    pub aims: bool,
    pub climbs: bool,
    pub senses: &'static [u32],
    pub suits: u32,
}

/// A place a dwarf could do something at, as its rules weigh it
/// (D-117): of which set of places, where, on which level, whom or what
/// it concerns, and what the dwarf senses of it.
#[derive(Clone, Copy)]
pub struct Place {
    pub set: u32,
    pub at: Option<(i32, i32)>,
    pub level: i32,
    pub aid: u32,
    pub senses: PlaceSenses,
}

impl Place {
    /// Nowhere in particular, where work is.
    pub const NOWHERE: Self = Self {
        set: places::NOWHERE,
        at: None,
        level: 0,
        aid: u32::MAX,
        senses: [0; place_sensors::NAMES.len()],
    };
}

/// What a dwarf weighs its choices by: what it senses of itself, and the
/// places it could do something at.
pub struct Weighing {
    pub senses: Senses,
    pub places: Vec<Place>,
}

impl Weighing {
    /// Each thing it could do, by the colony's rules (D-117): a rule's
    /// task at each place of its set where the rule holds, scored and
    /// priced by it, in the rules' order.
    pub fn choices(&self, policy: &Policy, settings: &Settings) -> Vec<Choice> {
        let mut choices = Vec::new();
        for rule in &policy.rules {
            for place in self.places.iter().filter(|place| place.set == rule.places) {
                let value = |expr| policy.value(expr, &self.senses, &place.senses, settings);
                if policy.holds(rule.when, &self.senses, &place.senses, settings) {
                    choices.push(Choice {
                        task: rule.task,
                        at: place.at,
                        level: place.level,
                        aid: place.aid,
                        price: u32::try_from(value(rule.pays)).unwrap_or(0),
                        score: value(rule.score),
                        rule: rule.number,
                    });
                }
            }
        }
        choices
    }
}

/// What a dwarf makes of its choices (D-117): the rule of the one it
/// chose, and the two rules after it that offer the most, each by the
/// best it offers; its habit is for the hand to say.
pub fn thinking(choices: &[Choice], chosen: &Choice) -> Thought {
    let mut best: Vec<(u32, i32)> = Vec::new();
    for choice in choices.iter().filter(|choice| choice.rule != chosen.rule) {
        match best.iter_mut().find(|(rule, _)| *rule == choice.rule) {
            Some(kept) => kept.1 = kept.1.max(choice.score),
            None => best.push((choice.rule, choice.score)),
        }
    }
    best.sort_by_key(|&(rule, score)| (std::cmp::Reverse(score), rule));
    let mut next = best.into_iter();
    let (second, second_score) = next.next().unwrap_or((u32::MAX, 0));
    let (third, third_score) = next.next().unwrap_or((u32::MAX, 0));
    Thought {
        habit: u32::MAX,
        first: chosen.rule,
        first_score: chosen.score,
        second,
        second_score,
        third,
        third_score,
    }
}

impl Thought {
    /// What a dwarf that has chosen nothing yet thinks.
    pub const NOTHING: Self = Self {
        habit: u32::MAX,
        first: u32::MAX,
        first_score: 0,
        second: u32::MAX,
        second_score: 0,
        third: u32::MAX,
        third_score: 0,
    };
}

impl Intent {
    /// What `think` chose, and what it made of its other choices
    /// (D-131).
    pub fn of(chosen: &Choice, thought: &Thought) -> Self {
        let (x, y) = chosen.at.unwrap_or_default();
        Self {
            ready: true,
            task: chosen.task,
            set: chosen.at.is_some(),
            x,
            y,
            z: chosen.level,
            aid: chosen.aid,
            price: chosen.price,
            rule: chosen.rule,
            score: chosen.score,
            second: thought.second,
            second_score: thought.second_score,
            third: thought.third,
            third_score: thought.third_score,
        }
    }

    /// The choice it holds.
    pub fn choice(&self) -> Choice {
        Choice {
            task: self.task,
            at: self.set.then_some((self.x, self.y)),
            level: self.z,
            aid: self.aid,
            price: self.price,
            score: self.score,
            rule: self.rule,
        }
    }

    /// What the dwarf made of its choices; its habit is the hand's to say.
    pub fn thought(&self) -> Thought {
        Thought {
            first: self.rule,
            first_score: self.score,
            second: self.second,
            second_score: self.second_score,
            third: self.third,
            third_score: self.third_score,
            ..Thought::NOTHING
        }
    }
}

/// Sets what `sensor` senses in `senses`.
pub fn sense(senses: &mut [i32], sensor: u32, value: i32) {
    usize::try_from(sensor)
        .ok()
        .and_then(|sensor| senses.get_mut(sensor))
        .into_iter()
        .for_each(|word| *word = value);
}

/// Whether a dwarf carries enough of what a recipe makes to make no more
/// (D-137, D-175): as many as the recipes worth working take; and of a
/// thing it keeps that is worth making for its own sake, a batch at
/// least, so that a thing the trader buys, or one asked for aloud, is
/// not made without end.
pub fn carried_enough(carried: u32, needed: u32, alone: bool, keeps: bool, yields: u32) -> bool {
    if alone {
        keeps && carried >= needed.max(yields.max(1))
    } else {
        carried >= needed
    }
}

/// Whether a dwarf carries enough of what a recipe worth working for its
/// own sake makes (D-137, D-183): a pick or tool faster than its own, or
/// a stool to stand on, and all they take. One, or as many as a recipe
/// worth working takes, if that is more; before, such a thing was made
/// without end.
pub fn carried_enough_for_me(carried: u32, needed: u32) -> bool {
    carried >= needed.max(1)
}

/// Whether a tile is another's, `first` the first by slot of those
/// headed for it: of several, it is the first's, as rock is (D-133,
/// D-449). Before, a tile several were headed for was none of theirs:
/// each turned from it, the next tick the claims were gone, and all
/// chose it again, by turns, without end.
pub fn claimed_by_another(first: Option<u32>, slot: u32) -> bool {
    first.is_some_and(|first| first != slot)
}

/// The claims by tile, on its level and on any (D-135): of those headed
/// for a tile the first by slot, and before any of them the body asleep
/// on it (D-467). A dwarf that lay down and then thought of other work
/// slept on with its destination elsewhere: the bed read as free, and
/// the next to tire lay down in it too.
pub fn claims(headed: &[(u32, Spot)], lying: &[(u32, Spot)]) -> (Claims, ClaimsAcross) {
    let (mut on, mut across) = (Claims::new(), ClaimsAcross::new());
    for &(slot, (x, y, z)) in headed {
        for first in [
            on.entry((x, y, z)).or_insert(slot),
            across.entry((x, y)).or_insert(slot),
        ] {
            *first = (*first).min(slot);
        }
    }
    for &(slot, (x, y, z)) in lying {
        on.insert((x, y, z), slot);
        across.insert((x, y), slot);
    }
    (on, across)
}

/// Who claims each tile of a level, and each across the levels.
pub type Claims = BTreeMap<Spot, u32>;
/// See [`Claims`].
pub type ClaimsAcross = BTreeMap<(i32, i32), u32>;

/// How many of some points lie within a square about a tile, asked in
/// one step (D-455): a table of how many lie above and left of each
/// tile of the box that holds them all, summed once. Before, each dwarf
/// counted those near it by asking of every dwarf on its level.
#[derive(Debug, Default, Clone)]
pub struct Counts {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    sums: Vec<u32>,
}

impl Counts {
    /// The table of `points`.
    pub fn of(points: &[(i32, i32)]) -> Self {
        let xs = points.iter().map(|&(x, _)| x);
        let ys = points.iter().map(|&(_, y)| y);
        let (left, right) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(-1));
        let (top, bottom) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(-1));
        let span = |from: i32, to: i32| to.abs_diff(from).saturating_add(1);
        let (width, height) = if points.is_empty() {
            (0, 0)
        } else {
            (span(left, right), span(top, bottom))
        };
        // One more each way: the row above and the column left of all.
        let across = usize::try_from(width.saturating_add(1)).unwrap_or(usize::MAX);
        let down = usize::try_from(height.saturating_add(1)).unwrap_or(usize::MAX);
        let mut sums = vec![0_u32; across.saturating_mul(down)];
        for &(x, y) in points {
            let column = usize::try_from(x.abs_diff(left))
                .unwrap_or(0)
                .saturating_add(1);
            let row = usize::try_from(y.abs_diff(top))
                .unwrap_or(0)
                .saturating_add(1);
            let at = row.saturating_mul(across).saturating_add(column);
            sums[at] = sums[at].saturating_add(1);
        }
        for row in 1..down {
            for column in 1..across {
                let at = row.saturating_mul(across).saturating_add(column);
                let above = sums[at.saturating_sub(across)];
                let before = sums[at.saturating_sub(1)];
                let both = sums[at.saturating_sub(across).saturating_sub(1)];
                sums[at] = sums[at]
                    .saturating_add(above)
                    .saturating_add(before)
                    .saturating_sub(both);
            }
        }
        Self {
            left,
            top,
            width,
            height,
            sums,
        }
    }

    /// How many lie above and left of the corner `(column, row)` of the
    /// table, each from 0 to its width and height.
    fn before(&self, column: u32, row: u32) -> u32 {
        let across = self.width.saturating_add(1);
        let at = row.saturating_mul(across).saturating_add(column);
        usize::try_from(at)
            .ok()
            .and_then(|at| self.sums.get(at))
            .copied()
            .unwrap_or(0)
    }

    /// How many lie within `reach` tiles of `(x, y)`, corners too.
    pub fn within(&self, (x, y): (i32, i32), reach: u32) -> u32 {
        // The square, clipped to the table: from a column to one past
        // another, and so the rows.
        let clip = |at: i32, first: i32, size: u32| {
            let reach = i64::from(reach);
            let from = i64::from(at)
                .saturating_sub(reach)
                .saturating_sub(i64::from(first));
            let to = i64::from(at)
                .saturating_add(reach)
                .saturating_sub(i64::from(first));
            let inside = |edge: i64| u32::try_from(edge.clamp(0, i64::from(size))).unwrap_or(0);
            (inside(from), inside(to.saturating_add(1)))
        };
        let (from_x, to_x) = clip(x, self.left, self.width);
        let (from_y, to_y) = clip(y, self.top, self.height);
        self.before(to_x, to_y)
            .saturating_add(self.before(from_x, from_y))
            .saturating_sub(self.before(from_x, to_y))
            .saturating_sub(self.before(to_x, from_y))
    }
}

/// A thing filed: its number, and its tile on its level.
type Filed = (u32, (i32, i32));

/// Things by where they are, filed by area (D-455): those within reach
/// of a spot are found among the few areas round it, not by asking of
/// every one. Each is known by a number the caller gives it.
#[derive(Debug, Default, Clone)]
pub struct Areas {
    filed: BTreeMap<(i32, i32, i32), Vec<Filed>>,
}

impl Areas {
    /// How many tiles wide an area is.
    /// Not tuning: how the index is cut, not what it finds.
    const AREA: i32 = 8;

    /// The things `(number, spot)`, filed.
    pub fn of(things: impl Iterator<Item = (u32, Spot)>) -> Self {
        let mut filed: BTreeMap<(i32, i32, i32), Vec<Filed>> = BTreeMap::new();
        for (number, (x, y, z)) in things {
            let area = (z, x.div_euclid(Self::AREA), y.div_euclid(Self::AREA));
            filed.entry(area).or_default().push((number, (x, y)));
        }
        Self { filed }
    }

    /// The numbers of those on the level of `at` within `reach` tiles of
    /// it, corners too, in order.
    pub fn within(&self, (x, y, z): Spot, reach: u32) -> Vec<u32> {
        let reach_i = i32::try_from(reach).unwrap_or(i32::MAX);
        let area = |at: i32, by: i32| at.saturating_add(by).div_euclid(Self::AREA);
        let across = area(x, reach_i.saturating_neg())..=area(x, reach_i);
        let mut found: Vec<u32> = across
            .flat_map(|ax| {
                (area(y, reach_i.saturating_neg())..=area(y, reach_i)).map(move |ay| (z, ax, ay))
            })
            .filter_map(|area| self.filed.get(&area))
            .flatten()
            .filter(|&&(_, (tx, ty))| tx.abs_diff(x) <= reach && ty.abs_diff(y) <= reach)
            .map(|&(number, _)| number)
            .collect();
        found.sort_unstable();
        found
    }
}

/// The order a hauler weighs loads in, the first three of its level and
/// of other levels (D-128, D-172): a load of what work worth doing takes
/// first, then the rest (D-182); of each, the fewest levels away, then
/// the nearest, then the first.
pub fn load_order(wanted: bool, levels: u32, away: i32, item: u32) -> (bool, u32, i32, u32) {
    (!wanted, levels, away, item)
}

/// The `few` first of `items` by `key`, in its order, as sorting them
/// all and taking the first would give, for keys that differ: without
/// sorting the rest, of thousands of loads (D-239).
pub fn first_few<T: Copy, K: Ord>(items: Vec<T>, few: usize, key: impl Fn(T) -> K) -> Vec<T> {
    let mut keyed: Vec<(K, T)> = items.into_iter().map(|item| (key(item), item)).collect();
    if let Some(last) = few.checked_sub(1).filter(|_| keyed.len() > few) {
        keyed.select_nth_unstable_by(last, |a, b| a.0.cmp(&b.0));
    }
    keyed.truncate(few);
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    keyed.into_iter().map(|(_, item)| item).collect()
}

/// The hand a dwarf works with (D-174): the one that holds something,
/// or else the last; eating, the one that holds food, if one does, so
/// that food in one hand reaches its mouth whatever the other holds
/// (D-184).
pub fn working_hand(
    hands: &[u32],
    held_by: impl Fn(u32) -> Option<u32>,
    edible: impl Fn(u32) -> bool,
    eating: bool,
) -> Option<u32> {
    let food = hands
        .iter()
        .copied()
        .find(|&hand| eating && held_by(hand).is_some_and(&edible));
    food.or_else(|| hands.iter().copied().find(|&hand| held_by(hand).is_some()))
        .or_else(|| hands.last().copied())
}

/// The hand a seller hands a thing over with (D-139, D-179): the one that
/// holds it, if one does, as hands are alike (D-174); else one that holds
/// nothing, so that what the other holds, a well's coins its keeper
/// carries, is not put down on the floor for it (D-338); else the last.
pub fn handing_hand(hands: &[u32], held_by: impl Fn(u32) -> Option<u32>, item: u32) -> Option<u32> {
    hands
        .iter()
        .copied()
        .find(|&hand| held_by(hand) == Some(item))
        .or_else(|| {
            hands
                .iter()
                .copied()
                .rev()
                .find(|&hand| held_by(hand).is_none())
        })
        .or_else(|| hands.last().copied())
}

/// What a seller's hand does with the ware it hands over (D-139): with
/// the ware in hand, puts it into the buyer's `pack`; holding another
/// thing, puts that down first (D-338), `into` `u32::MAX` for nowhere;
/// empty, takes the ware.
pub fn handing(held: Option<u32>, ware: u32, pack: u32) -> (u32, u32, u32) {
    match held {
        Some(held) if held == ware => (PUT, ware, pack),
        Some(held) => (PUT, held, u32::MAX),
        None => (TAKE, ware, u32::MAX),
    }
}

/// What each of a seller's hands does while it hands a ware over
/// (D-139, D-467): one hands it over, as [`handing`] says, the others
/// that hold nothing take nothing up meanwhile, `act` 0 for idle. The
/// one is the hand that holds the ware; else one that holds a thing held
/// in both hands (`both`), which it puts down first; else as
/// [`handing_hand`] says. Before, a seller with its pick in both hands
/// reached for the ware in its pack with its other hand, which takes
/// nothing while the pick is held (D-342), and its buyer, paid up, stood
/// waiting with it for good.
pub fn handing_hands(
    hands: &[u32],
    held_by: impl Fn(u32) -> Option<u32>,
    both: impl Fn(u32) -> bool,
    (ware, pack): (u32, u32),
) -> Vec<(u32, (u32, u32, u32))> {
    let holds = |hand: &u32| held_by(*hand).is_some_and(|held| held != ware && both(held));
    let giving = handing_hand(hands, &held_by, ware)
        .filter(|&hand| held_by(hand).is_some())
        .or_else(|| hands.iter().copied().find(holds))
        .or_else(|| handing_hand(hands, &held_by, ware));
    hands
        .iter()
        .filter_map(|&hand| {
            let held = held_by(hand);
            let idle = held.is_none().then_some((0, u32::MAX, u32::MAX));
            let does = (Some(hand) == giving).then(|| handing(held, ware, pack));
            Some((hand, does.or(idle)?))
        })
        .collect()
}

/// Whether there are fewer of `kind`, of what there is (`have`), than a
/// thing asked for aloud takes, by `asked` (D-378).
pub fn short_of(kind: u32, asked: &BTreeMap<(u32, u32), u32>, have: &BTreeMap<u32, u32>) -> bool {
    asked
        .iter()
        .filter(|&(&(_, of), _)| of == kind)
        .any(|(_, &need)| have.get(&kind).copied().unwrap_or(0) < need)
}

/// Whether a recipe at the workshop numbered `at`, taking `makings`,
/// would leave its store, which holds `stored` of a kind, too few for a
/// thing asked for aloud there, taking the most of each kind `asked` says
/// by workshop and kind (D-378).
pub fn spends_asked(
    at: u32,
    makings: &[(u32, u32)],
    asked: &BTreeMap<(u32, u32), u32>,
    stored: impl Fn(u32) -> u32,
) -> bool {
    // Only what the store holds is held back: of a kind it holds none
    // of, what is made comes from elsewhere.
    makings.iter().any(|&(kind, count)| {
        asked.get(&(at, kind)).is_some_and(|&need| {
            let held = stored(kind);
            held > 0 && held < need.saturating_add(count)
        })
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn those_within_reach_are_found_by_area_as_by_asking_of_each() {
        // D-455.
        use super::Areas;
        let spots = [
            (3, 4, 0),
            (3, 4, 0),
            (11, 4, 0),
            (-2, 7, 0),
            (9, -1, 1),
            (4, 6, 1),
            (40, 40, 0),
        ];
        let numbered = || (0_u32..).zip(spots);
        let areas = Areas::of(numbered());
        for at in [(3, 4, 0), (0, 0, 0), (9, 0, 1), (38, 41, 0), (3, 4, 2)] {
            for reach in [0, 1, 3, 8, 20, 100] {
                let asked: Vec<u32> = numbered()
                    .filter(|&(_, (x, y, z))| {
                        z == at.2 && x.abs_diff(at.0) <= reach && y.abs_diff(at.1) <= reach
                    })
                    .map(|(number, _)| number)
                    .collect();
                assert_eq!(areas.within(at, reach), asked, "{at:?} {reach}");
            }
        }
    }

    #[test]
    fn points_within_a_square_are_counted_as_by_asking_of_each() {
        // D-455.
        use super::Counts;
        let points = [(3, 4), (3, 4), (5, 4), (-2, 7), (9, -1), (4, 6)];
        let counts = Counts::of(&points);
        let asked = |(x, y): (i32, i32), reach: u32| {
            let near = |&&(px, py): &&(i32, i32)| px.abs_diff(x).max(py.abs_diff(y)) <= reach;
            u32::try_from(points.iter().filter(near).count()).unwrap()
        };
        for at in [(3, 4), (0, 0), (-5, 9), (9, -1), (20, 20), (4, 5)] {
            for reach in [0, 1, 2, 6, 40] {
                assert_eq!(counts.within(at, reach), asked(at, reach), "{at:?} {reach}");
            }
        }
        assert_eq!(Counts::of(&[]).within((0, 0), 5), 0);
    }

    #[test]
    fn a_tile_several_are_headed_for_is_the_first_by_slot() {
        use super::claimed_by_another;
        assert!(!claimed_by_another(None, 4), "nobody's");
        assert!(!claimed_by_another(Some(4), 4), "its own, alone or first");
        assert!(claimed_by_another(Some(2), 4), "one before it");
        assert!(claimed_by_another(Some(7), 4), "another's, not its own");
        // D-467: of two headed for a tile the first by slot has it, on
        // its level and across them; a body asleep on it has it before
        // either.
        let headed = [(7, (3, 3, 0)), (4, (3, 3, 0)), (9, (5, 5, 1))];
        let (on, across) = claims(&headed, &[]);
        assert_eq!((on[&(3, 3, 0)], across[&(3, 3)], on[&(5, 5, 1)]), (4, 4, 9));
        let (on, across) = claims(&headed, &[(8, (3, 3, 0))]);
        assert_eq!(
            (on[&(3, 3, 0)], across[&(3, 3)], across[&(5, 5)]),
            (8, 8, 9)
        );
    }

    use super::*;

    #[test]
    fn a_thing_asked_for_is_short_of_what_it_takes_while_too_few_are_there() {
        // D-378: six pegs asked for; with five there, short; with six, not;
        // of what nothing asked for takes, never.
        let asked = BTreeMap::from([((12, 9), 6)]);
        assert!(short_of(9, &asked, &BTreeMap::from([(9, 5)])));
        assert!(!short_of(9, &asked, &BTreeMap::from([(9, 6)])));
        assert!(!short_of(8, &asked, &BTreeMap::new()));
    }

    #[test]
    fn a_recipe_spends_what_a_thing_asked_for_takes_only_if_too_few_are_left() {
        // D-378: two clear glass asked for at workshop 10: a bottle of one
        // there spends them, with two in the store; with three, not; with
        // none, it is made of glass from elsewhere; at another workshop, or
        // of what nothing asked for takes, never.
        let asked = BTreeMap::from([((10, 7), 2)]);
        assert!(spends_asked(10, &[(7, 1)], &asked, |_| 2));
        assert!(!spends_asked(10, &[(7, 1)], &asked, |_| 3));
        assert!(!spends_asked(10, &[(7, 1)], &asked, |_| 0));
        assert!(!spends_asked(11, &[(7, 1)], &asked, |_| 1));
        assert!(!spends_asked(10, &[(8, 1)], &asked, |_| 1));
    }

    #[test]
    fn the_first_few_are_those_sorting_would_put_first() {
        let items: Vec<u32> = vec![9, 3, 7, 1, 8, 2, 6];
        let mut sorted = items.clone();
        sorted.sort_by_key(|&item| item % 5 * 10 + item);
        for few in 0..9 {
            let first = first_few(items.clone(), few, |item| item % 5 * 10 + item);
            assert_eq!(first, sorted.iter().copied().take(few).collect::<Vec<_>>());
        }
    }

    #[test]
    fn jobs_are_shared_out_over_every_core_a_run_at_most_so_long() {
        assert_eq!(run_of(9, 24), 1, "a small colony's minds, each its own");
        assert_eq!(run_of(48, 24), 2);
        assert_eq!(run_of(2000, 24), SIDE_BY_SIDE);
        assert_eq!(run_of(0, 24), 1);
        assert_eq!(run_of(5, 0), SIDE_BY_SIDE.min(5));
    }

    #[test]
    fn crafting_another_recipe_at_the_same_bench_is_not_what_it_does() {
        let craft = |recipe: u32| Choice {
            task: CRAFT,
            at: Some((3, 4)),
            aid: recipe,
            ..Choice::WORK
        };
        assert!(craft(7).same(&craft(7)));
        assert!(!craft(8).same(&craft(7)), "another recipe (D-185)");
    }

    #[test]
    fn a_task_taken_up_is_kept_to_while_it_can_be_done_but_for_what_is_urgent() {
        // D-482: hauling from (1, 1), with a rock worth more to mine and a
        // drink it is not dying for.
        let at = |task, x, score| Choice {
            task,
            at: Some((x, 1)),
            score,
            ..Choice::WORK
        };
        let (haul, mine, drink) = (at(HAUL, 1, 50), at(MINE, 2, 400), at(DRINK, 3, 300));
        let of = |choices: &[Choice], doing: &Choice, thirsty: bool| {
            let urgent = |choice: &Choice| thirsty && choice.task == DRINK;
            choose(
                &committed(choices.to_vec(), doing, urgent),
                doing,
                (100, 150),
            )
            .task
        };
        let all = [haul, mine, drink];
        assert_eq!(of(&all, &haul, false), HAUL);
        assert_eq!(of(&all, &haul, true), DRINK);
        // Another load is another haul; the load gone, it weighs all there
        // is.
        assert_eq!(of(&all, &at(HAUL, 9, 0), false), MINE);
        assert_eq!(of(&[mine, drink], &haul, false), MINE);
        // A patient that walked on is the same patient; another is not.
        let heal = |aid, x| Choice {
            aid,
            ..at(HEAL, x, 50)
        };
        assert_eq!(of(&[heal(7, 5), mine], &heal(7, 1), false), HEAL);
        assert_eq!(of(&[heal(8, 5), mine], &heal(7, 1), false), MINE);
    }

    #[test]
    fn a_seller_hands_a_thing_over_with_the_hand_that_holds_it() {
        // Hands 5 and 6; 5 holds the thing sold, 9, and 6 a pick, 8.
        let held = |hand: u32| {
            [(5, 9), (6, 8)]
                .iter()
                .find(|&&(of, _)| of == hand)
                .map(|&(_, item)| item)
        };
        // Not the last hand, which would reach for it in the other and
        // never get it, while the buyer, paid up, waited.
        assert_eq!(handing_hand(&[5, 6], held, 9), Some(5));
        // From its pack, with the last.
        assert_eq!(handing_hand(&[5, 6], held, 7), Some(6));
        assert_eq!(handing_hand(&[], held, 9), None);
        // Its last hand full, with the one free: its coins stay in hand.
        assert_eq!(handing_hand(&[4, 5], held, 7), Some(4));
    }

    #[test]
    fn a_thing_kept_for_its_own_sake_is_made_until_a_batch_is_carried() {
        // Pegs, a batch of twelve, that the trader buys: made while it
        // carries fewer than twelve, and no more once it carries them.
        assert!(!carried_enough(11, 0, true, true, 12));
        assert!(carried_enough(12, 0, true, true, 12));
        // As many as a recipe worth working takes, if that is more.
        assert!(!carried_enough(12, 20, true, true, 12));
        // Not kept, what it carries never stops it being made.
        assert!(!carried_enough(500, 0, true, false, 12));
        // Made only for what wants it: until it carries as many.
        assert!(!carried_enough(5, 6, false, true, 12));
        assert!(carried_enough(6, 6, false, true, 12));
    }

    #[test]
    fn a_dwarf_eating_eats_with_the_hand_that_holds_its_food() {
        // Hand 5 holds a mallet (8), hand 6 a plum (9).
        let held = |hand: u32| match hand {
            5 => Some(8),
            6 => Some(9),
            _ => None,
        };
        let edible = |item: u32| item == 9;
        // Eating, the plum's hand; before, the mallet's, which never
        // reached the mouth, and a smith starved holding both.
        assert_eq!(working_hand(&[5, 6], held, edible, true), Some(6));
        // At other work, the first that holds something.
        assert_eq!(working_hand(&[5, 6], held, edible, false), Some(5));
        // Nothing held: the last.
        assert_eq!(working_hand(&[3, 4], held, edible, true), Some(4));
    }

    #[test]
    fn a_hauler_weighs_a_load_work_wants_before_nearer_loads_nothing_wants() {
        // Coal for the smelter three levels down, far off; stones nothing
        // wants beside it, on its level: the coal first.
        let mut loads = [
            load_order(false, 0, 2, 1),
            load_order(true, 3, 40, 9),
            load_order(false, 0, 3, 2),
        ];
        loads.sort_unstable();
        assert_eq!(loads[0], load_order(true, 3, 40, 9));
        // Of loads alike, the nearer level, then the nearer.
        assert!(load_order(true, 1, 40, 9) < load_order(true, 2, 1, 1));
        assert!(load_order(true, 1, 4, 9) < load_order(true, 1, 5, 1));
    }

    #[test]
    fn what_a_dwarf_makes_for_itself_it_makes_until_it_carries_what_is_wanted() {
        // A pick for itself, that nothing takes: one.
        assert!(!carried_enough_for_me(0, 0));
        assert!(carried_enough_for_me(1, 0));
        // Pegs for a stool, four, and twelve for a bed: twelve, not 48.
        assert!(!carried_enough_for_me(11, 12));
        assert!(carried_enough_for_me(12, 12));
        assert!(carried_enough_for_me(48, 12));
    }

    #[test]
    fn a_seller_hands_its_ware_over_and_sets_down_another_hold_first() {
        assert_eq!(handing(Some(9), 9, 4), (PUT, 9, 4), "into the pack");
        assert_eq!(handing(Some(8), 9, 4), (PUT, 8, u32::MAX), "down first");
        assert_eq!(handing(None, 9, 4), (TAKE, 9, u32::MAX), "taken up");
        // D-467: hand 5 holds a pick (8) in both hands, hand 6 nothing,
        // hand 7 coins (3). The pick is put down by the hand that holds
        // it, the free hand waits, the coins stay in hand; both free, the
        // last takes the ware and the other idles; the ware in hand, it
        // goes into the pack.
        let held = |hand| [(5, 8), (7, 3)].into_iter().find(|&(of, _)| of == hand);
        let held = |hand| held(hand).map(|(_, item)| item);
        let both = |thing| thing == 8;
        let (down, idle) = ((PUT, 8, u32::MAX), (0, u32::MAX, u32::MAX));
        assert_eq!(
            handing_hands(&[5, 6, 7], held, both, (9, 4)),
            vec![(5, down), (6, idle)]
        );
        assert_eq!(
            handing_hands(&[5, 6], |_| None, both, (9, 4)),
            vec![(5, idle), (6, (TAKE, 9, u32::MAX))]
        );
        let ware = |hand| (hand == 6).then_some(9);
        assert_eq!(
            handing_hands(&[5, 6], ware, both, (9, 4)),
            vec![(5, idle), (6, (PUT, 9, 4))]
        );
        assert_eq!(handing_hands(&[], held, both, (9, 4)), vec![]);
    }
}
