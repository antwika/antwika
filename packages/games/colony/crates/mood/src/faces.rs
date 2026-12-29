//! The `faces` system.

use colony_core::faces::{FacesReads, FacesWrites};
#[allow(unused_imports)]
use colony_core::*;

/// The faces kernel (D-83): each dwarf's face shows its mood, and its
/// heart shows while a dwarf it thinks warmly of stands beside it.
pub struct Faces;

impl CpuKernel for Faces {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FacesReads::of(kernel);
        // How warmly a dwarf must think of another to show a heart (D-83).
        let fond: i32 = colony_core::tuning::tuned(kernel, "fond")?;
        let shown: (i32, i32) = (
            colony_core::tuning::tuned(kernel, "face_even")?,
            colony_core::tuning::tuned(kernel, "face_strong")?,
        );
        let FacesReads {
            attached,
            mood: moods,
            regard: regards,
            walker: walkers,
            fond: fonds,
            dead: deads,
            ..
        } = reading;
        let links = Links::shared(kernel.frame(), attached, kernel.generations());
        let Some(FacesWrites {
            face: faces,
            hide: hides,
            ..
        }) = FacesWrites::of(kernel)
        else {
            return Err(1);
        };
        let mood_of = |body: u32| moods.get(body).map_or(0, |words| Mood::read(words).level);
        let at = |body: u32| {
            walkers
                .get(body)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y))
        };
        for (part, words) in faces.entries() {
            let mood = links.body(part).map_or(0, mood_of);
            Face {
                look: mind::look(mood, shown),
            }
            .write(words);
        }
        // Whom each body is fond of, filed by body once a run, not
        // searched for each part (D-135).
        let mut fond_of: std::collections::BTreeMap<u32, Vec<u32>> =
            std::collections::BTreeMap::new();
        for regard in regards.values.chunks(Regard::WORDS).map(Regard::read) {
            if regard.warmth >= fond && deads.get(regard.whom.slot).is_none() {
                fond_of
                    .entry(regard.who.slot)
                    .or_default()
                    .push(regard.whom.slot);
            }
        }
        for (part, words) in hides.entries() {
            // No heart over one of the dead, nor for one (D-531).
            let body = links
                .body(part)
                .filter(|&body| fonds.get(part).is_some() && deads.get(body).is_none());
            let near_friend = body.is_some_and(|body| {
                fond_of
                    .get(&body)
                    .into_iter()
                    .flatten()
                    .any(|&whom| at(body).zip(at(whom)).is_some_and(|(a, b)| near(a, b)))
            });
            Hide {
                hidden: !near_friend,
            }
            .write(words);
        }
        Ok(())
    }
}
