//! The seasons of the land above (D-662): spring, summer, autumn and winter,
//! each so many ticks, by the tick alone. Under the open sky they have trees
//! and crops grow faster, slower or not at all, freeze the pools, and have a
//! dwarf with little on feel the cold. Below the surface there are none.

use super::*;
use crate::tuning::tuned;

/// Not tuning: numbers that name the seasons (D-390).
pub const SPRING: u32 = 0;
pub const SUMMER: u32 = 1;
pub const AUTUMN: u32 = 2;
pub const WINTER: u32 = 3;
/// What each is called in the settings.
const NAMES: [&str; 4] = ["spring", "summer", "autumn", "winter"];

antwika_abi::reads! {
    /// The components `seasons` reads.
    pub struct SeasonsReads {
        pool: crate::Pool,
        tile: crate::Tile,
    }
}

antwika_abi::writes! {
    /// The components `seasons` writes, and spawns.
    pub struct SeasonsWrites {
        season: crate::Season,
        ice: crate::Ice,
    }
}

/// The season at `tick`, each `lasts` ticks long, from a spring on, and how
/// many ticks of it are gone.
pub fn at(tick: u64, lasts: u64) -> (u32, u64) {
    let gone = tick.checked_div(lasts.max(1)).unwrap_or(0);
    let number = u32::try_from(gone & u64::from(WINTER)).unwrap_or(0);
    (number, tick.checked_rem(lasts.max(1)).unwrap_or(0))
}

/// The season now over the land above; none where there is no open sky, or
/// the seasons last no time.
pub fn now(kernel: &Kernel<'_>) -> Result<Option<(u32, u64)>, u32> {
    let (sky, lasts) = (tuned(kernel, "sky")?, tuned(kernel, "season_lasts")?);
    Ok(over(sky, lasts, kernel.tick()))
}

/// The season at `tick` under an open `sky`, if it is one, each `lasts` ticks.
pub fn over(sky: i64, lasts: i64, tick: u64) -> Option<(u32, u64)> {
    let lasts = u64::try_from(lasts).unwrap_or(0);
    (sky != 0 && lasts > 0).then(|| at(tick, lasts))
}

/// How much of `what` there is now, in hundredths of an even season's, as the
/// setting of its name and the season's says: `grows_winter` and the like.
pub fn share(kernel: &Kernel<'_>, what: &str) -> Result<u32, u32> {
    match now(kernel)? {
        Some((season, _)) => {
            let name = usize::try_from(season).ok().and_then(|at| NAMES.get(at));
            tuned(kernel, &format!("{what}_{}", name.unwrap_or(&"summer")))
        }
        None => Ok(100),
    }
}

/// How many more things to keep the cold out, of `warm`, one wearing `worn` of
/// them would want in the open: none but in winter.
pub fn cold(winter: bool, worn: usize, warm: u32) -> u32 {
    let worn = u32::try_from(worn).unwrap_or(u32::MAX);
    if winter { warm.saturating_sub(worn) } else { 0 }
}

/// Whether what is worn `on` there keeps the cold out: on the head, the trunk
/// and the limbs, not a ring or a belt.
pub fn warms(on: u32) -> bool {
    use crate::words::worn_on::{FEET, FRONT, HANDS, HEAD, LEGS, SHOULDERS, TORSO};
    [HEAD, SHOULDERS, TORSO, FRONT, HANDS, LEGS, FEET].contains(&on)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seasons_follow_each_other_and_come_round_again() {
        let seasons = [0, 899, 900, 2699, 2700, 3600].map(|tick| at(tick, 900));
        assert_eq!(
            seasons,
            [
                (SPRING, 0),
                (SPRING, 899),
                (SUMMER, 0),
                (AUTUMN, 899),
                (WINTER, 0),
                (SPRING, 0)
            ]
        );
    }

    #[test]
    fn winter_is_cold_to_who_has_little_on() {
        assert_eq!([0, 1, 3, 9].map(|worn| cold(true, worn, 4)), [4, 3, 1, 0]);
        assert_eq!(cold(false, 0, 4), 0);
        // None below the ground, nor where they last no time.
        assert_eq!(
            [(1, 9), (0, 9), (1, 0)].map(|(sky, lasts)| over(sky, lasts, 9)),
            [Some((1, 0)), None, None]
        );
        assert!(warms(words::worn_on::HEAD) && !warms(words::worn_on::FINGERS));
    }
}
