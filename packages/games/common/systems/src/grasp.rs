//! Hands taking and putting things, as bodies can (D-76, D-77).
//!
//! A hand takes a thing lying within reach of its body, on its level
//! (D-116), or one inside a
//! container it can get into: a container within reach, wherever it is
//! (on the ground, in its own body's other hand, in someone else's), that
//! the hand is not itself holding, and that is not locked against it. A
//! Lock lets in only a body carrying its key, and with a slot lets
//! anyone put things in. A hand puts what it holds on the ground under
//! its body, into a container it can get into, or into any empty part
//! that holds things, a hand or a mouth, of a body within reach: its
//! own, or another's. A hand puts what it holds on its own body to wear
//! it, and takes off what its body wears (D-166): what may be worn, and
//! where, is the game's to say. It takes out what its own body's mouth
//! holds (D-247).
//!
//! Of a Stack a hand moves as many things as it is asked, all at 0
//! (D-106). Moving part of a stack splits it: the part moved is a new
//! stack, and the one it came from, which others may know, stays where
//! it was. Then stacks of a kind in the same place, in the same
//! container, hand or mouth or lying on the same tile, are merged into
//! the one in the lowest slot, those this tick split off and those other
//! systems spawned among them, so that a place holds one stack of each
//! kind, and no thing is made or lost on the way.
//!
//! Things weigh what their kind does (D-107, D-109), and only kinds
//! that stack are split and merged: of a kind that does not, a stack of
//! more than one moves whole (D-263). A hand grips a thing, with all inside it, of at
//! most its grip; a body bears at most what the brawn of its whole parts
//! carries, of all its hands and mouths hold. A thing goes only where no
//! hand would then grip, nor body bear, more than it can; of a stack, as
//! many go as can, and the rest stays.
//!
//! A hand that bears a thing (D-265) lends its grip to the hand that
//! takes or holds it, from within two tiles of it on its level: two
//! carry together what neither could alone. A thing held that its hand
//! and those bearing it can no longer grip, its bearers gone, is set
//! down where its holder stands. What a hand throws at another comes down
//! where that is (D-584).

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel, WriteColumn};
use antwika_domain::entity::Entity;
use antwika_domain::storage::ColumnRef;
use common_components::hold::{
    BEAR, HELD, INSIDE, LOOSE, Links, Living, PART, PUT, Strength, TAKE, THROW, THROWN, WORN,
    alive, carry, near, works,
};
use common_components::kinds::Kinds;
use common_components::rules::{entity, value_mut};
use common_components::terrain::{SIDE, Spot, chunk_of};
use common_components::{
    Attached, Container, Deed, Grip, Hand, Knock, Lock, Position, Stack, Tile, Walker,
};
use std::collections::{BTreeMap, BTreeSet};

/// The grasp kernel.
pub struct Grasp;

/// A thing a hand moved: how it is attached now, and the tile it was
/// put down on, if it was.
type Move = (u32, Attached, Option<Spot>);

/// Part of a stack a hand moved this tick, to be merged or spawned where
/// it went: the stack, how it is attached and on which tile.
#[derive(Clone, Copy)]
struct Part {
    stack: Stack,
    link: Attached,
    tile: Tile,
}

/// Where a stack is, to merge it with others of its kind there: how it
/// is attached, to what, on which tile if loose, its kind, and, for a
/// kind that does not stack, the thing itself, so that it merges with
/// none.
type Place = (u32, Entity, (i32, i32, i32), u32, u32);

/// What the kernel knows of the world, to judge one hand's grip.
struct Scene<'a> {
    links: Links,
    /// Every stack, by slot, as hands have left it so far this tick.
    stacks: BTreeMap<u32, Stack>,
    /// Hands and mouths given part of a stack this tick, now full.
    filled: BTreeSet<u32>,
    /// Containers given parts of stacks this tick, and how many.
    added: BTreeMap<u32, usize>,
    /// And how many items those parts are, for a container that counts
    /// by items (D-413).
    added_items: BTreeMap<u32, u32>,
    /// What parts of stacks put in a container or a hand this tick weigh,
    /// by where they went.
    heavier: BTreeMap<u32, u64>,
    kinds: Kinds,
    /// The grip lent to each thing by the hands that bear it (D-265).
    help: BTreeMap<u32, u64>,
    strength: Strength<'a>,
    hands: ColumnRef<'a>,
    mouths: ColumnRef<'a>,
    containers: ColumnRef<'a>,
    locks: ColumnRef<'a>,
    walkers: ColumnRef<'a>,
    healths: ColumnRef<'a>,
    living: std::sync::Arc<Living>,
    generations: &'a [u32],
}

