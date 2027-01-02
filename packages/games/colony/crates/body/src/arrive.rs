//! The `arrive` system.

use colony_core::arrive::{
    ArriveReads, ArriveWrites, DRAWS, Fills, Newcomer, Planned, Standing, beast, body, drawn, fill,
    first_regard, group, heard, name_of, physique_of, piece, plan_of, practised, role_for, scars,
    stage, standing,
};
#[allow(unused_imports)]
use colony_core::*;
#[allow(unused_imports)]
use colony_core::*;

/// The arrive kernel. Settings, each defaulting to the constant of its
/// name: `look_every`, the ticks between looks for a newcomer (`every`
/// being the engine's, how often a system runs); `odds`, one
/// look in so many brings one; `food`, the energy in food no dwarf
/// carries for each dwarf, and
/// `mood`, the dwarves' mood, on average, the colony wants for one;
/// `bond`, the regard two dwarves have for each other each way to have
/// a child; `grow_up`, the ticks a child takes to grow up; `most`, the
/// most dwarves; and `gate_x` and `gate_y`, where migrants come in.
pub struct Arrive;

impl CpuKernel for Arrive {
    #[allow(clippy::too_many_lines)]
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = ArriveReads::of(kernel);
        // Every setting from the composition, none in the code (D-390).
        use colony_core::tuning::tuned;
        let (every, odds, food, grow_up, most): (u32, u32, u32, u32, u32) = (
            tuned(kernel, "look_every")?,
            tuned(kernel, "odds")?,
            tuned(kernel, "food")?,
            tuned(kernel, "grow_up")?,
            tuned(kernel, "most")?,
        );
        let (mood_wanted, bond): (i32, i32) = (tuned(kernel, "mood")?, tuned(kernel, "bond")?);
        // How much better word of the colony brings one more migrant with
        // the first (D-424).
        let group_renown: i32 = tuned::<i32>(kernel, "group_renown")?.max(1);
        // Migrants are rare (D-523), one look in so many may bring one, by
        // how the colony is spoken of; a mother has no other child for so
        // long; and how old those are who come grown.
        let widow_odds: u32 = tuned(kernel, "widow_odds")?;
        let (migrant_odds, nursing): (u32, u32) =
            (tuned(kernel, "migrant_odds")?, tuned(kernel, "nursing")?);
        let (young, old): (u32, u32) = (tuned(kernel, "comes_from")?, tuned(kernel, "comes_to")?);
        let years = colony_core::aging::Years {
            year: tuned::<u32>(kernel, "year")?.max(1),
            least: tuned(kernel, "life_least")?,
            most: tuned(kernel, "life_most")?,
        };
        let gate: (i32, i32, i32) = (tuned(kernel, "gate_x")?, tuned(kernel, "gate_y")?, 0);
        let fills: Fills = (tuned(kernel, "body_fill")?, tuned(kernel, "part_fill")?);
        // The lamp a newcomer carries (D-427).
        let lamp: (u32, u32) = (tuned(kernel, "lamp_light")?, tuned(kernel, "lamp_fuel")?);
        let asks = colony_core::trades::Asks {
            dig_share: tuned(kernel, "dig_share")?,
            managed_from: tuned(kernel, "managed_from")?,
            horizon: tuned(kernel, "horizon")?,
            measured: true,
        };
        let weights = Standing::of(|key| kernel.setting_given(key))?;
        let even = mind::even(|key| kernel.setting_given(key))?;
        let (tick, seed) = (kernel.tick(), kernel.seed());
        let now = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
        let generations = kernel.generations();
        let frame = kernel.frame();
        // When what lives on the land above may come (D-663), and how wide that is.
        let roams_every: u64 = tuned::<u64>(kernel, "roams_every")?.max(1);
        let roams = tuned::<i32>(kernel, "sky")? != 0
            && tick.is_multiple_of(roams_every)
            && tick > 0
            && colony_core::season::now(kernel)?
                .is_none_or(|(season, _)| season != colony_core::season::WINTER);
        let (width, height): (i32, i32) = (tuned(kernel, "width")?, tuned(kernel, "height")?);
        // How far from every dwarf a creature is when its cavern is found.
        let lurks: u32 = tuned(kernel, "lurks")?;
        let links = Links::shared(kernel.frame(), reading.attached, generations);
        let catalogue = Catalogue::new(reading.kind, reading.stack, reading.edible, reading.digs);
        let alive = Living::shared(kernel.frame(), &links, reading.health, reading.vital);
        let thing = |slot: u32| entity(generations, slot);
        // How many names there are for them, as the appearance lists them (D-649).
        let names: u32 = tuned(kernel, "names")?;
        // A newcomer's body and belongings, as the world's anatomy says
        // (D-157).
        // Each creature's (D-538), a dwarf's the first.
        let bodies: Vec<(Vec<Planned>, Physique)> = (0..u32::try_from(words::species::NAMES.len())
            .unwrap_or(1))
            .map(|species| {
                (
                    plan_of(reading.anatomy, species),
                    physique_of(reading.physique, species),
                )
            })
            .collect();
        let species_of = |slot: u32| {
            let species = reading.species.get(slot);
            let number = species.map_or(0, |words| Species::read(words).number);
            usize::try_from(number).unwrap_or(0)
        };
        let nobody = (Vec::new(), Physique::default());
        let physique = bodies
            .first()
            .map_or(Physique::default(), |(_, physique)| *physique);
        // What natures are drawn within and from (D-162): the roles, the
        // kinds of food and of pastime of the catalogue's.
        let bounds = nature::natures_of(reading.natures);
        let kinds_with = |column: ColumnRef<'_>| -> Vec<u32> {
            entries(column)
                .filter_map(|(slot, _)| {
                    reading.kind.get(slot).map(|words| Kind::read(words).number)
                })
                .collect()
        };
        let choices = nature::Choices {
            roles: colony_core::trades::talents(),
            foods: kinds_with(reading.edible),
            pastimes: kinds_with(reading.pastime),
        };
        let strength = |slot: u32| {
            reading
                .nature
                .get(slot)
                .map_or(nature::PLAIN, |words| Nature::read(words).strength)
        };
        // Each piece of a newcomer, by its newcomer and place in the plan.
        let pieces: BTreeMap<(u32, u32), u32> = entries(reading.piece)
            .map(|(slot, words)| {
                let piece = Piece::read(words);
                let of = if piece.of == Entity::NONE {
                    slot
                } else {
                    piece.of.slot
                };
                ((of, piece.index), slot)
            })
            .collect();
        // The colony's dwarves: bodies with minds of no other species
        // (D-157).
        let dwarves: Vec<u32> = entries(reading.dwarf)
            .map(|(slot, _)| slot)
            .filter(|&slot| reading.species.get(slot).is_none())
            .collect();
        let living: Vec<u32> = dwarves
            .iter()
            .copied()
            .filter(|&slot| alive.lives(slot))
            .collect();
        let spot = |slot: u32| {
            reading
                .walker
                .get(slot)
                .map(Walker::read)
                .map(|walker| (walker.x, walker.y, walker.z))
        };
        let Some(ArriveWrites {
            arrival: arrivals,
            youth: youths,
            grow: grows,
            seep: seeps,
            renown: renowns,
            ..
        }) = ArriveWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut commands: Vec<PluginCommand> = Vec::new();
        // Those who came together this moment, not born here, know each other
        // (D-648), each pair by a draw of its own.
        let together: Vec<u32> = arrivals
            .entries()
            .filter(|(slot, _)| reading.species.get(*slot).is_none())
            .map(|(slot, words)| (slot, Arrival::read(words)))
            .filter(|(_, it)| it.stage == 0 && it.mother == Entity::NONE)
            .map(|(slot, _)| slot)
            .collect();
        for &who in &together {
            for &whom in together.iter().filter(|&&whom| whom != who) {
                let (low, high) = (who.min(whom), who.max(whom));
                let pair = random_u32(seed, u64::from(low), high, 52);
                let warmth = first_regard(pair, random_u32(seed, u64::from(who), whom, 53));
                let regard = Regard {
                    who: thing(who),
                    whom: thing(whom),
                    warmth,
                    best: warmth.max(0),
                    worst: warmth.min(0),
                    through: Entity::NONE,
                    ..Regard::default()
                };
                let regard = (ArriveWrites::regard, regard.to_words());
                commands.push(PluginCommand::Spawn(vec![regard]));
            }
        }
        // Each newcomer still arriving gains its next layer, or, whole,
        // is done arriving.
        for (slot, words) in arrivals.entries() {
            let mut arrival = Arrival::read(words);
            let next = arrival.stage.saturating_add(1);
            let at = spot(slot).unwrap_or(gate);
            let root = thing(slot);
            let (plan, physique) = bodies.get(species_of(slot)).unwrap_or(&nobody);
            let of = |index: usize| {
                pieces
                    .get(&(slot, u32::try_from(index).unwrap_or(u32::MAX)))
                    .map(|&piece| thing(piece))
            };
            let layer: Vec<(usize, Planned)> = plan
                .iter()
                .copied()
                .enumerate()
                .skip(1)
                .filter(|&(index, _)| stage(plan, index) == next)
                .collect();
            if layer.is_empty() {
                commands.push(PluginCommand::Remove {
                    entity: root,
                    write: ArriveWrites::arrival,
                });
                continue;
            }
            for (index, (on, what)) in layer {
                let on = if on == 0 { Some(root) } else { of(on) };
                let none = Some((Entity::NONE, Entity::NONE));
                let held = what.knows().map_or(none, |(what, by)| of(what).zip(of(by)));
                let made = on.zip(held).map(|(on, held)| {
                    piece(
                        (plan, physique, strength(slot), fills),
                        (index, what),
                        root,
                        on,
                        at,
                        held,
                    )
                });
                commands.extend(made.map(PluginCommand::Spawn));
            }
            // Come, it is noted, and born, each parent is its kin (D-146). That the
            // founders are there is no news (D-647).
            if next == 1 && now > 1 && reading.species.get(slot).is_none() {
                let (what, other) = if arrival.mother == Entity::NONE {
                    (chronicle::ARRIVED, Entity::NONE)
                } else {
                    (chronicle::BORN, arrival.mother)
                };
                let noted = note(root, what, other, now, 0);
                commands.push(PluginCommand::Spawn(vec![(
                    ArriveWrites::note,
                    noted.to_words(),
                )]));
                for parent in [arrival.mother, arrival.father]
                    .into_iter()
                    .filter(|&parent| parent != Entity::NONE)
                {
                    let kin = Kin {
                        parent,
                        child: root,
                    };
                    commands.push(PluginCommand::Spawn(vec![(
                        ArriveWrites::kin,
                        kin.to_words(),
                    )]));
                }
            }
            // Born, it and its parents are fond of each other.
            if next == 1 {
                for parent in [arrival.mother, arrival.father]
                    .into_iter()
                    .filter(|&parent| parent != Entity::NONE)
                {
                    for (who, whom) in [(parent, root), (root, parent)] {
                        let regard = Regard {
                            who,
                            whom,
                            warmth: bond.saturating_mul(2),
                            best: bond.saturating_mul(2),
                            through: Entity::NONE,
                            ..Regard::default()
                        };
                        commands.push(PluginCommand::Spawn(vec![(
                            ArriveWrites::regard,
                            regard.to_words(),
                        )]));
                    }
                }
            }
            arrival.stage = next;
            arrival.write(words);
        }
        // Each piece filled from the earth stops drawing on it.
        for (&(of, index), &slot) in &pieces {
            let index = usize::try_from(index).unwrap_or(usize::MAX);
            let (energy, water) = bodies
                .get(species_of(of))
                .map_or((0, 0), |(plan, physique)| fill(plan, physique, index));
            let has = |column: ColumnRef<'_>| {
                column
                    .get(slot)
                    .and_then(|words| words.first().copied())
                    .unwrap_or(0)
            };
            if grows.slots.binary_search(&slot).is_ok() && has(reading.energy) >= energy {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::grow,
                });
            }
            if seeps.slots.binary_search(&slot).is_ok() && has(reading.water) >= water {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::seep,
                });
            }
        }
        // A child grown up goes to work.
        for (slot, words) in youths.entries() {
            if Youth::read(words).until <= now {
                commands.push(PluginCommand::Remove {
                    entity: thing(slot),
                    write: ArriveWrites::youth,
                });
            }
        }
        // What lives in a cavern found this moment comes out of the dark
        // (D-538): of each breed that lives so deep, by its odds, so many, on
        // its floors, apart from who found it.
        let breeds: Vec<Breed> = entries(reading.breed)
            .map(|(_, words)| Breed::read(words))
            .collect();
        let just_found = entries(reading.cavern)
            .map(|(slot, words)| (slot, Cavern::read(words)))
            .filter(|(_, cavern)| cavern.found > 0 && now.wrapping_sub(cavern.found) == 1);
        for (slot, cavern) in just_found {
            let terrain = Terrain::sensed(
                frame,
                reading.chunk,
                reading.solid.slots,
                reading.tile,
                reading.size,
                reading.air,
            );
            let apart = |at: &Spot| {
                living.iter().all(|&dwarf| {
                    spot(dwarf).is_none_or(|(x, y, z)| {
                        z != at.2 || x.abs_diff(at.0).max(y.abs_diff(at.1)) >= lurks
                    })
                })
            };
            let floor: Vec<Spot> = colony_core::delve::tiles(&cavern)
                .filter(|at| colony_core::delve::within(&cavern, *at))
                .filter(|at| terrain.open(*at) && !terrain.air(*at) && apart(at))
                .collect();
            for (nth, breed) in (0_u32..).zip(&breeds) {
                let roll = |salt: u32| {
                    random_u32(
                        seed,
                        u64::from(slot),
                        nth.wrapping_mul(64).wrapping_add(salt),
                        51,
                    )
                };
                let lives = breed.deep > 0
                    && (breed.low..=breed.deep).contains(&cavern.z)
                    && roll(0).checked_rem(1000) < Some(breed.odds);
                let more = breed.most.saturating_sub(breed.least).saturating_add(1);
                let many = roll(1)
                    .checked_rem(more)
                    .unwrap_or(0)
                    .saturating_add(breed.least);
                let physique = usize::try_from(breed.species)
                    .ok()
                    .and_then(|at| bodies.get(at));
                for one in (0..many).filter(|_| lives) {
                    let which = usize::try_from(roll(one.saturating_add(2))).unwrap_or(0);
                    let at = which.checked_rem(floor.len()).and_then(|at| floor.get(at));
                    commands.extend(at.zip(physique).map(|(&at, (_, physique))| {
                        PluginCommand::Spawn(beast(breed, thing(slot), at, physique, fills))
                    }));
                }
            }
        }
        // And what lives on the land above wanders in over its edge (D-663), but
        // in winter: of each breed of level 0, by its odds each look, no more
        // than the most of it at once.
        if roams {
            let terrain = Terrain::sensed(
                frame,
                reading.chunk,
                reading.solid.slots,
                reading.tile,
                reading.size,
                reading.air,
            );
            let about: Vec<u32> = entries(reading.beast)
                .filter(|(_, words)| Beast::read(words).home == Entity::NONE)
                .filter_map(|(slot, _)| reading.species.get(slot))
                .map(|words| Species::read(words).number)
                .collect();
            let (right, low) = (width.saturating_sub(2), height.saturating_sub(2));
            let rim = (1..=right)
                .flat_map(|x| [(x, 1, 0), (x, low, 0)])
                .chain((1..=low).flat_map(|y| [(1, y, 0), (right, y, 0)]));
            let rim: Vec<Spot> = rim.filter(|&at| terrain.open(at)).collect();
            let above = (0_u32..).zip(&breeds).filter(|(_, breed)| breed.deep == 0);
            for (nth, breed) in above {
                let roll = |salt: u32| random_u32(seed, tick, nth, salt.wrapping_add(70));
                let here = about.iter().filter(|&&of| of == breed.species).count();
                let room = breed.most.saturating_sub(u32::try_from(here).unwrap_or(0));
                let comes = roll(0).checked_rem(1000) < Some(breed.odds);
                let physique = usize::try_from(breed.species)
                    .ok()
                    .and_then(|at| bodies.get(at));
                for one in (0..breed.least.min(room)).filter(|_| comes) {
                    let which = usize::try_from(roll(one.saturating_add(1))).unwrap_or(0);
                    let at = which.checked_rem(rim.len()).and_then(|at| rim.get(at));
                    commands.extend(at.zip(physique).map(|(&at, (_, physique))| {
                        PluginCommand::Spawn(beast(breed, Entity::NONE, at, physique, fills))
                    }));
                }
            }
        }
        // Now and then, a newcomer, if the colony does well: a bed for
        // each, which the plan then builds the newcomer, food in its stores, its dwarves content, no other
        // arriving and room for more.
        // Not at the start (D-426): with the likelier odds, a newcomer
        // walked in on the first tick.
        let looking = now > 0
            && now.checked_rem(every.max(1)) == Some(0)
            && arrivals.slots.is_empty()
            && u32::try_from(living.len()).unwrap_or(u32::MAX) < most;
        // What a newcomer is (D-162): drawn within its species'
        // bounds; born, taking after its parents; even-tempered and
        // plain where the world says nothing of natures.
        // The `nth` of those who come at once draws its own (D-424):
        // before, a group came as one dwarf thrice, name and all.
        let roll = |salt: u32| random_u32(seed, tick, salt, 10);
        let taken: BTreeSet<u32> = entries(reading.name)
            .map(|(_, words)| Name::read(words).index)
            .collect();
        let made_of = |parent: Entity| {
            let temper = Temper::read(reading.temper.get(parent.slot)?);
            Some((temper, Nature::read(reading.nature.get(parent.slot)?)))
        };
        let newcomer = |at,
                        (mother, father): (Entity, Entity),
                        grown: Option<u32>,
                        (nth, sex): (u32, Option<Sex>),
                        role: u32| {
            let of_its_own = |salt: u32| roll(salt.wrapping_add(nth.wrapping_mul(DRAWS)));
            let fresh = bounds.map(|bounds| nature::draw(&bounds, &choices, role, &of_its_own));
            let (temper, nature) = made_of(mother)
                .zip(made_of(father))
                .zip(bounds.as_ref())
                .map(|(parents, bounds)| nature::inherit(parents, bounds, &choices, &roll))
                .or(fresh)
                .map_or((even, None), |(temper, nature)| (temper, Some(nature)));
            // Its sex by a roll of its own, if it is not said, and a name of its
            // own that fits it (D-469).
            let sex = sex.unwrap_or_else(|| nature::sex(&of_its_own));
            let seen = |parent: Entity| reading.looks.get(parent.slot).map(Looks::read);
            let looks = nature::looks(seen(mother).zip(seen(father)), &of_its_own);
            let span = old.saturating_sub(young).saturating_add(1);
            let come_at = young.saturating_add(of_its_own(31).checked_rem(span).unwrap_or(0));
            let aged = if grown.is_some() { 0 } else { come_at };
            Newcomer {
                at,
                role,
                name: name_of(sex, &taken, names, (roll(33), nth)),
                temper,
                nature,
                sex,
                parents: (mother, father),
                grown,
                lamp,
                age: years.aged(aged, now, of_its_own(32)),
                skill: practised(role, aged, of_its_own(34)),
                scars: scars(aged, of_its_own(35)),
                looks,
            }
        };
        // The founders (D-647), as the world begins, each where the world has a
        // place for it: a female and a male by turns, which first by a draw, so that
        // the colony can live on.
        for (nth, (slot, words)) in (0_u32..).zip(entries(reading.founder)) {
            let tile = reading.tile.get(slot).map(Tile::read);
            let at = tile.map_or(gate, |tile| (tile.x, tile.y, tile.z));
            let role = Founder::read(words).role;
            let any = || {
                let which = usize::try_from(roll(36)).unwrap_or(0);
                let of = which.checked_rem(choices.roles.len());
                of.and_then(|at| choices.roles.get(at).copied())
            };
            let known = usize::try_from(role).is_ok_and(|role| role < roles::NAMES.len());
            let role = if known { role } else { any().unwrap_or(0) };
            let sex = Sex {
                number: roll(37).wrapping_add(nth) & 1,
            };
            let parents = (Entity::NONE, Entity::NONE);
            let comer = newcomer(at, parents, None, (nth, Some(sex)), role);
            // What the place holds is its own, as rested, fed and watered as the
            // world says: nothing is made of nothing (D-79).
            let holds = [
                (ArriveWrites::energy, reading.energy.get(slot)),
                (ArriveWrites::water, reading.water.get(slot)),
                (ArriveWrites::rest, reading.rest.get(slot)),
            ];
            let mut parts = body(&comer, &physique, fills);
            for (column, words) in &mut parts {
                let held = holds.iter().find(|(of, _)| of == column);
                let held = held.and_then(|(_, held)| *held);
                held.into_iter().for_each(|held| *words = held.to_vec());
            }
            commands.push(PluginCommand::Spawn(parts));
            commands.push(PluginCommand::Despawn(thing(slot)));
        }
        if looking {
            // A Bed holds no words, so its column is read by its slots.
            let beds = reading
                .bed
                .slots
                .iter()
                .filter(|&&slot| links.of(slot).is_none_or(|link| link.how == LOOSE))
                .count();
            // The energy in food no dwarf carries: growing, lying about, or
            // in a store.
            let stored = reading
                .stack
                .slots
                .iter()
                .filter(|&&item| catalogue.edible(item))
                .filter(|&&item| reading.dwarf.get(links.root(item).0).is_none())
                .filter_map(|&item| {
                    reading
                        .energy
                        .get(item)
                        .map(|words| Energy::read(words).amount)
                })
                .fold(0_u32, u32::saturating_add);
            let moods: Vec<i32> = living
                .iter()
                .filter_map(|&slot| reading.mood.get(slot).map(|words| Mood::read(words).level))
                .collect();
            let content = i64::from(mood_wanted)
                .saturating_mul(i64::try_from(moods.len()).unwrap_or(i64::MAX))
                <= moods.iter().map(|&mood| i64::from(mood)).sum::<i64>();
            // Fed and watered: on the whole half full of each, and none
            // spent.
            let fill_of = |column: ColumnRef<'_>| {
                living.iter().filter_map(|&slot| column.get(slot)).fold(
                    (0_u64, 0_u64, false),
                    |(amount, most, spent), words| {
                        let has = words.first().copied().unwrap_or(0);
                        let room = words.get(1).copied().unwrap_or(0);
                        (
                            amount.saturating_add(u64::from(has)),
                            most.saturating_add(u64::from(room)),
                            spent || has == 0,
                        )
                    },
                )
            };
            let well = |(amount, most, spent): (u64, u64, bool)| {
                !spent && amount.saturating_mul(2) >= most
            };
            let fed = well(fill_of(reading.energy)) && well(fill_of(reading.water));
            let enough = u32::try_from(living.len())
                .unwrap_or(u32::MAX)
                .saturating_mul(food);
            let thriving = beds >= living.len() && stored >= enough && content && fed;
            // What is said of the colony (D-153): how it stands now, and
            // word of it, a quarter of the way there.
            let mood = moods
                .iter()
                .map(|&mood| i64::from(mood))
                .sum::<i64>()
                .checked_div(i64::try_from(moods.len()).unwrap_or(1).max(1))
                .and_then(|mood| i32::try_from(mood).ok())
                .unwrap_or(0);
            let dead =
                u32::try_from(dwarves.len().saturating_sub(living.len())).unwrap_or(u32::MAX);
            let said = renowns
                .entries()
                .map(|(_, words)| Renown::read(words))
                .next()
                .unwrap_or_default();
            let stands = standing(
                mood,
                (fed, beds >= living.len(), stored >= enough),
                dead.saturating_sub(said.dead),
                weights,
            );
            let renown = heard(said, stands, weights.carries);
            for (_, words) in renowns.entries() {
                Renown {
                    stands,
                    renown,
                    dead,
                    looks: said.looks.saturating_add(1),
                }
                .write(words);
            }
            // Who is whose child, and how lately each bore one (D-523).
            let kin: Vec<(u32, u32)> = entries(reading.kin)
                .map(|(_, words)| Kin::read(words))
                .map(|kin| (kin.parent.slot, kin.child.slot))
                .collect();
            let nurses = |slot: u32| {
                kin.iter()
                    .filter(|&&(parent, _)| parent == slot)
                    .filter_map(|&(_, child)| reading.age.get(child).map(Age::read))
                    .any(|age| {
                        i64::from(now).saturating_sub(i64::from(age.born)) < i64::from(nursing)
                    })
            };
            let lucky = |salt| random_u32(seed, tick, salt, 9).checked_rem(odds.max(1)) == Some(0);
            let recipes: Vec<Recipe> = entries(reading.recipe)
                .map(|(_, words)| Recipe::read(words))
                .filter(|recipe| !recipe.mends)
                .collect();
            let wants: Vec<(u32, u32)> = living
                .iter()
                .filter_map(|&slot| reading.barter.get(slot).map(Barter::read))
                .filter_map(|barter| (barter.want != 0).then_some((barter.want, barter.bid)))
                .collect();
            let roles_held: Vec<u32> = living
                .iter()
                .filter_map(|&slot| reading.role.get(slot).map(|words| Role::read(words).held))
                .collect();
            // What the colony asks of each role, as its roles are weighed
            // (D-488), by the time each takes, as its manager has it.
            let calls: colony_core::trades::Calls = entries(reading.calling)
                .map(|(_, words)| Calling::read(words))
                .map(|calling| (calling.role, (calling.work, calling.shops, calling.time)))
                .collect();
            let role_next = |with_them: &[u32]| {
                let held = [&roles_held, with_them].concat();
                role_for(&held, &calls, &recipes, &wants, asks)
            };
            // Two content dwarves, grown, a female and a male (D-469),
            // each fond of the other: the fondest pair.
            let sex = |slot: u32| reading.sex.get(slot).map(Sex::read);
            let warmth: BTreeMap<(u32, u32), i32> = entries(reading.regard)
                .map(|(_, words)| Regard::read(words))
                .map(|regard| ((regard.who.slot, regard.whom.slot), regard.warmth))
                .collect();
            let grown = |slot: &u32| youths.slots.binary_search(slot).is_err();
            let glad = |slot: u32| {
                reading
                    .mood
                    .get(slot)
                    .is_some_and(|words| Mood::read(words).level >= 0)
            };
            let pair = living
                .iter()
                .copied()
                .filter(grown)
                .filter(|&slot| glad(slot))
                .flat_map(|a| {
                    living
                        .iter()
                        .copied()
                        .filter(move |&b| b > a)
                        .map(move |b| (a, b))
                })
                .filter(|&(_, b)| grown(&b) && glad(b))
                .filter_map(|(a, b)| {
                    let each = warmth.get(&(a, b))?.min(warmth.get(&(b, a))?);
                    nature::mother_first((sex(a), sex(b)))?;
                    // Nor with a child at the breast, nor of near kin
                    // (D-523): a colony that lives on its own children has
                    // them of more than one pair at a time.
                    let apart = !nurses(a) && !nurses(b);
                    (apart && !colony_core::arrive::near_kin(&kin, a, b)).then_some(())?;
                    (*each >= bond).then_some((*each, a, b))
                })
                .max_by_key(|&(each, a, b)| (each, std::cmp::Reverse((a, b))));
            let born = pair.filter(|_| thriving && lucky(2)).and_then(|(_, a, b)| {
                let first = nature::mother_first((sex(a), sex(b)))?;
                let (mother, father) = if first { (a, b) } else { (b, a) };
                Some((mother, father, spot(mother)?))
            });
            let child = born.map(|(mother, father, at)| {
                let grown = Some(now.saturating_add(grow_up));
                newcomer(
                    at,
                    (thing(mother), thing(father)),
                    grown,
                    (0, None),
                    role_next(&[]),
                )
            });
            // With no child born, a small group if migrants are drawn, the
            // larger the better the colony is spoken of, never past its
            // most (D-424).
            // Sooner while no two of them could have one (D-528).
            let sexes: BTreeMap<u32, Sex> = living
                .iter()
                .copied()
                .filter(grown)
                .filter_map(|slot| Some((slot, sex(slot)?)))
                .collect();
            let couple = colony_core::arrive::matches(&kin, &sexes);
            let couple = couple.values().any(|might| !might.is_empty());
            let migrant_odds = if couple { migrant_odds } else { widow_odds };
            let come = child.is_none() && drawn(renown, random_u32(seed, tick, 3, 9), migrant_odds);
            let room = most.saturating_sub(u32::try_from(living.len()).unwrap_or(u32::MAX));
            // Each comes with the role wanted once those before it are
            // there (D-488).
            let mut with_them: Vec<u32> = Vec::new();
            let comers: Vec<Newcomer> = (0..group(renown, group_renown).min(room))
                .filter(|_| come)
                .map(|nth| {
                    let role = role_next(&with_them);
                    with_them.push(colony_core::trades::bit(role));
                    newcomer(gate, (Entity::NONE, Entity::NONE), None, (nth, None), role)
                })
                .collect();
            commands.extend(
                child
                    .into_iter()
                    .chain(comers)
                    .map(|comer| PluginCommand::Spawn(body(&comer, &physique, fills))),
            );
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// How the colony stands, as `arrive`'s settings weigh it.
    fn weights() -> Standing {
        Standing::of(|key| colony_core::tuning::given::setting("arrive", key)).unwrap()
    }

    use super::*;
    use colony_core::arrive::wanted_role;

    #[test]
    fn the_better_word_of_the_colony_goes_the_more_come_at_once() {
        // D-424.
        assert_eq!(group(0, 300), 1);
        assert_eq!(group(299, 300), 1);
        assert_eq!(group(650, 300), 3);
        assert_eq!(group(-50, 300), 1);
    }

    #[test]
    fn how_the_colony_stands_is_its_mood_its_needs_met_and_its_dead() {
        // Glad, fed, bedded and stocked.
        assert_eq!(standing(400, (true, true, true), 0, weights()), 600);
        // Gloomy, hungry, with no beds nor stores: as ill as can be.
        assert_eq!(standing(-2000, (false, false, false), 0, weights()), -900);
        // Each death since the last look weighs heavily.
        assert_eq!(standing(400, (true, true, true), 2, weights()), 0);
        assert_eq!(standing(0, (false, false, false), 9, weights()), -1000);
    }

    #[test]
    fn word_of_the_colony_goes_a_quarter_of_the_way_to_how_it_stands() {
        let first = Renown::default();
        assert_eq!(heard(first, 600, weights().carries), 600);
        let said = Renown {
            renown: 600,
            looks: 1,
            ..Renown::default()
        };
        assert_eq!(heard(said, -200, weights().carries), 400);
        assert_eq!(heard(said, 600, weights().carries), 600);
    }

    #[test]
    fn a_migrant_comes_the_likelier_the_better_the_colony_is_spoken_of() {
        assert!(drawn(600, 599, 1));
        assert!(!drawn(600, 600, 1));
        // With odds of two, a draw from two thousand.
        assert!(!drawn(600, 1599, 2));
        assert!(drawn(600, 2599, 2));
        // Spoken ill of, nobody comes.
        assert!(!drawn(-300, 0, 1));
    }

    /// The values of each of the colony's world's `component`s, in its
    /// order, as `data/creatures` made them (D-157), the dwarf's first: each
    /// of `words` words, those the world leaves out at the end nothing, as a
    /// dwarf's species is (D-538).
    fn in_world(component: &str, words: usize) -> Vec<Vec<u32>> {
        let world = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/world.ron"),
        )
        .unwrap();
        world
            .lines()
            .filter(|line| line.contains(&format!("\"{component}\": {{")))
            .map(|line| {
                let (_, fields) = line.split_once(&format!("\"{component}\": {{")).unwrap();
                let fields = fields.split('}').next().unwrap();
                let mut values: Vec<u32> = fields
                    .split("Int(")
                    .skip(1)
                    .map(|value| value.split(')').next().unwrap().parse().unwrap())
                    .collect();
                values.resize(words, 0);
                values
            })
            .collect()
    }

    /// What the dwarf's body holds, as the colony's world has it (D-158).
    fn dwarf_physique() -> Physique {
        Physique::read(&in_world("Physique", Physique::WORDS)[0])
    }

    /// The dwarf's plan, as the colony's world has it from
    /// `data/creatures/dwarf.ron` (D-157).
    fn dwarf_plan() -> Vec<Planned> {
        let pieces = in_world("Anatomy", Anatomy::WORDS);
        let rows: Vec<(u32, &[u32])> = (1..).zip(pieces.iter().map(Vec::as_slice)).collect();
        let words = u32::try_from(Anatomy::WORDS).unwrap();
        plan_of(antwika_test_kit::column(words, &rows).view(), 0)
    }

    #[test]
    fn a_newcomer_is_made_a_layer_at_a_time_each_piece_after_what_it_is_on() {
        let plan = dwarf_plan();
        assert!(
            plan.iter()
                .enumerate()
                .skip(1)
                .all(|(index, &(on, _))| on < index)
        );
        assert_eq!(stage(&plan, 1), 1, "its chest on its body");
        assert_eq!(stage(&plan, 29), 6, "its feet on its shins");
        let body = dwarf_physique();
        assert_eq!(fill(&plan, &body, 0), (2000, 1800), "its body fills most");
        assert_eq!(fill(&plan, &body, 10), (0, 40), "its stomach, no energy");
        assert_eq!(fill(&plan, &body, 2), (0, 0), "its face, nothing");
        assert_eq!(fill(&plan, &body, 26), (300, 0), "its fat, energy only");
    }

    #[test]
    fn a_creature_whose_plan_has_things_comes_with_them_and_knows_them() {
        // The dwarves come with nothing (D-516); one with a skin, held, that
        // is a container too, and knowing it.
        let none = u32::MAX;
        let bare = Anatomy {
            limb: none,
            ..Anatomy::default()
        };
        let skin = Anatomy {
            index: 1,
            what: 4,
            kind: 8,
            room: 2,
            how: HELD,
            water: 1200,
            ..bare
        };
        let knows = Anatomy {
            index: 2,
            on: 1,
            what: 5,
            thing: 1,
            by: 1,
            ..bare
        };
        // And a pick, that holds neither.
        let pick = Anatomy {
            index: 3,
            what: 4,
            kind: 2,
            how: HELD,
            ..bare
        };
        let rows = [skin.to_words(), knows.to_words(), pick.to_words()];
        let rows: Vec<(u32, &[u32])> = (1..).zip(rows.iter().map(Vec::as_slice)).collect();
        let words = u32::try_from(Anatomy::WORDS).unwrap();
        let plan = plan_of(antwika_test_kit::column(words, &rows).view(), 0);
        let body = dwarf_physique();
        assert_eq!(fill(&plan, &body, 1), (0, 1200));
        assert_eq!((plan[1].1.knows(), plan[2].1.knows()), (None, Some((1, 1))));
        let (root, thing) = (Entity::new(7, 0), Entity::new(8, 0));
        let made = |index: usize, held| {
            let to = (&plan[..], &body, 100, (5, 1));
            piece(to, (index, plan[index].1), root, root, (3, 4, 1), held)
        };
        let has =
            |parts: &[(u32, Vec<u32>)], words: Vec<u32>| parts.iter().any(|(_, had)| *had == words);
        let skin = made(1, (Entity::NONE, Entity::NONE));
        assert!(has(&skin, Stack { kind: 8, count: 1 }.to_words()));
        assert!(has(&skin, Owner { by: root }.to_words()));
        let (water, room) = (
            Water {
                amount: 0,
                most: 1200,
            },
            Container {
                capacity: 2,
                items: false,
            },
        );
        assert!(has(&skin, water.to_words()) && has(&skin, room.to_words()));
        let pick = made(3, (Entity::NONE, Entity::NONE));
        let holds = |parts: &[(u32, Vec<u32>)]| parts.len();
        assert_eq!(holds(&skin) - holds(&pick), 4, "room, water and its flow");
        let memory = made(2, (thing, root));
        let its = memory
            .iter()
            .filter(|(_, words)| words.len() == Recall::WORDS)
            .map(|(_, words)| Recall::read(words))
            .find(|recall| recall.what == thing)
            .unwrap();
        assert!(its.mine && its.who == root && its.by == root);
    }

    #[test]
    fn a_newcomers_limbs_lend_strength_in_the_hundredths_its_nature_has() {
        let plan = dwarf_plan();
        let body = dwarf_physique();
        // Its chest, which the dwarf's file has lend 4000.
        let brawn = |strength| {
            piece(
                (&plan, &body, strength, (60, 2)),
                (1, plan[1].1),
                Entity::NONE,
                Entity::NONE,
                (0, 0, 0),
                (Entity::NONE, Entity::NONE),
            )
            .into_iter()
            .find(|&(column, _)| column == ArriveWrites::brawn)
            .map(|(_, words)| Brawn::read(&words).amount)
        };
        assert_eq!(brawn(nature::PLAIN), Some(4000));
        assert_eq!(brawn(120), Some(4800));
        assert_eq!(brawn(80), Some(3200));
    }

    #[test]
    fn those_who_come_grown_have_a_trade_a_name_of_their_own_and_a_past() {
        // D-648, D-649.
        let practice = |years, roll| practised(roles::MASON, years, roll).mason;
        assert_eq!(
            (practice(16, 0), practice(0, 6), practice(40, 5)),
            (0, 0, 17)
        );
        assert_eq!(practised(99, 40, 5), Skill::default(), "of no such role");
        assert_eq!((scars(0, 0), scars(30, 29), scars(30, 30)), (0, 1, 0));
        let (female, male) = (Sex { number: 1 }, Sex { number: 0 });
        let taken = BTreeSet::from([0, 3]);
        let named = |sex, roll, nth| name_of(sex, &taken, 8, (roll, nth));
        // Each once, in an order of the draw's own (D-698).
        let order = |sex, roll| [0, 1, 2].map(|nth| named(sex, roll, nth));
        let of = |sex, roll| BTreeSet::from(order(sex, roll));
        assert!((0..20).all(|roll| of(female, roll) == BTreeSet::from([2, 4, 6])));
        assert!((0..20).all(|roll| of(male, roll) == BTreeSet::from([1, 5, 7])));
        let orders: BTreeSet<[u32; 3]> = (0..40).map(|roll| order(male, roll)).collect();
        assert!(orders.len() > 3, "{orders:?}");
        let all: BTreeSet<u32> = (0..8).collect();
        let past = |sex, nth| name_of(sex, &all, 8, (5, nth));
        assert_eq!(
            (past(female, 0), past(female, 1), past(male, 0)),
            (8, 10, 9)
        );
        // Well of most, ill of some, and each of the two much as the other.
        assert_eq!((first_regard(0, 25), first_regard(1, 25)), (-90, 70));
        assert!((1..12).all(|pair| first_regard(pair, 0) > 0));
    }

    #[test]
    fn there_is_a_name_for_each_number_drawn() {
        // As many as the appearance lists (D-649).
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path.join("../../data/appearance.ron")).unwrap();
        let (_, names) = text
            .split_once(r#"(component: "Name", field: "index", values: ["#)
            .unwrap();
        let many = names.split(']').next().unwrap().split(',').count();
        let setting = colony_core::tuning::given::setting("arrive", "names");
        assert_eq!(setting, i64::try_from(many).ok());
    }

    #[test]
    fn a_newcomer_comes_with_its_nature_and_the_world_bounds_a_dwarfs() {
        let comer = |nature| Newcomer {
            at: (0, 0, 0),
            role: 0,
            name: 0,
            temper: mind::even(|key| colony_core::tuning::given::setting("arrive", key)).unwrap(),
            nature,
            sex: Sex { number: 1 },
            parents: (Entity::NONE, Entity::NONE),
            grown: None,
            lamp: (2, 6000),
            age: Age {
                born: 0,
                years: 30,
                dies: 80,
            },
            skill: practised(2, 30, 0),
            scars: 0,
            looks: Looks::default(),
        };
        let its_nature = |nature| {
            body(&comer(nature), &dwarf_physique(), (60, 2))
                .into_iter()
                .find(|&(column, _)| column == ArriveWrites::nature)
                .map(|(_, words)| Nature::read(&words))
        };
        let nature = Nature {
            knack: 3,
            strength: 110,
            ..Nature::default()
        };
        assert_eq!(its_nature(Some(nature)), Some(nature));
        assert_eq!(its_nature(None), None, "plain, it has none");
        // The bounds, as its file says.
        let bounds = Natures::read(&in_world("Natures", Natures::WORDS)[0]);
        assert_eq!(
            (
                bounds.work_least,
                bounds.work_most,
                bounds.strength_least,
                bounds.strength_most
            ),
            (80, 240, 65, 145)
        );
    }

    #[test]
    fn a_migrant_brings_the_trade_the_colony_asks_for_most_that_none_has() {
        let making = |makes, role| Recipe {
            makes,
            role,
            ..Recipe::default()
        };
        let recipes = [making(70, roles::SCRIBE), making(71, roles::BREWER)];
        let none = BTreeSet::new();
        assert_eq!(
            wanted_role(&none, &recipes, &[(70, 5), (71, 9)]),
            Some(roles::BREWER)
        );
        let brewing = BTreeSet::from([roles::BREWER]);
        assert_eq!(
            wanted_role(&brewing, &recipes, &[(70, 5), (71, 9)]),
            Some(roles::SCRIBE)
        );
        assert_eq!(
            wanted_role(&none, &recipes, &[]),
            Some(roles::MINER),
            "asked nothing"
        );
        let all: BTreeSet<u32> = (0..20).collect();
        assert_eq!(wanted_role(&all, &recipes, &[]), None, "every trade held");
    }

    #[test]
    fn those_who_come_together_bring_each_the_trade_wanted_with_the_others_there() {
        // D-488: before, all came with the one.
        use colony_core::trades::{Asks, Calls, bit};
        let asks = Asks {
            dig_share: 6,
            managed_from: 6,
            horizon: 600,
            measured: true,
        };
        let come = |calls: &Calls, there: &[u32], many: usize| {
            let mut held: Vec<u32> = there.iter().map(|&role| bit(role)).collect();
            (0..many)
                .map(|_| {
                    let role = role_for(&held, calls, &[], &[], asks);
                    held.push(bit(role));
                    role
                })
                .collect::<Vec<u32>>()
        };
        let there = [roles::MINER; 4];
        let managed = (roles::MANAGER, (0, 0, 0));
        let quiet = Calls::from([managed]);
        assert_eq!(
            come(&quiet, &there, 3),
            [roles::MASON, roles::SMITH, roles::MANAGER]
        );
        // The trade short of hands first, as many as it is short of.
        let potting = Calls::from([managed, (roles::POTTER, (9, 2, 0))]);
        assert_eq!(
            come(&potting, &there, 3),
            [roles::POTTER, roles::POTTER, roles::MANAGER]
        );
        // A third mine, or the next does.
        assert_eq!(come(&quiet, &[roles::COOK; 3], 1), [roles::MINER]);
        // Every trade had, what has the most waiting.
        let every: Vec<u32> = [roles::MINER; 9].into_iter().chain(0..20).collect();
        let mut building = Calls::from([(roles::MASON, (40, 0, 1))]);
        assert_eq!(come(&building, &every, 1), [roles::MASON]);
        building.clear();
        assert_eq!(come(&building, &every, 1), [roles::MINER]);
    }
}
