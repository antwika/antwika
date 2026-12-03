//! Forgetting the story (D-102): each Note lasts `keep` ticks, and of
//! those about one body, only the `most` newest stay; either unlimited
//! at 0. Nothing decides from notes, so how long they last changes only
//! what a sheet shows. It need not run every tick (D-97).

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel};
use common_components::Note;
use common_components::rules::entity;
use std::collections::BTreeMap;

/// The chronicle kernel.
pub struct Chronicle;

antwika_abi::reads! {
    /// The components `chronicle` reads.
    pub struct ChronicleReads {}
}

antwika_abi::writes! {
    /// The components `chronicle` writes.
    pub struct ChronicleWrites {
        note: crate::Note,
    }
}

impl CpuKernel for Chronicle {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let keep = u32::try_from(kernel.setting("keep", 0)).unwrap_or(0);
        let most = usize::try_from(kernel.setting("most", 0)).unwrap_or(0);
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let Some(ChronicleWrites { note: notes, .. }) = ChronicleWrites::of(kernel) else {
            return Err(1);
        };
        let mut forgotten = Vec::new();
        let mut about: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
        for (slot, words) in notes.entries() {
            let note = Note::read(words);
            if keep > 0 && now.wrapping_sub(note.when) > keep {
                forgotten.push(slot);
            } else {
                about
                    .entry(note.who.slot)
                    .or_default()
                    .push((note.when, slot));
            }
        }
        for mut kept in about.into_values().filter(|_| most > 0) {
            // The newest first; past the most, the rest go.
            kept.sort_unstable_by(|a, b| b.cmp(a));
            forgotten.extend(kept.into_iter().skip(most).map(|(_, slot)| slot));
        }
        forgotten.sort_unstable();
        for slot in forgotten {
            kernel.command(&PluginCommand::Despawn(entity(generations, slot)));
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::entity::Entity;
    use antwika_test_kit::{column, despawned, run_system};
    use common_components::chronicle::{HURT, note};

    #[test]
    fn notes_last_so_long_and_each_body_keeps_its_newest() {
        let system = system("chronicle");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let about = |who, when| note(Entity::new(who, 0), HURT, Entity::NONE, when, 1).to_words();
        // Ticks run from 0: a note "when" u32::MAX - n was n + 1 ticks ago.
        let mut writes = [column(
            Note::WORDS as u32,
            &[
                (10, &about(1, u32::MAX - 200)),
                (11, &about(1, u32::MAX - 5)),
                (12, &about(1, u32::MAX - 3)),
                (13, &about(1, u32::MAX - 1)),
                (14, &about(2, u32::MAX - 9)),
            ],
        )];
        let config = BTreeMap::from([("keep".to_string(), 100), ("most".to_string(), 2)]);
        let commands = run_system(system.as_ref(), &[], &mut writes, 20, &config).unwrap();
        // Note 10 is too old; of body 1's others, 11 is the oldest past two.
        assert_eq!(despawned(&commands), vec![10, 11]);
        let all = run_system(system.as_ref(), &[], &mut writes, 20, &BTreeMap::new()).unwrap();
        assert!(all.is_empty(), "unlimited, all stay");
    }
}
