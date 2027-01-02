//! The `society` system.

use colony_core::society::{
    SENTENCE_CELL, SENTENCE_WORK, SocietyReads, SocietyWrites, find_rooms, heirs, housing, key_for,
    owner_of, room_of, treasury, vote,
};
#[allow(unused_imports)]
use colony_core::*;

/// The society kernel. Settings, each defaulting to the constant of its
/// name: `payday`, the ticks from one payday to the next; `term`, from
/// one vote to the next; `rooms`, how often it looks for rooms, and
/// `floor`, what a tile of a room's floor is worth (D-168); and the
/// cave's `width` and `height`; and `sight`, how far a dwarf sees a
/// theft (D-170).
pub struct Society;

impl CpuKernel for Society {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = SocietyReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let every = |key: &str| tuned::<u64>(kernel, key).map(|ticks| ticks.max(1));
        let (payday, term) = (every("payday")?, every("term")?);
        // How long a dwarf may owe more than the limit before it is accused,
        // apart from how often they vote (D-567).
        let grace = every("grace")?;
        let looking = kernel.tick().is_multiple_of(every("rooms")?);
        let floor_worth: u32 = tuned(kernel, "floor")?;
        let water: (u32, u32) = (tuned(kernel, "water_worth")?, tuned(kernel, "draught")?);
        // What a dwarf that has put by so many coins or more counts as rich
        // enough to have the colony save as it does (D-567).
        let rich: u32 = tuned::<u32>(kernel, "rich")?.max(1);
        // The most interest any would have on debt beyond the limit, in
        // thousandths a payday (D-329).
        let interest_most: u32 = tuned(kernel, "interest_most")?;
        let jail_per_coin: u32 = tuned(kernel, "jail_per_coin")?;
        // What one pays for having gone for another's life, in coins (D-693).
        let blood_price: u32 = tuned(kernel, "blood_price")?;
        let sight: u32 = tuned(kernel, "sight")?;
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        let tick = kernel.tick();
        // The tick, as a note tells it (D-424).
        let stamp = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let living = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        // The colony's coffers (D-459): the first the treasury's own, its
        // key the treasurer's; each other a paymaster's.
        let coffers: Vec<u32> = reading.coffer.slots.to_vec();
        let branch = |coffer: &u32| {
            reading
                .coffer
                .get(*coffer)
                .is_some_and(|words| Coffer::read(words).branch)
        };
        let coffer = coffers.iter().copied().find(|coffer| !branch(coffer));
        let coins_in = |container: u32| -> u32 {
            links
                .inside(container)
                .into_iter()
                .filter_map(|thing| catalogue.count(thing, COIN))
                .fold(0, u32::saturating_add)
        };
        // What a dwarf makes for itself (D-164), and what its makings are
        // worth, at the worth of each kind.
        let recipes: BTreeMap<u32, Recipe> = entries(reading.recipe)
            .map(|(_, words)| Recipe::read(words))
            .map(|recipe| (recipe.number, recipe))
            .collect();
        let of_kind = |column: ColumnRef<'_>, kind: u32| {
            catalogue
                .entity(kind)
                .and_then(|entity| column.get(entity))
                .map(<[u32]>::to_vec)
        };
        let own = |mind: &Mind| {
            mind.task == CRAFT
                && recipes.get(&mind.make).is_some_and(|recipe| {
                    let bed = of_kind(reading.bed, recipe.makes).is_some();
                    craft::for_itself(recipe, bed, catalogue.stacks(recipe.makes))
                })
        };
        let makings_worth = |recipe: &Recipe| {
            makings(recipe)
                .into_iter()
                .map(|(kind, count)| {
                    let worth =
                        of_kind(reading.worth, kind).map_or(0, |words| Worth::read(&words).coins);
                    worth.saturating_mul(count)
                })
                .fold(0, u32::saturating_add)
        };
        // What is of the wild has a mind too, but no part in any of this: goats were
        // voted treasurer, and counted among the mouths (D-719).
        let minds: BTreeMap<u32, Mind> = entries(reading.dwarf)
            .filter(|&(slot, _)| reading.species.get(slot).is_none())
            .map(|(slot, words)| (slot, Mind::read(words)))
            .collect();
        // The grown, living dwarves, who vote and may hold an office.
        let grown: Vec<u32> = minds
            .keys()
            .copied()
            .filter(|&slot| living.lives(slot) && reading.youth.get(slot).is_none())
            .collect();
        let warmth: BTreeMap<(u32, u32), i32> = entries(reading.regard)
            .map(|(_, words)| Regard::read(words))
            .map(|regard| ((regard.who.slot, regard.whom.slot), regard.warmth))
            .collect();
        let packs_of = |body: u32| {
            links
                .worn(body)
                .into_iter()
                .find(|&pack| reading.container.get(pack).is_some() && catalogue.is_pack(pack))
        };
        // Whether it has anywhere to put a coin: with others, or in a free
        // place of its pack or its pockets (D-525).
        let fits_coins = |body: u32| {
            links.worn(body).into_iter().any(|worn| {
                let inside = links.inside(worn);
                let room = reading.container.get(worn).map(Container::read);
                room.is_some_and(|room| {
                    let full = u32::try_from(inside.len()).unwrap_or(u32::MAX) >= room.capacity;
                    !catalogue.is_belt(worn)
                        && (!full || inside.iter().any(|&thing| catalogue.is(thing, COIN)))
                })
            })
        };
        // The rooms there are (D-168), each its door, its tiles, and what
        // it is worth, when it looks.
        let found: Vec<(u32, Vec<Spot>, u32)> = if looking {
            find_rooms(&reading, &catalogue, &links, (width, height), floor_worth)
        } else {
            Vec::new()
        };
        let mut commands = Vec::new();
        let Some(SocietyWrites {
            account: accounts,
            owner: owners,
            polity: polities,
            lock: locks,
            opens,
            room: room_column,
            lease: lease_column,
            crime: crimes,
            pool: pools,
            ..
        }) = SocietyWrites::of(kernel)
        else {
            return Err(1);
        };
        let owned_by: BTreeMap<u32, u32> = owners
            .entries()
            .map(|(slot, words)| (slot, Owner::read(words).by.slot))
            .collect();
        let owned = |slot: u32| owned_by.get(&slot).copied();
        // Whose each owned thing is, alive or not.
        let owned_whole: BTreeMap<u32, Entity> = owners
            .entries()
            .map(|(slot, words)| (slot, Owner::read(words).by))
            .collect();
        let mut polity = polities
            .values
            .chunks(Polity::WORDS)
            .map(Polity::read)
            .next()
            .unwrap_or_default();
        // What each dwarf's account moves by this tick.
        let mut moves: BTreeMap<u32, i64> = BTreeMap::new();
        // Nothing is owed before there is any money (D-521), a coffer or a
        // coin: what the first dwarves eat and wear is everybody's.
        let money = !coffers.is_empty()
            || (reading.stack.slots.iter()).any(|&thing| catalogue.is(thing, COIN));
        let mut move_by = |slot: u32, by: i64| {
            let by = if money { by } else { 0 };
            let total = moves.entry(slot).or_insert(0);
            *total = total.saturating_add(by);
        };
        // Things that pass from one owner to another (D-164): what its
        // owner put into another's hand, pack or purse, given or sold.
        let mut passes: BTreeMap<u32, u32> = BTreeMap::new();
        // What each room's lease comes to, by its door (D-169).
        let mut leased: BTreeMap<u32, Option<Lease>> = BTreeMap::new();
        // What each had of another dwarf, toward how it would vote.
        let mut takings: BTreeMap<u32, u64> = BTreeMap::new();
        // Where each dwarf is, to see a theft from (D-170).
        let standing = |slot: u32| reading.walker.get(slot).map(Walker::read);
        // Food and drink taken out of a workshop's store to eat, charged to
        // the eater's account at what the colony asks (D-318), by supply
        // and demand: its worth, the more the more mouths against the
        // stock; a child's to its living parents, shared.
        let stores: BTreeSet<u32> = reading.workshop.slots.iter().copied().collect();
        let mut stock: BTreeMap<u32, u32> = BTreeMap::new();
        let stocked = stores
            .iter()
            .flat_map(|&store| links.inside(store))
            .filter_map(|item| Some((item, catalogue.kind(item)?)));
        for (item, kind) in stocked {
            let count = catalogue.count(item, kind).unwrap_or(1);
            let held = stock.entry(kind).or_insert(0);
            *held = held.saturating_add(count);
        }
        // What is taken off a stockpile to eat is charged as much (D-493): it
        // is where the one who took it stands beside.
        let piles: BTreeSet<Spot> = entries(reading.mark)
            .filter(|(_, words)| Mark::read(words).kind == PILE_MARK)
            .filter_map(|(slot, _)| reading.tile.get(slot).map(Tile::read))
            .map(|tile| (tile.x, tile.y, tile.z))
            .collect();
        let piled = |item: u32| {
            let at = reading.walker.get(links.root(item).0).map(Walker::read);
            at.is_some_and(|at| {
                let near = |by: i32, to: i32| to.saturating_add(by);
                (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| piles.contains(&(near(dx, at.x), near(dy, at.y), at.z)))
                })
            })
        };
        let eaters = u32::try_from(minds.keys().filter(|&&slot| living.lives(slot)).count())
            .unwrap_or(u32::MAX);
        let eaten = entries(reading.deed)
            .filter_map(|(hand, words)| Some((links.body(hand)?, Deed::read(words))))
            .filter(|(body, deed)| {
                // Or a pack or a belt nobody owned put on (D-516), as by
                // one who carried it for the colony.
                let dons = deed.act == PUT && deed.into.slot == *body;
                deed.done
                    && owned(deed.item.slot).is_none()
                    && (dons
                        || deed.act == TAKE
                            && (stores.contains(&deed.into.slot) || piled(deed.item.slot))
                            && minds
                                .get(body)
                                .is_some_and(|mind| matches!(mind.task, EAT | OUTFIT)))
            })
            .filter_map(|(body, deed)| {
                let kind = catalogue.kind(deed.item.slot)?;
                // And what it fits itself out with (D-516), its own from
                // then on.
                let fits =
                    deed.act == PUT || minds.get(&body).is_some_and(|mind| mind.task == OUTFIT);
                if fits {
                    passes.insert(deed.item.slot, body);
                } else {
                    catalogue.food(kind)?;
                }
                let worth =
                    of_kind(reading.worth, kind).map_or(0, |words| Worth::read(&words).coins);
                let held = stock.get(&kind).copied().unwrap_or(0);
                let price = colony_core::prices::colony_price(worth, eaters, held);
                Some((body, if money { price } else { 0 }))
            });
        // Who pays for what a dwarf eats or drinks: a child's living
        // parents, shared; else itself.
        let payers_of = |body: u32| {
            let parents: Vec<u32> = if reading.youth.get(body).is_some() {
                entries(reading.kin)
                    .map(|(_, words)| Kin::read(words))
                    .filter(|kin| kin.child.slot == body && living.lives(kin.parent.slot))
                    .map(|kin| kin.parent.slot)
                    .collect()
            } else {
                Vec::new()
            };
            if parents.is_empty() {
                vec![body]
            } else {
                parents
            }
        };
        let eaten: Vec<(u32, u32)> = eaten.collect();
        // A well its keeper stands beside is tagged at what a draught of
        // its water fetches now, by the mouths against the draughts the
        // wells hold (D-328).
        let held_clean = pools
            .entries()
            .filter(|(_, words)| Pool::read(words).clean)
            .filter_map(|(pool, _)| reading.water.get(pool).map(Water::read))
            .fold(0_u32, |held, water| held.saturating_add(water.amount));
        let price_now = colony_core::prices::well_price(eaters, held_clean, water);
        let keepers: Vec<Walker> = minds
            .iter()
            .filter(|&(&slot, mind)| mind.task == KEEP_WELL && living.lives(slot))
            .filter_map(|(&slot, _)| standing(slot))
            .collect();
        for (pool, words) in pools.entries() {
            let mut well = Pool::read(words);
            let beside = reading.tile.get(pool).map(Tile::read).is_some_and(|tile| {
                keepers.iter().any(|keeper| {
                    keeper.z == tile.z
                        && keeper.x.abs_diff(tile.x).max(keeper.y.abs_diff(tile.y)) <= 1
                })
            });
            if well.clean && beside {
                well.price = price_now;
                well.write(words);
            }
        }
        // What each took in and paid out this tick (D-509).
        let mut ledger: BTreeMap<u32, Ledger> = BTreeMap::new();
        for (body, price) in eaten {
            let payers = payers_of(body);
            let share = price.div_ceil(u32::try_from(payers.len()).unwrap_or(1).max(1));
            for payer in payers {
                move_by(payer, i64::from(share).saturating_neg());
                let its = ledger.entry(payer).or_default();
                its.spent = its.spent.saturating_add(share);
                polity.moved = polity.moved.saturating_add(share);
            }
        }
        let deeds = entries(reading.deed)
            .filter_map(|(hand, words)| Some((links.body(hand)?, Deed::read(words))));
        for (body, deed) in deeds {
            // A theft (D-170): another's thing taken; seen by the others
            // living within sight on its level, a crime to try.
            let victim = owned(deed.item.slot)
                .filter(|&victim| victim != body && minds.contains_key(&victim));
            // Not one it carries already, taken off its own belt or out of
            // its own pack, nor one it is yet to be tried for (D-258); nor
            // the pick it digs with, stolen once and taken up again after
            // it set it down to eat, a theft each time (D-307).
            let known = links.root(deed.into.slot).0 == body
                || minds.get(&body).is_some_and(|mind| mind.tool == deed.item)
                || crimes.entries().any(|(_, words)| {
                    let crime = Crime::read(words);
                    (crime.thief.slot, crime.thing) == (body, deed.item)
                });
            if let Some(victim) = victim.filter(|_| deed.done && deed.act == TAKE && !known) {
                polity.thefts = polity.thefts.saturating_add(1);
                let at = standing(body);
                let seen = grown
                    .iter()
                    .filter(|&&other| other != body)
                    .filter_map(|&other| standing(other))
                    .filter(|there| {
                        at.is_some_and(|at| {
                            at.z == there.z
                                && at.x.abs_diff(there.x).max(at.y.abs_diff(there.y)) <= sight
                        })
                    })
                    .count();
                let worth = catalogue
                    .kind(deed.item.slot)
                    .and_then(|kind| of_kind(reading.worth, kind))
                    .map_or(0, |words| Worth::read(&words).coins);
                if seen > 0 {
                    let crime = Crime {
                        thief: entity(generations, body),
                        victim: entity(generations, victim),
                        thing: deed.item,
                        worth,
                        seen: u32::try_from(seen).unwrap_or(u32::MAX),
                    };
                    commands.push(PluginCommand::Spawn(vec![(
                        SocietyWrites::crime,
                        crime.to_words(),
                    )]));
                    // A theft seen, in the colony's story (D-424).
                    commands.push(PluginCommand::Spawn(vec![(
                        SocietyWrites::note,
                        note(
                            crime.thief,
                            chronicle::STOLE,
                            crime.victim,
                            stamp,
                            i32::try_from(worth).unwrap_or(i32::MAX),
                        )
                        .to_words(),
                    )]));
                }
            }
            // A pack or a belt laid down is cast off, for whoever has none as
            // good (D-525).
            let mine = owned(deed.item.slot) == Some(body);
            if deed.done
                && deed.act == PUT
                && deed.into == Entity::NONE
                && mine
                && catalogue.carries(deed.item.slot)
            {
                commands.push(PluginCommand::Remove {
                    entity: deed.item,
                    write: SocietyWrites::owner,
                });
            }
            // What was agreed on, handed over: a trade (D-575).
            let to = links.root(deed.into.slot).0;
            let deal = minds.get(&to).map(|mind| (to, mind));
            let deal = deal.filter(|(_, mind)| {
                let given = deed.done && deed.act == PUT && to != body;
                given && mind.task == DEAL && mind.aid == deed.item
            });
            let kind = catalogue.kind(deed.item.slot).unwrap_or(0);
            commands.extend(deal.map(|(to, mind)| {
                let amount = kind.saturating_mul(1000);
                let amount = amount.saturating_add(mind.price.min(999));
                let written = note(
                    entity(generations, to),
                    chronicle::TRADED,
                    entity(generations, body),
                    stamp,
                    i32::try_from(amount).unwrap_or(0),
                );
                PluginCommand::Spawn(vec![(SocietyWrites::note, written.to_words())])
            }));
            if deed.done && deed.act == PUT && owned(deed.item.slot) == Some(body) {
                let to = owner_of(&links, &owned, deed.into.slot)
                    .or_else(|| links.body(deed.into.slot))
                    .filter(|&to| to != body && minds.contains_key(&to));
                passes.extend(to.map(|to| (deed.item.slot, to)));
            }
            if !(deed.done && deed.act == PUT && deed.kind == COIN && deed.count > 0) {
                continue;
            }
            let task = minds.get(&body).map_or(u32::MAX, |mind| mind.task);
            let count = i64::from(deed.count);
            if coffers.contains(&deed.into.slot) {
                if task == SETTLE {
                    move_by(body, count);
                    let its = ledger.entry(body).or_default();
                    its.dues = its.dues.saturating_add(deed.count);
                    polity.moved = polity.moved.saturating_add(deed.count);
                }
                continue;
            }
            // The treasurer pays itself, as any; no other pays itself.
            // Into what nobody owns, whoever wears it is paid (D-516).
            let payee = owner_of(&links, &owned, deed.into.slot)
                .or_else(|| links.body(deed.into.slot))
                .filter(|&payee| minds.contains_key(&payee) && (task == PAY || payee != body));
            if let Some(payee) = payee {
                polity.moved = polity.moved.saturating_add(deed.count);
                let owes = if task == PAY {
                    let its = ledger.entry(payee).or_default();
                    its.drawn = its.drawn.saturating_add(deed.count);
                    deed.count
                } else {
                    let its = ledger.entry(payee).or_default();
                    its.sold = its.sold.saturating_add(deed.count);
                    let its = ledger.entry(body).or_default();
                    its.spent = its.spent.saturating_add(deed.count);
                    let took = takings.entry(payee).or_insert(0);
                    *took = took.saturating_add(u64::from(deed.count));
                    polity.traded = polity.traded.saturating_add(deed.count);
                    treasury::share(deed.count, polity.tax)
                };
                move_by(payee, i64::from(owes).saturating_neg());
            }
        }
        // One told of as having gone for another's life (D-693), a crime to try: of no
        // thing, and `blood_price` its worth.
        let told = entries(reading.note).map(|(_, words)| Note::read(words));
        let told =
            told.filter(|it| it.what == chronicle::ACCUSED && it.when.wrapping_add(1) == stamp);
        commands.extend(told.map(|it| {
            let crime = Crime {
                thief: it.who,
                victim: it.other,
                thing: Entity::NONE,
                worth: blood_price,
                seen: u32::try_from(it.amount).unwrap_or(0).max(1),
            };
            PluginCommand::Spawn(vec![(SocietyWrites::crime, crime.to_words())])
        }));
        // A thief tried (D-170): the judge beside it, each crime it was
        // seen at it pays for: the victim what its thing was worth, and
        // the colony the fine; and the thing is its own.
        let judging = minds
            .get(&polity.judge.slot)
            .filter(|judge| judge.task == TRY && judge.working && alive(generations, polity.judge))
            .map(|judge| judge.aid.slot);
        // A debtor tried (D-330): no victim but the colony. The judge
        // rules by its mercy, how much it cares for others and how warm it
        // is to the debtor: the most merciful dismiss it, the rest have it
        // work the debt off.
        let cares = nature::natures_of(reading.natures)
            .map(|natures| (natures.care_least, natures.care_most));
        let mercy = |debtor: u32| {
            let care = reading
                .temper
                .get(polity.judge.slot)
                .map(Temper::read)
                .map_or(0, |temper| {
                    vote::thrifty(temper.care, cares.unwrap_or((temper.care, temper.care)))
                });
            let warm = warmth
                .get(&(polity.judge.slot, debtor))
                .copied()
                .unwrap_or(0);
            i64::from(care).saturating_add(i64::from(warm))
        };
        // The colony's cell (D-331): a room nobody owns or rents, the one
        // it had while it still is, else the first such; ready while an
        // iron chain lies in it.
        let let_out: BTreeSet<u32> = lease_column
            .entries()
            .filter(|(_, words)| Lease::read(words).tenant != Entity::NONE)
            .map(|(door, _)| door)
            .collect();
        let empty_rooms: Vec<Room> = room_column
            .entries()
            .map(|(_, words)| Room::read(words))
            .filter(|room| owned(room.door.slot).is_none() && !let_out.contains(&room.door.slot))
            .collect();
        let cell = empty_rooms
            .iter()
            .find(|room| room.door == polity.cell)
            .or_else(|| empty_rooms.first())
            .copied();
        polity.cell = cell.map_or(Entity::NONE, |room| room.door);
        let chained = cell.is_some_and(|room| {
            reading.stack.slots.iter().any(|&item| {
                catalogue.is(item, content::kinds::IRON_CHAIN)
                    && links.of(item).is_some_and(|link| link.how == LOOSE)
                    && reading.tile.get(item).map(Tile::read).is_some_and(|tile| {
                        tile.z == room.z
                            && (room.x0..=room.x1).contains(&tile.x)
                            && (room.y0..=room.y1).contains(&tile.y)
                    })
            })
        });
        let now_tick = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        // A theft tried is done with once the thief has given the thing
        // back, set down out of its hands and pack, or the thing is gone
        // (D-394).
        for (slot, words) in crimes.entries() {
            let crime = Crime::read(words);
            let given = !alive(generations, crime.thing)
                || links.root(crime.thing.slot).0 != crime.thief.slot;
            if crime.seen == 0 && crime.victim != Entity::NONE && given {
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
            }
        }
        let mut sentenced: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
        for (slot, words) in crimes.entries() {
            let crime = Crime::read(words);
            if Some(crime.thief.slot) != judging || crime.seen == 0 {
                continue;
            }
            if crime.victim == Entity::NONE {
                let ruling = vote::debt_ruling(mercy(crime.thief.slot), chained);
                // In the cell for a time by what it owes (D-331).
                let until = now_tick.saturating_add(crime.worth.saturating_mul(jail_per_coin));
                sentenced.insert(crime.thief.slot, (ruling, until));
                polity.convictions = polity.convictions.saturating_add(u32::from(ruling != 0));
                commands.push(PluginCommand::Despawn(entity(generations, slot)));
                continue;
            }
            if crime.thing == Entity::NONE {
                // For blood it pays the price of it, and works that off, or sits in
                // the cell for it, if there is one (D-693).
                move_by(crime.thief.slot, i64::from(crime.worth).saturating_neg());
                let ruling = if chained {
                    SENTENCE_CELL
                } else {
                    SENTENCE_WORK
                };
                let until = now_tick.saturating_add(crime.worth.saturating_mul(jail_per_coin));
                sentenced.insert(crime.thief.slot, (ruling, until));
                Crime { seen: 0, ..crime }.write(words);
                polity.convictions = polity.convictions.saturating_add(1);
                let price = i32::try_from(crime.worth).unwrap_or(i32::MAX);
                let told = note(
                    crime.thief,
                    chronicle::CONDEMNED,
                    crime.victim,
                    stamp,
                    price,
                );
                commands.push(PluginCommand::Spawn(vec![(
                    SocietyWrites::note,
                    told.to_words(),
                )]));
                continue;
            }
            // The thief pays the colony the fine, and gives the thing
            // back: still its owner's, set down by the thief; the crime
            // tried, kept till then (D-394).
            let fine = treasury::share(crime.worth, polity.fine);
            move_by(crime.thief.slot, i64::from(fine).saturating_neg());
            Crime { seen: 0, ..crime }.write(words);
            polity.convictions = polity.convictions.saturating_add(1);
            // Convicted, in the colony's story (D-424).
            commands.push(PluginCommand::Spawn(vec![(
                SocietyWrites::note,
                note(
                    crime.thief,
                    chronicle::CONVICTED,
                    crime.victim,
                    stamp,
                    i32::try_from(fine).unwrap_or(i32::MAX),
                )
                .to_words(),
            )]));
        }
        // A chest bought of the colony (D-167): one nobody owns that a
        // dwarf came to put its things in, at its worth; the first's, of
        // two at once.
        let holds_of = |item: u32| {
            catalogue
                .kind(item)
                .and_then(|kind| of_kind(reading.holds, kind))
                .map(|words| Holds::read(&words))
        };
        let mut bought: BTreeMap<u32, u32> = BTreeMap::new();
        for (&slot, mind) in &minds {
            let chest = mind.aid.slot;
            let buys = mind.task == STORE
                && mind.working
                && living.lives(slot)
                && alive(generations, mind.aid)
                && owned(chest).is_none()
                && holds_of(chest).is_some()
                && !coffers.contains(&chest);
            if buys && !bought.contains_key(&chest) {
                bought.insert(chest, slot);
                let worth = catalogue
                    .kind(chest)
                    .and_then(|kind| of_kind(reading.worth, kind))
                    .map_or(0, |words| Worth::read(&words).coins);
                move_by(slot, i64::from(worth).saturating_neg());
            }
        }
        for (&chest, &by) in &bought {
            commands.push(PluginCommand::Insert {
                entity: entity(generations, chest),
                write: SocietyWrites::owner,
                value: Owner {
                    by: entity(generations, by),
                }
                .to_words(),
            });
        }
        // What it made for itself, done last tick, paid for.
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        for (slot, words) in entries(reading.crafting) {
            let done = Crafting::read(words).done == now && now > 0;
            let mind = minds.get(&slot).filter(|mind| done && own(mind));
            if let Some(recipe) = mind.and_then(|mind| recipes.get(&mind.make)) {
                move_by(slot, i64::from(makings_worth(recipe)).saturating_neg());
            }
        }
        // Work for the colony, a tick at a time, toward a wage: not for
        // itself, nor dead.
        let at_work = |slot: u32, mind: &Mind| {
            mind.working
                && words::tasks::WORK.contains(&mind.task)
                && !own(mind)
                && living.lives(slot)
        };
        let paying = tick > 0 && tick.is_multiple_of(payday);
        let mut books: Vec<(u32, Account)> = accounts
            .entries()
            .map(|(slot, words)| (slot, Account::read(words)))
            .collect();
        for (slot, account) in &mut books {
            account.balance =
                treasury::moved(account.balance, moves.get(slot).copied().unwrap_or(0));
            let took = u32::try_from(takings.get(slot).copied().unwrap_or(0)).unwrap_or(u32::MAX);
            account.takings = account.takings.saturating_add(took);
            // Its ledger, for good (D-509).
            let more = ledger.get(slot).copied().unwrap_or_default();
            account.drawn = account.drawn.saturating_add(more.drawn);
            account.dues = account.dues.saturating_add(more.dues);
            account.spent = account.spent.saturating_add(more.spent);
            account.sold = account.sold.saturating_add(more.sold);
            // The judge's ruling on its debt; dismissed, it is tried again
            // its grace on, if it still owes past the limit (D-330).
            if let Some(&(ruling, until)) = sentenced.get(slot) {
                account.sentence = ruling;
                account.until = until;
                account.over = u32::try_from(tick & u64::from(u32::MAX))
                    .unwrap_or(0)
                    .max(1);
            }
            if minds.get(slot).is_some_and(|mind| at_work(*slot, mind)) {
                account.worked = account.worked.saturating_add(1);
            }
            // Paid what it was owed, it is in arrears no more (D-458).
            if account.balance <= 0 {
                account.arrears = 0;
            }
        }
        if paying {
            // Still owed pay of a payday before, a payday more in arrears
            // (D-458): what it was owed has not reached its purse.
            // But of one with nothing to carry coins in, who leaves them
            // with the colony (D-516), or no room there (D-525): it stood
            // at the coffer for good, more miserable every payday.
            let owed = books.iter_mut().filter(|(_, account)| account.balance > 0);
            for (slot, account) in owed {
                account.arrears = if fits_coins(*slot) {
                    account.arrears.saturating_add(1)
                } else {
                    0
                };
            }
            // Debt beyond the limit grows by the interest (D-329).
            for (_, account) in &mut books {
                let due = treasury::interest_due(account.balance, polity.limit, polity.interest);
                account.balance = treasury::moved(account.balance, i64::from(due).saturating_neg());
            }
            // Debt over the limit for all its grace is tried (D-330): the tick it
            // went over kept, and once it is paid off, any sentence ended.
            let now = u32::try_from(tick & u64::from(u32::MAX))
                .unwrap_or(0)
                .max(1);
            let accused: BTreeSet<u32> = crimes
                .entries()
                .map(|(_, words)| Crime::read(words))
                .filter(|crime| crime.victim == Entity::NONE)
                .map(|crime| crime.thief.slot)
                .collect();
            for (slot, account) in &mut books {
                let owed = account.balance.min(0).unsigned_abs();
                if owed <= polity.limit {
                    account.over = 0;
                }
                // Worked off once paid; out of the cell once its time is
                // served, what it owes still owed (D-331).
                let served = account.sentence == SENTENCE_CELL && now >= account.until;
                if (account.balance >= 0 && account.sentence == SENTENCE_WORK) || served {
                    account.sentence = 0;
                }
                if owed > polity.limit && account.over == 0 {
                    account.over = now;
                }
                let due = account.over > 0
                    && u64::from(now.saturating_sub(account.over)) >= grace
                    && account.sentence == 0
                    && !accused.contains(slot)
                    && living.lives(*slot);
                if due {
                    let crime = Crime {
                        thief: entity(generations, *slot),
                        victim: Entity::NONE,
                        thing: Entity::NONE,
                        worth: owed,
                        seen: 1,
                    };
                    commands.push(PluginCommand::Spawn(vec![(
                        SocietyWrites::crime,
                        crime.to_words(),
                    )]));
                }
            }
            let promised = books
                .iter()
                .map(|(_, account)| account.balance.max(0).unsigned_abs())
                .fold(0, u32::saturating_add);
            let held = coffers
                .iter()
                .map(|&coffer| coins_in(coffer))
                .fold(0, u32::saturating_add);
            let pool = treasury::wages_pool(held, promised, polity.reserve);
            let worked: Vec<u32> = books.iter().map(|(_, account)| account.worked).collect();
            for ((_, account), wage) in books.iter_mut().zip(treasury::wages(pool, &worked)) {
                account.balance = treasury::moved(account.balance, i64::from(wage));
                account.wages = account.wages.saturating_add(wage);
                account.made = account.made.saturating_add(wage);
                polity.moved = polity.moved.saturating_add(wage);
                polity.wages = polity.wages.saturating_add(wage);
                (account.earned, account.worked) = (wage, 0);
            }
            // The housing market (D-169), on what each has: the coins in
            // its purse and what the colony owes it, less what it owes.
            // In any purse, pack or chest of its own (D-174).
            let mut purses: BTreeMap<u32, u32> = BTreeMap::new();
            for (&thing, &by) in owned_by
                .iter()
                .filter(|&(&thing, _)| reading.container.get(thing).is_some())
            {
                let held = purses.entry(by).or_insert(0);
                *held = held.saturating_add(coins_in(thing));
            }
            let leases: BTreeMap<u32, Lease> = lease_column
                .entries()
                .map(|(door, words)| (door, Lease::read(words)))
                .collect();
            let mut homes: Vec<housing::Home> = room_column
                .entries()
                .map(|(_, words)| Room::read(words))
                .map(|room| {
                    let door = room.door.slot;
                    let lease = leases.get(&door);
                    housing::Home {
                        door,
                        worth: room.worth,
                        owner: owned(door),
                        tenant: lease.map(|lease| lease.tenant.slot),
                        rent: lease.map_or(0, |lease| lease.rent),
                    }
                })
                .collect();
            let means: Vec<housing::Means> = books
                .iter()
                .filter(|(slot, _)| grown.contains(slot))
                .map(|&(slot, account)| housing::Means {
                    dwarf: slot,
                    wealth: i64::from(purses.get(&slot).copied().unwrap_or(0))
                        .saturating_add(i64::from(account.balance)),
                    earned: account.earned,
                })
                .collect();
            let before = homes.clone();
            let settled = housing::settle(&mut homes, &means, polity.rent, polity.tax);
            for (slot, account) in &mut books {
                if let Some(settled) = settled.get(slot) {
                    account.balance = treasury::moved(account.balance, settled.moves);
                    account.rents = account.rents.saturating_add(settled.rents);
                    account.lets = account.lets.saturating_add(settled.lets);
                    polity.moved = polity.moved.saturating_add(settled.rents);
                }
            }
            // A day's trade told (D-509).
            (polity.turnover, polity.moved) = (polity.moved, 0);
            for (was, home) in before.iter().zip(&homes) {
                if let Some(owner) = home.owner.filter(|_| home.owner != was.owner) {
                    passes.insert(home.door, owner);
                }
                if (home.tenant, home.rent) != (was.tenant, was.rent) {
                    leased.insert(
                        home.door,
                        home.tenant.map(|tenant| Lease {
                            tenant: entity(generations, tenant),
                            rent: home.rent,
                        }),
                    );
                }
            }
        }
        // The colony votes (D-165): on its rates each term, from the
        // start; and fills its offices then, or whenever one is empty.
        let holds = |office: Entity| alive(generations, office) && grown.contains(&office.slot);
        let voting = tick.is_multiple_of(term);
        // A judge seen stealing, and yet to be tried, the others vote to
        // remove (D-264): each that cares for others more than it is fond
        // of the judge, a majority of them. Removed, it is tried by the
        // judge they choose in its place.
        let accused = crimes
            .entries()
            .any(|(_, words)| Crime::read(words).thief == polity.judge);
        let voters: Vec<u32> = grown
            .iter()
            .copied()
            .filter(|&slot| slot != polity.judge.slot)
            .collect();
        let ayes = if accused {
            voters
                .iter()
                .filter(|&&voter| {
                    let care = reading
                        .temper
                        .get(voter)
                        .map_or(0, |words| Temper::read(words).care);
                    let fond = warmth
                        .get(&(voter, polity.judge.slot))
                        .copied()
                        .unwrap_or(0);
                    i64::from(care) > i64::from(fond)
                })
                .count()
        } else {
            0
        };
        let impeach = ayes.saturating_mul(2) > voters.len();
        let removed = impeach.then_some(polity.judge.slot);
        // What a vote came to, in the colony's story (D-556).
        let voted = |who: Entity, what, other, votes: usize| {
            let votes = i32::try_from(votes).unwrap_or(i32::MAX);
            let written = note(who, what, other, stamp, votes);
            PluginCommand::Spawn(vec![(SocietyWrites::note, written.to_words())])
        };
        if impeach {
            commands.push(voted(polity.judge, chronicle::OUSTED, Entity::NONE, ayes));
            polity.judge = Entity::NONE;
        }
        let unkeyed = coffer.is_some_and(|coffer| {
            !opens
                .entries()
                .any(|(_, words)| Opens::read(words).lock.slot == coffer)
        });
        let unkeyed = unkeyed && packs_of(polity.treasurer.slot).is_some();
        if (voting || unkeyed || !holds(polity.treasurer) || !holds(polity.judge))
            && !grown.is_empty()
        {
            let book_of: BTreeMap<u32, Account> = books.iter().copied().collect();
            let bounds = nature::natures_of(reading.natures)
                .map(|natures| (natures.thrift_least, natures.thrift_most));
            if voting {
                // Those stolen from since the last vote, and those who stole
                // (D-567).
                let notes = reading.note.values.chunks(Note::WORDS).map(Note::read);
                let thefts = notes.filter(|note| {
                    let since = u64::from(stamp.wrapping_sub(note.when));
                    note.what == chronicle::STOLE && since <= term
                });
                let (stole, robbed): (BTreeSet<u32>, BTreeSet<u32>) =
                    thefts.map(|note| (note.who.slot, note.other.slot)).unzip();
                let thrift = |account: &Account, temper: Temper| {
                    let own = vote::thrifty(
                        temper.thrift,
                        bounds.unwrap_or((temper.thrift, temper.thrift)),
                    );
                    vote::lived(own, account, rich)
                };
                let wants = |want: &dyn Fn(&Account, Temper) -> u32| {
                    vote::middle(
                        grown
                            .iter()
                            .map(|slot| {
                                let account = book_of.get(slot).copied().unwrap_or_default();
                                let temper = reading
                                    .temper
                                    .get(*slot)
                                    .map(Temper::read)
                                    .unwrap_or_default();
                                want(&account, temper)
                            })
                            .collect(),
                    )
                };
                // Each would have the more taxed, and rent the dearer,
                // the more it lives on what they pay for, but never more
                // than half: what it would keep of its own earnings.
                let half = |share: u32| share / 2;
                polity.tax =
                    wants(&|account, _| half(vote::share_of(account.wages, account.takings)))
                        .unwrap_or(polity.tax);
                // The rent, by what each lives on: who lets or rents, by
                // that; a tenant, paying or not, as one who rents, the
                // cheaper the better; who has no home, as one who would
                // rent, what its last wage pays of the cheapest empty
                // room, never more than half; who lives in its own and
                // neither lets nor rents, as the tax, by how much of its
                // living its wages are, which the colony's rents pay
                // (D-311). Each saying half, with nobody renting, kept it
                // so dear that nobody could (D-310); then tenants paying
                // nothing said nothing, and it stayed at nothing.
                let tenants: BTreeMap<u32, u32> = lease_column
                    .entries()
                    .map(|(door, words)| (door, Lease::read(words).tenant.slot))
                    .collect();
                let renting: BTreeSet<u32> = tenants.values().copied().collect();
                let housed: BTreeSet<u32> = room_column
                    .entries()
                    .map(|(_, words)| Room::read(words).door.slot)
                    .flat_map(|door| [owned(door), tenants.get(&door).copied()])
                    .flatten()
                    .collect();
                let cheapest = room_column
                    .entries()
                    .map(|(_, words)| Room::read(words))
                    .filter(|room| {
                        owned(room.door.slot).is_none() && !tenants.contains_key(&room.door.slot)
                    })
                    .map(|room| room.worth)
                    .min();
                let affords = |earned: u32| {
                    cheapest.map_or(0, |worth| {
                        u32::try_from(
                            u64::from(earned)
                                .saturating_mul(u64::from(treasury::WHOLE))
                                .checked_div(u64::from(worth))
                                .unwrap_or(0),
                        )
                        .unwrap_or(u32::MAX)
                    })
                };
                polity.rent = vote::middle(
                    grown
                        .iter()
                        .map(|slot| {
                            let account = book_of.get(slot).copied().unwrap_or_default();
                            let lodging = if renting.contains(slot) {
                                vote::Lodging::Tenant
                            } else if housed.contains(slot) {
                                vote::Lodging::Owner
                            } else {
                                vote::Lodging::Homeless(affords(account.earned))
                            };
                            vote::rent_wanted(
                                (account.lets, account.rents),
                                (account.wages, account.takings),
                                lodging,
                            )
                        })
                        .collect(),
                )
                .unwrap_or(polity.rent);
                // Never more than half: the rest is there to pay them.
                polity.reserve = wants(&|account, temper| half(thrift(account, temper)))
                    .unwrap_or(polity.reserve);
                // The share of its free gold the plan's work may come to:
                // the more the less thrifty, and the more for who has no
                // home (D-334).
                polity.build = vote::middle(
                    grown
                        .iter()
                        .map(|slot| {
                            let temper = reading
                                .temper
                                .get(*slot)
                                .map(Temper::read)
                                .unwrap_or_default();
                            let account = book_of.get(slot).copied().unwrap_or_default();
                            let wanted = vote::build_wanted(
                                thrift(&account, temper),
                                !housed.contains(slot),
                            );
                            // Pay first, then halls.
                            if account.arrears > 0 {
                                wanted / 2
                            } else {
                                wanted
                            }
                        })
                        .collect(),
                )
                .unwrap_or(polity.build);
                // The fine for a theft, of what was stolen: the more the
                // more it cares for others (D-170).
                let cares = nature::natures_of(reading.natures)
                    .map(|natures| (natures.care_least, natures.care_most));
                polity.fine = vote::middle(
                    grown
                        .iter()
                        .map(|slot| {
                            let temper = reading.temper.get(*slot).map(Temper::read);
                            let care = temper.unwrap_or_default().care;
                            let cares = vote::thrifty(care, cares.unwrap_or((care, care)));
                            vote::fine_wanted(cares, robbed.contains(slot), stole.contains(slot))
                        })
                        .collect(),
                )
                .unwrap_or(polity.fine);
                // The debt it lets a dwarf run up: what each one's wages
                // this term would pay back; and the interest beyond it, of
                // a debtor none, of the rest by their thrift, at most
                // `interest_most` (D-329).
                // As much of its wages as it will have earned till it is
                // accused.
                let terms = grace
                    .checked_div(term)
                    .and_then(|terms| u32::try_from(terms).ok());
                let terms = terms.unwrap_or(1).max(1);
                polity.limit = wants(&|account, _| account.wages.saturating_mul(terms))
                    .unwrap_or(polity.limit);
                polity.interest = wants(&|account, temper| {
                    vote::interest_wanted(account.balance, thrift(account, temper), interest_most)
                })
                .unwrap_or(polity.interest);
                for (_, account) in &mut books {
                    (account.wages, account.takings, account.lets, account.rents) = (0, 0, 0, 0);
                }
            }
            let warm = |who: u32, whom: u32| warmth.get(&(who, whom)).copied();
            let ballot = |candidates: &[u32]| -> Vec<u32> {
                grown
                    .iter()
                    .filter_map(|&voter| vote::choice(voter, candidates, &warm))
                    .collect()
            };
            let incumbent = |office: Entity| holds(office).then_some(office.slot);
            let for_treasurer = ballot(&grown);
            let treasurer = vote::elect(&for_treasurer, incumbent(polity.treasurer), &grown);
            let others: Vec<u32> = grown
                .iter()
                .copied()
                .filter(|&slot| Some(slot) != treasurer && Some(slot) != removed)
                .collect();
            let for_judge = ballot(&others);
            let judge = vote::elect(&for_judge, incumbent(polity.judge), &others);
            let chosen =
                |slot: Option<u32>| slot.map_or(Entity::NONE, |slot| entity(generations, slot));
            // A new treasurer: the coffer's lock changed, its old key
            // handed in and cut again for it, into the new treasurer's
            // pack (D-194).
            let pack = treasurer.and_then(packs_of);
            // Or a first coffer built since it was chosen (D-521).
            let keyless = coffer.is_some_and(|coffer| {
                !opens
                    .entries()
                    .any(|(_, words)| Opens::read(words).lock.slot == coffer)
            });
            let rekey = coffer
                .zip(pack)
                .filter(|_| chosen(treasurer) != polity.treasurer || keyless);
            if let Some((coffer, pack)) = rekey {
                let old = opens
                    .entries()
                    .filter(|(_, words)| Opens::read(words).lock.slot == coffer)
                    .map(|(key, _)| PluginCommand::Despawn(entity(generations, key)));
                commands.extend(old.collect::<Vec<_>>());
                commands.push(key_for(generations, coffer, pack, None));
            }
            for (now, was, what, ballot) in [
                (
                    treasurer,
                    polity.treasurer,
                    chronicle::VOTED_TREASURER,
                    &for_treasurer,
                ),
                (judge, polity.judge, chronicle::VOTED_JUDGE, &for_judge),
            ] {
                let votes = ballot.iter().filter(|&&vote| Some(vote) == now).count();
                let new = chosen(now) != was && now.is_some();
                commands.extend(new.then(|| voted(chosen(now), what, was, votes)));
            }
            (polity.treasurer, polity.judge) = (chosen(treasurer), chosen(judge));
        }
        // Each chest that locks, a key cut for its owner, if it carries
        // none, its lock fitted first if it has none (D-167).
        let keys: Vec<(u32, u32)> = opens
            .entries()
            .map(|(key, words)| (key, Opens::read(words).lock.slot))
            .collect();
        let locked: BTreeSet<u32> = locks.slots.iter().copied().collect();
        for (&chest, &owner) in &owned_by {
            let locks_it = holds_of(chest).is_some_and(|holds| holds.locks);
            let pack = packs_of(owner).filter(|_| locks_it && living.lives(owner));
            let carries = keys
                .iter()
                .any(|&(key, lock)| lock == chest && links.root(key).0 == owner);
            let Some(pack) = pack.filter(|_| !carries) else {
                continue;
            };
            // Its old key handed in and cut again for its owner (D-194).
            for &(key, _) in keys.iter().filter(|&&(_, lock)| lock == chest) {
                commands.push(PluginCommand::Despawn(entity(generations, key)));
            }
            commands.extend((!locked.contains(&chest)).then(|| PluginCommand::Insert {
                entity: entity(generations, chest),
                write: SocietyWrites::lock,
                value: Lock::default().to_words(),
            }));
            commands.push(key_for(generations, chest, pack, Some(owner)));
        }
        // Each coffer the colony built besides its first, a branch, has a
        // paymaster (D-459): whoever
        // carries its key. With nobody grown and living to carry it, as
        // when it is newly built, the dwarf the others think most of who
        // is not the treasurer and carries no coffer's key, a key cut for
        // it into its pack, as the treasurer's is.
        let carrier_of = |lock: u32| {
            keys.iter()
                .filter(|&&(_, of)| of == lock)
                .map(|&(key, _)| links.root(key).0)
                .find(|&holder| grown.contains(&holder) && living.lives(holder))
        };
        let mut busy: BTreeSet<u32> = std::iter::once(polity.treasurer.slot)
            .chain(coffers.iter().filter_map(|&coffer| carrier_of(coffer)))
            .collect();
        let unkept: Vec<u32> = coffers
            .iter()
            .copied()
            .filter(|coffer| branch(coffer) && carrier_of(*coffer).is_none())
            .collect();
        for coffer in unkept {
            let may: Vec<u32> = grown
                .iter()
                .copied()
                .filter(|slot| !busy.contains(slot) && living.lives(*slot))
                .collect();
            let votes: Vec<u32> = grown
                .iter()
                .filter_map(|&voter| {
                    vote::choice(voter, &may, &|who, whom| warmth.get(&(who, whom)).copied())
                })
                .collect();
            let appointed = vote::elect(&votes, None, &may)
                .and_then(|paymaster| Some((paymaster, packs_of(paymaster)?)));
            appointed.into_iter().for_each(|(paymaster, pack)| {
                busy.insert(paymaster);
                let old = keys.iter().filter(|&&(_, of)| of == coffer);
                commands
                    .extend(old.map(|&(key, _)| PluginCommand::Despawn(entity(generations, key))));
                commands.push(key_for(generations, coffer, pack, None));
            });
        }
        // Each lock opens to the key last cut for it.
        let cut: BTreeMap<u32, u32> = opens
            .entries()
            .map(|(key, words)| (Opens::read(words).lock.slot, key))
            .collect();
        for (lock, words) in locks.entries() {
            if let Some(&key) = cut.get(&lock) {
                let mut kept = Lock::read(words);
                kept.key = entity(generations, key);
                kept.write(words);
            }
        }
        for (_, words) in polities.entries() {
            polity.write(words);
        }
        // The rooms as found: each kept by its door, changed as it is
        // now; those gone, despawned; the new, spawned.
        if looking {
            let by_door: BTreeMap<u32, &(u32, Vec<Spot>, u32)> =
                found.iter().map(|room| (room.0, room)).collect();
            let mut kept: BTreeSet<u32> = BTreeSet::new();
            for (slot, words) in room_column.entries() {
                let door = Room::read(words).door.slot;
                match by_door.get(&door).filter(|_| !kept.contains(&door)) {
                    Some(&(door, tiles, worth)) => {
                        kept.insert(*door);
                        room_of(generations, *door, tiles, *worth).write(words);
                    }
                    None => commands.push(PluginCommand::Despawn(entity(generations, slot))),
                }
            }
            for (door, tiles, worth) in found.iter().filter(|(door, ..)| !kept.contains(door)) {
                let room = room_of(generations, *door, tiles, *worth);
                commands.push(PluginCommand::Spawn(vec![(
                    SocietyWrites::room,
                    room.to_words(),
                )]));
            }
        }
        // What the dead leave (D-171), now and then: their things to
        // their heirs in turn, or the colony's with none; what the
        // colony owed them shared among their heirs, what they owed it
        // gone.
        if looking {
            let kin: Vec<(u32, u32)> = entries(reading.kin)
                .map(|(_, words)| Kin::read(words))
                .map(|kin| (kin.parent.slot, kin.child.slot))
                .collect();
            let lives = |slot: u32| minds.contains_key(&slot) && living.lives(slot);
            let dead = |by: Entity| !alive(generations, by) || !living.lives(by.slot);
            let mut left: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            for (&thing, &by) in owned_whole.iter().filter(|&(_, &by)| dead(by)) {
                left.entry(by.slot).or_default().push(thing);
            }
            // What lies by a cairn still, taken off the dead and not come for
            // by its heir while the funeral went on, is the colony's (D-534).
            let cairns: Vec<Spot> = reading
                .buried
                .slots
                .iter()
                .filter_map(|&body| reading.walker.get(body).map(Walker::read))
                .map(|walker| (walker.x, walker.y, walker.z))
                .collect();
            for &thing in owned_whole.keys() {
                let lies = links.of(thing).is_some_and(|link| link.how == LOOSE);
                let tile = reading.tile.get(thing).filter(|_| lies).map(Tile::read);
                let by_one = tile.is_some_and(|tile| {
                    cairns.iter().any(|&(x, y, z)| {
                        z == tile.z && x.abs_diff(tile.x).max(y.abs_diff(tile.y)) <= 1
                    })
                });
                commands.extend(by_one.then(|| PluginCommand::Remove {
                    entity: entity(generations, thing),
                    write: SocietyWrites::owner,
                }));
            }
            let gone: BTreeSet<u32> = books
                .iter()
                .filter(|(slot, account)| account.balance != 0 && !living.lives(*slot))
                .map(|&(slot, _)| slot)
                .collect();
            for &the_dead in left.keys().chain(&gone).collect::<BTreeSet<&u32>>() {
                let heirs = heirs::heirs(the_dead, &kin, &lives);
                for (thing, heir) in
                    heirs::shares(&left.get(&the_dead).cloned().unwrap_or_default(), &heirs)
                {
                    match heir {
                        Some(heir) => {
                            passes.insert(thing, heir);
                        }
                        None => commands.push(PluginCommand::Remove {
                            entity: entity(generations, thing),
                            write: SocietyWrites::owner,
                        }),
                    }
                }
                let owed = books
                    .iter()
                    .find(|(slot, _)| *slot == the_dead)
                    .map_or(0, |(_, account)| account.balance);
                let shared: BTreeMap<u32, i32> =
                    heirs::owed_shares(owed, &heirs).into_iter().collect();
                for (slot, account) in &mut books {
                    if *slot == the_dead {
                        account.balance = 0;
                    } else if let Some(&share) = shared.get(slot) {
                        account.balance = treasury::moved(account.balance, i64::from(share));
                    }
                }
            }
        }
        for (slot, words) in owners.entries() {
            if let Some(&to) = passes.get(&slot) {
                Owner {
                    by: entity(generations, to),
                }
                .write(words);
            }
        }
        // Things owned anew: a room's door bought (D-169).
        for (&thing, &to) in passes
            .iter()
            .filter(|&(thing, _)| !owned_by.contains_key(thing))
        {
            commands.push(PluginCommand::Insert {
                entity: entity(generations, thing),
                write: SocietyWrites::owner,
                value: Owner {
                    by: entity(generations, to),
                }
                .to_words(),
            });
        }
        // Leases changed: made anew, or ended.
        for (&door, lease) in &leased {
            commands.push(match lease {
                Some(lease) => PluginCommand::Insert {
                    entity: entity(generations, door),
                    write: SocietyWrites::lease,
                    value: lease.to_words(),
                },
                None => PluginCommand::Remove {
                    entity: entity(generations, door),
                    write: SocietyWrites::lease,
                },
            });
        }
        // The books are read from and written to the same column, in
        // its order.
        for ((_, words), (_, account)) in accounts.entries().zip(&books) {
            account.write(words);
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// What a dwarf took in and paid out in a tick (D-509), in coins, as its
/// account's ledger has it.
#[derive(Clone, Copy, Debug, Default)]
struct Ledger {
    drawn: u32,
    dues: u32,
    spent: u32,
    sold: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use colony_core::society::*;

    #[test]
    fn a_thing_is_its_owners_or_whoever_owns_the_container_it_lies_in() {
        // Purse 1 is dwarf 9's; coin 2 lies in it, in pouch 3 in it the
        // coin 4; coin 5 lies loose, coin 6 in a hand.
        let mut links = Links::default();
        let link = |to: u32, how: u32| Attached {
            to: Entity::new(to, 0),
            how,
        };
        links.set(2, link(1, INSIDE));
        links.set(3, link(1, INSIDE));
        links.set(4, link(3, INSIDE));
        links.set(5, Attached::default());
        links.set(6, link(7, common_components::hold::HELD));
        let owned = |slot: u32| (slot == 1).then_some(9);
        let whose = |slot| owner_of(&links, &owned, slot);
        assert_eq!((whose(1), whose(2), whose(4)), (Some(9), Some(9), Some(9)));
        assert_eq!((whose(5), whose(6)), (None, None));
    }
}
