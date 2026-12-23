//! What makes each dwarf itself (D-162): a temper drawn within its
//! species' bounds, a knack and a fumble among the roles, a food it
//! relishes and one it loathes, a pastime it loves best, and its
//! strength. A child takes after one parent or the other in each, but
//! its knack and fumble are its own.

use crate::components::{Nature, Natures, Sex, Temper};
use antwika_domain::storage::ColumnRef;

/// Hundredths: a pace or a strength as its species' plain one.
/// Not tuning: a unit numbers are counted in (D-390).
pub const PLAIN: u32 = 100;

/// The bounds natures are drawn within, the first the world holds; none
/// if it holds none.
pub fn natures_of(column: ColumnRef<'_>) -> Option<Natures> {
    crate::tasks::entries(column)
        .map(|(_, words)| Natures::read(words))
        .next()
}

/// What a nature is drawn from: the roles a knack or fumble may be for,
/// the kinds of food a dwarf may relish or loathe, and the pastimes it
/// may love.
#[derive(Clone, Debug, Default)]
pub struct Choices {
    pub roles: Vec<u32>,
    pub foods: Vec<u32>,
    pub pastimes: Vec<u32>,
}

/// One of `from`, by `roll`; none if there are none.
fn one_of(from: &[u32], roll: u32) -> Option<u32> {
    let at = usize::try_from(roll).ok()?.checked_rem(from.len())?;
    from.get(at).copied()
}

/// One of `from` besides `not`, by `roll`; none if there is no other.
fn other_than(from: &[u32], not: Option<u32>, roll: u32) -> Option<u32> {
    let rest: Vec<u32> = from
        .iter()
        .copied()
        .filter(|&one| Some(one) != not)
        .collect();
    one_of(&rest, roll)
}

/// A number from `least` to `most`, each as likely, by `roll`.
fn within(least: u32, most: u32, roll: u32) -> u32 {
    let span = most.saturating_sub(least).saturating_add(1);
    least.saturating_add(roll.checked_rem(span).unwrap_or(0))
}

/// A newcomer's temper and nature, within `bounds`, of `choices`, each
/// trait by `roll` of its own number: its fumble never the role it
/// `comes` for.
pub fn draw(
    bounds: &Natures,
    choices: &Choices,
    comes: u32,
    roll: &dyn Fn(u32) -> u32,
) -> (Temper, Nature) {
    let temper = Temper {
        work: within(bounds.work_least, bounds.work_most, roll(0)),
        care: within(bounds.care_least, bounds.care_most, roll(1)),
        thrift: within(bounds.thrift_least, bounds.thrift_most, roll(2)),
        sloth: within(bounds.sloth_least, bounds.sloth_most, roll(3)),
        // How talkative, by a roll of its own after the others, so that
        // they draw as they did (D-409).
        talk: within(bounds.talk_least, bounds.talk_most, roll(10)),
    };
    let (knack, fumble) = talents(choices, comes, &|salt| roll(salt.saturating_add(4)));
    let fare = one_of(&choices.foods, roll(6));
    let (likes, dislikes) = tastes(choices, comes, (knack, fumble), &|salt| {
        roll(salt.saturating_add(11))
    });
    let nature = Nature {
        knack,
        fumble,
        fare: fare.unwrap_or(u32::MAX),
        loathes: other_than(&choices.foods, fare, roll(7)).unwrap_or(u32::MAX),
        pastime: one_of(&choices.pastimes, roll(8)).unwrap_or(u32::MAX),
        strength: within(bounds.strength_least, bounds.strength_most, roll(9)),
        likes,
        dislikes,
    };
    (temper, nature)
}

/// A dwarf's sex (D-469): one or the other, as likely, by `roll` of its
/// own number, after every trait's, so that they draw as they did.
pub fn sex(roll: &dyn Fn(u32) -> u32) -> Sex {
    Sex {
        number: roll(20) & 1,
    }
}

/// The number of a [`Sex`] that bears a child, the mother; the other's is
/// the father's. Not tuning: what a number means (D-390).
pub const FEMALE: u32 = 1;

