//! The `compost` system.

#[allow(unused_imports)]
use colony_core::*;

antwika_abi::reads! {
    /// The components `compost` reads.
    pub struct CompostReads {
        stack: colony_core::Stack,
        attached: colony_core::Attached,
        tile: colony_core::Tile,
        mark: colony_core::Mark,
        kind: colony_core::Kind,
        sort: colony_core::Sort,
    }
}

antwika_abi::writes! {
    /// The components `compost` spawns with: it writes none.
    pub struct CompostWrites {
    }
    spawns {
        stack: colony_core::Stack,
        attached: colony_core::Attached,
        tile: colony_core::Tile,
        position: colony_core::Position,
    }
}

/// The compost kernel (D-512): what lies on a stockpile kept for waste rots
/// there. Every `compost_every` ticks, on each level, `compost_of` of it, or
/// as many times that as `compost_share` of it is, becomes as much fertile
/// soil, lying where the last of it lay. Settings: those.
pub struct Compost;

impl CpuKernel for Compost {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        use colony_core::tuning::tuned;
        let reading = CompostReads::of(kernel);
        let every: u64 = tuned::<u64>(kernel, "compost_every")?.max(1);
        let (of, share): (u32, u32) = (
            tuned::<u32>(kernel, "compost_of")?.max(1),
            tuned::<u32>(kernel, "compost_share")?.max(1),
        );
        let sky = tuned::<i32>(kernel, "sky")? != 0;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        if !tick.is_multiple_of(every) {
            return Ok(());
        }
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let waste = content::kinds::FOOD_SCRAPS;
        let sort = entries(reading.kind)
            .find(|(_, words)| Kind::read(words).number == waste)
            .and_then(|(slot, _)| reading.sort.get(slot))
            .map(|words| Sort::read(words).number.saturating_add(1));
        let place = |slot: u32| {
            let tile = Tile::read(reading.tile.get(slot)?);
            Some((tile.x, tile.y, tile.z))
        };
        let heap: BTreeSet<Spot> = entries(reading.mark)
            .map(|(slot, words)| (slot, Mark::read(words)))
            .filter(|(_, mark)| {
                mark.kind == PILE_MARK && (mark.what == 0 || Some(mark.what) == sort)
            })
            .filter_map(|(slot, _)| place(slot))
            .collect();
        // Under the open sky the weather and the worms see to it: of what
        // lies strewn there one in `compost_share` is gone at each turn.
        let mut commands = Vec::new();
        // What lies there, by level.
        let mut lying: BTreeMap<i32, Vec<(u32, u32, Spot)>> = BTreeMap::new();
        for (slot, words) in entries(reading.stack) {
            let stack = Stack::read(words);
            let loose = links.of(slot).is_some_and(|link| link.how == LOOSE);
            let strewn = place(slot).filter(|at| at.2 == 0 && !heap.contains(at));
            if sky && stack.kind == waste && loose && strewn.is_some() {
                let gone = random_u32(seed, tick, slot, 18).is_multiple_of(share);
                commands.extend(gone.then(|| PluginCommand::Despawn(entity(generations, slot))));
                continue;
            }
            if let Some(at) =
                place(slot).filter(|at| stack.kind == waste && loose && heap.contains(at))
            {
                let on = lying.entry(at.2).or_default();
                on.push((slot, stack.count, at));
            }
        }
        let put = |kind: u32, count: u32, (x, y, z): Spot| {
            let position = Position {
                z,
                ..Position::at(x, y)
            };
            PluginCommand::Spawn(vec![
                (CompostWrites::stack, Stack { kind, count }.to_words()),
                (CompostWrites::attached, Attached::default().to_words()),
                (CompostWrites::tile, Tile { x, y, z }.to_words()),
                (CompostWrites::position, position.to_words()),
            ])
        };
        for (_, heap) in lying {
            let all = heap
                .iter()
                .fold(0_u32, |all, &(_, count, _)| all.saturating_add(count));
            let made = all
                .div_ceil(share)
                .div_ceil(of)
                .min(all.checked_div(of).unwrap_or(0));
            let mut left = made.saturating_mul(of);
            let mut last = None;
            for (slot, count, at) in heap {
                let taken = count.min(left);
                if taken == 0 {
                    break;
                }
                left = left.saturating_sub(taken);
                last = Some(at);
                let generation = entity(generations, slot);
                commands.push(PluginCommand::Despawn(generation));
                let rest = count.saturating_sub(taken);
                commands.extend((rest > 0).then(|| put(waste, rest, at)));
            }
            commands.extend(last.map(|at| put(content::kinds::FERTILE_SOIL, made, at)));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
