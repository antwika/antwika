//! A dwarf's inner life (D-82): its temper, its mood, and how they bend
//! what it wants.

use crate::components::Temper;

/// The temper of a dwarf that has none of its own: work 150, care 400,
/// a coin 6, tiredness weighing seven tenths (D-81).
pub const EVEN: Temper = Temper {
    work: 150,
    care: 400,
    thrift: 6,
    sloth: 700,
};

/// The bounds of a mood.
const MOOD: i32 = 1000;

/// How a mood moves on events (D-82).
pub const ATE_MEAL: i32 = 150;
pub const ATE_MUSHROOM: i32 = 80;
pub const DRINKING: i32 = 1;
pub const WOKE_RESTED: i32 = 100;
pub const FOUND_GOLD: i32 = 10;
pub const FED_BY_ANOTHER: i32 = 200;
pub const HARDSHIP: i32 = -1;
pub const LOSS: i32 = -1;
pub const DISTRESS: i32 = -1;
/// How a mood falls each tick a dwarf sees one dead, twice for a friend
/// (D-95).
pub const GRIEF: i32 = -3;
/// How far gone a need is before it is hardship.
pub const HARD: i32 = 400;

/// How a mood moves on talk heard, and how much company weighs when
/// it is wanted (D-92).
pub const CHATTED: i32 = 20;
pub const SOCIAL: i32 = 500;

/// How regard moves on events: talk heard warms to the speaker; gossip
/// moves a listener a tenth of the way the speaker feels.
pub const WARM_CHAT: i32 = 5;
pub const HEARSAY: i32 = 10;

/// How regard moves on events.
pub const WORKED_BESIDE: i32 = 1;
pub const FED_ME: i32 = 400;
/// How regard falls toward one that shoved it (D-95).
pub const WRONGED: i32 = -150;

/// How much each event moves a mood or a regard, and how far gone a
/// need is before it is hardship, as a system's settings have it
/// (D-103): each setting is named for its field and defaults to the
/// constant of the same name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feelings {
    pub ate_meal: i32,
    pub ate_mushroom: i32,
    pub drinking: i32,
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
}

impl Feelings {
    /// The feelings `setting` gives: a setting's value by its key, or
    /// the default given.
    pub fn of(setting: impl Fn(&str, i64) -> i64) -> Self {
        let get = |key: &str, default: i32| {
            i32::try_from(setting(key, i64::from(default))).unwrap_or(default)
        };
        Self {
            ate_meal: get("ate_meal", ATE_MEAL),
            ate_mushroom: get("ate_mushroom", ATE_MUSHROOM),
            drinking: get("drinking", DRINKING),
            woke_rested: get("woke_rested", WOKE_RESTED),
            found_gold: get("found_gold", FOUND_GOLD),
            fed_by_another: get("fed_by_another", FED_BY_ANOTHER),
            hardship: get("hardship", HARDSHIP),
            loss: get("loss", LOSS),
            distress: get("distress", DISTRESS),
            grief: get("grief", GRIEF),
            hard: get("hard", HARD),
            chatted: get("chatted", CHATTED),
            warm_chat: get("warm_chat", WARM_CHAT),
            hearsay: get("hearsay", HEARSAY),
            worked_beside: get("worked_beside", WORKED_BESIDE),
            fed_me: get("fed_me", FED_ME),
            wronged: get("wronged", WRONGED),
        }
    }
}

/// A drive bent by mood: half again at its most content, half at its
/// most miserable.
pub fn bent(drive: u32, mood: i32) -> i32 {
    let scale = i64::from(mood.clamp(-MOOD, MOOD))
        .checked_div(2)
        .unwrap_or(0)
        .saturating_add(1000);
    let bent = i64::from(drive)
        .saturating_mul(scale)
        .checked_div(1000)
        .unwrap_or(0);
    i32::try_from(bent).unwrap_or(i32::MAX)
}

/// A mood a tick on: drifted back toward nothing, by a five-hundredth of
/// itself and, every eighth tick, by one more, so that even a slight one
/// fades; then moved by what happened, within its bounds.
pub fn moved(mood: i32, change: i32, tick: u64) -> i32 {
    let ebb = if tick.is_multiple_of(8) {
        mood.signum()
    } else {
        0
    };
    mood.saturating_sub(mood.checked_div(500).unwrap_or(0))
        .saturating_sub(ebb)
        .saturating_add(change)
        .clamp(-MOOD, MOOD)
}

/// How warmly a dwarf must think of another to be glad to see it beside
/// it, with a heart shown (D-83).
pub const FOND: i32 = 100;

/// The face a mood shows (D-83): 0 miserable, 1 glum, 2 even, 3 glad,
/// 4 content.
pub fn look(mood: i32) -> u32 {
    match mood {
        ..-500 => 0,
        -500..-100 => 1,
        -100..=100 => 2,
        101..=500 => 3,
        _ => 4,
    }
}

/// A regard moved by what happened, within the bounds of a mood.
pub fn warmed(warmth: i32, change: i32) -> i32 {
    warmth.saturating_add(change).clamp(-MOOD, MOOD)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feelings_come_from_settings_or_default_to_the_constants() {
        let even = Feelings::of(|_, default| default);
        assert_eq!(
            (even.ate_meal, even.grief, even.wronged),
            (ATE_MEAL, GRIEF, WRONGED)
        );
        let bitter = Feelings::of(|key, default| if key == "grief" { -9 } else { default });
        assert_eq!(bitter, Feelings { grief: -9, ..even });
        let wild = Feelings::of(|_, _| i64::MAX);
        assert_eq!(wild, even, "out of range, the constant");
    }

    #[test]
    fn mood_bends_drives_drifts_home_and_stays_in_bounds() {
        assert_eq!(bent(150, 0), 150);
        assert_eq!(bent(150, 1000), 225, "content: half again");
        assert_eq!(bent(150, -5000), 75, "miserable: half");
        assert_eq!(moved(1000, 0, 1), 998, "drifts back");
        assert_eq!(moved(1000, 0, 8), 997);
        assert_eq!(moved(100, 0, 8), 99, "a slight one fades too");
        assert_eq!(moved(-999, -50, 1), -1000);
        assert_eq!(moved(0, ATE_MEAL, 8), 150);
        assert_eq!(warmed(990, FED_ME), 1000);
        assert_eq!([-900, -300, 0, 300, 900].map(look), [0, 1, 2, 3, 4]);
    }
}
