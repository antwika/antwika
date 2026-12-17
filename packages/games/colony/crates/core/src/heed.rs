//! What a mind heeds (D-105): how vividly each dwarf, and the trader,
//! holds each memory, which perceive forgets the least vivid of first.
//! Food weighs always, once ripe (D-153), and the more the hungrier the
//! one remembering it;
//! anything seen weighs what was felt seeing it, fading in time. A
//! dwarf's tool it holds as vividly as can be, never to lose track of it
//! (D-115).

use super::*;

antwika_abi::reads! {
    /// The components `heed` reads.
    pub struct HeedReads {
        recall: crate::Recall,
        mood: crate::Mood,
        energy: crate::Energy,
        stomach: crate::Stomach,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        dwarf: crate::Mind,
    }
}

antwika_abi::writes! {
    /// The components `heed` writes.
    pub struct HeedWrites {
        vivid: crate::Vivid,
    }
}

/// How a mind weighs what it remembers, from the system's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub food: u32,
    pub hunger: i32,
    pub stirred: u32,
    pub fade: u32,
}

impl Weights {
    /// The weights `setting` gives, each by the key of its field: the
    /// composition's, none in the code (D-390).
    pub fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            food: get("food")?,
            hunger: setting("hunger")
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)?,
            stirred: get("stirred")?,
            fade: get("fade")?,
        })
    }

    /// How strongly a mind at `mood` feels what it sees.
    pub fn felt(self, mood: i32) -> u32 {
        mood.unsigned_abs()
            .saturating_mul(self.stirred)
            .checked_div(1000)
            .unwrap_or(0)
    }

    /// How vivid a memory is at `now`: what was felt `since`, less what
    /// has faded of it, and, for food, what food weighs and how hungry
    /// (`starving`) the mind is.
    pub fn amount(self, vivid: Vivid, now: u32, food: bool, starving: i32) -> u32 {
        let faded = now
            .wrapping_sub(vivid.since)
            .checked_div(self.fade)
            .unwrap_or(0);
        let needed = if food {
            self.food
                .saturating_add(u32::try_from(starving).unwrap_or(0))
        } else {
            0
        };
        vivid.felt.saturating_sub(faded).saturating_add(needed)
    }
}