impl Scene<'_> {
    /// What one of a thing weighs, as its kind does.
    fn each(&self, slot: u32) -> u64 {
        self.stacks
            .get(&slot)
            .map_or(0, |stack| self.kinds.each(stack.kind))
    }

    /// Whether a thing is of a kind that stacks.
    fn stacking(&self, slot: u32) -> bool {
        self.stacks
            .get(&slot)
            .is_some_and(|stack| self.kinds.stacks(stack.kind))
    }

    /// What a thing weighs, without what is inside it: a stack as many
    /// as it has, with the parts put into it this tick.
    fn weight(&self, slot: u32) -> u64 {
        let count = self.stacks.get(&slot).map_or(1, |stack| stack.count);
        self.each(slot)
            .saturating_mul(u64::from(count))
            .saturating_add(self.heavier.get(&slot).copied().unwrap_or(0))
    }

    /// How many of `item` can go where `link` puts it, of `all` (D-107):
    /// as many as the hand that would bear it can grip, and the body it
    /// would weigh on carry, besides what each bears already.
    fn fits(&self, item: u32, link: Attached, all: u32) -> u32 {
        let weigh = |slot| self.weight(slot);
        // The hand that would grip it and the body that would bear it, and
        // those that do now: moving it within one changes it nothing.
        let (to_part, to_body) = self.links.carried_by(link);
        let (from_part, from_body) = self.links.carrier(item);
        let grips = to_part.filter(|&part| Some(part) != from_part);
        let bears = to_body.filter(|&body| Some(body) != from_body);
        // One of a stack, or a thing with all inside it.
        let one = if self.stacking(item) {
            self.each(item)
        } else {
            self.links.load(item, &weigh)
        };
        let mut room = u64::MAX;
        let grip = grips
            .and_then(|part| self.hands.get(part))
            .map_or(0, |words| Hand::read(words).grip);
        if let Some(part) = grips.filter(|_| grip > 0) {
            let gripped = self
                .links
                .held_by(part)
                .map_or(0, |held| self.links.load(held, &weigh))
                .saturating_add(weigh(part));
            let help = self.help.get(&item).copied().unwrap_or(0);
            room = u64::from(grip).saturating_add(help).saturating_sub(gripped);
        }
        let most = bears.and_then(|body| Some((body, carry(&self.links, &self.strength, body)?)));
        if let Some((body, most)) = most {
            let borne = self
                .links
                .parts_of(body)
                .iter()
                .copied()
                .map(weigh)
                .fold(self.links.borne(body, &weigh), u64::saturating_add);
            room = room.min(most.saturating_sub(borne));
        }
        let fit = room
            .checked_div(one)
            .map_or(all, |fit| u32::try_from(fit).unwrap_or(u32::MAX).min(all));
        // Into a store that counts by items, as many as it has room for
        // (D-413).
        let into = link.to.slot;
        let counted = (link.how == INSIDE)
            .then(|| self.containers.get(into).map(Container::read))
            .flatten()
            .filter(|holds| holds.items);
        counted.map_or(fit, |holds| {
            let held = self
                .links
                .inside(into)
                .iter()
                .map(|thing| self.stacks.get(thing).map_or(1, |stack| stack.count))
                .fold(0, u32::saturating_add)
                .saturating_add(self.added_items.get(&into).copied().unwrap_or(0));
            fit.min(holds.capacity.saturating_sub(held))
        })
    }

    /// The tile a thing is on, and its level (D-116): where what it
    /// hangs from walks or lies.
    fn spot(&self, slot: u32, tiles: &[(u32, Spot)]) -> Option<Spot> {
        let (root, _) = self.links.root(slot);
        self.walkers
            .get(root)
            .map(|words| {
                let walker = Walker::read(words);
                (walker.x, walker.y, walker.z)
            })
            .or_else(|| {
                tiles
                    .binary_search_by_key(&root, |&(slot, _)| slot)
                    .ok()
                    .map(|index| tiles[index].1)
            })
    }

    fn reaches(&self, body: u32, slot: u32, tiles: &[(u32, Spot)]) -> bool {
        self.spot(body, tiles)
            .zip(self.spot(slot, tiles))
            .is_some_and(|(a, b)| a.2 == b.2 && near((a.0, a.1), (b.0, b.1)))
    }

    /// Whether `body` carries `key`: holds it, or has it in something it
    /// holds.
    fn carries(&self, body: u32, key: Entity) -> bool {
        alive(self.generations, key) && self.links.root(key.slot).0 == body
    }

    /// Whether a hand of `body` can get into `container`, to take a
    /// thing out or, when not `taking`, to put one in. A container
    /// inside another is got into through it.
    fn opens(
        &self,
        hand: u32,
        body: u32,
        container: u32,
        taking: bool,
        tiles: &[(u32, Spot)],
    ) -> bool {
        let busy = self.links.held_by(hand) == Some(container);
        let unlocked = self
            .locks
            .get(container)
            .map(Lock::read)
            .is_none_or(|lock| (lock.slot && !taking) || self.carries(body, lock.key));
        let link = self.links.of(container).unwrap_or_default();
        let at_hand = link.how != PART
            && if link.how == INSIDE {
                self.opens(hand, body, link.to.slot, true, tiles)
            } else {
                self.reaches(body, container, tiles)
            };
        !busy && unlocked && at_hand
    }

    /// Whether `entity` is alive and can be held: it has an attachment,
    /// and it is not a part of a body.
    fn thing(&self, entity: Entity) -> bool {
        alive(self.generations, entity)
            && self
                .links
                .of(entity.slot)
                .is_some_and(|attached| attached.how != PART)
    }

    /// Carries out one hand's grip, if the body can; returns the new
    /// attachment of what moved, and where it was dropped.
    fn grip(&self, hand: u32, grip: &Grip, tiles: &[(u32, Spot)]) -> Option<Move> {
        let body = self
            .links
            .body(hand)
            .filter(|_| self.hands.get(hand).is_some() && works(&self.links, self.healths, hand))?;
        let held = self.links.held_by(hand);
        let into = grip.into;
        let attach = |to, how| Attached { to, how };
        match grip.act {
            TAKE if held.is_none() && self.thing(grip.item) => {
                let item = grip.item.slot;
                let link = self.links.of(item)?;
                let can = match link.how {
                    LOOSE => self.reaches(body, item, tiles),
                    INSIDE => self.opens(hand, body, link.to.slot, true, tiles),
                    // Off its own body, or one dead in reach (D-534).
                    WORN => {
                        link.to.slot == body
                            || !self.living.lives(link.to.slot)
                                && self.reaches(body, link.to.slot, tiles)
                    }
                    // Held: out of its own body's mouth (D-247).
                    _ => {
                        let whose = self.links.body(link.to.slot);
                        let dead = whose.filter(|&whose| !self.living.lives(whose));
                        self.mouths.get(link.to.slot).is_some() && whose == Some(body)
                            || dead.is_some_and(|whose| self.reaches(body, whose, tiles))
                    }
                };
                can.then_some((item, attach(entity(self.generations, hand), HELD), None))
            }
            // Down where the one it is thrown at is (D-584).
            THROW if held.is_some_and(|item| item == grip.item.slot) => {
                let from = self.spot(body, tiles)?;
                let to = self.spot(into.slot, tiles)?;
                let far = from.0.abs_diff(to.0).max(from.1.abs_diff(to.1));
                let reaches = alive(self.generations, into) && from.2 == to.2 && far <= THROWN;
                let lies = attach(Entity::NONE, LOOSE);
                reaches.then_some((grip.item.slot, lies, Some(to)))
            }
            PUT if held.is_some_and(|item| item == grip.item.slot) => {
                let item = grip.item.slot;
                if into == Entity::NONE {
                    let ground = self.spot(body, tiles)?;
                    return Some((item, attach(into, LOOSE), Some(ground)));
                }
                if !alive(self.generations, into) || self.links.within(into.slot, item) {
                    return None;
                }
                let target = into.slot;
                if target == body {
                    return Some((item, attach(into, WORN), None));
                }
                if let Some(words) = self.containers.get(target) {
                    // Room for one more thing, or a stack of its kind to
                    // join, of a kind that stacks: one that does not stays
                    // a thing of its own, and would overfill it.
                    let inside = self.links.inside(target);
                    let things = inside
                        .len()
                        .saturating_add(self.added.get(&target).copied().unwrap_or(0));
                    let kind = self
                        .stacks
                        .get(&item)
                        .map(|stack| stack.kind)
                        .filter(|&kind| self.kinds.stacks(kind));
                    let joins = kind.is_some_and(|kind| {
                        inside
                            .iter()
                            .any(|other| self.stacks.get(other).is_some_and(|it| it.kind == kind))
                    });
                    let holds = Container::read(words);
                    // Counted by items (D-413): each thing as many as its
                    // stack, what it puts in too.
                    let many = |thing: &u32| self.stacks.get(thing).map_or(1, |stack| stack.count);
                    // At least one of it, as many as fit going in.
                    let room = if holds.items {
                        inside
                            .iter()
                            .map(many)
                            .fold(1, u32::saturating_add)
                            .saturating_add(self.added_items.get(&target).copied().unwrap_or(0))
                            <= holds.capacity
                    } else {
                        joins || things < usize::try_from(holds.capacity).unwrap_or(0)
                    };
                    return (room && self.opens(hand, body, target, false, tiles)).then_some((
                        item,
                        attach(into, INSIDE),
                        None,
                    ));
                }
                // Any empty part that holds things, of a body in reach.
                let holds = (self.hands.get(target).is_some() || self.mouths.get(target).is_some())
                    && works(&self.links, self.healths, target);
                let other = self.links.body(target).filter(|_| holds)?;
                let handed = self.links.held_by(target).is_none()
                    && !self.filled.contains(&target)
                    && self.reaches(body, other, tiles);
                handed.then_some((item, attach(into, HELD), None))
            }
            _ => None,
        }
    }
}

antwika_abi::reads! {
    /// The components `grasp` reads.
    pub struct GraspReads {
        grip: crate::Grip,
        hand: crate::Hand,
        container: crate::Container,
        walker: crate::Walker,
        mouth: crate::Mouth,
        lock: crate::Lock,
        health: crate::Health,
        kind: crate::Kind,
        brawn: crate::Brawn,
        energy: crate::Energy,
        rest: crate::Rest,
        air: crate::Air,
        vital: crate::Vital,
        knock: crate::Knock,
    }
}

antwika_abi::writes! {
    /// The components `grasp` writes, and those it spawns with.
    pub struct GraspWrites {
        attached: crate::Attached,
        tile: crate::Tile,
        deed: crate::Deed,
        stack: crate::Stack,
    }
    spawns {
        position: crate::Position,
    }
}

