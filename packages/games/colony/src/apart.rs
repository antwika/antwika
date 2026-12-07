//! Taking things apart (D-163): a thing the colony has no more use for,
//! taken apart where it is made, by the trade that makes it, gives back
//! what it was joined of, its parts, whole, and what it was shaped of as
//! leftovers, less than went in, to be smelted, melted, ground or
//! pulped back into stuff. What only chemistry parts, an alloy, is taken
//! apart only so: electrum with salt, brass in the smelter's fire; what
//! nothing parts, bronze, steel, food, is never taken apart.
//!
//! A part's kind that wears has a life; a part comes back as worn as the
//! thing it came out of, and the recipe's `wears` hundredths of its life
//! more, or not at all once that wears it through; and a thing made of
//! worn parts is made as worn as the most worn of them.

use crate::components::Recipe;

/// What a recipe gives: what it makes, and, for one that takes a thing
/// apart, its other parts and leftovers; each kind and how many.
pub(crate) fn gives(recipe: &Recipe) -> Vec<(u32, u32)> {
    let mut gives = vec![(recipe.makes, recipe.yields.max(1))];
    if recipe.apart {
        gives.extend(
            [
                (recipe.makes2, recipe.yields2),
                (recipe.makes3, recipe.yields3),
            ]
            .into_iter()
            .filter(|&(_, count)| count > 0),
        );
    }
    gives
}

/// `used` of a life of `lasts`, as much of a life of `onto`.
fn share(used: u32, lasts: u32, onto: u32) -> u64 {
    u64::from(used)
        .saturating_mul(u64::from(onto))
        .checked_div(u64::from(lasts))
        .unwrap_or(0)
}

/// How worn a part of a life of `lasts` comes out of a thing worn `worn`,
/// its use and its life, if it wears, taken apart by a recipe that wears
/// its parts `wears` hundredths of their life: none, if that wears it
/// through.
pub(crate) fn part_wear(worn: Option<(u32, u32)>, wears: u32, lasts: u32) -> Option<u32> {
    let was = worn.map_or(0, |(used, life)| share(used, life, lasts));
    let more = u64::from(wears)
        .saturating_mul(u64::from(lasts))
        .checked_div(100)
        .unwrap_or(0);
    let used = was.saturating_add(more);
    (used < u64::from(lasts))
        .then(|| u32::try_from(used).ok())
        .flatten()
}

/// How worn a thing of a life of `lasts` is made of parts worn as
/// `parts`, each its use and its life: as the most worn of them.
pub(crate) fn made_wear(parts: impl IntoIterator<Item = (u32, u32)>, lasts: u32) -> u32 {
    parts
        .into_iter()
        .map(|(used, life)| share(used, life, lasts).min(u64::from(lasts.saturating_sub(1))))
        .max()
        .map_or(0, |used| u32::try_from(used).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_comes_back_as_worn_as_its_thing_and_more_or_not_at_all() {
        // New, out of a new thing: a quarter of its life gone.
        assert_eq!(part_wear(None, 25, 1000), Some(250));
        // Out of a thing worn half through: three quarters.
        assert_eq!(part_wear(Some((600, 1200)), 25, 1000), Some(750));
        // Worn through: gone.
        assert_eq!(part_wear(Some((900, 1200)), 25, 1000), None);
    }

    #[test]
    fn a_thing_is_made_as_worn_as_its_most_worn_part() {
        assert_eq!(made_wear([(250, 1000), (100, 1000)], 2400), 600);
        assert_eq!(made_wear([], 2400), 0, "of new parts, new");
    }

    #[test]
    fn a_recipe_that_takes_apart_gives_each_of_its_parts() {
        let recipe = Recipe {
            makes: 1,
            yields: 1,
            makes2: 2,
            yields2: 3,
            apart: true,
            ..Recipe::default()
        };
        assert_eq!(gives(&recipe), vec![(1, 1), (2, 3)]);
        let made = Recipe {
            apart: false,
            ..recipe
        };
        assert_eq!(gives(&made), vec![(1, 1)], "a recipe that makes, its one");
    }
}
