//! What dwarves say (D-92).
//!
//! A dwarf speaks with a working mouth that holds nothing, at most once
//! every so often, and only to tell one in earshot what it does not
//! remember hearing from it (D-408). Spent, it cries for help. Talking
//! with a friend beside it, every few turns, it talks for its own sake
//! or says what it feels about another dwarf it feels strongly about.
//! Otherwise, with another dwarf in earshot, it says what it would
//! trade, or tells where a mushroom or a coin lies, the latest it saw
//! itself or, knowing none, the latest it was told of, once. What
//! it was only told it passes on a tile off, as like as not, so news
//! loses its detail the further it goes (D-101). Each dwarf's want of
//! company runs down while it is alone and awake, not asleep (D-196), and
//! fills as it talks and is talked to. Asleep, it says nothing (D-424).

use common_components::speech::{CALL, DEATH, FAREWELL, HELP, OFFER, TELL, WANT};

/// How talkative a dwarf is is counted in thousandths of an even one's.
/// Not tuning: a unit numbers are counted in (D-390).
pub const THOUSANDTHS: u64 = 1000;

/// What drives a dwarf to say something, as the composition sets it
/// (D-409): the urge of each kind of thing it might say, in thousandths,
/// what each tick of silence adds, what work takes away, and what the
/// urge must come to, as talkative as it is, for it to speak.
#[derive(Clone, Copy, Debug)]
pub struct Urges {
    pub help: u32,
    pub bargain: u32,
    pub tell: u32,
    pub chat: u32,
    pub silence: u32,
    pub hush: u32,
    pub speak_at: u32,
}

impl Urges {
    /// Whether a dwarf `talkative` thousandths of an even one, `silent`
    /// ticks since it last spoke, `busy` at work or not, says something
    /// of `topic`.
    pub fn speaks(&self, topic: u32, silent: u32, talkative: u32, busy: bool) -> bool {
        let of_it = match topic {
            // News of a death waits for nothing (D-532).
            HELP | CALL | DEATH | FAREWELL => self.help,
            OFFER | WANT => self.bargain,
            TELL => self.tell,
            _ => self.chat,
        };
        let urge = of_it
            .saturating_add(silent.saturating_mul(self.silence))
            .saturating_sub(if busy { self.hush } else { 0 });
        let felt = u64::from(urge).saturating_mul(u64::from(talkative)) / THOUSANDTHS;
        felt >= u64::from(self.speak_at)
    }
}

/// The task of talking with a friend (D-92).
/// Not tuning: a number that names it (D-390).
pub const TALKING: u32 = 5;

antwika_abi::reads! {
    /// The components `talk` reads.
    pub struct TalkReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        recall: crate::Recall,
        regard: crate::Regard,
        heard: crate::Heard,
        attached: crate::Attached,
        mouth: crate::Mouth,
        health: crate::Health,
        energy: crate::Energy,
        kind: crate::Kind,
        stack: crate::Stack,
        vital: crate::Vital,
        edible: crate::Edible,
        digs: crate::Digs,
        barter: crate::Barter,
        rest: crate::Rest,
        temper: crate::Temper,
        loss: crate::Loss,
        buried: crate::Buried,
    }
}

antwika_abi::writes! {
    /// The components `talk` writes, and those it spawns with.
    pub struct TalkWrites {
        chatter: crate::Chatter,
    }
    spawns {
        utterance: crate::Utterance,
        tile: crate::Tile,
        position: crate::Position,
    }
}
