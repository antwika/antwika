//! A dwarf's mind as data (D-117): the rules it weighs what it could do
//! by, and the habits its working hand follows, as `scripts/worlds.py`
//! compiled them from `data/minds/dwarf.ron` and the other species' into the world; and the
//! stack machine their expressions run on.

use crate::components::{Branch, Habit, Op, Rule, Sense};
use crate::words::{ops, place_sensors, sensors, settings};

/// What a dwarf senses of itself, by the vocabulary's sensors, then the
/// senses it makes of them.
pub type Senses = Vec<i32>;
/// What it senses of a place it weighs, by the place sensors.
pub type PlaceSenses = [i32; place_sensors::NAMES.len()];
/// The colony's settings, by the vocabulary's.
pub type Settings = [i32; settings::NAMES.len()];

/// No expression: one that holds, and is worth nothing.
/// Not tuning: a number that names it (D-390).
pub const NONE: u32 = u32::MAX;

/// The colony's senses, rules, habits with their branches, and the steps
/// of each expression, all in order.
#[derive(Default)]
pub struct Policy {
    pub senses: Vec<Sense>,
    pub rules: Vec<Rule>,
    pub habits: Vec<(Habit, Vec<Branch>)>,
    pub exprs: Vec<Vec<Op>>,
}

impl Policy {
    /// The policy of these senses, rules, habits, branches and steps, in
    /// any order.
    pub fn new(
        mut senses: Vec<Sense>,
        mut rules: Vec<Rule>,
        mut habits: Vec<Habit>,
        mut branches: Vec<Branch>,
        mut steps: Vec<Op>,
    ) -> Self {
        senses.sort_by_key(|sense| sense.sensor);
        rules.sort_by_key(|rule| rule.number);
        habits.sort_by_key(|habit| habit.number);
        branches.sort_by_key(|branch| (branch.habit, branch.index));
        steps.sort_by_key(|op| (op.expr, op.index));
        let mut exprs: Vec<Vec<Op>> = Vec::new();
        for op in steps {
            let expr = usize::try_from(op.expr).unwrap_or(usize::MAX);
            if exprs.len() <= expr {
                exprs.resize(expr.saturating_add(1), Vec::new());
            }
            exprs
                .get_mut(expr)
                .into_iter()
                .for_each(|steps| steps.push(op));
        }
        let habits = habits
            .into_iter()
            .map(|habit| {
                let its = branches
                    .iter()
                    .filter(|branch| branch.habit == habit.number)
                    .copied()
                    .collect();
                (habit, its)
            })
            .collect();
        Self {
            senses,
            rules,
            habits,
            exprs,
        }
    }

    /// The value of the expression `expr`, of what a dwarf senses of
    /// itself and of `place`, and the settings: worked on a stack, every
    /// sum saturating and a share of nothing nothing; none, nothing.
    pub fn value(
        &self,
        expr: u32,
        senses: &Senses,
        place: &PlaceSenses,
        settings: &Settings,
    ) -> i32 {
        let steps = usize::try_from(expr)
            .ok()
            .and_then(|expr| self.exprs.get(expr));
        // As deep as it has steps at the most: a few words here, or, for an
        // expression longer than any the minds have, a list (D-479). A list
        // made for each of the thousands a tick was a tenth of a thought.
        let steps = steps.map_or(&[][..], Vec::as_slice);
        let mut few = [0_i64; FEW];
        let mut more = Vec::new();
        let room = if steps.len() <= FEW {
            &mut few[..]
        } else {
            more.resize(steps.len(), 0);
            &mut more[..]
        };
        let mut stack = Stack { room, depth: 0 };
        for op in steps {
            let read = |words: &[i32]| {
                usize::try_from(op.arg)
                    .ok()
                    .and_then(|index| words.get(index))
                    .copied()
                    .map_or(0, i64::from)
            };
            let word = match op.code {
                ops::NUMBER => Some(i64::from(op.arg)),
                ops::SENSOR => Some(read(senses)),
                ops::PLACE => Some(read(place)),
                ops::SETTING => Some(read(settings)),
                ops::NOT => Some(i64::from(stack.pop() == 0)),
                _ => None,
            };
            if let Some(word) = word {
                stack.push(word);
                continue;
            }
            let b = stack.pop();
            let a = stack.pop();
            stack.push(match op.code {
                ops::ADD => a.saturating_add(b),
                ops::SUB => a.saturating_sub(b),
                ops::MUL => a.saturating_mul(b),
                ops::DIV => a.checked_div(b).unwrap_or(0),
                ops::MIN => a.min(b),
                ops::MAX => a.max(b),
                ops::LESS => i64::from(a < b),
                ops::AT_LEAST => i64::from(a >= b),
                ops::SAME => i64::from(a == b),
                ops::BOTH => i64::from(a != 0 && b != 0),
                _ => i64::from(a != 0 || b != 0),
            });
        }
        // Worked in wide numbers, so that a square of thousandths does not
        // overflow; the value is as near as a word holds.
        let value = stack.pop();
        i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
    }

