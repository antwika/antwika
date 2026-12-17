//! Practice (D-428): each job a dwarf finishes, at a workshop or a tile
//! of rock dug, counts toward its Skill at that job's role, which `craft`
//! and `dig` read to set how fast it works: the more jobs, the faster, up
//! to a most.

use super::*;

/// The practice kernel.
pub struct Practise;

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
pub(crate) fn practised(skill: &mut [u32], role: u32) {
    if let Some(jobs) = usize::try_from(role).ok().and_then(|at| skill.get_mut(at)) {
        *jobs = jobs.saturating_add(1);
    }
}

/// The jobs of `role` in `skill`, the words of a Skill; none if it has
/// none.
pub(crate) fn jobs(skill: Option<&[u32]>, role: u32) -> u32 {
    skill
        .zip(usize::try_from(role).ok())
        .and_then(|(skill, at)| skill.get(at).copied())
        .unwrap_or(0)
}

/// The pace, in hundredths of its plain one, `pace` makes with `jobs` done
/// of the work: `step` hundredths more a job, `most` more at the most.
pub(crate) fn skilled(pace: u32, jobs: u32, (step, most): (u32, u32)) -> u32 {
    let more = jobs.saturating_mul(step).min(most);
    nature::paced(pace, nature::PLAIN.saturating_add(more))
}

impl CpuKernel for Practise {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = PracticeReads::of(kernel);
        let now = u32::try_from(kernel.tick() & u64::from(u32::MAX)).unwrap_or(0);
        // Each job finished this tick, and its role.
        let finished: Vec<(u32, u32)> = entries(reading.crafting)
            .map(|(slot, words)| (slot, Crafting::read(words)))
            .filter(|(_, job)| job.done == now && job.took > 0)
            .map(|(slot, job)| (slot, job.job))
            .chain(
                entries(reading.toil)
                    .map(|(slot, words)| (slot, Toil::read(words)))
                    .filter(|(_, toil)| toil.done == now && toil.took > 0)
                    .map(|(slot, _)| (slot, roles::MINER)),
            )
            .collect();
        let Some(PracticeWrites { skill: skills, .. }) = PracticeWrites::of(kernel) else {
            return Err(1);
        };
        for (slot, role) in finished {
            if let Some(words) = value_mut(skills, slot) {
                practised(words, role);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_job_done_counts_and_quickens_the_work_up_to_a_most() {
        // D-428: a job of role 2 counted; a role past the list, nothing.
        let mut skill = vec![0; 4];
        practised(&mut skill, 2);
        practised(&mut skill, 2);
        practised(&mut skill, 9);
        assert_eq!(skill, vec![0, 0, 2, 0]);
        assert_eq!(jobs(Some(&skill), 2), 2);
        assert_eq!(jobs(None, 2), 0);
        assert_eq!(jobs(Some(&skill), 9), 0);
        // A plain pace, 2 hundredths a job, 50 at most.
        assert_eq!(skilled(100, 0, (2, 50)), 100);
        assert_eq!(skilled(100, 10, (2, 50)), 120);
        assert_eq!(skilled(100, 99, (2, 50)), 150);
        assert_eq!(skilled(120, 10, (2, 50)), 144);
    }
}
