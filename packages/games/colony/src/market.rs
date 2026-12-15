//! The trader's market: the price of the meals in its larder (D-75); no
//! caravan brings meals any longer, the colony selling only what its
//! dwarves make (D-339); and the caravan carries off one of the wares
//! the till holds more of than a glut, the most first, so that a glut
//! drains away and its price recovers, and the trader keeps a few of
//! each to sell (D-138). Setting: `glut`, as `tasks` has it.

use super::*;

/// The market kernel.
pub struct Trade;

antwika_abi::reads! {
    /// The components `market` reads.
    pub struct TradeReads {
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
    }
}

antwika_abi::writes! {
    /// The components `market` writes, and those it spawns with.
    pub struct TradeWrites {
        market: crate::Market,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
    }
}

impl CpuKernel for Trade {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = TradeReads::of(kernel);
        // From the composition, none in the code (D-390).
        let glut: u32 = crate::tuning::tuned(kernel, "glut")?;
        let larder = Larder::of(|key| kernel.setting_given(key))?;
        let attached = reading.attached;
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), attached, generations);
        let Some(TradeWrites {
            market: markets, ..
        }) = TradeWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (_, value) in markets.entries() {
            let mut market = Market::read(value);
            let stock = count(&links.inside(market.larder.slot));
            market.restock = market.restock.saturating_sub(1);
            if market.restock == 0 {
                market.restock = larder.restock;
                // Of the kind the till holds most of, past a glut, the first
                // of equals, one carried off: the rest of its stack left
                // where it was.
                let wares: Vec<(u32, Stack)> = links
                    .inside(market.till.slot)
                    .into_iter()
                    .filter_map(|ware| Some((ware, Stack::read(reading.stack.get(ware)?))))
                    // Coins stay, and food, whose energy is kept (D-79).
                    .filter(|&(ware, stack)| stack.kind != COIN && !catalogue.edible(ware))
                    .collect();
                let mut held: BTreeMap<u32, u32> = BTreeMap::new();
                for (_, stack) in &wares {
                    let count = held.entry(stack.kind).or_insert(0);
                    *count = count.saturating_add(stack.count);
                }
                let glutted = held
                    .iter()
                    .filter(|&(_, &count)| count > glut)
                    .max_by_key(|&(&kind, &count)| (count, std::cmp::Reverse(kind)))
                    .map(|(&kind, _)| kind);
                let carried_off = wares
                    .into_iter()
                    .find(|&(_, stack)| Some(stack.kind) == glutted);
                if let Some((ware, stack)) = carried_off {
                    commands.push(PluginCommand::Despawn(entity(generations, ware)));
                    let left = Stack {
                        count: stack.count.saturating_sub(1),
                        ..stack
                    };
                    let into = Attached {
                        to: market.till,
                        how: INSIDE,
                    };
                    commands.extend((left.count > 0).then(|| {
                        PluginCommand::Spawn(vec![
                            (TRADE_MEAL, left.to_words()),
                            (TRADE_ATTACHED, into.to_words()),
                            (TRADE_TILE, Tile::default().to_words()),
                            (TRADE_POSITION, Position::hidden().to_words()),
                        ])
                    }));
                }
                // No meals brought from nowhere: what the stall sells is what
                // the dwarves made (D-339).
            }
            market.price = larder.price(stock);
            market.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