    /// What a dwarf senses, as long as the vocabulary's sensors and the
    /// senses made of them, all nothing yet.
    pub fn senses(&self) -> Senses {
        let made = self
            .senses
            .iter()
            .map(|sense| sense.sensor.saturating_add(1));
        let most = made
            .max()
            .map_or(0, |most| usize::try_from(most).unwrap_or(0));
        vec![0; most.max(sensors::NAMES.len())]
    }

    /// The senses it makes of what it senses, in order, each from those
    /// before it.
    pub fn make_sense(&self, senses: &mut Senses, settings: &Settings) {
        let nowhere = [0; place_sensors::NAMES.len()];
        for sense in &self.senses {
            let value = self.value(sense.expr, senses, &nowhere, settings);
            crate::tasks::sense(senses, sense.sensor, value);
        }
    }

    /// Whether the expression `expr` holds; none always does.
    pub fn holds(
        &self,
        expr: u32,
        senses: &Senses,
        place: &PlaceSenses,
        settings: &Settings,
    ) -> bool {
        expr == NONE || self.value(expr, senses, place, settings) != 0
    }
}

/// How many steps an expression has whose stack is made without a list.
const FEW: usize = 64;

/// The words an expression is worked on, the last on top.
struct Stack<'a> {
    room: &'a mut [i64],
    depth: usize,
}

impl Stack<'_> {
    fn push(&mut self, word: i64) {
        // Always room: there is as much as the expression has steps.
        let top = self.room.get_mut(self.depth);
        top.into_iter().for_each(|top| *top = word);
        self.depth = self.depth.saturating_add(1);
    }

    /// The last word, taken off; nothing, of none.
    fn pop(&mut self) -> i64 {
        let Some(below) = self.depth.checked_sub(1) else {
            return 0;
        };
        self.depth = below;
        self.room.get(below).copied().unwrap_or(0)
    }
}

/// A sense that is so or not, as a sensor reads it.
pub fn so(yes: bool) -> i32 {
    i32::from(yes)
}

/// A count, as a sensor reads it.
pub fn many(count: u32) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

#[cfg(any(test, feature = "testing"))]
/// The colony's own policy, as its world holds it.
pub fn colony() -> Policy {
    let (senses, rules, habits, branches, steps) = colony_parts();
    Policy::new(senses, rules, habits, branches, steps)
}

#[cfg(any(test, feature = "testing"))]
/// A policy's senses, rules, habits, branches and steps.
pub type Parts = (Vec<Sense>, Vec<Rule>, Vec<Habit>, Vec<Branch>, Vec<Op>);

