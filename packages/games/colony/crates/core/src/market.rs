//! The trader's market: the price of the meals in its larder (D-75); no
//! caravan brings meals any longer, the colony selling only what its
//! dwarves make (D-339); and the caravan carries off one of the wares
//! the till holds more of than a glut, the most first, so that a glut
//! drains away and its price recovers, and the trader keeps a few of
//! each to sell (D-138). Setting: `glut`, as `tasks` has it.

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