impl CpuKernel for Grasp {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = GraspReads::of(kernel);
        let GraspReads {
            grip: grips,
            hand: hands,
            container: containers,
            walker: walkers,
            mouth: mouths,
            lock: locks,
            health: healths,
            ..
        } = reading;
        let (generations, frame) = (kernel.generations(), kernel.frame());
        let Some(GraspWrites {
            attached,
            tile: tiles,
            deed: deeds,
            stack: stacks,
            ..
        }) = GraspWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut placed: BTreeMap<u32, Tile> = tiles
            .entries()
            .map(|(slot, words)| (slot, Tile::read(words)))
            .collect();
        let links = Links::new(attached.slots, attached.values, generations);
        // What was knocked about (D-601) is there before any hand takes it.
        for &slot in reading.knock.slots {
            let to = reading.knock.get(slot).map(Knock::read);
            let to = to.filter(|_| links.of(slot).is_some_and(|link| link.how == LOOSE));
            let to = to.map(|Knock { x, y, z }| Tile { x, y, z });
            let moved = to.zip(value_mut(tiles, slot)).map(|(tile, words)| {
                tile.write(words);
                (slot, tile)
            });
            placed.extend(moved);
        }
        let living = Living::shared(frame, &links, healths, reading.vital);
        let mut scene = Scene {
            links,
            stacks: stacks
                .entries()
                .map(|(slot, words)| (slot, Stack::read(words)))
                .collect(),
            filled: BTreeSet::new(),
            added: BTreeMap::new(),
            added_items: BTreeMap::new(),
            heavier: BTreeMap::new(),
            kinds: Kinds::new(reading.kind),
            help: BTreeMap::new(),
            strength: Strength {
                healths,
                brawns: reading.brawn,
                energies: reading.energy,
                rests: reading.rest,
            },
            hands,
            mouths,
            containers,
            locks,
            walkers,
            healths,
            living,
            generations,
        };
        let mut lying: Vec<(u32, Spot)> = tiles
            .entries()
            .map(|(slot, words)| {
                let tile = Tile::read(words);
                (slot, (tile.x, tile.y, tile.z))
            })
            .collect();
        // The hands that bear a thing, each lending its grip from
        // within two tiles of it on its level (D-265).
        let grip_of = |hand: u32| {
            hands
                .get(hand)
                .map_or(0, |words| u64::from(Hand::read(words).grip))
        };
        for (&hand, words) in grips.slots.iter().zip(grips.values.chunks(Grip::WORDS)) {
            let grip = Grip::read(words);
            let bearer = scene
                .links
                .body(hand)
                .filter(|_| grip.act == BEAR && works(&scene.links, healths, hand));
            let beside = bearer.is_some_and(|body| {
                scene.links.held_by(hand).is_none()
                    && scene
                        .spot(body, &lying)
                        .zip(scene.spot(grip.item.slot, &lying))
                        .is_some_and(|(a, b)| {
                            a.2 == b.2 && a.0.abs_diff(b.0) <= 2 && a.1.abs_diff(b.1) <= 2
                        })
            });
            if beside && scene.thing(grip.item) {
                let lent = scene.help.entry(grip.item.slot).or_insert(0);
                *lent = lent.saturating_add(grip_of(hand));
            }
        }
        // A body's free hands lend their grip too (D-314): each hand that
        // works and holds, takes and bears nothing, to what another hand
        // of its body holds, takes or bears, so that a body carries with
        // both hands what one cannot grip.
        let acts: BTreeMap<u32, Grip> = grips
            .slots
            .iter()
            .zip(grips.values.chunks(Grip::WORDS))
            .map(|(&hand, words)| (hand, Grip::read(words)))
            .collect();
        let mut free: BTreeMap<u32, u64> = BTreeMap::new();
        let mut busy: BTreeMap<u32, u32> = BTreeMap::new();
        let bodied = hands
            .slots
            .iter()
            .filter(|&&hand| works(&scene.links, healths, hand))
            .filter_map(|&hand| Some((hand, scene.links.body(hand)?)));
        for (hand, body) in bodied {
            let act = acts.get(&hand);
            let on = scene.links.held_by(hand).or_else(|| {
                act.filter(|grip| grip.act == TAKE || grip.act == BEAR)
                    .map(|grip| grip.item.slot)
            });
            match on {
                Some(item) => {
                    busy.entry(body).or_insert(item);
                }
                None => {
                    let lent = free.entry(body).or_insert(0);
                    *lent = lent.saturating_add(grip_of(hand));
                }
            }
        }
        for (body, item) in busy {
            let lent = free.get(&body).copied().unwrap_or(0);
            let part = scene.links.of(item).is_none_or(|link| link.how == PART);
            if lent > 0 && !part {
                let help = scene.help.entry(item).or_insert(0);
                *help = help.saturating_add(lent);
            }
        }
        let mut moved = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        // Hands in slot order, each seeing what those before it did.
        for (&hand, words) in grips.slots.iter().zip(grips.values.chunks(Grip::WORDS)) {
            let grip = Grip::read(words);
            // What a thing taken was in, worn on or held by.
            let from = scene
                .links
                .of(grip.item.slot)
                .filter(|link| grip.act == TAKE && link.how != LOOSE)
                .map_or(grip.into, |link| link.to);
            // A thing held in both hands (D-342): taken into a hand only
            // while the body's other hands hold nothing; and while a body
            // holds one, its other hands take nothing into them.
            let asked = scene.grip(hand, &grip, &lying).filter(|&(item, link, _)| {
                if grip.act != TAKE || link.how != HELD {
                    return true;
                }
                let both = |thing: u32| {
                    scene
                        .stacks
                        .get(&thing)
                        .and_then(|stack| scene.kinds.get(stack.kind))
                        .is_some_and(|(_, kind)| kind.hands >= 2)
                };
                let body = scene.links.body(hand);
                let others: Vec<Option<u32>> = hands
                    .slots
                    .iter()
                    .filter(|&&other| other != hand && scene.links.body(other) == body)
                    .map(|&other| scene.links.held_by(other))
                    .collect();
                let held_both = others.iter().flatten().any(|&held| both(held));
                !held_both && (!both(item) || others.iter().all(Option::is_none))
            });
            let (mut count, mut kind, mut done) = (0, 0, false);
            if let Some((item, link, ground)) = asked {
                // Of a stack, as many as asked, all at 0, and as can be
                // borne.
                let stack = scene.stacks.get(&item).copied();
                let all = stack.map_or(1, |stack| stack.count);
                // A kind that does not stack, made more than one at once,
                // moves whole: split, the part would go without the
                // energy and water the stack holds, food that feeds
                // nobody (D-263).
                let whole = !scene.stacking(item);
                let wanted = if grip.count == 0 || whole {
                    all
                } else {
                    grip.count.min(all)
                };
                let fits = scene.fits(item, link, all);
                let moving = if whole && fits > 0 {
                    all
                } else {
                    wanted.min(fits)
                };
                done = moving > 0;
                if let Some(stack) = stack.filter(|_| done) {
                    (count, kind) = (moving, stack.kind);
                }
                match stack.filter(|_| moving < all) {
                    _ if !done => {}
                    // Part of it: split off where it goes; the rest stays.
                    Some(stack) => {
                        scene.stacks.insert(
                            item,
                            Stack {
                                count: all.saturating_sub(moving),
                                ..stack
                            },
                        );
                        let tile = ground.map_or(
                            placed.get(&item).copied().unwrap_or_default(),
                            |(x, y, z)| Tile { x, y, z },
                        );
                        if link.how == INSIDE {
                            let added = scene.added.entry(link.to.slot).or_default();
                            *added = added.saturating_add(1);
                            let items = scene.added_items.entry(link.to.slot).or_default();
                            *items = items.saturating_add(moving);
                        } else if link.how == HELD {
                            scene.filled.insert(link.to.slot);
                        }
                        if link.how != LOOSE {
                            let weight = scene.each(item).saturating_mul(u64::from(moving));
                            let heavier = scene.heavier.entry(link.to.slot).or_default();
                            *heavier = heavier.saturating_add(weight);
                        }
                        parts.push(Part {
                            stack: Stack {
                                count: moving,
                                ..stack
                            },
                            link,
                            tile,
                        });
                    }
                    None => {
                        scene.links.set(item, link);
                        // Later hands this tick find it where it was put
                        // down.
                        ground
                            .zip(lying.binary_search_by_key(&item, |&(slot, _)| slot).ok())
                            .into_iter()
                            .for_each(|(at, index)| lying[index].1 = at);
                        if let Some((x, y, z)) = ground {
                            placed.insert(item, Tile { x, y, z });
                        }
                        moved.push((item, link, ground));
                    }
                }
            }
            let deed = Deed {
                act: grip.act,
                item: grip.item,
                into: from,
                done,
                count,
                kind,
            };
            value_mut(deeds, hand)
                .into_iter()
                .for_each(|words| deed.write(words));
        }
        // What a hand holds that it and its bearers no longer grip, set
        // down where its holder stands (D-265).
        let dropped: Vec<Move> = hands
            .slots
            .iter()
            .filter_map(|&hand| {
                let held = scene.links.held_by(hand)?;
                let one = if scene.stacking(held) {
                    scene.each(held).saturating_mul(u64::from(
                        scene.stacks.get(&held).map_or(1, |stack| stack.count),
                    ))
                } else {
                    scene.links.load(held, &|slot| scene.weight(slot))
                };
                let help = scene.help.get(&held).copied().unwrap_or(0);
                let body = scene.links.body(hand)?;
                (grip_of(hand) > 0 && one > grip_of(hand).saturating_add(help))
                    .then(|| scene.spot(body, &lying))
                    .flatten()
                    .map(|ground| {
                        (
                            held,
                            Attached {
                                to: Entity::NONE,
                                how: LOOSE,
                            },
                            Some(ground),
                        )
                    })
            })
            .collect();
        moved.extend(dropped);
        for (item, link, ground) in moved {
            value_mut(attached, item)
                .into_iter()
                .for_each(|words| link.write(words));
            ground
                .and_then(|(x, y, z)| Some((value_mut(tiles, item)?, Tile { x, y, z })))
                .into_iter()
                .for_each(|(words, tile)| tile.write(words));
        }
        // What lies where there is no floor falls to the first there is
        // (D-519), as a body does: a stone left where a hole was cut hung
        // over it.
        let holes: BTreeMap<Spot, &[u32]> = reading
            .air
            .slots
            .iter()
            .filter_map(|&slot| Some((slot, reading.air.get(slot)?)))
            .filter(|(_, words)| words.iter().skip(3).any(|&row| row != 0))
            .map(|(_, words)| {
                let at = |field: usize| words.get(field).copied().unwrap_or(0).cast_signed();
                ((at(0), at(1), at(2)), words)
            })
            .collect();
        let hole = |(x, y, z): Spot| {
            let row = usize::try_from(y.rem_euclid(SIDE)).unwrap_or(0);
            holes.get(&chunk_of((x, y, z))).is_some_and(|words| {
                let bits = words.get(row.saturating_add(3)).copied().unwrap_or(0);
                bits >> x.rem_euclid(SIDE) & 1 == 1
            })
        };
        for (slot, words) in tiles.entries().filter(|_| !holes.is_empty()) {
            let mut tile = Tile::read(words);
            let lies = scene.stacks.contains_key(&slot)
                && scene.links.of(slot).is_none_or(|link| link.how == LOOSE);
            if !lies || !hole((tile.x, tile.y, tile.z)) {
                continue;
            }
            while hole((tile.x, tile.y, tile.z)) {
                tile.z = tile.z.saturating_add(1);
            }
            tile.write(words);
            placed.insert(slot, tile);
        }
        let commands = settle(&scene, &placed, &parts, stacks, |slot| {
            entity(generations, slot)
        });
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

/// Merges the stacks of a kind in the same place, with the parts split
/// off this tick, into the one in the lowest slot, writing its count and
/// forgetting the others; parts that went where no stack of their kind
/// is become one new stack there. Writes the counts of stacks split.
fn settle(
    scene: &Scene<'_>,
    placed: &BTreeMap<u32, Tile>,
    parts: &[Part],
    stacks: &mut WriteColumn<'_>,
    thing: impl Fn(u32) -> Entity,
) -> Vec<PluginCommand> {
    let place = |link: Attached, tile: Tile, kind: u32, alone: u32| -> Place {
        if link.how == LOOSE {
            (LOOSE, Entity::NONE, (tile.x, tile.y, tile.z), kind, alone)
        } else {
            (link.how, link.to, (0, 0, 0), kind, alone)
        }
    };
    // Each place: the stacks there, the count of parts that went, and
    // the tile of the last part, for a stack made of parts alone.
    // Only of a kind that stacks (D-455): a thing of a kind that does
    // not is alone in its place, joined by nothing, and filing every
    // thing in the world cost more than all else the hands did.
    let mut places: BTreeMap<Place, (Vec<u32>, u32, Tile)> = BTreeMap::new();
    let stacking = scene
        .stacks
        .iter()
        .filter(|(_, stack)| scene.kinds.stacks(stack.kind))
        .filter_map(|(&slot, stack)| Some((slot, stack, scene.links.of(slot)?)));
    for (slot, stack, link) in stacking {
        let tile = placed.get(&slot).copied().unwrap_or_default();
        places
            .entry(place(link, tile, stack.kind, u32::MAX))
            .or_default()
            .0
            .push(slot);
    }
    for part in parts {
        let (_, count, tile) = places
            .entry(place(part.link, part.tile, part.stack.kind, u32::MAX))
            .or_default();
        *count = count.saturating_add(part.stack.count);
        *tile = part.tile;
    }
    let mut commands = Vec::new();
    // The counts that change, and the stacks joined to another, gone: the
    // rest are as the hands left them.
    let mut joined: BTreeMap<u32, u32> = BTreeMap::new();
    let mut gone: BTreeSet<u32> = BTreeSet::new();
    let held = |slot: &u32| scene.stacks.get(slot).map_or(0, |stack| stack.count);
    for ((how, to, _, kind, _), (slots, more, tile)) in places {
        let Some((&first, others)) = slots.split_first() else {
            // Only parts: one new stack of them all.
            let link = Attached { to, how };
            commands.push(PluginCommand::Spawn(vec![
                (GraspWrites::attached, link.to_words()),
                (GraspWrites::tile, tile.to_words()),
                (GraspWrites::stack, Stack { kind, count: more }.to_words()),
                (
                    GraspWrites::position,
                    Position::at(tile.x, tile.y).to_words(),
                ),
            ]));
            continue;
        };
        let total = others.iter().map(held).fold(more, u32::saturating_add);
        joined.insert(first, held(&first).saturating_add(total));
        for &other in others {
            gone.insert(other);
            commands.push(PluginCommand::Despawn(thing(other)));
        }
    }
    // Each stack's count written as the hands and the joining left it:
    // the stacks and the column are both in slot order, walked together.
    let mut left = scene.stacks.iter().peekable();
    for (slot, words) in stacks.entries() {
        while left.next_if(|&(&other, _)| other < slot).is_some() {}
        let now = left
            .next_if(|&(&other, _)| other == slot)
            .filter(|_| !gone.contains(&slot));
        if let Some((_, stack)) = now {
            let mut written = Stack::read(words);
            written.count = joined.get(&slot).copied().unwrap_or(stack.count);
            written.write(words);
        }
    }
    commands
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_domain::storage::SparseSet;
    use antwika_test_kit::{column, run_system};
    use common_components::{Brawn, Health, Kind};
    use std::collections::BTreeMap;

    const SLOTS: u32 = 24;

    /// Body 0 at (5, 5) has hands 1 and 2 and mouth 13; body 3 at (6, 5)
    /// hand 4; body 9, far off at (20, 20), hand 10. Hand 1 holds purse
    /// 5, with room for one, which holds pouch 6, which holds coin 12.
    /// Coin 7 lies at (5, 6), coin 8 far off, key 14 far off. Till 11
    /// stands at (6, 6) with coin 15 inside, locked by key 14 with a
    /// slot. The purse, if dropped, was last on (5, 4). `more` changes
    /// how things are attached, `locks` adds locks.
    fn tick(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
    ) -> (Vec<Attached>, Vec<Tile>, Vec<bool>) {
        tick_broken(more, locks, grips, &[])
    }

    /// As [`tick`], with the parts `broken` broken.
    fn tick_broken(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
        broken: &[u32],
    ) -> (Vec<Attached>, Vec<Tile>, Vec<bool>) {
        let (writes, _) = world(more, locks, grips, broken, &[]);
        let attached = (0..SLOTS)
            .map(|slot| {
                writes[0]
                    .get(slot)
                    .map_or(Attached::default(), Attached::read)
            })
            .collect();
        let tiles = (0..SLOTS)
            .map(|slot| writes[1].get(slot).map_or(Tile::default(), Tile::read))
            .collect();
        let done = (0..SLOTS)
            .map(|slot| {
                writes[2]
                    .get(slot)
                    .is_some_and(|words| Deed::read(words).done)
            })
            .collect();
        (attached, tiles, done)
    }

    /// As [`tick_broken`], with the Stacks `stacks`: the columns written,
    /// attached, tile, deed and stack, and the commands sent.
    fn world(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
        broken: &[u32],
        stacks: &[(u32, Stack)],
    ) -> ([SparseSet; 4], Vec<Command>) {
        weighed(more, locks, grips, broken, stacks, &Heft::default())
    }

    /// What things weigh, hands grip and parts lend to carry (D-107).
    #[derive(Default)]
    struct Heft {
        /// Kinds, by number, what one weighs and whether they stack: the
        /// catalogue's entities in slots 16 on (D-109).
        kinds: Vec<(u32, u32, bool)>,
        grips: Vec<(u32, u32)>,
        brawns: Vec<(u32, u32)>,
        /// Things lying on the level below, not the bodies' own.
        below: Vec<u32>,
        /// The kinds, by number, held in both hands (D-342).
        both: Vec<u32>,
    }

    /// As [`world`], things weighing and bodies bearing as `heft` has it.
    fn weighed(
        more: &[(u32, Attached)],
        locks: &[(u32, Lock)],
        grips: &[(u32, Grip)],
        broken: &[u32],
        stacks: &[(u32, Stack)],
        heft: &Heft,
    ) -> ([SparseSet; 4], Vec<Command>) {
        let to = |slot, how| Attached {
            to: Entity::new(slot, 0),
            how,
        };
        let mut links: BTreeMap<u32, Attached> = [
            (1, to(0, PART)),
            (2, to(0, PART)),
            (13, to(0, PART)),
            (4, to(3, PART)),
            (10, to(9, PART)),
            (5, to(1, HELD)),
            (6, to(5, INSIDE)),
            (12, to(6, INSIDE)),
            (15, to(11, INSIDE)),
            (7, Attached::default()),
            (8, Attached::default()),
            (14, Attached::default()),
        ]
        .into();
        links.extend(more.iter().copied());
        let mut locked: BTreeMap<u32, Lock> = [(
            11,
            Lock {
                key: Entity::new(14, 0),
                slot: true,
            },
        )]
        .into();
        locked.extend(locks.iter().copied());
        let words = |values: Vec<(u32, Vec<u32>)>, size| {
            let pairs: Vec<(u32, &[u32])> = values
                .iter()
                .map(|(slot, words)| (*slot, &words[..]))
                .collect();
            column(size, &pairs)
        };
        let walker = |x, y| {
            Walker {
                x,
                y,
                ..Walker::default()
            }
            .to_words()
        };
        let marks = |slots: &[u32]| slots.iter().map(|&slot| (slot, Vec::new())).collect();
        let reads = [
            words(
                grips
                    .iter()
                    .map(|(slot, grip)| (*slot, grip.to_words()))
                    .collect(),
                Grip::WORDS as u32,
            ),
            words(
                [1, 2, 4, 10]
                    .map(|slot| {
                        let grip = heft
                            .grips
                            .iter()
                            .find(|(hand, _)| *hand == slot)
                            .map_or(0, |(_, grip)| *grip);
                        (slot, Hand { grip }.to_words())
                    })
                    .to_vec(),
                Hand::WORDS as u32,
            ),
            words(
                vec![
                    (
                        5,
                        Container {
                            capacity: 1,
                            items: false,
                        }
                        .to_words(),
                    ),
                    (
                        6,
                        Container {
                            capacity: 9,
                            items: false,
                        }
                        .to_words(),
                    ),
                    (
                        11,
                        Container {
                            capacity: 9,
                            items: false,
                        }
                        .to_words(),
                    ),
                    (
                        15,
                        Container {
                            capacity: 9,
                            items: false,
                        }
                        .to_words(),
                    ),
                ],
                Container::WORDS as u32,
            ),
            words(
                vec![(0, walker(5, 5)), (3, walker(6, 5)), (9, walker(20, 20))],
                Walker::WORDS as u32,
            ),
            words(marks(&[13]), 0),
            words(
                locked
                    .iter()
                    .map(|(slot, lock)| (*slot, lock.to_words()))
                    .collect(),
                Lock::WORDS as u32,
            ),
            words(
                broken
                    .iter()
                    .map(|&slot| (slot, Health { amount: 0, most: 9 }.to_words()))
                    .collect(),
                Health::WORDS as u32,
            ),
            words(
                heft.kinds
                    .iter()
                    .zip(16..)
                    .map(|(&(number, weight, stacks), slot)| {
                        (
                            slot,
                            Kind {
                                number,
                                weight,
                                stacks,
                                hands: if heft.both.contains(&number) { 2 } else { 1 },
                            }
                            .to_words(),
                        )
                    })
                    .collect(),
                Kind::WORDS as u32,
            ),
            words(
                heft.brawns
                    .iter()
                    .map(|&(slot, amount)| (slot, Brawn { amount }.to_words()))
                    .collect(),
                Brawn::WORDS as u32,
            ),
        ];
        let mut writes = [
            words(
                links
                    .iter()
                    .map(|(slot, link)| (*slot, link.to_words()))
                    .collect(),
                Attached::WORDS as u32,
            ),
            words(
                [
                    (5, (5, 4)),
                    (7, (5, 6)),
                    (8, (30, 30)),
                    (11, (6, 6)),
                    (14, (30, 30)),
                ]
                .into_iter()
                .map(|(slot, (x, y))| {
                    let z = i32::from(heft.below.contains(&slot));
                    (slot, Tile { x, y, z }.to_words())
                })
                .collect(),
                Tile::WORDS as u32,
            ),
            words(
                [1, 2, 4, 10]
                    .map(|slot| (slot, Deed::default().to_words()))
                    .to_vec(),
                Deed::WORDS as u32,
            ),
            words(
                stacks
                    .iter()
                    .map(|(slot, stack)| (*slot, stack.to_words()))
                    .collect(),
                Stack::WORDS as u32,
            ),
        ];
        let commands = run_system(
            system("grasp").as_ref(),
            &reads,
            &mut writes,
            SLOTS,
            &BTreeMap::new(),
        )
        .unwrap();
        (writes, commands)
    }

    fn item(slot: u32) -> Entity {
        Entity::new(slot, 0)
    }

    fn take(slot: u32) -> Grip {
        Grip {
            act: TAKE,
            item: item(slot),
            into: Entity::NONE,
            count: 0,
        }
    }

    fn put(slot: u32, into: Entity) -> Grip {
        Grip {
            act: PUT,
            item: item(slot),
            into,
            count: 0,
        }
    }

    /// `count` of what a grip moves.
    fn of(count: u32, grip: Grip) -> Grip {
        Grip { count, ..grip }
    }

    fn coins(count: u32) -> Stack {
        Stack { kind: 0, count }
    }

    /// The stacks written, and how many each hand's deed moved.
    fn counts(writes: &[SparseSet; 4]) -> (BTreeMap<u32, u32>, BTreeMap<u32, u32>) {
        let stacks = (0..SLOTS)
            .filter_map(|slot| Some((slot, Stack::read(writes[3].get(slot)?).count)))
            .collect();
        let moved = (0..SLOTS)
            .filter_map(|slot| Some((slot, Deed::read(writes[2].get(slot)?).count)))
            .collect();
        (stacks, moved)
    }

    /// A new stack spawned: its kind and count, how it is attached, and
    /// its tile.
    fn new_stack(count: u32, link: Attached, at: (i32, i32)) -> Command {
        Command::Spawn(stack_parts(count, link, at))
    }

    /// The components a new stack of coins is spawned with.
    fn stack_parts(count: u32, link: Attached, (x, y): (i32, i32)) -> Vec<(u32, Vec<u32>)> {
        vec![
            (0, link.to_words()),
            (1, Tile::at(x, y).to_words()),
            (3, coins(count).to_words()),
            (4, Position::at(x, y).to_words()),
        ]
    }

    fn held(slot: u32) -> Attached {
        Attached {
            to: item(slot),
            how: HELD,
        }
    }

    /// Whether one grip, alone, is done.
    fn does(more: &[(u32, Attached)], hand: u32, grip: Grip) -> bool {
        tick(more, &[], &[(hand, grip)]).2[hand as usize]
    }

    #[test]
    fn hands_take_what_is_in_reach_and_from_any_open_container_they_reach() {
        assert!(run_system(system("grasp").as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        // Hand 1 is full; hand 2 takes the pouch from the purse hand 1
        // holds; body 3 takes the coin lying by body 0; body 9 is too far.
        let (attached, _, done) = tick(
            &[],
            &[],
            &[(1, take(7)), (2, take(6)), (4, take(7)), (10, take(8))],
        );
        assert_eq!(
            (done[1], done[2], done[4], done[10]),
            (false, true, true, false)
        );
        assert_eq!((attached[6], attached[7]), (held(2), held(4)));
        // Body 3 can steal from the purse body 0 holds, and reach into the
        // pouch inside it; body 9 cannot reach either.
        assert!(does(&[], 4, take(6)));
        assert!(does(&[], 2, take(12)));
        assert!(!does(&[], 10, take(12)));
        // A purse on the ground opens to one hand within reach.
        assert!(does(&[(5, Attached::default())], 2, take(6)));
        // Nobody takes a part, a thing that is gone, a thing from a hand,
        // or does what no hand can.
        assert!(!does(&[], 2, take(1)));
        let gone = Grip {
            item: Entity::new(7, 1),
            ..take(7)
        };
        assert!(!does(&[], 2, gone));
        assert!(!does(&[], 2, take(5)));
        assert!(!does(&[], 2, Grip { act: 9, ..take(7) }));
        // A grip on what is not a hand does nothing.
        assert!(!does(&[(3, Attached::default())], 3, take(7)));
    }

    #[test]
    fn a_hand_takes_nothing_lying_on_another_level_however_near() {
        // Coin 7 lies by body 0, but on the level below.
        let below = Heft {
            below: vec![7],
            ..Heft::default()
        };
        let (writes, _) = weighed(&[], &[], &[(2, take(7))], &[], &[], &below);
        assert!(!writes[2].get(2).is_some_and(|words| Deed::read(words).done));
        // On its own level, it takes it.
        assert!(does(&[], 2, take(7)));
    }

    #[test]
    fn a_thing_thrown_comes_down_where_the_one_it_is_thrown_at_stands() {
        // D-584: from the hand of body 0 at body 3 beside it; not at the one so
        // far off, nor by one that does not hold it.
        let throw = |into: u32| Grip {
            act: THROW,
            ..put(7, item(into))
        };
        let holds = [(7, held(2))];
        let (attached, tiles, done) = tick(&holds, &[], &[(2, throw(3))]);
        assert_eq!((done[2], attached[7].how), (true, LOOSE));
        let (_, own, _) = tick(&holds, &[], &[(2, put(7, Entity::NONE))]);
        assert_ne!(tiles[7], own[7]);
        assert!(!does(&holds, 2, throw(9)));
        assert!(!does(&[], 2, throw(3)));
    }

    #[test]
    fn a_hand_puts_on_its_own_body_what_it_wears_and_takes_it_off_again() {
        // Hand 2 of body 0 holds coin 7, and puts it on its body.
        let (attached, _, done) = tick(&[(7, held(2))], &[], &[(2, put(7, item(0)))]);
        assert!(done[2]);
        let worn = Attached {
            to: item(0),
            how: WORN,
        };
        assert_eq!(attached[7], worn);
        // Its own hand takes it off; another's, beside it, cannot.
        assert!(does(&[(7, worn)], 2, take(7)));
        assert!(!does(&[(7, worn)], 4, take(7)));
    }

    #[test]
    fn a_broken_hand_takes_nothing_and_a_broken_mouth_is_given_nothing() {
        let (_, _, done) = tick_broken(&[], &[], &[(4, take(7))], &[4]);
        assert!(!done[4]);
        let (_, _, done) = tick_broken(&[(7, held(2))], &[], &[(2, put(7, item(13)))], &[13]);
        assert!(!done[2]);
        let (_, _, done) = tick_broken(&[(7, held(2))], &[], &[(2, put(7, item(13)))], &[]);
        assert!(done[2], "whole, it takes it");
    }

    #[test]
    fn a_lock_keeps_out_all_but_the_body_with_its_key_and_a_slot_lets_anyone_pay() {
        // Coin 7 in hand 2: the till's slot takes it, but its coin stays in.
        assert!(does(&[(7, held(2))], 2, put(7, item(11))));
        assert!(!does(&[], 2, take(15)));
        // With the key in hand 1, body 0 takes the coin out.
        assert!(does(
            &[(14, held(1)), (5, Attached::default())],
            2,
            take(15)
        ));
        // A lock without a slot keeps things out too, but not from the key
        // carrier, even with the key inside something it carries.
        let shut = Lock {
            key: item(14),
            slot: false,
        };
        let (_, _, done) = tick(&[(7, held(2))], &[(6, shut)], &[(2, put(7, item(6)))]);
        assert!(!done[2]);
        let (_, _, done) = tick(
            &[
                (7, held(2)),
                (
                    14,
                    Attached {
                        to: item(5),
                        how: INSIDE,
                    },
                ),
            ],
            &[(6, shut)],
            &[(2, put(7, item(6)))],
        );
        assert!(done[2]);
    }

    #[test]
    fn hands_put_things_down_away_and_into_any_empty_hand_or_mouth_in_reach() {
        // The purse is full; the hand holding it cannot open it.
        assert!(!does(&[(7, held(2))], 2, put(7, item(5))));
        assert!(!does(&[], 1, put(5, item(5))));
        // Not into what it holds, a dead thing, or what holds nothing.
        assert!(!does(&[], 1, put(5, item(6))));
        assert!(!does(&[], 1, put(5, Entity::new(11, 3))));
        assert!(!does(&[], 1, put(5, item(7))));
        assert!(!does(&[], 1, put(7, Entity::NONE)), "it holds no coin");
        // On the ground under body 0.
        let (attached, tiles, done) = tick(&[], &[], &[(1, put(5, Entity::NONE))]);
        assert!(done[1]);
        assert_eq!((attached[5].how, tiles[5]), (LOOSE, Tile::at(5, 5)));
        // Into body 3's empty hand, not a full one or one far off.
        let (attached, _, _) = tick(&[], &[], &[(1, put(5, item(4)))]);
        assert_eq!(attached[5], held(4));
        assert!(!does(&[(7, held(4))], 1, put(5, item(4))));
        assert!(!does(&[], 1, put(5, item(10))));
        // Into its own mouth, or fed into body 0's by body 3.
        let (attached, _, _) = tick(&[(7, held(2))], &[], &[(2, put(7, item(13)))]);
        assert_eq!(attached[7], held(13));
        assert!(does(&[(7, held(4))], 4, put(7, item(13))));
        assert!(!does(&[(7, held(4)), (8, held(13))], 4, put(7, item(13))));
    }

    #[test]
    fn a_hand_takes_part_of_a_stack_as_a_new_one_and_the_rest_stays() {
        // Hand 2 takes three of the ten coins lying at (5, 6): a stack of
        // three in its hand, seven left lying. Body 3's hand cannot put
        // coin 8 into that hand this tick: it is full now.
        let (writes, commands) = world(
            &[(8, held(4))],
            &[],
            &[(2, of(3, take(7))), (4, put(8, item(2)))],
            &[],
            &[(7, coins(10))],
        );
        let (stacks, moved) = counts(&writes);
        assert_eq!((stacks[&7], moved[&2], moved[&4]), (7, 3, 0));
        assert_eq!(
            Attached::read(writes[0].get(7).unwrap()),
            Attached::default()
        );
        assert_eq!(commands, vec![new_stack(3, held(2), (5, 6))]);
        // At 0, or more than there are, it takes them all, the stack
        // itself; a thing that is no stack is one.
        for count in [0, 99] {
            let (writes, commands) =
                world(&[], &[], &[(2, of(count, take(7)))], &[], &[(7, coins(10))]);
            let (stacks, moved) = counts(&writes);
            assert_eq!((stacks[&7], moved[&2]), (10, 10));
            assert_eq!(Attached::read(writes[0].get(7).unwrap()), held(2));
            assert!(commands.is_empty());
        }
        // The deed says what a thing was taken out of, if it did not lie
        // loose (D-258).
        let from = |slot| {
            let (writes, _) = world(&[], &[], &[(2, take(slot))], &[], &[]);
            let deed = Deed::read(writes[2].get(2).unwrap());
            (deed.done, deed.into)
        };
        assert_eq!(from(6), (true, item(5)));
        assert_eq!(from(7), (true, take(7).into));
        // What is no stack moves no count.
        let (writes, _) = world(&[], &[], &[(2, of(5, take(7)))], &[], &[]);
        let deed = Deed::read(writes[2].get(2).unwrap());
        assert_eq!((deed.done, deed.count), (true, 0));
        // The deed keeps the kind of what moved, though it is merged away.
        let (writes, _) = world(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(5)))],
            &[],
            &[(6, coins(2)), (7, Stack { kind: 4, count: 1 })],
        );
        let deed = Deed::read(writes[2].get(2).unwrap());
        assert_eq!((deed.done, deed.count, deed.kind), (false, 0, 0));
        let (writes, commands) = world(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(5)))],
            &[],
            &[
                (6, Stack { kind: 4, count: 2 }),
                (7, Stack { kind: 4, count: 1 }),
            ],
        );
        let deed = Deed::read(writes[2].get(2).unwrap());
        assert_eq!((deed.done, deed.count, deed.kind), (true, 1, 4));
        assert_eq!(commands, vec![Command::Despawn(item(7))]);
    }

    #[test]
    fn stacks_of_a_kind_put_in_one_place_merge_and_no_coin_is_made_or_lost() {
        // Four of the ten in hand 2 go into the till, onto its five.
        let (writes, commands) = world(
            &[(7, held(2))],
            &[],
            &[(2, of(4, put(7, item(11))))],
            &[],
            &[(7, coins(10)), (15, coins(5))],
        );
        let (stacks, _) = counts(&writes);
        assert_eq!((stacks[&7], stacks[&15]), (6, 9));
        assert!(commands.is_empty());
        // The full purse takes coins to join the pouch, a stack of their
        // kind; the two become the pouch, the one in the lower slot.
        let (writes, commands) = world(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(5)))],
            &[],
            &[(6, coins(2)), (7, coins(10))],
        );
        assert_eq!(counts(&writes).0[&6], 12);
        assert_eq!(commands, vec![Command::Despawn(item(7))]);
        // Not a stack of another kind.
        let (writes, _) = world(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(5)))],
            &[],
            &[(6, coins(2)), (7, Stack { kind: 1, count: 10 })],
        );
        assert!(!Deed::read(writes[2].get(2).unwrap()).done);
    }

    #[test]
    fn parts_put_down_together_become_one_stack_and_piles_of_a_kind_merge() {
        // Both hands of body 0 put two coins down under it, where none
        // lie: one new stack of four, never two the same.
        let (writes, commands) = world(
            &[(5, Attached::default()), (7, held(2)), (8, held(1))],
            &[],
            &[
                (1, of(2, put(8, Entity::NONE))),
                (2, of(2, put(7, Entity::NONE))),
            ],
            &[],
            &[(7, coins(10)), (8, coins(10))],
        );
        let (stacks, _) = counts(&writes);
        assert_eq!((stacks[&7], stacks[&8]), (8, 8));
        let ground = Attached {
            to: Entity::NONE,
            how: LOOSE,
        };
        assert_eq!(commands, vec![new_stack(4, ground, (5, 5))]);
        // Coins 8 and key 14 lie together far off: as coins they merge,
        // into 8; as a coin and a key they do not. Body 9 is not a thing.
        let (writes, commands) = world(
            &[],
            &[],
            &[],
            &[],
            &[(8, coins(3)), (9, coins(1)), (14, coins(4))],
        );
        assert_eq!(counts(&writes).0[&8], 7);
        assert_eq!(commands, vec![Command::Despawn(item(14))]);
        let (_, commands) = world(
            &[],
            &[],
            &[],
            &[],
            &[(8, coins(3)), (14, Stack { kind: 1, count: 1 })],
        );
        assert!(commands.is_empty());
    }

    #[test]
    fn two_hands_carry_together_what_neither_grips_alone() {
        // A coin of 60 lies at (5, 6); hands 2 and 4 grip 40 each, of
        // bodies 0 and 3, beside it. Alone, hand 2 cannot take it; with
        // hand 4 bearing it, it can (D-265). Held with nobody bearing it,
        // it is set down.
        let heft = Heft {
            kinds: vec![(0, 60, true)],
            grips: vec![(2, 40), (4, 40)],
            ..Heft::default()
        };
        let bear = Grip {
            act: BEAR,
            ..take(7)
        };
        let alone = weighed(&[], &[], &[(2, take(7))], &[], &[(7, coins(1))], &heft).0;
        assert_eq!(Attached::read(alone[0].get(7).unwrap()).how, LOOSE);
        let together = weighed(
            &[],
            &[],
            &[(2, take(7)), (4, bear)],
            &[],
            &[(7, coins(1))],
            &heft,
        )
        .0;
        assert_eq!(Attached::read(together[0].get(7).unwrap()), held(2));
        let left = weighed(&[(7, held(2))], &[], &[], &[], &[(7, coins(1))], &heft).0;
        assert_eq!(Attached::read(left[0].get(7).unwrap()).how, LOOSE);
    }

    #[test]
    fn a_body_carries_with_both_hands_what_one_cannot_grip() {
        // A coin of 60 lies at (5, 6); body 0's hands 1 and 2 grip 40
        // each. With hand 1 empty, it lends its grip, and hand 2 takes the
        // coin (D-314); with hand 1 holding the purse, hand 2 cannot.
        let heft = Heft {
            kinds: vec![(0, 60, true)],
            grips: vec![(1, 40), (2, 40)],
            ..Heft::default()
        };
        let empty = [(5, Attached::default())];
        let both = weighed(&empty, &[], &[(2, take(7))], &[], &[(7, coins(1))], &heft).0;
        assert_eq!(Attached::read(both[0].get(7).unwrap()), held(2));
        let one = weighed(&[], &[], &[(2, take(7))], &[], &[(7, coins(1))], &heft).0;
        assert_eq!(Attached::read(one[0].get(7).unwrap()).how, LOOSE);
    }

    #[test]
    fn a_thing_held_in_both_hands_is_taken_only_with_the_other_hand_free() {
        // A thing of kind 1, held in both hands, lies at (5, 6); body 0's
        // hands are 1 and 2. With hand 1 holding the purse, hand 2 cannot
        // take it; with hand 1 empty, it does (D-342). And with hand 1
        // holding such a thing, hand 2 takes no coin.
        let heft = Heft {
            kinds: vec![(0, 10, true), (1, 50, false)],
            both: vec![1],
            ..Heft::default()
        };
        let thing = Stack { kind: 1, count: 1 };
        // Hand 1 holds the purse, slot 5, as the world has it.
        let refused = weighed(&[], &[], &[(2, take(7))], &[], &[(7, thing)], &heft).0;
        assert_eq!(Attached::read(refused[0].get(7).unwrap()).how, LOOSE);
        let empty = [(5, Attached::default())];
        let taken = weighed(&empty, &[], &[(2, take(7))], &[], &[(7, thing)], &heft).0;
        assert_eq!(Attached::read(taken[0].get(7).unwrap()), held(2));
        let laden = [(5, Attached::default()), (8, held(1))];
        let stacks = [(7, coins(1)), (8, thing)];
        let no_coin = weighed(&laden, &[], &[(2, take(7))], &[], &stacks, &heft).0;
        assert_eq!(Attached::read(no_coin[0].get(7).unwrap()).how, LOOSE);
    }

    #[test]
    fn a_stack_of_a_kind_that_does_not_stack_moves_whole() {
        // Two things of kind 1, which does not stack, made at once into
        // one stack: a hand asked for one takes both (D-263).
        let heft = Heft {
            kinds: vec![(0, 10, true), (1, 50, false)],
            ..Heft::default()
        };
        let pair = Stack { kind: 1, count: 2 };
        let (writes, commands) =
            weighed(&[], &[], &[(2, of(1, take(7)))], &[], &[(7, pair)], &heft);
        assert_eq!(counts(&writes).0[&7], 2);
        assert_eq!(Attached::read(writes[0].get(7).unwrap()), held(2));
        assert!(commands.is_empty(), "no part split off");
    }

    #[test]
    fn a_hand_grips_no_more_than_its_grip_with_all_inside() {
        // Coins of 10 each: hand 2, gripping 35, takes three of the ten
        // lying, though asked for all; asked for two, two.
        let heft = |grip| Heft {
            kinds: vec![(0, 10, true), (1, 50, false)],
            grips: vec![(2, grip)],
            ..Heft::default()
        };
        let (writes, commands) =
            weighed(&[], &[], &[(2, take(7))], &[], &[(7, coins(10))], &heft(35));
        let (stacks, moved) = counts(&writes);
        assert_eq!((stacks[&7], moved[&2]), (7, 3));
        assert_eq!(commands, vec![new_stack(3, held(2), (5, 6))]);
        let (writes, _) = weighed(
            &[],
            &[],
            &[(2, of(2, take(7)))],
            &[],
            &[(7, coins(10))],
            &heft(35),
        );
        assert_eq!(counts(&writes).1[&2], 2);
        // A thing of a kind that does not stack, too heavy, stays where
        // it is.
        let alone = Stack { kind: 1, count: 1 };
        let (writes, _) = weighed(&[], &[], &[(2, take(7))], &[], &[(7, alone)], &heft(40));
        let deed = Deed::read(writes[2].get(2).unwrap());
        assert_eq!((deed.done, deed.count), (false, 0));
        // Hand 1 grips purse 5, of 100, with pouch 6 in it: of the ten
        // coins hand 2 puts in the pouch, five go before hand 1 would
        // grip more than 150. The other five stay in hand 2.
        let (writes, commands) = weighed(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(6)))],
            &[],
            &[(5, Stack { kind: 2, count: 1 }), (7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true), (1, 50, false), (2, 100, false)],
                grips: vec![(1, 150)],
                ..Heft::default()
            },
        );
        assert_eq!(counts(&writes).0[&7], 5);
        assert_eq!(
            commands,
            vec![new_stack(
                5,
                Attached {
                    to: item(6),
                    how: INSIDE
                },
                (5, 6)
            )]
        );
    }

    #[test]
    fn a_body_bears_no_more_than_the_brawn_of_its_whole_parts() {
        // Body 3, whose hand 4 lends 50, is handed coins of 10 by body
        // 0: five of the ten.
        let (writes, commands) = weighed(
            &[(7, held(2))],
            &[],
            &[(2, put(7, item(4)))],
            &[],
            &[(7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true)],
                brawns: vec![(4, 50)],
                ..Heft::default()
            },
        );
        assert_eq!(
            counts(&writes),
            ([(7, 5)].into(), [(1, 0), (2, 5), (4, 0), (10, 0)].into())
        );
        assert_eq!(commands, vec![new_stack(5, held(4), (5, 6))]);
        // Body 0 bears 100, its purse put down: hand 1 takes six of the
        // ten, then hand 2 the four left, all it can bear besides.
        let (writes, commands) = weighed(
            &[(5, Attached::default())],
            &[],
            &[(1, of(6, take(7))), (2, take(7))],
            &[],
            &[(7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true)],
                brawns: vec![(13, 100)],
                ..Heft::default()
            },
        );
        assert_eq!(counts(&writes).1, [(1, 6), (2, 4), (4, 0), (10, 0)].into());
        assert_eq!(Attached::read(writes[0].get(7).unwrap()), held(2));
        assert_eq!(commands, vec![new_stack(6, held(1), (5, 6))]);
        // With its mouth broken, the body bears nothing.
        let (writes, _) = weighed(
            &[(5, Attached::default())],
            &[],
            &[(1, take(7))],
            &[13],
            &[(7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true)],
                brawns: vec![(13, 100)],
                ..Heft::default()
            },
        );
        assert!(!Deed::read(writes[2].get(1).unwrap()).done);
    }

    #[test]
    fn a_thing_that_does_not_stack_goes_into_no_full_container_of_its_kind() {
        // Pack 5, room for one, holds 6; hand 2 puts 7, of 6's kind, in
        // it. Of a kind that stacks, 7 joins 6; of one that does not, it
        // would be a second thing in a pack for one, and stays in the
        // hand. Before, any thing of a kind the pack held went in.
        let one = Stack { kind: 3, count: 1 };
        let put_in = |stacks: bool| {
            let (writes, _) = weighed(
                &[(7, held(2))],
                &[],
                &[(2, put(7, item(5)))],
                &[],
                &[(6, one), (7, one)],
                &Heft {
                    kinds: vec![(3, 10, stacks)],
                    ..Heft::default()
                },
            );
            writes[0]
                .get(7)
                .map(Attached::read)
                .map(|link| link.to.slot)
        };
        assert_eq!(put_in(true), Some(5));
        assert_ne!(put_in(false), Some(5));
    }

    #[test]
    fn things_of_a_kind_that_does_not_stack_never_merge() {
        // Coin 8 and key 14 lie together far off, both purses: they stay
        // two.
        let purse = Stack { kind: 2, count: 1 };
        let (_, commands) = weighed(
            &[],
            &[],
            &[],
            &[],
            &[(8, purse), (14, purse)],
            &Heft {
                kinds: vec![(2, 100, false)],
                ..Heft::default()
            },
        );
        assert!(commands.is_empty());
    }

    #[test]
    fn what_a_body_wears_weighs_on_it_and_no_hand() {
        // Body 0 wears pack 15 (D-111); body 3's hand 4, gripping 20, puts
        // coins of 10 in it: five of ten go, as body 0, lending 50, can
        // bear, and no hand of either grips them.
        let worn = Attached {
            to: item(0),
            how: WORN,
        };
        let (writes, commands) = weighed(
            &[(7, held(4)), (15, worn)],
            &[],
            &[(4, put(7, item(15)))],
            &[],
            &[(7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true)],
                grips: vec![(4, 20)],
                brawns: vec![(13, 50)],
                ..Heft::default()
            },
        );
        assert_eq!(counts(&writes).0[&7], 5);
        let into = Attached {
            to: item(15),
            how: INSIDE,
        };
        assert_eq!(commands, vec![new_stack(5, into, (5, 6))]);
        // Its own hand puts them in all, weighing on it no more.
        let (writes, _) = weighed(
            &[(7, held(2)), (15, worn)],
            &[],
            &[(2, put(7, item(15)))],
            &[],
            &[(7, coins(10))],
            &Heft {
                kinds: vec![(0, 10, true)],
                brawns: vec![(13, 50)],
                ..Heft::default()
            },
        );
        assert_eq!(Attached::read(writes[0].get(7).unwrap()), into);
    }
}