#[cfg(any(test, feature = "testing"))]
/// The colony's senses, rules, habits, branches and steps, as its world
/// holds them.
pub fn colony_parts() -> Parts {
    let world = include_str!("../../../data/world.ron");
    let field = |line: &str, key: &str| -> u32 {
        let start = line
            .find(&format!("\"{key}\": Int("))
            .expect("the field is there");
        let rest = &line[start.saturating_add(key.len()).saturating_add(8)..];
        let number: i64 = rest[..rest.find(')').expect("closes")]
            .parse()
            .expect("a number");
        u32::try_from(number.rem_euclid(1 << 32)).expect("fits in a word")
    };
    let of = |name: &'static str| {
        world
            .lines()
            .filter(move |line| line.contains(&format!("{{\"{name}\": ")))
    };
    // The dwarf's, species 0 (D-157).
    let dwarfs = |line: &&str| !line.contains("\"species\": Int(") || field(line, "species") == 0;
    let rules = of("Rule")
        .filter(dwarfs)
        .map(|line| Rule {
            number: field(line, "number"),
            task: field(line, "task"),
            places: field(line, "places"),
            when: field(line, "when"),
            score: field(line, "score"),
            pays: field(line, "pays"),
            species: 0,
        })
        .collect();
    let habits = of("Habit")
        .filter(dwarfs)
        .map(|line| Habit {
            number: field(line, "number"),
            part: field(line, "part"),
            when: field(line, "when"),
            species: 0,
        })
        .collect();
    let branches = of("Branch")
        .map(|line| Branch {
            habit: field(line, "habit"),
            index: field(line, "index"),
            holding: field(line, "holding"),
            when: field(line, "when"),
            act: field(line, "act"),
            object: field(line, "object"),
            count: field(line, "count"),
        })
        .collect();
    let steps = of("Op")
        .map(|line| Op {
            expr: field(line, "expr"),
            index: field(line, "index"),
            code: field(line, "code"),
            arg: field(line, "arg").cast_signed(),
        })
        .collect();
    let senses = of("Sense")
        .filter(dwarfs)
        .map(|line| Sense {
            sensor: field(line, "sensor"),
            expr: field(line, "expr"),
            species: 0,
        })
        .collect();
    (senses, rules, habits, branches, steps)
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    /// The value of the expression of these steps, of a dwarf sensing 7
    /// with its first sensor, a place sensed at 3 and settings of 2.
    fn value(steps: &[(u32, i32)]) -> i32 {
        policy(steps).value(
            0,
            &vec![7],
            &[3; place_sensors::NAMES.len()],
            &[2; settings::NAMES.len()],
        )
    }

    /// The policy with only the expression of these steps, numbered 0.
    fn policy(steps: &[(u32, i32)]) -> Policy {
        let steps = (0..)
            .zip(steps)
            .map(|(index, &(code, arg))| Op {
                expr: 0,
                index,
                code,
                arg,
            })
            .collect();
        Policy::new(Vec::new(), Vec::new(), Vec::new(), Vec::new(), steps)
    }

    /// `a` and `b` worked by the op `code`.
    fn of(code: u32, a: i32, b: i32) -> i32 {
        value(&[(ops::NUMBER, a), (ops::NUMBER, b), (code, 0)])
    }

    fn holds(steps: &[(u32, i32)]) -> bool {
        policy(steps).holds(
            0,
            &vec![],
            &[0; place_sensors::NAMES.len()],
            &[0; settings::NAMES.len()],
        )
    }

    #[test]
    fn an_expression_reads_numbers_senses_place_senses_and_settings() {
        assert_eq!(
            [ops::NUMBER, ops::SENSOR, ops::PLACE, ops::SETTING].map(|code| value(&[(code, 0)])),
            [0, 7, 3, 2]
        );
    }

    #[test]
    fn a_sensor_that_is_not_there_reads_nothing() {
        assert_eq!(
            (value(&[(ops::SENSOR, 0)]), value(&[(ops::SENSOR, 1)])),
            (7, 0)
        );
    }

    #[test]
    fn an_op_works_on_the_two_last_on_the_stack() {
        assert_eq!(
            [ops::ADD, ops::SUB, ops::MUL, ops::DIV, ops::MIN, ops::MAX].map(|code| of(code, 7, 2)),
            [9, 5, 14, 3, 2, 7]
        );
    }

    #[test]
    fn an_expression_however_long_is_worked_whole() {
        // D-479: a hundred ones, then a sum of them all; and one that takes
        // more than there is.
        let ones = std::iter::repeat_n((ops::NUMBER, 1), 100);
        let sums = std::iter::repeat_n((ops::ADD, 0), 99);
        let steps: Vec<(u32, i32)> = ones.chain(sums).collect();
        assert_eq!(value(&steps), 100);
        assert_eq!(value(&[(ops::NUMBER, 3), (ops::ADD, 0), (ops::ADD, 0)]), 3);
    }

    #[test]
    fn a_share_of_nothing_is_nothing() {
        assert_eq!((of(ops::DIV, 7, 1), of(ops::DIV, 7, 0)), (7, 0));
    }

    #[test]
    fn a_comparison_is_one_if_so_and_nothing_if_not() {
        let so_and_not =
            |code, yes: (i32, i32), no: (i32, i32)| (of(code, yes.0, yes.1), of(code, no.0, no.1));
        assert_eq!(so_and_not(ops::LESS, (2, 3), (3, 3)), (1, 0));
        assert_eq!(so_and_not(ops::AT_LEAST, (3, 3), (2, 3)), (1, 0));
        assert_eq!(so_and_not(ops::SAME, (3, 3), (2, 3)), (1, 0));
        assert_eq!(so_and_not(ops::BOTH, (7, 1), (7, 0)), (1, 0));
        assert_eq!(so_and_not(ops::EITHER, (7, 0), (0, 0)), (1, 0));
    }

    #[test]
    fn not_holds_of_nothing_only() {
        let not = |a| holds(&[(ops::NUMBER, a), (ops::NOT, 0)]);
        assert_eq!((not(0), not(1)), (true, false));
    }

    #[test]
    fn no_expression_holds_and_is_worth_nothing() {
        let settings = [0; settings::NAMES.len()];
        let place = [0; place_sensors::NAMES.len()];
        let none = policy(&[]);
        assert!(none.holds(NONE, &vec![], &place, &settings));
        assert_eq!(none.value(NONE, &vec![], &place, &settings), 0);
    }

    #[test]
    fn an_op_on_an_empty_stack_takes_nothing() {
        assert_eq!(value(&[(ops::ADD, 0)]), 0);
    }

    #[test]
    fn worked_in_wide_numbers_a_square_of_thousandths_does_not_overflow() {
        let square = |a| {
            value(&[
                (ops::NUMBER, a),
                (ops::NUMBER, a),
                (ops::MUL, 0),
                (ops::NUMBER, 1000),
                (ops::DIV, 0),
            ])
        };
        assert_eq!(square(100_000), 10_000_000);
    }

    #[test]
    fn a_value_past_a_word_is_as_near_as_a_word_holds() {
        assert_eq!(
            (of(ops::ADD, i32::MAX, 1), of(ops::SUB, i32::MIN, 1)),
            (i32::MAX, i32::MIN)
        );
    }

    #[test]
    fn a_sense_that_is_so_reads_one_and_one_that_is_not_nothing() {
        assert_eq!((so(true), so(false)), (1, 0));
    }

    #[test]
    fn a_count_reads_as_near_as_a_word_holds() {
        assert_eq!((many(5), many(u32::MAX)), (5, i32::MAX));
    }

    /// What the colony makes of these senses, as the sense `name` of its
    /// minds.
    fn made(name: &str, given: &[(u32, i32)]) -> i32 {
        let minds = include_str!("../../../data/minds/dwarf.ron");
        let start = minds.find("    senses: [").expect("the senses are there");
        let index = minds[start..]
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("(name: \""))
            .position(|rest| rest.starts_with(&format!("{name}\"")))
            .expect("made");
        let policy = colony();
        let mut senses = policy.senses();
        for &(sensor, value) in given {
            crate::tasks::sense(&mut senses, sensor, value);
        }
        // The room kept at 3000, the colony's other settings none, and
        // the weights its rules are written with as the tuning has them.
        let mut settings = [0; settings::NAMES.len()];
        for (value, name) in settings.iter_mut().zip(settings::NAMES).skip(11) {
            *value = crate::tuning::given::setting("tasks", name)
                .and_then(|value| i32::try_from(value).ok())
                .unwrap();
        }
        let room = usize::try_from(settings::UNLOAD_ROOM).unwrap();
        *settings.get_mut(room).unwrap() = 3000;
        policy.make_sense(&mut senses, &settings);
        senses[sensors::NAMES.len() + index]
    }

    #[test]
    fn a_drive_is_bent_by_mood_half_again_at_its_most_content_and_half_at_its_most_miserable() {
        let work = |mood| made("work", &[(sensors::WORK_DRIVE, 150), (sensors::MOOD, mood)]);
        assert_eq!((work(0), work(1000), work(-5000)), (150, 225, 75));
    }

    #[test]
    fn a_dwarf_is_burdened_past_the_room_it_keeps_with_something_to_put_down() {
        let burdened = |room, ballast| {
            made(
                "burdened",
                &[(sensors::CARRY_ROOM, room), (sensors::BALLAST, ballast)],
            )
        };
        assert_eq!((burdened(2999, 1), burdened(3000, 1)), (1, 0));
        assert_eq!(burdened(2999, 0), 0, "nothing to put down");
    }

    /// The names of the rules or habits of the colony's minds.
    fn names(list: &str) -> Vec<String> {
        let minds = include_str!("../../../data/minds/dwarf.ron");
        let start = minds
            .find(&format!("    {list}: ["))
            .expect("the list is there");
        minds[start..]
            .lines()
            .skip(1)
            .take_while(|line| !line.starts_with("    ]"))
            .filter_map(|line| line.trim_start().strip_prefix("(name: \""))
            .map(|rest| rest[..rest.find('"').expect("closes")].to_string())
            .collect()
    }

    /// The names the sheet's row `label` shows.
    fn listed(label: &str) -> Vec<String> {
        let appearance = include_str!("../../../data/appearance.ron");
        let line = appearance
            .lines()
            .find(|line| line.contains(&format!("(label: \"{label}\"")))
            .expect("the sheet has the row");
        let start = line.find("values: [").expect("named") + 9;
        line[start..start + line[start..].find(']').expect("closes")]
            .split(", ")
            .map(|name| name.trim_matches('"').to_string())
            .collect()
    }

    #[test]
    fn the_colony_policy_has_every_rule_and_habit_of_its_minds() {
        let policy = colony();
        assert_eq!(
            (policy.rules.len(), policy.habits.len()),
            (names("rules").len(), names("habits").len())
        );
    }

    #[test]
    fn the_sheet_names_the_rules_as_the_minds_do_then_nothing() {
        assert_eq!(
            listed("Chose"),
            [names("rules"), vec!["nothing".into()]].concat()
        );
    }

    #[test]
    fn the_sheet_names_the_habits_as_the_minds_do_then_resting() {
        assert_eq!(
            listed("Habit"),
            [names("habits"), vec!["resting".into()]].concat()
        );
    }
}
