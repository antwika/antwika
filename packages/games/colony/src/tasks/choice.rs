//! How a mind chooses (D-103, D-117, D-131): what weighs in a choice, the
//! places it weighs and their senses, what it chose and why, and the
//! jobs worked out side by side.

use super::*;
use antwika_domain::cores::cores;

/// How much a dwarf wants each thing (D-81): the drive to work of one
/// with no temper of its own, the bonus for keeping on with what it does,
/// and the cost of a tile to walk. What a coin costs it, how much it
/// cares and how tiredness weighs are its temper's (D-82).
pub(crate) const WORK: i32 = 150;
pub(crate) const INERTIA: i32 = 100;
pub(crate) const DISTANCE: i32 = 4;
/// The tiles of walk each later turn of the plan's sites weighs as to a
/// builder choosing among them (D-228), unless the settings say.
pub(crate) const TURN: i32 = 10;
/// What a bed is worth over the floor to a dwarf whose tiredness weighs
/// its most, in the walk it would make for one (D-230), unless the
/// settings say: some seven levels' climb.
pub(crate) const COMFORT: i32 = 300;
/// How much a dwarf would rather not eat what nature gives, raw, in the
/// score of a need (D-321).
pub(crate) const WILD: i32 = 80;
/// The least water a pool tile must hold to be worth drinking from.
pub(crate) const WET: u32 = 200;
/// How much thirst and hunger weigh, in thousandths.
pub(crate) const THIRST: i32 = 1000;
pub(crate) const HUNGER: i32 = 1000;

/// How much each need weighs, in thousandths (D-103): thirst, hunger
/// and the want of company, from a system's settings `thirst`, `hunger`
/// and `social`, each defaulting to the constant of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Urges {
    pub(crate) thirst: i32,
    pub(crate) hunger: i32,
    pub(crate) social: i32,
}

impl Urges {
    /// The urges `setting` gives: a setting's value by its key, or the
    /// default given.
    pub(crate) fn of(setting: impl Fn(&str, i64) -> i64) -> Self {
        let get = |key: &str, default: i32| {
            i32::try_from(setting(key, i64::from(default))).unwrap_or(default)
        };
        Self {
            thirst: get("thirst", THIRST),
            hunger: get("hunger", HUNGER),
            social: get("social", mind::SOCIAL),
        }
    }
}

