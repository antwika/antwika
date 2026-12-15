//! Faces and hearts: what a dwarf feels, shown over it (D-83).

use super::*;

/// The faces kernel (D-83): each dwarf's face shows its mood, and its
/// heart shows while a dwarf it thinks warmly of stands beside it.
pub struct Faces;

antwika_abi::reads! {
    /// The components `faces` reads.
    pub struct FacesReads {
        attached: crate::Attached,
        mood: crate::Mood,
        regard: crate::Regard,
        walker: crate::Walker,
        fond: crate::Fond,
    }
}

antwika_abi::writes! {
    /// The components `faces` writes.
    pub struct FacesWrites {
        face: crate::Face,
        hide: crate::Hide,
    }
}

impl CpuKernel for Faces {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = FacesReads::of(kernel);
        // How warmly a dwarf must think of another to show a heart (D-83).
        let fond: i32 = crate::tuning::tuned(kernel, "fond")?;
        let shown: (i32, i32) = (
            crate::tuning::tuned(kernel, "face_even")?,
            crate::tuning::tuned(kernel, "face_strong")?,
        );
        let FacesReads {
            attached,
            mood: moods,
            regard: regards,
            walker: walkers,
            fond: fonds,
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
            if regard.warmth >= fond {
                fond_of
                    .entry(regard.who.slot)
                    .or_default()
                    .push(regard.whom.slot);
            }
        }
        for (part, words) in hides.entries() {
            let body = links.body(part).filter(|_| fonds.get(part).is_some());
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
