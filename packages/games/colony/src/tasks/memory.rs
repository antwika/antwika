//! What a mind needs and remembers (D-78, D-91, D-121): its body's needs,
//! what it knows of things and where, and how the trader serves.

use super::*;

/// A dwarf's body and temper, and how much each need weighs on it.
pub(crate) struct Needs {
    pub(crate) rest: Rest,
    pub(crate) temper: Temper,
    /// No energy left: it lies where it fell.
    pub(crate) spent: bool,
    pub(crate) thirsty: i32,
    pub(crate) starving: i32,
    pub(crate) weary: i32,
    pub(crate) lonely: i32,
}

/// The needs of the dwarf `slot`, from its Energy, Water, Rest, Temper
/// and Chatter, with what it has eaten and not yet digested counted as
/// eaten (D-90).
pub(crate) fn needs(
    slot: u32,
    [energies, waters, rests, tempers, chatters]: [ColumnRef<'_>; 5],
    digesting: u32,
    urges: Urges,
) -> Needs {
    let energy = energies
        .get(slot)
        .map_or(Energy { amount: 1, most: 1 }, Energy::read);
    let water = waters
        .get(slot)
        .map_or(Water { amount: 1, most: 1 }, Water::read);
    let rest = rests.get(slot).map_or(
        Rest {
            amount: 1,
            most: 1,
            asleep: false,
        },
        Rest::read,
    );
    let temper = tempers.get(slot).map_or(mind::EVEN, Temper::read);
    // Lonely, it wants company (D-92).
    let company = chatters.get(slot).map_or(
        Chatter {
            company: 1,
            most: 1,
            ..Chatter::default()
        },
        Chatter::read,
    );
    Needs {
        spent: energy.amount == 0,
        thirsty: urgency(water.amount, water.most, urges.thirst),
        starving: urgency(
            energy.amount.saturating_add(digesting).min(energy.most),
            energy.most,
            urges.hunger,
        ),
        weary: urgency(
            rest.amount,
            rest.most,
            i32::try_from(temper.sloth).unwrap_or(0),
        ),
        lonely: urgency(company.company, company.most, urges.social),
        rest,
        temper,
    }
}

/// The memory of a thing of its own of the kind `kind`.
pub(crate) fn own(recalled: &[Recall], kind: &dyn Fn(u32) -> bool) -> Option<Recall> {
    recalled
        .iter()
        .find(|memory| memory.mine && kind(memory.what.slot))
        .copied()
}

/// Where a remembered thing lies loose, if it is still there.
pub(crate) fn lying(memory: Option<Recall>) -> Option<(i32, i32)> {
    memory
        .filter(|memory| memory.how == LOOSE && !memory.gone)
        .map(|memory| (memory.x, memory.y))
}

/// Where it last saw a thing of its own it has since lost.
pub(crate) fn lost_at(memory: Option<Recall>) -> Option<(i32, i32)> {
    memory
        .filter(|memory| memory.gone)
        .map(|memory| (memory.x, memory.y))
}

/// Things it remembers of a kind, as `kind` tells, attached `how` to
/// `by`, and where.
pub(crate) fn known(
    recalled: &[Recall],
    kind: &dyn Fn(u32) -> bool,
    how: u32,
    by: Entity,
) -> Vec<(u32, (i32, i32))> {
    recalled
        .iter()
        .filter(|memory| {
            !memory.gone && memory.how == how && memory.by == by && kind(memory.what.slot)
        })
        .map(|memory| (memory.what.slot, (memory.x, memory.y)))
        .collect()
}

/// Who the trader deals with at its stall: the first buyer's hand, held
/// out for a meal, and the first seller's, held out for what it is owed
/// (D-121); a meal it knows of in its larder, and the till with a stack
/// of coins in it.
#[derive(Clone, Copy)]
pub(crate) struct Counter {
    /// The first buyer's hand, and the ware it bought, if not a meal.
    pub(crate) buyer: Option<(u32, Option<u32>)>,
    pub(crate) seller: Option<(u32, u32)>,
    pub(crate) stocked: Option<u32>,
    pub(crate) till: Entity,
    pub(crate) coins: Option<u32>,
}

/// What the trader's hand does, holding a thing of a kind or nothing:
/// hands a meal it holds to the buyer, or coins to the seller, or puts
/// them back in the till with nobody to pay; with nothing in hand, takes
/// what the seller is owed from the till, or as much as it holds, and
/// else a meal from the larder for the buyer.
pub(crate) fn serving(
    held: Option<(u32, u32)>,
    counter: Counter,
    thing: impl Fn(u32) -> Entity,
) -> Grip {
    let grip = |act, item: u32, into, count| Grip {
        act,
        item: thing(item),
        into,
        count,
    };
    match (held, counter.seller, counter.buyer) {
        (Some((meal, MEAL)), _, Some((buyer, None))) => grip(PUT, meal, thing(buyer), 0),
        (Some((ware, _)), _, Some((buyer, Some(bought)))) if ware == bought => {
            grip(PUT, ware, thing(buyer), 0)
        }
        (Some((coins, COIN)), Some((seller, _)), _) => grip(PUT, coins, thing(seller), 0),
        (Some((coins, COIN)), None, _) => grip(PUT, coins, counter.till, 0),
        (None, Some((_, owed)), _) if counter.coins.is_some() => counter
            .coins
            .map_or(IDLE, |coins| grip(TAKE, coins, Entity::NONE, owed)),
        (None, _, Some((_, Some(bought)))) => grip(TAKE, bought, Entity::NONE, 0),
        (None, _, Some((_, None))) => counter
            .stocked
            .map_or(IDLE, |meal| grip(TAKE, meal, Entity::NONE, 0)),
        // A ware nobody waits for any more back into the till.
        (Some((ware, kind)), _, _) if kind != MEAL => grip(PUT, ware, counter.till, 0),
        _ => IDLE,
    }
}
