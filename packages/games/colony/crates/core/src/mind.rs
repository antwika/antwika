//! A dwarf's inner life (D-82): its temper, its mood, and how they bend
//! what it wants.

use crate::components::Temper;

/// The temper of a dwarf that has none of its own (D-81), as `setting`
/// gives it: its `even_work`, `even_care`, `even_thrift`, `even_sloth`
/// and `even_talk` (D-409); `UNTUNED` if one is missing (D-390).
pub fn even(setting: impl Fn(&str) -> Option<i64>) -> Result<Temper, u32> {
    let get = |key: &str| {
        setting(key)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(crate::tuning::UNTUNED)
    };
    Ok(Temper {
        work: get("even_work")?,
        care: get("even_care")?,
        thrift: get("even_thrift")?,
        sloth: get("even_sloth")?,
        talk: get("even_talk")?,
    })
}

/// The bounds of a mood.
/// Not tuning: a unit numbers are counted in (D-390).
const MOOD: i32 = 1000;

/// How much each event moves a mood or a regard, and how far gone a
/// need is before it is hardship, as a system's settings have it
/// (D-103, D-390): each setting is named for its field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feelings {
    pub ate_meal: i32,
    pub ate_mushroom: i32,
    /// What food eaten sitting down lifts it (D-498).
    pub ate_seated: i32,
    pub drinking: i32,
    pub drinking_wild: i32,
    pub upset_food: i32,
    pub upset_water: i32,
    pub upset_every: i32,
    pub woke_rested: i32,
    pub found_gold: i32,
    pub fed_by_another: i32,
    pub hardship: i32,
    pub loss: i32,
    pub distress: i32,
    pub grief: i32,
    pub hard: i32,
    pub chatted: i32,
    pub warm_chat: i32,
    pub hearsay: i32,
    pub worked_beside: i32,
    pub fed_me: i32,
    pub wronged: i32,
    pub unwinding: i32,
    pub music: i32,
    pub played_with: i32,
    pub relished: i32,
    pub loathed: i32,
    pub wet_feet: i32,
    pub slept_rough: i32,
    /// Waking where it was disturbed, in noise or by strangers (D-502).
    pub slept_badly: i32,
    /// What an argument sinks the one who starts it, and cools each to
    /// the other (D-423).
    pub argued: i32,
    pub argue_cold: i32,
    /// The harm a miserable dwarf's blow does, and the care below which
    /// one strikes and breaks things (D-423).
    pub blow: i32,
    pub callous: i32,
    /// How much one is hated by who was fond of whom it went for the life of, and by
    /// whoever thinks it did (D-693).
    pub abhors: i32,
    pub suspects: i32,
    /// How far apart one of two dwarves' traits must be for them to clash,
    /// and what clashing cools each to the other, a tick worked beside it
    /// and a word heard from it (D-425).
    pub clash_apart: i32,
    pub clashed: i32,
    pub clash_chat: i32,
}

impl Feelings {
    /// The feelings `setting` gives, each by the key of its field: the
    /// composition's, none in the code (D-390); [`UNTUNED`] if one is
    /// missing or out of range.
    ///
    /// [`UNTUNED`]: crate::tuning::UNTUNED
    pub fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            ate_meal: get("ate_meal")?,
            ate_mushroom: get("ate_mushroom")?,
            ate_seated: get("ate_seated")?,
            drinking: get("drinking")?,
            drinking_wild: get("drinking_wild")?,
            upset_food: get("upset_food")?,
            upset_water: get("upset_water")?,
            upset_every: get("upset_every")?,
            woke_rested: get("woke_rested")?,
            found_gold: get("found_gold")?,
            fed_by_another: get("fed_by_another")?,
            hardship: get("hardship")?,
            loss: get("loss")?,
            distress: get("distress")?,
            grief: get("grief")?,
            hard: get("hard")?,
            chatted: get("chatted")?,
            warm_chat: get("warm_chat")?,
            hearsay: get("hearsay")?,
            worked_beside: get("worked_beside")?,
            fed_me: get("fed_me")?,
            wronged: get("wronged")?,
            unwinding: get("unwinding")?,
            music: get("music")?,
            played_with: get("played_with")?,
            relished: get("relished")?,
            loathed: get("loathed")?,
            wet_feet: get("wet_feet")?,
            slept_rough: get("slept_rough")?,
            slept_badly: get("slept_badly")?,
            argued: get("argued")?,
            argue_cold: get("argue_cold")?,
            blow: get("blow")?,
            callous: get("callous")?,
            abhors: get("abhors")?,
            suspects: get("suspects")?,
            clash_apart: get("clash_apart")?,
            clashed: get("clashed")?,
            clash_chat: get("clash_chat")?,
        })
    }
}

