//! Practice (D-428): each job a dwarf finishes, at a workshop or a tile
//! of rock dug, counts toward its Skill at that job's role, which `craft`
//! and `dig` read to set how fast it works: the more jobs, the faster, up
//! to a most.

use super::*;

antwika_abi::reads! {
    /// The components `practice` reads.
    pub struct PracticeReads {
        crafting: crate::Crafting,
        toil: crate::Toil,
    }
}

antwika_abi::writes! {
    /// The components `practice` writes.
    pub struct PracticeWrites {
        skill: crate::Skill,
    }
}

/// `skill`, the words of a Skill, with a job of `role` more.
pub fn practised(skill: &mut [u32], role: u32) {
    if let Some(jobs) = usize::try_from(role).ok().and_then(|at| skill.get_mut(at)) {
        *jobs = jobs.saturating_add(1);
    }
}

/// The jobs of `role` in `skill`, the words of a Skill; none if it has
/// none.
pub fn jobs(skill: Option<&[u32]>, role: u32) -> u32 {
    skill
        .zip(usize::try_from(role).ok())
        .and_then(|(skill, at)| skill.get(at).copied())
        .unwrap_or(0)
}

/// The pace, in hundredths of its plain one, `pace` makes with `jobs` done
/// of the work: `step` hundredths more a job, `most` more at the most.
pub fn skilled(pace: u32, jobs: u32, (step, most): (u32, u32)) -> u32 {
    let more = jobs.saturating_mul(step).min(most);
    nature::paced(pace, nature::PLAIN.saturating_add(more))
}
