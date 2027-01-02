//! The `fray` system.

use colony_core::fray::{FrayReads, FrayWrites};
#[allow(unused_imports)]
use colony_core::*;

/// The kernel of those a fight has killed (D-539): each told of; and a dead
/// creature lies for `carcass_lasts` ticks before its hides are all that is
/// left. The blows are `melee`'s.
pub struct Fallen;

impl CpuKernel for Fallen {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = FrayReads::of(kernel);
        let carcass_lasts: u32 = tuned(kernel, "carcass_lasts")?;
        let tick = kernel.tick();
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let thing = |slot: u32| entity(generations, slot);
        let noted = |note: Note| PluginCommand::Spawn(vec![(FrayWrites::note, note.to_words())]);
        let Some(FrayWrites { beast: beasts, .. }) = FrayWrites::of(kernel) else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // Those told of as killed by one: once, however many were after it (D-646).
        let notes = entries(reading.note).map(|(_, words)| Note::read(words));
        let mut slain: BTreeSet<Entity> = notes
            .filter(|note| note.what == chronicle::SLAIN)
            .map(|note| note.who)
            .collect();
        // A dwarf killed by one, and one killed by a dwarf; and what is left
        // of it in time.
        for (slot, words) in beasts.entries() {
            let mut beast = Beast::read(words);
            let mind = reading.dwarf.get(slot).map(Mind::read).unwrap_or_default();
            if living.lives(slot) {
                let prey = mind.aid.slot;
                if mind.task == HUNT && reading.dwarf.get(prey).is_some() && !living.lives(prey) {
                    let told = note(thing(prey), chronicle::SLAIN, thing(slot), now, 0);
                    commands.extend(slain.insert(told.who).then(|| noted(told)));
                }
                continue;
            }
            if beast.died == 0 {
                beast.died = now.max(1);
                beast.write(words);
                // Whoever of those at it did it the most harm: it may have bled
                // for a while since, and they gone about something else.
                let slayer = entries(reading.fighter)
                    .map(|(slayer, words)| (slayer, Fighter::read(words)))
                    .filter(|(_, it)| it.foe.slot == slot && it.harm > 0)
                    .max_by_key(|&(slayer, it)| (it.harm, slayer));
                commands.extend(slayer.map(|(slayer, _)| {
                    noted(note(thing(slayer), chronicle::SLEW, thing(slot), now, 0))
                }));
                continue;
            }
            // It lies a while; and all of it, with whatever it held, has given
            // what is in it back to the earth, as a seed sown does (`tasks`), and then is gone.
            let whole: Vec<u32> = reading
                .attached
                .slots
                .iter()
                .copied()
                .filter(|&part| links.root(part).0 == slot && part != slot)
                .chain([slot])
                .collect();
            let holds = |part: u32| {
                let energy = reading.energy.get(part).map(Energy::read);
                let water = reading.water.get(part).map(Water::read);
                energy.is_some_and(|it| it.amount > 0) || water.is_some_and(|it| it.amount > 0)
            };
            let lies = now.wrapping_sub(beast.died) < carcass_lasts;
            if lies || whole.iter().any(|&part| holds(part)) {
                continue;
            }
            let lay = reading.walker.get(slot).map(Walker::read);
            commands.extend(lay.filter(|_| beast.hides > 0).map(|at| {
                let hides = Stack {
                    kind: content::kinds::LEATHER,
                    count: beast.hides,
                };
                let (x, y, z) = (at.x, at.y, at.z);
                let position = Position {
                    z,
                    ..Position::at(x, y)
                };
                PluginCommand::Spawn(vec![
                    (FrayWrites::stack, hides.to_words()),
                    (FrayWrites::attached, Attached::default().to_words()),
                    (FrayWrites::tile, Tile { x, y, z }.to_words()),
                    (FrayWrites::position, position.to_words()),
                ])
            }));
            commands.extend(
                whole
                    .iter()
                    .map(|&part| PluginCommand::Despawn(thing(part))),
            );
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