/// A mood a tick on: drifted back toward nothing, by a `fade`th of
/// itself and, every `ebb_every`th tick, by one more, so that even a
/// slight one fades; then moved by what happened, within its bounds.
/// A `fade`th of a mood smaller than `fade` is less than a point: it
/// drifts by one on as many ticks of each `fade` as the part of a point
/// is (D-438), so that it drifts by a `fade`th of itself on the whole.
pub fn moved(mood: i32, change: i32, tick: u64, (fade, ebb_every): (i32, u64)) -> i32 {
    let ebb = if tick.is_multiple_of(ebb_every.max(1)) {
        mood.signum()
    } else {
        0
    };
    // Spread evenly over the `fade` ticks: on the ticks where the
    // part's multiple comes round past a whole point again.
    let part = mood.checked_rem(fade).unwrap_or(0);
    let share = u64::from(part.unsigned_abs());
    let comes = u64::try_from(fade).ok().is_some_and(|fade| {
        tick.checked_rem(fade)
            .map(|turn| turn.saturating_mul(share))
            .and_then(|multiple| multiple.checked_rem(fade))
            .is_some_and(|left| left < share)
    });
    let drift = mood
        .checked_div(fade)
        .unwrap_or(0)
        .saturating_add(if comes { part.signum() } else { 0 });
    mood.saturating_sub(drift)
        .saturating_sub(ebb)
        .saturating_add(change)
        .clamp(-MOOD, MOOD)
}

/// The level of a mood its sheet tells (D-426): `shown` as it was, till
/// the `level` is `steady` from it, then the level.
pub fn shown(shown: i32, level: i32, steady: i32) -> i32 {
    if level.abs_diff(shown) >= steady.unsigned_abs() {
        level
    } else {
        shown
    }
}

/// The face a mood shows (D-83): 0 miserable, 1 glum, 2 even, 3 glad,
/// 4 content; even within `even` either way, glad or glum past it, and
/// content or miserable past `strong`.
pub fn look(mood: i32, (even, strong): (i32, i32)) -> u32 {
    match mood {
        _ if mood < strong.saturating_neg() => 0,
        _ if mood < even.saturating_neg() => 1,
        _ if mood <= even => 2,
        _ if mood <= strong => 3,
        _ => 4,
    }
}

/// A regard moved by what happened, within the bounds of a mood.
pub fn warmed(warmth: i32, change: i32) -> i32 {
    warmth.saturating_add(change).clamp(-MOOD, MOOD)
}

#[cfg(test)]
mod tests {
    /// A mood's fade and ebb, as the tuning has them.
    const EBB: (i32, u64) = (500, 8);

    use super::*;

    #[test]
    fn a_moods_sheet_tells_its_level_only_once_it_moves_steadily() {
        // D-426: within `steady` of what it told, it tells that still.
        assert_eq!(shown(500, 530, 60), 500);
        assert_eq!(shown(500, 441, 60), 500);
        assert_eq!(shown(500, 560, 60), 560);
        assert_eq!(shown(500, 440, 60), 440);
    }

