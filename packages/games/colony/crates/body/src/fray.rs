//! The `fray` system.

use colony_core::fray::{FrayReads, FrayWrites, lands};
#[allow(unused_imports)]
use colony_core::*;

/// The fighting kernel (D-539). Settings: `strike_every`, the ticks between a
/// dwarf's blows; `fists`, what one does with bare hands, and `pick_share`,
/// how much of a pick's speed its blow does more, one part in so many;
/// `misses`, of a hundred blows, how many land on nothing; `dwarf_aim` and
/// `beast_aim`, one blow in how many tells, as [`lands`] has it; and
/// `carcass_lasts`, the ticks a dead creature lies before its hides are all
/// that is left.
pub struct Fighting;

impl CpuKernel for Fighting {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = FrayReads::of(kernel);
        let strike_every: u32 = tuned::<u32>(kernel, "strike_every")?.max(1);
        let (fists, pick_share): (u32, u32) =
            (tuned(kernel, "fists")?, tuned(kernel, "pick_share")?);
        let misses: u32 = tuned(kernel, "misses")?;
        let aims: (u32, u32) = (tuned(kernel, "dwarf_aim")?, tuned(kernel, "beast_aim")?);
        let carcass_lasts: u32 = tuned(kernel, "carcass_lasts")?;
        let frailty = colony_core::aging::Frailty::of(|key| tuned(kernel, key))?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let thing = |slot: u32| entity(generations, slot);
        let noted = |note: Note| PluginCommand::Spawn(vec![(FrayWrites::note, note.to_words())]);
        let Some(FrayWrites {
            beast: beasts,
            harm: harms,
            ..
        }) = FrayWrites::of(kernel)
        else {
            return Err(1);
        };
        let bites: BTreeMap<u32, Beast> = beasts
            .entries()
            .map(|(slot, words)| (slot, Beast::read(words)))
            .collect();
        let mut commands: Vec<PluginCommand> = Vec::new();
        // Each blow struck this tick, by whom, at whom and how hard.
        let at_it = entries(reading.dwarf)
            .map(|(slot, words)| (slot, Mind::read(words)))
            .filter(|(_, mind)| mind.working && (mind.task == HUNT || mind.task == FIGHT));
        for (striker, mind) in at_it {
            let victim = mind.aid.slot;
            let bite = bites.get(&striker);
            let every = bite.map_or(strike_every, |beast| beast.every.max(1));
            let due = now
                .wrapping_add(striker.wrapping_mul(7))
                .is_multiple_of(every);
            if !due || !living.lives(striker) || !living.lives(victim) {
                continue;
            }
            let roll = random_u32(seed, tick, striker, 41);
            if roll.checked_rem(100) < Some(misses) {
                continue;
            }
            let blow = bite.map_or_else(
                || {
                    let hands = links.parts_of(striker);
                    let held = hands
                        .iter()
                        .filter(|&&part| reading.hand.get(part).is_some());
                    let pick = held
                        .filter_map(|&hand| catalogue.digs(links.held_by(hand)?))
                        .max()
                        .unwrap_or(0);
                    let years = reading
                        .age
                        .get(striker)
                        .map_or(0, |words| Age::read(words).years);
                    let arm = fists.saturating_add(pick.checked_div(pick_share).unwrap_or(0));
                    nature::paced(arm, frailty.vigour(years))
                },
                |beast| beast.harm,
            );
            let parts = links.parts_of(victim);
            let sound: Vec<u32> = parts
                .iter()
                .copied()
                .filter(|&part| reading.health.get(part).is_some())
                .collect();
            let vital: Vec<u32> = sound
                .iter()
                .copied()
                .filter(|&part| reading.vital.get(part).is_some())
                .collect();
            let aim = if bite.is_some() { aims.1 } else { aims.0 };
            let part = lands(&sound, &vital, random_u32(seed, tick, striker, 42), aim);
            part.and_then(|part| value_mut(harms, part))
                .into_iter()
                .for_each(|words| Harm { amount: blow }.write(words));
            // The first bite in a while is told of.
            if bite.is_some() {
                let told = note(thing(victim), chronicle::ATTACKED, thing(striker), now, 0);
                let before = chronicle::known(reading.note, &told, carcass_lasts);
                commands.extend((!before).then(|| noted(told)));
            }
        }
        // A dwarf killed by one, and one killed by a dwarf; and what is left
        // of it in time.
        for (slot, words) in beasts.entries() {
            let mut beast = Beast::read(words);
            let mind = reading.dwarf.get(slot).map(Mind::read).unwrap_or_default();
            if living.lives(slot) {
                let prey = mind.aid.slot;
                if mind.task == HUNT && reading.dwarf.get(prey).is_some() && !living.lives(prey) {
                    let told = note(thing(prey), chronicle::SLAIN, thing(slot), now, 0);
                    let before = chronicle::known(reading.note, &told, u32::MAX);
                    commands.extend((!before).then(|| noted(told)));
                }
                continue;
            }
            if beast.died == 0 {
                beast.died = now.max(1);
                beast.write(words);
                let slayer = entries(reading.dwarf)
                    .map(|(slayer, words)| (slayer, Mind::read(words)))
                    .find(|(_, mind)| mind.task == FIGHT && mind.aid.slot == slot);
                commands.extend(slayer.map(|(slayer, _)| {
                    noted(note(thing(slayer), chronicle::SLEW, thing(slot), now, 0))
                }));
                continue;
            }
            if now.wrapping_sub(beast.died) < carcass_lasts {
                continue;
            }
            // All of it, with whatever it held, has given what is in it back to
            // the earth first, as a seed sown does (`tasks`), and then is gone.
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
            if whole.iter().any(|&part| holds(part)) {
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