/// How urgent a need is: the square of how empty the body is of it, in
/// thousandths of full, so a nearly empty body wants it most; weighed.
pub(crate) fn urgency(amount: u32, most: u32, weight: i32) -> i32 {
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
pub(crate) struct Choice {
    pub(crate) task: u32,
    pub(crate) at: Option<(i32, i32)>,
    /// The level of `at` (D-116).
    pub(crate) level: i32,
    pub(crate) aid: u32,
    pub(crate) price: u32,
    pub(crate) score: i32,
    /// The rule that offers it, by number (D-117).
    pub(crate) rule: u32,
}

impl Choice {
    /// Work, which needs no place yet.
    pub(crate) const WORK: Self = Self {
        task: MINE,
        at: None,
        level: 0,
        aid: u32::MAX,
        price: 0,
        score: WORK,
        rule: 0,
    };

    /// Whether this is what `doing` is already doing: the same task, the
    /// same patient when feeding, the same place for anything but work;
    /// crafting, the same recipe there too (D-185).
    pub(crate) fn same(&self, doing: &Self) -> bool {
        self.task == doing.task
            && match self.task {
                MINE => true,
                FEED | CHAT | DEAL | PAY | STEAL | TRY => self.aid == doing.aid,
                // Building, the same site: fetching for two, the store is
                // the same place (D-228).
                CRAFT | BUILD => {
                    self.aid == doing.aid && self.at == doing.at && self.level == doing.level
                }
                _ => self.at == doing.at && self.level == doing.level,
            }
    }
}

/// The choice a dwarf makes: the one it wants most, what it is doing
/// already counting a little more; of equals, the first.
pub(crate) fn choose(choices: &[Choice], doing: &Choice, inertia: i32) -> Choice {
    choices
        .iter()
        .copied()
        .rev()
        .max_by_key(|choice| {
            choice
                .score
                .saturating_add(if choice.same(doing) { inertia } else { 0 })
        })
        .unwrap_or(Choice::WORK)
}

/// Asks nothing of a hand.
pub(crate) const IDLE: Grip = Grip {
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
pub(crate) fn side_by_side<J: Sync, R: Send>(jobs: &[J], f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    antwika_domain::cores::side_by_side(jobs, run_of(jobs.len(), cores()), f)
}

/// How many of `jobs` a core takes at a time, with `cores` to share
/// them: enough for each core a run, at most `SIDE_BY_SIDE` (D-239).
pub(crate) fn run_of(jobs: usize, cores: usize) -> usize {
    jobs.div_ceil(cores.max(1)).clamp(1, SIDE_BY_SIDE)
}

/// The places a dwarf weighs, gathered only while it thinks (D-131):
/// acting, what would be added is never worked out.
pub(crate) struct Weighed {
    pub(crate) places: Vec<Place>,
    pub(crate) open: bool,
}

impl Weighed {
    /// Adds `places`, if it thinks.
    pub(crate) fn extend(&mut self, places: impl IntoIterator<Item = Place>) {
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
pub(crate) struct Gathered {
    pub(crate) set: u32,
    pub(crate) source: u32,
    pub(crate) nearest: usize,
    pub(crate) aims: bool,
    pub(crate) climbs: bool,
    pub(crate) senses: &'static [u32],
    pub(crate) suits: u32,
}

/// A place a dwarf could do something at, as its rules weigh it
/// (D-117): of which set of places, where, on which level, whom or what
/// it concerns, and what the dwarf senses of it.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) set: u32,
    pub(crate) at: Option<(i32, i32)>,
    pub(crate) level: i32,
    pub(crate) aid: u32,
    pub(crate) senses: PlaceSenses,
}

impl Place {
    /// Nowhere in particular, where work is.
    pub(crate) const NOWHERE: Self = Self {
        set: places::NOWHERE,
        at: None,
        level: 0,
        aid: u32::MAX,
        senses: [0; place_sensors::NAMES.len()],
    };
}

/// What a dwarf weighs its choices by: what it senses of itself, and the
/// places it could do something at.
pub(crate) struct Weighing {
    pub(crate) senses: Senses,
    pub(crate) places: Vec<Place>,
}

impl Weighing {
    /// Each thing it could do, by the colony's rules (D-117): a rule's
    /// task at each place of its set where the rule holds, scored and
    /// priced by it, in the rules' order.
    pub(crate) fn choices(&self, policy: &Policy, settings: &Settings) -> Vec<Choice> {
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
pub(crate) fn thinking(choices: &[Choice], chosen: &Choice) -> Thought {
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
    pub(crate) const NOTHING: Self = Self {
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
    pub(crate) fn of(chosen: &Choice, thought: &Thought) -> Self {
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
    pub(crate) fn choice(&self) -> Choice {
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
    pub(crate) fn thought(&self) -> Thought {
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
pub(crate) fn sense(senses: &mut [i32], sensor: u32, value: i32) {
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
pub(crate) fn carried_enough(
    carried: u32,
    needed: u32,
    alone: bool,
    keeps: bool,
    yields: u32,
) -> bool {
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
pub(crate) fn carried_enough_for_me(carried: u32, needed: u32) -> bool {
    carried >= needed.max(1)
}

/// The order a hauler weighs loads in, the first three of its level and
/// of other levels (D-128, D-172): a load of what work worth doing takes
/// first, then the rest (D-182); of each, the fewest levels away, then
/// the nearest, then the first.
pub(crate) fn load_order(wanted: bool, levels: u32, away: i32, item: u32) -> (bool, u32, i32, u32) {
    (!wanted, levels, away, item)
}

/// The `few` first of `items` by `key`, in its order, as sorting them
/// all and taking the first would give, for keys that differ: without
/// sorting the rest, of thousands of loads (D-239).
pub(crate) fn first_few<T: Copy, K: Ord>(
    items: Vec<T>,
    few: usize,
    key: impl Fn(T) -> K,
) -> Vec<T> {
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
pub(crate) fn working_hand(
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
pub(crate) fn handing_hand(
    hands: &[u32],
    held_by: impl Fn(u32) -> Option<u32>,
    item: u32,
) -> Option<u32> {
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
pub(crate) fn handing(held: Option<u32>, ware: u32, pack: u32) -> (u32, u32, u32) {
    match held {
        Some(held) if held == ware => (PUT, ware, pack),
        Some(held) => (PUT, held, u32::MAX),
        None => (TAKE, ware, u32::MAX),
    }
}

/// Whether there are fewer of `kind`, of what there is (`have`), than a
/// thing asked for aloud takes, by `asked` (D-378).
pub(crate) fn short_of(
    kind: u32,
    asked: &BTreeMap<(u32, u32), u32>,
    have: &BTreeMap<u32, u32>,
) -> bool {
    asked
        .iter()
        .filter(|&(&(_, of), _)| of == kind)
        .any(|(_, &need)| have.get(&kind).copied().unwrap_or(0) < need)
}

/// Whether a recipe at the workshop numbered `at`, taking `makings`,
/// would leave its store, which holds `stored` of a kind, too few for a
/// thing asked for aloud there, taking the most of each kind `asked` says
/// by workshop and kind (D-378).
pub(crate) fn spends_asked(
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
    }
}