    #[test]
    fn an_upset_stomach_harms_it_less_than_a_cut() {
        // D-448: a mushroom eaten raw, or water as nature has it, harms
        // the stomach less than a cut takes: harm past `cut_at` is a
        // wound that bleeds on the floor, and a young colony living on
        // wild mushrooms bled everywhere from its stomachs.
        let cut = crate::tuning::given::setting("injury", "cut_at").unwrap();
        for upset in ["upset_food", "upset_water"] {
            let harm = crate::tuning::given::setting("feel", upset).unwrap();
            assert!(harm < cut, "{upset} {harm} against a cut at {cut}");
        }
    }

    #[test]
    fn a_feeling_comes_from_the_setting_of_its_name() {
        // D-390: from the composition, `feel`'s settings; one changed,
        // that one; one missing or out of range, none.
        let given = crate::tuning::given::of("feel");
        let even = Feelings::of(&given).unwrap();
        assert_eq!(even.grief, -3);
        let bitter = Feelings::of(|key| if key == "grief" { Some(-9) } else { given(key) });
        assert_eq!(bitter, Ok(Feelings { grief: -9, ..even }));
        assert_eq!(
            Feelings::of(|key| (key != "grief").then(|| given(key)).flatten()),
            Err(crate::tuning::UNTUNED)
        );
        assert_eq!(
            Feelings::of(|_| Some(i64::MAX)),
            Err(crate::tuning::UNTUNED)
        );
    }

    #[test]
    fn a_mood_drifts_back_by_a_five_hundredth_of_itself() {
        assert_eq!(moved(1000, 0, 1, EBB), 998);
    }

    #[test]
    fn every_eighth_tick_a_mood_drifts_back_one_more_so_a_slight_one_fades_too() {
        // On ticks past its part of a point (D-438), the ebb alone.
        assert_eq!(
            (moved(100, 0, 207, EBB), moved(100, 0, 208, EBB)),
            (100, 99)
        );
        assert_eq!(
            (moved(-100, 0, 207, EBB), moved(-100, 0, 208, EBB)),
            (-100, -99)
        );
    }

    #[test]
    fn a_mood_smaller_than_the_fade_drifts_by_its_share_of_a_point_on_the_whole() {
        // D-438: a mood of 100 drifts by a point on 100 ticks of each 500,
        // a fifth of a point a tick, not none.
        assert_eq!((moved(100, 0, 99, EBB), moved(100, 0, 100, EBB)), (100, 99));
        assert_eq!(
            (moved(-100, 0, 1, EBB), moved(-100, 0, 5, EBB)),
            (-100, -99)
        );
        // Held down by a point every two ticks, it settles where its
        // drift back meets it, not at the fade's whole point, 500.
        let held = (0..20_000u64).fold(0, |mood, tick| {
            moved(mood, if tick % 2 == 0 { -1 } else { 0 }, tick, EBB)
        });
        assert!((-250..-150).contains(&held), "{held}");
    }

    #[test]
    fn a_mood_moves_by_what_happened() {
        assert_eq!(moved(0, 5, 1, EBB), 5);
    }

    #[test]
    fn a_mood_stays_within_its_bounds() {
        assert_eq!(
            (moved(0, -999, 1, EBB), moved(0, -1001, 1, EBB)),
            (-999, -1000)
        );
        assert_eq!((moved(0, 999, 1, EBB), moved(0, 1001, 1, EBB)), (999, 1000));
    }

    #[test]
    fn a_regard_warms_within_the_bounds_of_a_mood() {
        assert_eq!((warmed(990, 5), warmed(990, 20)), (995, 1000));
    }

    #[test]
    fn a_mood_shows_the_face_of_its_band() {
        assert_eq!(
            [-501, -500, -101, -100, 100, 101, 500, 501].map(|mood| look(mood, (100, 500))),
            [0, 1, 1, 2, 2, 3, 3, 4]
        );
    }
}
