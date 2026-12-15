//! What the trader pays and asks (D-138): a kind's price falls the more
//! of it the till holds, and recovers as it is sold or carried off, so
//! that what is made too much of fetches little, and what is short, much;
//! and it rises the more coins the till holds, so that coins the trader
//! takes in it pays out again, and falls as it runs short.

/// What the trader holds and is: how many of a kind halve what it pays,
/// the coins in its till, and the coins it pays its worths with; the
/// purses' worth of till past which it is no richer, and the most times a
/// thing's worth it pays, as the tuning has them (D-390).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trader {
    pub(crate) glut: u32,
    pub(crate) coins: u32,
    pub(crate) purse: u32,
    pub(crate) rich_purses: u32,
    pub(crate) dear_most: u32,
}

impl Trader {
    /// What it pays for one thing worth `worth`, holding `held` of its
    /// kind already: its worth when it holds none, half of it holding a
    /// glut, a third holding twice as many, and so on; and that times as
    /// rich as its till is, against its purse, from half to `dear_most`
    /// times, in whole coins.
    pub(crate) fn offer(&self, worth: u32, held: u32) -> u32 {
        let glut = u64::from(self.glut.max(1));
        let purse = u64::from(self.purse.max(1));
        // Rich as half a purse and its till, against a purse and a half:
        // a half with none, one with a purse, toward more with plenty.
        let rich = u64::from(self.coins).min(purse.saturating_mul(u64::from(self.rich_purses)));
        let paid = u64::from(worth)
            .saturating_mul(glut)
            .saturating_mul(purse.saturating_add(rich))
            .checked_div(
                glut.saturating_add(u64::from(held))
                    .saturating_mul(purse.saturating_mul(2)),
            )
            .unwrap_or(0);
        let paid = paid.min(u64::from(worth).saturating_mul(u64::from(self.dear_most)));
        u32::try_from(paid).unwrap_or(u32::MAX)
    }

    /// What it asks for one thing worth `worth` of the `held` of its kind
    /// it holds: what it would pay holding one fewer, and a coin, so that
    /// buying a thing back always costs more than selling it fetched, and
    /// coins are never made.
    pub(crate) fn ask(&self, worth: u32, held: u32) -> u32 {
        self.offer(worth, held.saturating_sub(1)).saturating_add(1)
    }
}

/// What a dwarf makes of a kind, to value one more of it (D-141).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Uses {
    /// What one fetches among dwarves, a coin at least.
    pub(crate) worth: u32,
    /// How much faster, in hundredths, it works with it than with its
    /// own, as a pick or a tool for work that suits it.
    pub(crate) faster: u32,
    /// Whether work it would do now takes it.
    pub(crate) now: bool,
    /// Whether work its role does could take it, later.
    pub(crate) later: bool,
    /// How hungry it is, in hundredths, if it is food.
    pub(crate) hunger: Option<u32>,
    /// How many of it it has already.
    pub(crate) have: u32,
}

/// How a dwarf values things and coins (D-141), as the tuning has it
/// (D-390): what it fetches, by a `resale`th, if it has no use for it; a
/// coin more for each `faster` hundredths it works faster with it; `now`
/// times its worth if its work takes it now, `later` halves of it if
/// later; food by `hunger` hundredths more for each hundredth it hungers.
/// A coin weighs as a hundredth to a dwarf with `coin_even` coins, twice
/// to one with none, and at least `coin_least` hundredths.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Valuing {
    pub(crate) resale: u32,
    pub(crate) faster: u32,
    pub(crate) now: u32,
    pub(crate) later: u32,
    pub(crate) hunger: u32,
    pub(crate) coin_even: u32,
    pub(crate) coin_least: u32,
}

impl Valuing {
    /// The valuing `setting` gives; `UNTUNED` if a key is missing.
    pub(crate) fn of(setting: impl Fn(&str) -> Option<i64>) -> Result<Self, u32> {
        let get = |key: &str| {
            setting(key)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or(crate::tuning::UNTUNED)
        };
        Ok(Self {
            resale: get("resale_share")?,
            faster: get("faster_per")?,
            now: get("now_times")?,
            later: get("later_halves")?,
            hunger: get("hunger_times")?,
            coin_even: get("coin_even")?,
            coin_least: get("coin_least")?,
        })
    }
}