/// The first name from `least` on for one of `sex` (D-469): in the names
/// the appearance lists, a female's and a male's take turns, a female's
/// first.
pub fn name_from(least: u32, sex: Sex) -> u32 {
    let first = u32::from(sex.number != FEMALE);
    least.saturating_add((least ^ first) & 1)
}

/// Of two dwarves of the sexes `(a, b)`, each if it has one, whether they
/// may have a child together (D-469), a female and a male, and whether it
/// is the first who is the mother; none if they may not.
pub fn mother_first((a, b): (Option<Sex>, Option<Sex>)) -> Option<bool> {
    let (a, b) = (a?.number == FEMALE, b?.number == FEMALE);
    (a != b).then_some(a)
}

/// A knack and a fumble of `choices`' roles, by `roll`: two roles apart,
/// the fumble never `comes`; none, `u32::MAX`, where there are too few.
fn talents(choices: &Choices, comes: u32, roll: &dyn Fn(u32) -> u32) -> (u32, u32) {
    let knack = one_of(&choices.roles, roll(0)).unwrap_or(u32::MAX);
    let open: Vec<u32> = choices
        .roles
        .iter()
        .copied()
        .filter(|&role| role != knack && role != comes)
        .collect();
    (knack, one_of(&open, roll(1)).unwrap_or(u32::MAX))
}

/// The kinds of work a dwarf likes and dislikes besides its knack and
/// fumble, a bit a role, by `roll` (D-428): two of `choices`' roles it
/// likes, and one it dislikes, never the role it `comes` for.
fn tastes(
    choices: &Choices,
    comes: u32,
    (knack, fumble): (u32, u32),
    roll: &dyn Fn(u32) -> u32,
) -> (u32, u32) {
    let open = |not: &[u32]| -> Vec<u32> {
        choices
            .roles
            .iter()
            .copied()
            .filter(|role| !not.contains(role))
            .collect()
    };
    let first = one_of(&open(&[knack, fumble]), roll(0)).unwrap_or(u32::MAX);
    let second = one_of(&open(&[knack, fumble, first]), roll(1)).unwrap_or(u32::MAX);
    let disliked =
        one_of(&open(&[knack, fumble, first, second, comes]), roll(2)).unwrap_or(u32::MAX);
    let bit = |role: u32| 1_u32.checked_shl(role).unwrap_or(0);
    (bit(first) | bit(second), bit(disliked))
}

/// A child's temper and nature, of its parents' `mother` and `father`:
/// its temper whole from one, its tastes in food from one, its pastime
/// and its strength each from one, by `roll`; its knack and fumble its
/// own, of `choices`.
pub fn inherit(
    (mother, father): ((Temper, Nature), (Temper, Nature)),
    choices: &Choices,
    roll: &dyn Fn(u32) -> u32,
) -> (Temper, Nature) {
    let from = |salt: u32| {
        if roll(salt).is_multiple_of(2) {
            mother
        } else {
            father
        }
    };
    let (temper, _) = from(0);
    let (_, tastes) = from(1);
    let (_, pastime) = from(2);
    let (_, strength) = from(3);
    let (knack, fumble) = talents(choices, u32::MAX, &|salt| roll(salt.saturating_add(4)));
    // Its likes and dislikes of work its own, as its talents (D-428).
    let (likes, dislikes) = self::tastes(choices, u32::MAX, (knack, fumble), &|salt| {
        roll(salt.saturating_add(11))
    });
    let nature = Nature {
        knack,
        fumble,
        fare: tastes.fare,
        loathes: tastes.loathes,
        pastime: pastime.pastime,
        strength: strength.strength,
        likes,
        dislikes,
    };
    (temper, nature)
}

/// The pace, in hundredths of its plain one, at which a dwarf of
/// `nature` works at the trade of `role`: `knack` at its knack, `fumble`
/// at its fumble, plain else, or without a nature.
pub fn pace(nature: Option<Nature>, role: u32, (knack, fumble): (u32, u32)) -> u32 {
    match nature {
        Some(nature) if nature.knack == role => knack,
        Some(nature) if nature.fumble == role => fumble,
        _ => PLAIN,
    }
}

