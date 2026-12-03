//! The trader's market: meals into the larder, and their price (D-75).

use super::*;

/// The market kernel.
pub struct Trade;

antwika_abi::reads! {
    /// The components `market` reads.
    pub struct TradeReads {
        attached: crate::Attached,
    }
}

antwika_abi::writes! {
    /// The components `market` writes, and those it spawns with.
    pub struct TradeWrites {
        market: crate::Market,
    }
    spawns {
        meal: crate::Meal,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
    }
}

impl CpuKernel for Trade {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = TradeReads::of(kernel);
        let attached = reading.attached;
        let generations = kernel.generations();
        let links = Links::new(attached.slots, attached.values, generations);
        let Some(TradeWrites {
            market: markets, ..
        }) = TradeWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands = Vec::new();
        for (_, value) in markets.entries() {
            let mut market = Market::read(value);
            let mut stock = count(&links.inside(market.larder.slot));
            market.restock = market.restock.saturating_sub(1);
            if market.restock == 0 {
                market.restock = RESTOCK;
                if stock < MAX_STOCK && alive(generations, market.larder) {
                    stock = stock.saturating_add(1);
                    let into = Attached {
                        to: market.larder,
                        how: INSIDE,
                    };
                    commands.push(PluginCommand::Spawn(vec![
                        (TRADE_MEAL, vec![]),
                        (TRADE_ATTACHED, into.to_words()),
                        (TRADE_TILE, Tile::default().to_words()),
                        (TRADE_POSITION, Position::hidden().to_words()),
                        (
                            TRADE_ENERGY,
                            Energy {
                                amount: 0,
                                most: MEAL_ENERGY,
                            }
                            .to_words(),
                        ),
                        (TRADE_GROW, Grow { rate: MEAL_GROWTH }.to_words()),
                    ]));
                }
            }
            market.price = price(stock);
            market.write(value);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}