/// What one more of a kind is worth to a dwarf (D-141), in coins as a
/// dwarf of a middling purse counts them, by `valuing`: what it fetches,
/// shared, if it has no use for it; what it gains working faster with
/// it; times its worth if its work takes it now, less if later; food the
/// more the hungrier it is; and each the less the more of it it has
/// already. Whether it has any use for it besides selling it.
pub(crate) fn value(uses: &Uses, valuing: &Valuing) -> (u32, bool) {
    let worth = uses.worth.max(1);
    let resale = worth.div_ceil(valuing.resale.max(1));
    let quicker = (uses.faster > 0)
        .then(|| worth.saturating_add(uses.faster.checked_div(valuing.faster).unwrap_or(0)));
    let now = uses.now.then(|| worth.saturating_mul(valuing.now));
    let later = uses.later.then(|| worth.saturating_mul(valuing.later) / 2);
    let fed = uses.hunger.map(|hunger| {
        worth.saturating_mul(hunger.saturating_mul(valuing.hunger).saturating_add(100)) / 100
    });
    let used = [quicker, now, later, fed].into_iter().flatten().max();
    let whole = used.unwrap_or(resale).max(resale);
    // The second of a kind is worth two thirds of the first, the third
    // half, and so on.
    let valued = whole
        .saturating_mul(2)
        .checked_div(uses.have.saturating_add(2))
        .unwrap_or(0);
    (valued.max(1), used.is_some())
}

/// What a draught of a well's water fetches now (D-328): what water is
/// `worth`, by the `mouths` against the draughts, of `draught` each, in
/// the wells' `water`.
pub(crate) fn well_price(mouths: u32, water: u32, (worth, draught): (u32, u32)) -> u32 {
    colony_price(worth, mouths, water.checked_div(draught).unwrap_or(0))
}

/// What the colony asks for one of a kind of food or drink in its stores
/// (D-318), by supply and demand: its worth, the more the more mouths
/// there are to feed against the stock of it, a coin at least. Short of
/// it, near its worth; with plenty, less.
pub(crate) fn colony_price(worth: u32, mouths: u32, stock: u32) -> u32 {
    let mouths = u64::from(mouths.max(1));
    let asked = u64::from(worth.max(1))
        .saturating_mul(mouths)
        .div_ceil(mouths.saturating_add(u64::from(stock)));
    u32::try_from(asked).unwrap_or(u32::MAX).max(1)
}

/// What a coin is worth to a dwarf with `coins` (D-141), by `valuing`,
/// in hundredths of what it is to one with its `coin_even`: twice with
/// none, half with three times as many.
pub(crate) fn coin_weight(coins: u32, valuing: &Valuing) -> u32 {
    valuing
        .coin_even
        .saturating_mul(200)
        .checked_div(coins.saturating_add(valuing.coin_even))
        .unwrap_or(0)
        .max(valuing.coin_least)
}

/// How many coins `value` comes to for a dwarf whose coins weigh
/// `weight` (D-141): the poorer, the fewer it will give for it, and the
/// more it wants for it.
pub(crate) fn in_coins(value: u32, weight: u32) -> u32 {
    value.saturating_mul(100).checked_div(weight).unwrap_or(0)
}

/// What a dwarf asks for a thing worth `mine` to it (D-139, D-141): a
/// coin more than that at least, and toward the best `bid` it heard for
/// one, a share of the way the smaller the more `rivals` it heard offer
/// one: half with none. So that a buyer who values it more meets the
/// asking, and both gain.
pub(crate) fn asking(mine: u32, bid: u32, rivals: u32) -> u32 {
    let least = mine.saturating_add(1);
    let above = bid.saturating_sub(least);
    least.saturating_add(above.checked_div(rivals.saturating_add(2)).unwrap_or(0))
}

/// The price two dwarves meet at, half way between what one asks and the
/// other bids, rounded up; none if the bid falls short (D-139).
pub(crate) fn met(ask: u32, bid: u32) -> Option<u32> {
    (bid >= ask).then(|| ask.saturating_add(bid.saturating_sub(ask).div_ceil(2)))
}

#[cfg(test)]
mod tests {
    /// The valuing the tuning gives.
    fn valuing() -> Valuing {
        Valuing::of(|key| crate::tuning::given::setting("tasks", key)).unwrap()
    }

    /// What `uses` are worth, valued as the tuning has it.
    fn value_of(uses: &Uses) -> (u32, bool) {
        value(uses, &valuing())
    }

    use super::*;

    #[test]
    fn the_colony_asks_by_supply_and_demand() {
        // Worth 4, eight mouths: none in stock, its worth; as many as the
        // mouths, half; a glut, a coin.
        assert_eq!(colony_price(4, 8, 0), 4);
        assert_eq!(colony_price(4, 8, 8), 2);
        assert_eq!(colony_price(4, 8, 100), 1);
        assert_eq!(colony_price(0, 0, 0), 1);
    }