/// `amount` at `pace` hundredths.
pub fn paced(amount: u32, pace: u32) -> u32 {
    amount.saturating_mul(pace) / PLAIN
}

/// What a dwarf of `nature` makes of a thing of `kind`: 1 if it
/// relishes it or loves it best to pass the time with, -1 if it loathes
/// it, 0 else.
pub fn liking(nature: Option<Nature>, kind: u32) -> i32 {
    match nature {
        Some(nature) if nature.fare == kind || nature.pastime == kind => 1,
        Some(nature) if nature.loathes == kind => -1,
        _ => 0,
    }
}

/// What a dwarf of `nature` makes of the work of `role`: 1 at its knack
/// or a kind of work it likes, -1 at its fumble or one it dislikes
/// (D-428), 0 else.
pub fn taste_for(nature: Option<Nature>, role: u32) -> i32 {
    let bit = |bits: u32| bits.checked_shr(role).is_some_and(|bits| bits & 1 == 1);
    match nature {
        Some(nature) if nature.knack == role || bit(nature.likes) => 1,
        Some(nature) if nature.fumble == role || bit(nature.dislikes) => -1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds() -> Natures {
        Natures {
            work_least: 100,
            work_most: 220,
            care_least: 250,
            care_most: 700,
            thrift_least: 6,
            thrift_most: 12,
            sloth_least: 600,
            sloth_most: 1000,
            strength_least: 80,
            strength_most: 125,
            talk_least: 300,
            talk_most: 1700,
        }
    }

    fn choices() -> Choices {
        Choices {
            roles: vec![0, 2, 3],
            foods: vec![20, 21],
            pastimes: vec![30],
        }
    }

    #[test]
    fn a_nature_is_drawn_within_its_species_bounds_each_trait_by_its_own_roll() {
        let (temper, nature) = draw(&bounds(), &choices(), 0, &|salt| salt);
        assert_eq!(
            (temper.work, temper.care, temper.thrift, temper.sloth),
            (100, 251, 8, 603)
        );
        assert_eq!(nature.strength, 89);
        let (temper, nature) = draw(&bounds(), &choices(), 0, &|_| u32::MAX);
        assert!((100..=220).contains(&temper.work) && (80..=125).contains(&nature.strength));
    }

    #[test]
    fn only_a_female_and_a_male_may_have_a_child_and_each_is_named_as_it_is() {
        // D-469.
        let of = |number| Some(Sex { number });
        assert_eq!(mother_first((of(FEMALE), of(0))), Some(true));
        assert_eq!(mother_first((of(0), of(FEMALE))), Some(false));
        assert_eq!(mother_first((of(0), of(0))), None);
        assert_eq!(mother_first((of(FEMALE), of(FEMALE))), None);
        assert_eq!(mother_first((None, of(0))), None, "one of neither");
        assert_eq!(sex(&|_| 6), Sex { number: 0 });
        assert_eq!(sex(&|_| 7), Sex { number: FEMALE });
        // Names even for a female, odd for a male, never one before.
        let female = Sex { number: FEMALE };
        assert_eq!((name_from(6, female), name_from(7, female)), (6, 8));
        let male = Sex { number: 0 };
        assert_eq!((name_from(6, male), name_from(7, male)), (7, 7));
    }

    #[test]
    fn a_dwarf_never_fumbles_its_knack_nor_the_role_it_comes_for() {
        for roll in 0..12 {
            let (_, nature) = draw(&bounds(), &choices(), 2, &|_| roll);
            assert_ne!(nature.knack, nature.fumble);
            assert_ne!(nature.fumble, 2);
        }
    }

    #[test]
    fn a_dwarf_loathes_another_food_than_it_relishes_if_there_is_another() {
        let (_, nature) = draw(&bounds(), &choices(), 0, &|_| 0);
        assert_eq!((nature.fare, nature.loathes, nature.pastime), (20, 21, 30));
        let one = Choices {
            foods: vec![20],
            ..choices()
        };
        let (_, nature) = draw(&bounds(), &one, 0, &|_| 0);
        assert_eq!(
            (nature.fare, nature.loathes),
            (20, u32::MAX),
            "none to loathe"
        );
        let (_, nature) = draw(&bounds(), &Choices::default(), 0, &|_| 0);
        assert_eq!(
            (nature.knack, nature.fare, nature.pastime),
            (u32::MAX, u32::MAX, u32::MAX)
        );
    }

    #[test]
    fn a_child_takes_after_one_parent_or_the_other_in_each_but_its_talents() {
        let parent = |work, fare, pastime, strength| {
            (
                Temper {
                    work,
                    ..Temper::default()
                },
                Nature {
                    knack: 9,
                    fumble: 9,
                    fare,
                    loathes: fare.saturating_add(1),
                    pastime,
                    strength,
                    ..Nature::default()
                },
            )
        };
        let (mother, father) = (parent(100, 20, 30, 90), parent(200, 40, 50, 110));
        // Even rolls take after the mother, odd the father.
        let (temper, nature) = inherit((mother, father), &choices(), &|salt| salt);
        assert_eq!((temper.work, nature.fare, nature.loathes), (100, 40, 41));
        assert_eq!((nature.pastime, nature.strength), (30, 110));
        assert!(choices().roles.contains(&nature.knack) && nature.knack != 9);
    }

    #[test]
    fn a_dwarf_likes_two_kinds_of_work_and_dislikes_one_besides_its_talents() {
        // D-428: never its knack, its fumble nor the role it comes for
        // among them; glad at what it likes, sour at what it dislikes.
        let choices = Choices {
            roles: (0..8).collect(),
            ..choices()
        };
        for seed in 0..20_u32 {
            let roll = |salt: u32| seed.wrapping_mul(97).wrapping_add(salt.wrapping_mul(31));
            let (_, nature) = draw(&bounds(), &choices, 2, &roll);
            assert_eq!(nature.likes.count_ones(), 2, "{nature:?}");
            assert_eq!(nature.dislikes.count_ones(), 1, "{nature:?}");
            assert_eq!(nature.likes & nature.dislikes, 0);
            for role in [nature.knack, nature.fumble] {
                assert_eq!(
                    (nature.likes | nature.dislikes) >> role & 1,
                    0,
                    "{nature:?}"
                );
            }
            assert_eq!(nature.dislikes >> 2 & 1, 0, "not the role it comes for");
            let liked = nature.likes.trailing_zeros();
            let disliked = nature.dislikes.trailing_zeros();
            assert_eq!(taste_for(Some(nature), liked), 1);
            assert_eq!(taste_for(Some(nature), disliked), -1);
        }
        assert_eq!(taste_for(None, 3), 0);
    }

    #[test]
    fn a_dwarf_works_faster_at_its_knack_and_slower_at_its_fumble() {
        let nature = Nature {
            knack: 2,
            fumble: 3,
            ..Nature::default()
        };
        let paces = (150, 70);
        assert_eq!(pace(Some(nature), 2, paces), 150);
        assert_eq!(pace(Some(nature), 3, paces), 70);
        assert_eq!(pace(Some(nature), 0, paces), PLAIN);
        assert_eq!(pace(None, 2, paces), PLAIN, "without a nature, plain");
        assert_eq!(paced(100, 150), 150);
        assert_eq!(
            (taste_for(Some(nature), 2), taste_for(Some(nature), 3)),
            (1, -1)
        );
    }

    #[test]
    fn a_dwarf_likes_its_fare_and_pastime_and_not_what_it_loathes() {
        let nature = Nature {
            fare: 20,
            loathes: 21,
            pastime: 30,
            ..Nature::default()
        };
        let likes = |kind| liking(Some(nature), kind);
        assert_eq!((likes(20), likes(30), likes(21), likes(22)), (1, 1, -1, 0));
        assert_eq!(liking(None, 20), 0);
    }
}