    const AT_PURSE: Trader = Trader {
        glut: 4,
        rich_purses: 5,
        dear_most: 2,
        coins: 60,
        purse: 60,
    };

    #[test]
    fn the_more_the_trader_holds_the_less_it_pays_and_it_asks_a_coin_more() {
        let trader = AT_PURSE;
        assert_eq!(trader.offer(20, 0), 20);
        assert_eq!(trader.offer(20, 4), 10, "half, holding a glut");
        assert_eq!(trader.offer(20, 8), 6, "a third, holding twice that");
        assert_eq!(
            trader.offer(1, 5),
            0,
            "a glut of what is worth little fetches nothing"
        );
        let none = Trader { glut: 0, ..trader };
        assert_eq!(none.offer(20, 2), 6, "a glut of nothing counts as one");
        // What it paid for the last it buys back for a coin more.
        assert_eq!(trader.ask(20, 1), 21);
        assert_eq!(trader.ask(20, 5), trader.offer(20, 4) + 1);
        assert!((0..20).all(|held| trader.ask(9, held + 1) > trader.offer(9, held)));
    }

    #[test]
    fn the_richer_the_trader_the_more_it_pays_from_half_to_twice() {
        let at = |coins| Trader { coins, ..AT_PURSE }.offer(20, 0);
        assert_eq!(at(0), 10, "an empty till pays half");
        assert_eq!(at(60), 20, "a purse, the worth");
        assert_eq!(at(180), 40, "three purses, twice");
        assert_eq!(at(10_000), 40, "never more than twice");
    }

    #[test]
    fn dwarves_ask_toward_the_bid_they_heard_less_with_rivals_and_meet_half_way() {
        assert_eq!(asking(4, 0, 0), 5, "a coin more than it is worth to it");
        assert_eq!(asking(4, 11, 0), 8, "half way to the bid it heard");
        assert_eq!(asking(4, 11, 2), 6, "a quarter, with two others offering");
        assert_eq!(asking(4, 3, 0), 5, "never below what it is worth to it");
        assert!(
            (0..30).all(|bid| asking(1, bid, 0) <= bid.max(2)),
            "a bidder above meets it"
        );
        assert_eq!(met(4, 8), Some(6));
        assert_eq!(met(4, 5), Some(5));
        assert_eq!(met(5, 4), None, "short of the asking");
    }

    #[test]
    fn a_dwarf_values_a_thing_by_its_uses_and_less_the_more_it_has() {
        let worth = |worth| Uses {
            worth,
            ..Uses::default()
        };
        assert_eq!(
            value_of(&worth(4)),
            (2, false),
            "no use: half what it fetches"
        );
        assert_eq!(
            value_of(&Uses {
                now: true,
                ..worth(4)
            }),
            (12, true)
        );
        assert_eq!(
            value_of(&Uses {
                later: true,
                ..worth(4)
            }),
            (6, true)
        );
        assert_eq!(
            value_of(&Uses {
                faster: 50,
                ..worth(1)
            }),
            (6, true),
            "a pick half again as fast"
        );
        assert_eq!(
            value_of(&Uses {
                hunger: Some(50),
                ..worth(2)
            }),
            (4, true)
        );
        assert_eq!(
            value_of(&Uses {
                hunger: Some(0),
                ..worth(2)
            }),
            (2, true),
            "fed, food is but food"
        );
        assert_eq!(
            value_of(&Uses {
                now: true,
                have: 1,
                ..worth(4)
            }),
            (8, true),
            "a second"
        );
        assert_eq!(
            value_of(&Uses {
                now: true,
                have: 4,
                ..worth(4)
            }),
            (4, true),
            "a fifth"
        );
        assert_eq!(
            value_of(&Uses {
                have: 10,
                ..worth(1)
            }),
            (1, false),
            "never nothing"
        );
    }

    #[test]
    fn coins_weigh_the_more_the_fewer_a_dwarf_has() {
        assert_eq!(coin_weight(0, &valuing()), 200);
        assert_eq!(coin_weight(10, &valuing()), 100);
        assert_eq!(coin_weight(30, &valuing()), 50);
        assert_eq!(coin_weight(u32::MAX, &valuing()), 10);
        assert_eq!(in_coins(6, 200), 3, "poor, it gives three coins for six");
        assert_eq!(in_coins(6, 50), 12, "rich, twelve");
    }
}
