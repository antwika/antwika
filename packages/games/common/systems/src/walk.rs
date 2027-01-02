//! Walkers stepping toward their destinations (D-85), on foot or, with
//! two wings or more, flying, and falling through air with none (D-88). A walker with
//! Energy walks at half pace when it has less than a quarter of what it
//! can hold, not at all with none, and each step it takes is Exertion
//! (D-79). A sleeping walker does not walk (D-80).
//!
//! A walker heads for its Route's tile, and plans a new one when it gets
//! there or its goal changes. It walks straight to its goal when nothing
//! is in the way; otherwise it plans over the chart of the ground, with
//! one search back from a goal serving all the walkers planning for it
//! this tick, and only so many plans a tick, taken in turn. A step goes
//! along the straight line when that is clear and otherwise searches only
//! the ground near the walker and its Route's tile. A world with no
//! chunks has no chart: its walkers search all of it.
//!
//! A Wary walker steps round a tile of floor wetter than it will cross,
//! when a drier step gains it ground too, and never round the tile it is
//! going to (D-220). Each walker notes whether it `moved` this tick, for
//! the water and the slips a step brings, read the tick after (D-218).
//!
//! With `crowd` set, walkers take up room (D-427). One standing still, at
//! its work or with nowhere to go, is weighed as `past` tiles more to walk
//! (D-490): a walker goes round it if there is a way no longer than that,
//! and else squeezes past, at half pace. One walking that is in the way it
//! goes past if they meet, changing places; else it steps to a free tile
//! with a straight way on, or waits, but every `crowd`th tick, by its turn,
//! squeezes past, so that none is ever held for good.

use antwika_abi::command_words::PluginCommand;
use antwika_abi::kernel::{CpuKernel, Kernel, Memo};
use antwika_domain::cores::side_by_side;
use antwika_domain::entity::Entity;
use common_components::atlas::Atlas;
use common_components::chronicle::{FELL, note};
use common_components::hold::{Links, Living, works};
use common_components::nav::{estimate, step_round};
use common_components::rules::{entity, value_mut};
use common_components::terrain::{DIAGONAL, FLY, Gait, SIDE, STRAIGHT, Spot, Terrain, WALK};
use common_components::{
    Destination, Energy, Exertion, Harm, Rest, Route, Shove, Stiff, Stride, Tile, Walker, Wary,
    Water,
};
use std::collections::{BTreeMap, BTreeSet};

/// How many walkers a core takes at a time, when they are worked out
/// side by side (D-136).
const SIDE_BY_SIDE: usize = 64;

/// How many wings a body needs to fly (D-88).
const WINGS: usize = 2;
/// The pace of a body in its prime, in hundredths. Not tuning: a whole.
const PRIME: u32 = 100;

/// What walk keeps of a world from one tick to the next (D-86): the
/// ground as it last read it, and an atlas charted from it for each
/// gait.
struct Ways {
    terrain: Terrain,
    walking: Atlas,
    flying: Atlas,
}

impl Default for Ways {
    fn default() -> Self {
        Self {
            terrain: Terrain::default(),
            walking: Atlas::new(WALK),
            flying: Atlas::new(FLY),
        }
    }
}

/// What walk keeps, by world.
static WAYS: Memo<Ways> = Memo::new();

/// Where a walker moving by `gait` may stop for `target`: on it, or,
/// when it cannot stop there, beside it, four ways.
fn goals(terrain: &Terrain, target: Spot, gait: Gait) -> Vec<Spot> {
    if terrain.passable(target, gait) {
        return vec![target];
    }
    let (x, y, z) = target;
    [
        (x, y.saturating_sub(1), z),
        (x.saturating_add(1), y, z),
        (x, y.saturating_add(1), z),
        (x.saturating_sub(1), y, z),
    ]
    .into_iter()
    .filter(|&at| terrain.passable(at, gait))
    .collect()
}

/// A walker as this tick finds it.
struct Going {
    walker: Walker,
    weak: bool,
    /// Whether it walks on one foot only.
    limping: bool,
    /// Its feet, which a fall bruises.
    feet: Vec<u32>,
    gait: Gait,
    /// How many levels it fell, if it landed this tick.
    fell: u32,
    /// Whether it was shoved this tick.
    shoved: bool,
    /// Its goal, when it should step this tick.
    target: Option<Spot>,
    /// The tile it heads for next, once decided.
    toward: Option<Spot>,
}

impl Going {
    fn at(&self) -> Spot {
        (self.walker.x, self.walker.y, self.walker.z)
    }
}

/// The walk kernel. Settings: the `width` and `height` of a world with
/// no chunks, `step`, the exertion of a step, and `plans`, how many
/// walkers may plan in a tick.
pub struct Walk;

antwika_abi::reads! {
    /// The components `walk` reads.
    pub struct WalkReads {
        destination: crate::Destination,
        solid: crate::Solid,
        tile: crate::Tile,
        size: crate::Size,
        energy: crate::Energy,
        rest: crate::Rest,
        chunk: crate::Chunk,
        stair: crate::Stair,
        air: crate::Air,
        wing: crate::Wing,
        attached: crate::Attached,
        foot: crate::Foot,
        health: crate::Health,
        vital: crate::Vital,
        shove: crate::Shove,
        puddle: crate::Puddle,
        water: crate::Water,
        wary: crate::Wary,
        lame: crate::Lame,
        stiff: crate::Stiff,
        stride: crate::Stride,
    }
}

antwika_abi::writes! {
    /// The components `walk` writes.
    pub struct WalkWrites {
        walker: crate::Walker,
        exertion: crate::Exertion,
        route: crate::Route,
        harm: crate::Harm,
    }
    spawns {
        note: crate::Note,
    }
}

impl CpuKernel for Walk {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        WAYS.with(kernel.lineage(), |ways| walk(kernel, ways))
    }
}

/// A tick of walking, with what was kept from the last.
#[allow(clippy::too_many_lines)]
fn walk(kernel: &mut Kernel<'_>, ways: &mut Ways) -> Result<(), u32> {
    let reading = WalkReads::of(kernel);
    {
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let bounds = (setting("width", 64), setting("height", 64));
        let plans = usize::try_from(setting("plans", 256)).unwrap_or(0);
        let step_work = u32::try_from(setting("step", 0)).unwrap_or(0);
        let flap =
            u32::try_from(setting("flap", i64::from(step_work).saturating_mul(2))).unwrap_or(0);
        let fall = u32::try_from(setting("fall", 1)).unwrap_or(1);
        let bruise = u32::try_from(setting("bruise", 5)).unwrap_or(0);
        let crowd = u64::try_from(setting("crowd", 0)).unwrap_or(0);
        let past = u32::try_from(setting("past", 0))
            .unwrap_or(0)
            .saturating_mul(STRAIGHT);
        let (generations, tick) = (kernel.generations(), kernel.tick());
        let (destinations, energies, rests) = (reading.destination, reading.energy, reading.rest);
        let changed = ways.terrain.refresh(
            reading.chunk,
            reading.solid.slots,
            reading.tile,
            reading.size,
            reading.stair.slots,
            Some(bounds),
        );
        let aired = ways.terrain.refresh_air(reading.air);
        let changed: BTreeSet<Spot> = changed.union(&aired).copied().collect();
        ways.walking.forget(&changed);
        ways.flying.forget(&changed);
        let terrain = &ways.terrain;
        let charted = terrain.chunked();
        // The water lying on each tile of floor, and how wet each walker
        // will step (D-220).
        let mut wet: BTreeMap<Spot, u32> = BTreeMap::new();
        let lying = reading.puddle.slots.iter().filter_map(|&puddle| {
            let tile = Tile::read(reading.tile.get(puddle)?);
            Some(((tile.x, tile.y, tile.z), reading.water.get(puddle)?))
        });
        for (at, water) in lying {
            let lying = wet.entry(at).or_default();
            *lying = lying.saturating_add(Water::read(water).amount);
        }
        let wet_at = |at: Spot| wet.get(&at).copied().unwrap_or(0);
        let wary = reading.wary;
        // Bodies with wings enough fly (D-88).
        let attached = reading.attached;
        let links = Links::shared(kernel.frame(), attached, generations);
        let (healths, vitals, shoves) = (reading.health, reading.vital, reading.shove);
        let living = Living::shared(kernel.frame(), &links, healths, vitals);
        let working = |part: u32| works(&links, healths, part);
        let mut wings: BTreeMap<u32, usize> = BTreeMap::new();
        let flapping = reading.wing.slots.iter().filter(|&&wing| working(wing));
        for body in flapping.filter_map(|&wing| links.body(wing)) {
            let count = wings.entry(body).or_default();
            *count = count.saturating_add(1);
        }
        // Each body's feet, and how many of them it can stand on (D-90).
        let mut feet: BTreeMap<u32, (Vec<u32>, usize)> = BTreeMap::new();
        let with_body = kernel
            .read(11)
            .slots
            .iter()
            .filter_map(|&foot| Some((links.body(foot)?, foot)));
        for (body, foot) in with_body {
            let (all, standing) = feet.entry(body).or_default();
            all.push(foot);
            // A lame foot, broken, bears no weight (D-428).
            let bears = working(foot) && reading.lame.get(foot).is_none();
            *standing = standing.saturating_add(usize::from(bears));
        }
        let gait_of = |slot: u32| {
            if wings.get(&slot).is_some_and(|&count| count >= WINGS) {
                FLY
            } else {
                WALK
            }
        };
        let Some(WalkWrites {
            walker: walkers,
            exertion: exertions,
            route: routes,
            harm: harms,
            ..
        }) = WalkWrites::of(kernel)
        else {
            return Err(1);
        };
        let mut planned: BTreeMap<u32, Route> = routes
            .entries()
            .map(|(slot, words)| (slot, Route::read(words)))
            .collect();
        let mut going: Vec<(u32, Going)> = walkers
            .entries()
            .map(|(slot, value)| {
                let mut walker = Walker::read(value);
                walker.moved = false;
                let energy = energies.get(slot).map(Energy::read);
                let asleep = rests
                    .get(slot)
                    .is_some_and(|words| Rest::read(words).asleep);
                // The dead neither walk nor fly, though they fall (D-95).
                let dead = !living.lives(slot);
                let spent = dead || asleep || energy.is_some_and(|energy| energy.amount == 0);
                let weak =
                    energy.is_some_and(|energy| energy.amount.saturating_mul(4) < energy.most);
                walker.wait = walker.wait.saturating_sub(1);
                let gait = if dead { WALK } else { gait_of(slot) };
                // With feet, it walks on those that work: limping on one,
                // not at all on none. A body with no feet walks as ever.
                let (own_feet, standing) = feet
                    .get(&slot)
                    .map_or((Vec::new(), usize::MAX), |(all, standing)| {
                        (all.clone(), *standing)
                    });
                let lame = gait == WALK && standing == 0;
                let limping = gait == WALK && standing == 1;
                // Shoved, it goes a tile that way, if the tile is open,
                // whatever else it was doing (D-95).
                let push = shoves.get(slot).map_or(Shove::default(), Shove::read);
                // Or up or down a stair it lies on (D-696).
                let pushed_to = (
                    walker.x.saturating_add(push.dx.signum()),
                    walker.y.saturating_add(push.dy.signum()),
                    walker.z.saturating_add(push.dz.signum()),
                );
                let shoved = match (push.dx, push.dy, push.dz) {
                    (0, 0, 0) => false,
                    (_, _, 0) => terrain.open(pushed_to),
                    _ => {
                        let from = (walker.x, walker.y, walker.z);
                        let mut ways = terrain.steps(from, WALK).into_iter();
                        ways.any(|(at, _)| at == pushed_to)
                    }
                };
                if shoved {
                    (walker.step_x, walker.step_y) = (push.dx.signum(), push.dy.signum());
                    (walker.x, walker.y, walker.z) = pushed_to;
                    walker.wait = walker.wait.max(walker.period);
                    walker.pace = walker.wait;
                }
                // Over air and with no wings, it falls, whatever else it
                // was doing, until there is a floor or something below.
                // What is in the way there, a tree say, it lands beside
                // (D-537): before, it hung over it for good.
                let below = walker.z.saturating_add(1);
                let aired = gait == WALK
                    && terrain.air((walker.x, walker.y, walker.z))
                    && !terrain.rock((walker.x, walker.y, below));
                let lands = [0_i32, 1, -1]
                    .into_iter()
                    .flat_map(|dy| [0_i32, 1, -1].map(|dx| (dx, dy)))
                    .map(|(dx, dy)| {
                        let (x, y) = (walker.x.saturating_add(dx), walker.y.saturating_add(dy));
                        (x, y, below)
                    })
                    .find(|&at| aired && terrain.open(at));
                // It lands once there is no more to fall: by how far it fell
                // (D-694).
                let had = walker.fallen;
                walker.fallen = lands.map_or(0, |_| had.saturating_add(1));
                let fell = if lands.is_some() { 0 } else { had };
                if let Some((x, y, z)) = lands {
                    (walker.x, walker.y, walker.z) = (x, y, z);
                    walker.wait = fall;
                    (walker.step_x, walker.step_y) = (0, 0);
                }
                let at = (walker.x, walker.y, walker.z);
                // Nor does one that sits (D-604).
                let stride = reading.stride.get(slot).map(Stride::read);
                let sits = stride.is_some_and(|it| it.share == 0);
                let target = destinations
                    .get(slot)
                    .map(Destination::read)
                    .filter(|_| !sits)
                    // Or it makes room where it has nowhere to go (D-651).
                    .filter(|to| (to.set || to.aside) && walker.wait == 0 && !spent && !lame)
                    // Not while it stands with a new thing in mind (D-476).
                    .filter(|destination| tick >= u64::from(destination.hold))
                    .map(|destination| (destination.x, destination.y, destination.z))
                    .filter(|&target| !goals(terrain, target, gait).contains(&at));
                let going = Going {
                    walker,
                    weak,
                    limping,
                    feet: own_feet,
                    gait,
                    fell,
                    shoved,
                    target,
                    toward: None,
                };
                (slot, going)
            })
            .collect();
        // Those on their way keep their Route; those with nothing in the
        // way walk straight; the rest plan, in turn from a place that
        // moves on each tick, as many as may.
        // Worked out for each walker on its own, side by side (D-136).
        let towards = side_by_side(&going, SIDE_BY_SIDE, |(slot, going)| {
            let (target, at) = (going.target?, going.at());
            let route = planned.get(slot).filter(|route| {
                route.set
                    && (route.gx, route.gy, route.gz) == target
                    && (route.x, route.y, route.z) != at
                    // Built on since it was planned, it is no way (D-251).
                    && terrain.passable((route.x, route.y, route.z), going.gait)
            });
            let nearest = goals(terrain, target, going.gait)
                .into_iter()
                .min_by_key(|&end| (estimate(at, end), end));
            Some(match route {
                Some(route) => Some((route.x, route.y, route.z)),
                None if charted => nearest.filter(|&end| terrain.clear(at, end, going.gait)),
                None => nearest,
            })
        });
        let mut planning: Vec<usize> = Vec::new();
        let decided = going.iter_mut().zip(towards).enumerate();
        for (index, ((_, going), toward)) in decided {
            going.toward = toward.flatten();
            if toward.is_some_and(|toward| toward.is_none()) && charted {
                planning.push(index);
            }
        }
        let turn = usize::try_from(tick)
            .unwrap_or(0)
            .checked_rem(planning.len())
            .unwrap_or(0);
        planning.rotate_left(turn);
        planning.truncate(plans);
        planning.sort_unstable();
        // The ground round each, side by side; then the plans, in turn,
        // as they chart the atlas (D-136).
        let near = side_by_side(&planning, 1, |&index| {
            let going = &going[index].1;
            let atlas = if going.gait == FLY {
                &ways.flying
            } else {
                &ways.walking
            };
            let ends = going
                .target
                .map(|target| goals(terrain, target, going.gait))
                .unwrap_or_default();
            let near = atlas.near(terrain, going.at(), &ends);
            (ends, near)
        });
        for (index, (ends, near)) in planning.into_iter().zip(near) {
            let going = &mut going[index].1;
            let atlas = if going.gait == FLY {
                &mut ways.flying
            } else {
                &mut ways.walking
            };
            going.toward = atlas.plan_near(terrain, going.at(), &ends, &near);
        }
        let slack = if charted { SIDE } else { i32::MAX };
        // Where each awake, living walker stands, and which way it last
        // stepped if it is on its way (D-427, D-490).
        let standing = |slot: u32| {
            living.lives(slot)
                && !rests
                    .get(slot)
                    .is_some_and(|words| Rest::read(words).asleep)
        };
        let bound: BTreeMap<u32, (i32, i32)> = going
            .iter()
            .filter(|_| crowd > 0)
            .filter(|(slot, going)| {
                destinations
                    .get(*slot)
                    .map(Destination::read)
                    .is_some_and(|to| {
                        (to.set || to.aside)
                            && tick >= u64::from(to.hold)
                            && !goals(terrain, (to.x, to.y, to.z), going.gait).contains(&going.at())
                    })
            })
            .map(|(slot, going)| (*slot, (going.walker.step_x, going.walker.step_y)))
            .collect();
        let parked: BTreeSet<Spot> = going
            .iter()
            .filter(|&&(slot, _)| crowd > 0 && standing(slot) && !bound.contains_key(&slot))
            .map(|(_, going)| going.at())
            .collect();
        // Come for a thing it stops beside, with another standing on the side
        // it heads for, it takes a free one, if there is one it sees a way to
        // no longer than past the other (D-651).
        for (_, going) in &mut going {
            let (Some(target), Some(toward)) = (going.target, going.toward) else {
                continue;
            };
            let at = going.at();
            let sides = goals(terrain, target, going.gait);
            if !parked.contains(&toward) || !sides.contains(&toward) {
                continue;
            }
            let longest = estimate(at, toward).saturating_add(past);
            let free = sides
                .into_iter()
                .filter(|side| !parked.contains(side) && estimate(at, *side) <= longest)
                .filter(|&side| terrain.clear(at, side, going.gait))
                .min_by_key(|&side| (estimate(at, side), side));
            going.toward = free.or(going.toward);
        }
        // Each step, worked out side by side (D-136).
        // A wary walker's step onto a tile wetter than it will cross,
        // not its goal, goes round it by a drier one that gains as much
        // ground, if there is one (D-220).
        let nexts = side_by_side(&going, SIDE_BY_SIDE, |(slot, going)| {
            let (target, toward) = (going.target?, going.toward?);
            let way = (going.at(), toward);
            let next = step_round(terrain, way, slack, going.gait, &parked, past)?;
            let Some(limit) = wary.get(*slot).map(|words| Wary::read(words).wet) else {
                return Some(next);
            };
            if wet_at(next) <= limit || goals(terrain, target, going.gait).contains(&next) {
                return Some(next);
            }
            let ground = estimate(going.at(), toward);
            let round = terrain
                .steps(going.at(), going.gait)
                .into_iter()
                .map(|(spot, _)| spot)
                .filter(|&spot| wet_at(spot) <= limit && estimate(spot, toward) < ground)
                // With a way on from there, not a corner to come back out of
                // (D-490).
                .filter(|&spot| terrain.clear(spot, toward, going.gait))
                .min_by_key(|&spot| (estimate(spot, toward), spot));
            Some(round.unwrap_or(next))
        });
        // Who stands where, as they step in turn (D-427).
        let mut occupied: BTreeMap<Spot, u32> = if crowd > 0 {
            going
                .iter()
                .filter(|&&(slot, _)| standing(slot))
                .map(|&(slot, ref going)| (going.at(), slot))
                .collect()
        } else {
            BTreeMap::new()
        };
        let mut commands = Vec::new();
        for (((slot, value), (_, going)), next) in walkers.entries().zip(going).zip(nexts) {
            let mut walker = going.walker;
            // Another standing on the tile it would step to (D-427): past
            // one standing still, whom it could not go round, or one it
            // meets; round one going its way, or wait, but squeezing past by
            // its turn.
            let blocked_from = next;
            let mut squeezes = false;
            let next = next.and_then(|next| {
                let by_another = |at: Spot| occupied.get(&at).is_some_and(|&other| other != slot);
                if !by_another(next) {
                    return Some(next);
                }
                let (toward, at) = (going.toward?, going.at());
                let its = occupied.get(&next).and_then(|other| bound.get(other));
                let Some(&(dx, dy)) = its else {
                    squeezes = true;
                    return Some(next);
                };
                let along = |by: i32, mine: i32, its: i32| {
                    mine.saturating_sub(its).signum().saturating_mul(by)
                };
                let meets = along(dx, next.0, at.0).saturating_add(along(dy, next.1, at.1)) < 0;
                if meets {
                    return Some(next);
                }
                let ground = estimate(at, toward);
                let round = terrain
                    .steps(going.at(), going.gait)
                    .into_iter()
                    .map(|(spot, _)| spot)
                    .filter(|&spot| !by_another(spot) && estimate(spot, toward) < ground)
                    .filter(|&spot| terrain.clear(spot, toward, going.gait))
                    .min_by_key(|&spot| (estimate(spot, toward), spot));
                let squeeze = tick.wrapping_add(u64::from(slot)).checked_rem(crowd) == Some(0);
                round.or(squeeze.then_some(next))
            });
            if let Some(to) = next.filter(|_| crowd > 0 && standing(slot)) {
                if occupied.get(&going.at()) == Some(&slot) {
                    occupied.remove(&going.at());
                }
                occupied.entry(to).or_insert(slot);
            }
            // Waiting its turn, it keeps its way.
            let blocked = blocked_from.is_some() && next.is_none();
            if let (Some(target), Some(toward)) = (going.target, going.toward)
                && !blocked
            {
                if let Some((x, y, z)) = next {
                    (walker.step_x, walker.step_y) =
                        (x.saturating_sub(walker.x), y.saturating_sub(walker.y));
                    let cost = if x != walker.x && y != walker.y {
                        DIAGONAL
                    } else {
                        STRAIGHT
                    };
                    let pace = walker
                        .period
                        .saturating_mul(if going.weak { 2 } else { 1 })
                        .saturating_mul(if going.limping { 2 } else { 1 })
                        .saturating_mul(if squeezes { 2 } else { 1 })
                        .saturating_mul(cost)
                        .checked_div(STRAIGHT)
                        .unwrap_or(0);
                    // Stiff with age, the longer (D-536).
                    let stiff = reading
                        .stiff
                        .get(slot)
                        .map_or(0, |words| Stiff::read(words).more);
                    let pace = pace.saturating_mul(PRIME.saturating_add(stiff)) / PRIME;
                    // Running, or skipping along (D-604), if it is fit to.
                    let share = reading.stride.get(slot).map(Stride::read);
                    let share = share
                        .filter(|it| it.share > 0 && !going.weak && !going.limping)
                        .map_or(100, |it| it.share);
                    let pace = (pace.saturating_mul(share) / 100).max(1);
                    (walker.x, walker.y, walker.z, walker.wait) = (x, y, z, pace);
                    walker.pace = pace;
                    walker.moved = true;
                    value_mut(exertions, slot).into_iter().for_each(|words| {
                        let amount = if going.gait == FLY { flap } else { step_work };
                        let amount = amount.saturating_mul(100).checked_div(share);
                        let amount = amount.unwrap_or(0);
                        Exertion { amount }.write(words);
                    });
                }
                let (gx, gy, gz) = target;
                let route = Route {
                    x: toward.0,
                    y: toward.1,
                    z: toward.2,
                    gx,
                    gy,
                    gz,
                    set: next.is_some_and(|next| next != toward),
                };
                if planned.insert(slot, route).is_none() && route.set {
                    commands.push(PluginCommand::Insert {
                        entity: entity(generations, slot),
                        write: WalkWrites::route,
                        value: route.to_words(),
                    });
                }
            }
            // A fall bruises the feet it lands on, each level as much again, and is
            // noted (D-102), with how far it was (D-694).
            if going.fell > 0 {
                let when = u32::try_from(tick & u64::from(u32::MAX)).unwrap_or(0);
                let far = i32::try_from(going.fell).unwrap_or(i32::MAX);
                let fell = note(entity(generations, slot), FELL, Entity::NONE, when, far);
                commands.push(PluginCommand::Spawn(vec![(
                    WalkWrites::note,
                    fell.to_words(),
                )]));
            }
            let amount = bruise.saturating_mul(going.fell);
            for &foot in going.feet.iter().filter(|_| amount > 0) {
                value_mut(harms, foot)
                    .into_iter()
                    .for_each(|words| Harm { amount }.write(words));
            }
            // A fall, or a shove, leaves the way it was on.
            planned
                .get_mut(&slot)
                .filter(|_| going.walker.fallen > 0 || going.shoved)
                .into_iter()
                .for_each(|route| route.set = false);
            walker.write(value);
        }
        for (slot, words) in routes.entries() {
            planned
                .get(&slot)
                .into_iter()
                .for_each(|route| route.write(words));
        }
        commands.iter().for_each(|command| kernel.command(command));
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_domain::command::Command;
    use antwika_domain::storage::SparseSet;
    use antwika_test_kit::{column, run_system, run_system_at, run_system_in};
    use common_components::terrain::chunk_of;
    use common_components::{Air, Attached, Chunk, Health, Size, Solid, Tile};

    fn writes(walkers: &[(u32, &[u32])]) -> [SparseSet; 4] {
        [
            column(Walker::WORDS as u32, walkers),
            column(1, &[]),
            column(Route::WORDS as u32, &[]),
            column(Harm::WORDS as u32, &[]),
        ]
    }

    #[test]
    fn steps_round_solid_tiles_every_period_and_stops_beside_a_solid_target() {
        let system = system("walk");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let walker = |x, y, wait| {
            Walker {
                x,
                y,
                period: 3,
                wait,
                ..Walker::default()
            }
            .to_words()
        };
        let to = |x, y, set| {
            Destination {
                x,
                y,
                set,
                ..Destination::default()
            }
            .to_words()
        };
        // A rock at (1, 0); walker 0 heads for it, 1 for (2, 0) past it,
        // 2 waits, 3 has nowhere to go, 4 is where it wants to be.
        let reads = [
            column(
                Destination::WORDS as u32,
                &[
                    (0, &to(1, 0, true)),
                    (1, &to(2, 0, true)),
                    (2, &to(2, 0, true)),
                    (3, &to(2, 0, false)),
                    (4, &to(0, 2, true)),
                ],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
            column(2, &[]),
        ];
        let mut writes = writes(&[
            (0, &walker(0, 1, 0)),
            (1, &walker(0, 0, 1)),
            (2, &walker(0, 0, 2)),
            (3, &walker(0, 0, 0)),
            (4, &walker(0, 2, 0)),
        ]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 3)]);
        let commands = run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        // Only walker 1, still on its way, needs a Route.
        assert!(
            matches!(&commands[..], [Command::Insert { entity, .. }] if entity.slot == 1),
            "{commands:?}"
        );
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            ((walker.x, walker.y), walker.wait)
        };
        assert_eq!(at(0), ((0, 0), 3), "beside the rock");
        assert_eq!(at(1), ((0, 1), 3), "round the rock");
        let stepped = Walker::read(writes[0].get(1).unwrap());
        assert_eq!((stepped.step_x, stepped.step_y), (0, 1), "down");
        assert_eq!(at(2), ((0, 0), 1), "still waiting");
        assert_eq!(at(3), ((0, 0), 0));
        assert_eq!(at(4), ((0, 2), 0));
        // Already beside the rock, walker 0 stays.
        run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 0);
    }

    #[test]
    fn a_weak_walker_walks_at_half_pace_and_a_spent_one_not_at_all() {
        let system = system("walk");
        let walker = Walker {
            x: 0,
            y: 0,
            period: 3,
            wait: 0,
            ..Walker::default()
        }
        .to_words();
        let to = Destination {
            x: 2,
            y: 0,
            set: true,
            z: 0,
            ..Destination::default()
        }
        .to_words();
        let energy = |amount| Energy { amount, most: 100 }.to_words();
        // Walker 0 is strong, 1 weak, 2 spent.
        let reads = [
            column(Destination::WORDS as u32, &[(0, &to), (1, &to), (2, &to)]),
            column(0, &[]),
            column(2, &[]),
            column(2, &[]),
            column(
                Energy::WORDS as u32,
                &[(0, &energy(100)), (1, &energy(10)), (2, &energy(0))],
            ),
        ];
        let mut writes = writes(&[(0, &walker), (1, &walker), (2, &walker)]);
        writes[1] = column(1, &[(0, &[0]), (1, &[0]), (2, &[0])]);
        let config = BTreeMap::from([
            ("width".to_string(), 3),
            ("height".to_string(), 1),
            ("step".to_string(), 2),
        ]);
        run_system(system.as_ref(), &reads, &mut writes, 3, &config).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            (walker.x, walker.wait)
        };
        assert_eq!([0, 1, 2].map(at), [(1, 3), (1, 6), (0, 0)]);
        // And each knows how long its step takes, to be drawn by (D-598).
        let pace = |slot| Walker::read(writes[0].get(slot).unwrap()).pace;
        assert_eq!([0, 1, 2].map(pace), [3, 6, 0]);
        let worked = |slot| writes[1].get(slot).unwrap()[0];
        assert_eq!([0, 1, 2].map(worked), [2, 2, 0]);
    }

    #[test]
    fn a_walker_whose_next_waypoint_was_built_on_goes_round_it() {
        // On its way to (2, 0) by (1, 0), planned before something solid
        // was put there (D-251). Before, it stepped onto it, and could
        // plan no way off.
        let system = system("walk");
        let reads = [
            column(
                Destination::WORDS as u32,
                &[(0, &Destination::to(2, 0).to_words())],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
        ];
        let walker = Walker {
            period: 1,
            ..Walker::default()
        };
        let route = Route {
            x: 1,
            gx: 2,
            set: true,
            ..Route::default()
        };
        let mut writes = writes(&[(0, &walker.to_words())]);
        writes[2] = column(Route::WORDS as u32, &[(0, &route.to_words())]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 3)]);
        run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        let walker = Walker::read(writes[0].get(0).unwrap());
        assert_eq!((walker.x, walker.y), (0, 1));
    }

    /// A walker's tile, where it is headed, if anywhere, and its last step.
    type Placed = ((i32, i32), Option<(i32, i32)>, (i32, i32));

    /// Where the walkers `at` are after a tick `tick` of walk in a cave of
    /// `rows`, `#` rock, and how long each then waits.
    fn crowded(rows: &[&str], at: &[Placed], tick: u64) -> Vec<((i32, i32), u32)> {
        let slot = |index: usize| index as u32;
        let walkers: Vec<(u32, Vec<u32>)> = at
            .iter()
            .enumerate()
            .map(|(index, &((x, y), _, (step_x, step_y)))| {
                let walker = Walker {
                    x,
                    y,
                    step_x,
                    step_y,
                    period: 3,
                    ..Walker::default()
                };
                (slot(index), walker.to_words())
            })
            .collect();
        let heads: Vec<(u32, Vec<u32>)> = at
            .iter()
            .enumerate()
            .filter_map(|(index, &(_, to, _))| {
                let (x, y) = to?;
                Some((slot(index), Destination::to(x, y).to_words()))
            })
            .collect();
        let rocks: Vec<(u32, Vec<u32>)> = rows
            .iter()
            .enumerate()
            .flat_map(|(y, row)| row.chars().enumerate().map(move |(x, c)| (x, y, c)))
            .filter(|&(.., c)| c == '#')
            .enumerate()
            .map(|(n, (x, y, _))| (100 + n as u32, Tile::at(x as i32, y as i32).to_words()))
            .collect();
        fn borrowed(rows: &[(u32, Vec<u32>)]) -> Vec<(u32, &[u32])> {
            rows.iter()
                .map(|(slot, words)| (*slot, &words[..]))
                .collect()
        }
        let solid: Vec<(u32, &[u32])> = rocks.iter().map(|(slot, _)| (*slot, &[][..])).collect();
        let reads = [
            column(Destination::WORDS as u32, &borrowed(&heads)),
            column(Solid::WORDS as u32, &solid),
            column(Tile::WORDS as u32, &borrowed(&rocks)),
        ];
        let mut writes = writes(&borrowed(&walkers));
        let config = BTreeMap::from([
            ("width".to_string(), rows[0].len() as i64),
            ("height".to_string(), rows.len() as i64),
            ("crowd".to_string(), 4),
            ("past".to_string(), 4),
        ]);
        run_system_at(
            tick,
            system("walk").as_ref(),
            &reads,
            &mut writes,
            5,
            &config,
        )
        .unwrap();
        (0..at.len())
            .map(|index| Walker::read(writes[0].get(slot(index)).unwrap()))
            .map(|walker| ((walker.x, walker.y), walker.wait))
            .collect()
    }

    const EAST: (i32, i32) = (1, 0);
    const WEST: (i32, i32) = (-1, 0);
    const STILL: (i32, i32) = (0, 0);

    #[test]
    fn a_walker_goes_round_one_standing_still_or_squeezes_past_at_half_pace() {
        // D-490: in the open round it; in a passage one wide past it, at
        // once, there being no other way however long it waited (D-427).
        let past = |rows: &[&str], y: i32| {
            crowded(
                rows,
                &[((0, y), Some((4, y)), EAST), ((1, y), None, STILL)],
                1,
            )[0]
        };
        let (round, _) = past(&[".....", ".....", "....."], 1);
        assert!(round == (1, 0) || round == (1, 2), "{round:?}");
        assert_eq!(past(&["....."], 0), ((1, 0), 6), "slowly");
    }

    #[test]
    fn a_walker_come_to_what_another_stands_by_takes_a_side_that_is_free() {
        // D-651: for the rock at (2, 1), a tile past it; one stands west of it,
        // the nearest side: round by the north, in sight and no longer. With
        // rock on every other side, by the west, where the other is.
        let to = |rows: &[&str]| {
            let at = [((0, 0), Some((2, 1)), STILL), ((1, 1), None, STILL)];
            crowded(rows, &at, 1)[0].0
        };
        assert_eq!(to(&["....", "..#.", "...."]), (1, 0));
        assert_eq!(to(&["..#.", "..##", "..#."]), (1, 1));
    }

    #[test]
    fn a_walker_with_nowhere_to_go_steps_aside() {
        // D-651: not headed anywhere, but told to make room.
        let to = Destination {
            set: false,
            aside: true,
            ..Destination::to(1, 0)
        };
        let reads = [column(Destination::WORDS as u32, &[(0, &to.to_words())])];
        let mut writes = writes(&[(0, &Walker::default().to_words())]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 1)]);
        run_system(system("walk").as_ref(), &reads, &mut writes, 1, &config).unwrap();
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 1);
    }

    #[test]
    fn a_walker_whose_way_is_stood_on_takes_no_corner_it_must_come_back_from() {
        // D-490: from (3, 0) to (4, 3), the way leads west about the rock,
        // past one at work on (2, 0). East lies a corner nearer the goal as
        // the crow flies: before, it stepped there, and back, for ever.
        let rows = [".....", ".####", ".####", "....."];
        let first = |other| crowded(&rows, &[((3, 0), Some((4, 3)), WEST), other], 1)[0].0;
        assert_eq!(first(((2, 0), None, STILL)), (2, 0), "past it");
        assert_eq!(first(((2, 0), Some((0, 3)), WEST)), (3, 0), "behind it");
    }

    #[test]
    fn two_who_meet_change_places_and_one_behind_another_waits_its_turn() {
        // D-490: in a passage one wide, neither waits for the other.
        let meet = [((1, 0), Some((4, 0)), EAST), ((2, 0), Some((0, 0)), WEST)];
        let after = crowded(&["....."], &meet, 1);
        assert_eq!([after[0].0, after[1].0], [(2, 0), (1, 0)]);
        // One behind another going the same way waits, but on its turn, every fourth tick, squeezes past (D-427).
        let held = [((1, 0), Some((4, 0)), EAST), ((2, 0), Some((4, 0)), EAST)];
        let behind = |tick| crowded(&["....."], &held, tick)[0].0;
        assert_eq!(behind(1), (1, 0), "waits");
        assert_eq!(behind(4), (2, 0), "squeezes past");
        // In the open it steps aside, with a straight way on.
        let open = [((1, 1), Some((4, 1)), EAST), ((2, 1), Some((4, 1)), EAST)];
        let (aside, _) = crowded(&[".....", ".....", "....."], &open, 1)[0];
        assert!(aside == (2, 0) || aside == (2, 2), "{aside:?}");
    }

    #[test]
    fn a_walker_with_no_way_to_its_goal_stays() {
        let system = system("walk");
        let reads = [
            column(
                Destination::WORDS as u32,
                &[(0, &Destination::to(2, 0).to_words())],
            ),
            column(Solid::WORDS as u32, &[(9, &[])]),
            column(Tile::WORDS as u32, &[(9, &Tile::at(1, 0).to_words())]),
        ];
        let walker = Walker {
            period: 1,
            ..Walker::default()
        };
        let mut writes = writes(&[(0, &walker.to_words())]);
        let config = BTreeMap::from([("width".to_string(), 3), ("height".to_string(), 1)]);
        let commands = run_system(system.as_ref(), &reads, &mut writes, 10, &config).unwrap();
        assert_eq!(commands, vec![]);
        assert_eq!(Walker::read(writes[0].get(0).unwrap()).x, 0);
    }

    /// One level of three chunks in a row: a corridor along row 1, walled
    /// at x 16 and 32 down to row 7, with a way round each wall by row 8.
    const LEVEL: [&str; 9] = [
        "################################################",
        "#...............#...............#.............>#",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############.#.#############.#.##############",
        "###############...#############...##############",
    ];

    /// The ground of `levels`, rows of `#` for rock and `~` for air, with
    /// `stairs` down from them: the walk system's reads but its
    /// Destinations.
    fn charted(levels: &[Vec<String>], stairs: &[Spot]) -> Vec<SparseSet> {
        let mut chunks: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        let mut air: BTreeMap<Spot, [u32; 16]> = BTreeMap::new();
        for (z, rows) in levels.iter().enumerate() {
            for (y, line) in rows.iter().enumerate() {
                for (x, c) in line.chars().enumerate() {
                    let at = (x as i32, y as i32, z as i32);
                    let rows = chunks.entry(chunk_of(at)).or_insert([0xffff; 16]);
                    if c != '#' {
                        rows[y % 16] &= !(1 << (x % 16));
                    }
                    if c == '~' {
                        air.entry(chunk_of(at)).or_insert([0; 16])[y % 16] |= 1 << (x % 16);
                    }
                }
            }
        }
        let air: Vec<Vec<u32>> = air
            .into_iter()
            .map(|((cx, cy, z), rows)| {
                let mut words = Air {
                    cx,
                    cy,
                    z,
                    ..Air::default()
                }
                .to_words();
                words[3..19].copy_from_slice(&rows);
                words
            })
            .collect();
        let air: Vec<(u32, &[u32])> = air
            .iter()
            .enumerate()
            .map(|(i, words)| (150_000 + i as u32, words.as_slice()))
            .collect();
        let air = column(Air::WORDS as u32, &air);
        let chunks: Vec<Vec<u32>> = chunks
            .into_iter()
            .map(|((cx, cy, z), rows)| {
                let mut words = Chunk {
                    cx,
                    cy,
                    z,
                    ..Chunk::default()
                }
                .to_words();
                words[4..20].copy_from_slice(&rows);
                words
            })
            .collect();
        let chunks: Vec<(u32, &[u32])> = chunks
            .iter()
            .enumerate()
            .map(|(i, words)| (100_000 + i as u32, words.as_slice()))
            .collect();
        let chunks = column(Chunk::WORDS as u32, &chunks);
        let tiles: Vec<(u32, Vec<u32>)> = stairs
            .iter()
            .enumerate()
            .map(|(i, &(x, y, z))| (200_000 + i as u32, Tile { x, y, z }.to_words()))
            .collect();
        let tiles: Vec<(u32, &[u32])> = tiles
            .iter()
            .map(|(slot, words)| (*slot, words.as_slice()))
            .collect();
        let tiles = column(Tile::WORDS as u32, &tiles);
        let stairs: Vec<(u32, &[u32])> = (0..stairs.len())
            .map(|i| (200_000 + i as u32, &[][..]))
            .collect();
        let stairs = column(0, &stairs);
        let empty = column(Size::WORDS as u32, &[]);
        vec![
            column(0, &[]),
            column(Solid::WORDS as u32, &[]),
            tiles,
            empty,
            column(Energy::WORDS as u32, &[]),
            column(Rest::WORDS as u32, &[]),
            chunks,
            stairs,
            air,
            column(0, &[]),
            column(Attached::WORDS as u32, &[]),
        ]
    }

    /// `reads` with `wings` wings on each of `bodies`.
    fn winged(mut reads: Vec<SparseSet>, bodies: &[u32], wings: u32) -> Vec<SparseSet> {
        let parts: Vec<(u32, Vec<u32>)> = bodies
            .iter()
            .flat_map(|&body| {
                (0..wings).map(move |i| {
                    let link = Attached {
                        to: antwika_domain::entity::Entity::new(body, 0),
                        how: common_components::hold::PART,
                    };
                    (300_000 + body * 8 + i, link.to_words())
                })
            })
            .collect();
        let links: Vec<(u32, &[u32])> = parts
            .iter()
            .map(|(slot, words)| (*slot, words.as_slice()))
            .collect();
        let marks: Vec<(u32, &[u32])> = parts.iter().map(|(slot, _)| (*slot, &[][..])).collect();
        reads[9] = column(0, &marks);
        reads[10] = column(Attached::WORDS as u32, &links);
        reads
    }

    /// Two levels of [`LEVEL`], joined by the stairs at (46, 1).
    fn world() -> Vec<SparseSet> {
        let level: Vec<String> = LEVEL.iter().map(|line| line.to_string()).collect();
        charted(&[level.clone(), level], &[(46, 1, 0)])
    }

    /// Walkers going from and to `trips` on the ground `reads` for at
    /// most `ticks` ticks, `plans` a tick: where they end up, and after
    /// how many ticks all had stopped.
    fn walk(
        reads: Vec<SparseSet>,
        trips: &[(Spot, Spot)],
        plans: i64,
        ticks: u64,
    ) -> (Vec<Spot>, u64) {
        walk_kept(reads, trips, plans, ticks, true)
    }

    /// As [`walk`]; when not `kept`, each tick in a world of its own, so
    /// that walk keeps nothing from one to the next.
    fn walk_kept(
        mut reads: Vec<SparseSet>,
        trips: &[(Spot, Spot)],
        plans: i64,
        ticks: u64,
        kept: bool,
    ) -> (Vec<Spot>, u64) {
        let system = system("walk");
        let destinations: Vec<Vec<u32>> = trips
            .iter()
            .map(|&(_, (x, y, z))| {
                Destination {
                    z,
                    ..Destination::to(x, y)
                }
                .to_words()
            })
            .collect();
        let destinations: Vec<(u32, &[u32])> = destinations
            .iter()
            .enumerate()
            .map(|(slot, words)| (slot as u32, words.as_slice()))
            .collect();
        reads[0] = column(Destination::WORDS as u32, &destinations);
        let walkers: Vec<Vec<u32>> = trips
            .iter()
            .map(|&((x, y, z), _)| {
                Walker {
                    x,
                    y,
                    z,
                    period: 1,
                    ..Walker::default()
                }
                .to_words()
            })
            .collect();
        let walkers: Vec<(u32, &[u32])> = walkers
            .iter()
            .enumerate()
            .map(|(slot, words)| (slot as u32, words.as_slice()))
            .collect();
        let mut writes = writes(&walkers);
        let none = Route::default().to_words();
        let routes: Vec<(u32, &[u32])> = (0..trips.len())
            .map(|slot| (slot as u32, none.as_slice()))
            .collect();
        writes[2] = column(Route::WORDS as u32, &routes);
        let config = BTreeMap::from([("plans".to_string(), plans)]);
        let slots = trips.len() as u32;
        let at = |writes: &[SparseSet; 4]| -> Vec<Spot> {
            (0..slots)
                .map(|slot| {
                    let walker = Walker::read(writes[0].get(slot).unwrap());
                    (walker.x, walker.y, walker.z)
                })
                .collect()
        };
        let mut last = at(&writes);
        let mut still = 0;
        let mut tick = 0;
        // One world throughout, so walk keeps its atlas from tick to tick.
        let lineage = antwika_domain::world::Lineage::new().get();
        while still < 4 && tick < ticks {
            let fresh = antwika_domain::world::Lineage::new().get();
            let commands = run_system_in(
                if kept { lineage } else { fresh },
                system.as_ref(),
                &reads,
                &mut writes,
                slots,
                &config,
            )
            .unwrap();
            // Every walker has a Route already; a fall is only noted.
            assert!(
                commands
                    .iter()
                    .all(|command| matches!(command, Command::Spawn(_))),
                "{commands:?}"
            );
            let now = at(&writes);
            // Stopped when no one has moved for a few ticks.
            still = if now == last { still + 1 } else { 0 };
            last = now;
            tick += 1;
        }
        (last, tick)
    }

    fn walk_to(starts: &[Spot], goal: Spot, plans: i64, ticks: u64) -> Vec<Spot> {
        let trips: Vec<(Spot, Spot)> = starts.iter().map(|&start| (start, goal)).collect();
        walk(world(), &trips, plans, ticks).0
    }

    #[test]
    fn walkers_cross_chunks_and_levels_by_the_chart() {
        // One alone plans with A*: round both walls, down the stairs and
        // back along the corridor below.
        assert_eq!(walk_to(&[(2, 1, 0)], (2, 1, 1), 1, 300), vec![(2, 1, 1)]);
        // Three going the same way share one search back from the goal.
        let starts = [(2, 1, 0), (3, 1, 0), (20, 1, 0)];
        assert_eq!(walk_to(&starts, (44, 1, 0), 3, 300), vec![(44, 1, 0); 3]);
    }

    #[test]
    fn walkers_wait_their_turn_to_plan_but_not_to_walk_straight() {
        let starts = [(2, 1, 0), (3, 1, 0)];
        assert_eq!(walk_to(&starts, (44, 1, 0), 0, 40), starts.to_vec());
        assert_eq!(walk_to(&[(2, 1, 0)], (14, 1, 0), 0, 40), vec![(14, 1, 0)]);
    }

    /// A number from `seed`, moving it on.
    fn next(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *seed >> 33
    }

    /// A level `side` tiles square: open ground with pillars west of
    /// `wall`, a wall with a door every 16 rows, and east of it a maze
    /// with a third of its inner walls knocked through.
    fn level(side: usize, wall: usize, seed: &mut u64) -> Vec<String> {
        let mut rock = vec![vec![true; side]; side];
        for (y, row) in rock.iter_mut().enumerate().take(side - 1).skip(1) {
            for (x, rock) in row.iter_mut().enumerate().take(wall).skip(1) {
                *rock = x % 6 == 3 && y % 6 == 3;
            }
        }
        // The maze's cells are at odd tiles east of the wall.
        let cells_x: Vec<usize> = (wall + 1..side - 1).step_by(2).collect();
        let cells_y: Vec<usize> = (1..side - 1).step_by(2).collect();
        let mut seen = vec![vec![false; cells_x.len()]; cells_y.len()];
        let mut stack = vec![(0usize, 0usize)];
        seen[0][0] = true;
        rock[cells_y[0]][cells_x[0]] = false;
        while let Some(&(cx, cy)) = stack.last() {
            let near: Vec<(usize, usize)> = [(0i64, -1i64), (1, 0), (0, 1), (-1, 0)]
                .into_iter()
                .filter_map(|(dx, dy)| {
                    let (nx, ny) = (cx as i64 + dx, cy as i64 + dy);
                    let fits = (0..cells_x.len() as i64).contains(&nx)
                        && (0..cells_y.len() as i64).contains(&ny);
                    fits.then_some((nx as usize, ny as usize))
                })
                .filter(|&(nx, ny)| !seen[ny][nx])
                .collect();
            if near.is_empty() {
                stack.pop();
                continue;
            }
            let (nx, ny) = near[next(seed) as usize % near.len()];
            seen[ny][nx] = true;
            let (x, y) = (cells_x[nx], cells_y[ny]);
            rock[y][x] = false;
            rock[(y + cells_y[cy]) / 2][(x + cells_x[cx]) / 2] = false;
            stack.push((nx, ny));
        }
        for y in (1..side - 1).step_by(2) {
            for x in (wall + 2..side - 2).step_by(2) {
                if next(seed).is_multiple_of(3) {
                    rock[y][x] = false;
                }
            }
        }
        for y in (1..side - 1).step_by(16) {
            rock[y][wall] = false;
        }
        rock.iter()
            .map(|row| {
                row.iter()
                    .map(|&rock| if rock { '#' } else { '.' })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_thousand_walkers_find_their_way_over_vast_mazes_and_open_ground() {
        let mut seed = 7;
        let levels = [level(96, 48, &mut seed), level(96, 48, &mut seed)];
        // Stairs in the open, and in the maze.
        let stairs = [(10, 10, 0), (85, 85, 0)];
        let reads = charted(&levels, &stairs);
        let open: Vec<Spot> = levels
            .iter()
            .enumerate()
            .flat_map(|(z, rows)| {
                rows.iter().enumerate().flat_map(move |(y, line)| {
                    line.chars()
                        .enumerate()
                        .filter(|&(_, c)| c == '.')
                        .map(move |(x, _)| (x as i32, y as i32, z as i32))
                })
            })
            .collect();
        let mut pick = || open[next(&mut seed) as usize % open.len()];
        // Most go to one of four places; some have places of their own.
        let popular = [(1, 1, 0), (93, 93, 0), (45, 50, 1), (71, 1, 1)];
        let mut trips: Vec<(Spot, Spot)> = (0..950)
            .map(|i| (pick(), popular[i % popular.len()]))
            .collect();
        trips.extend((0..50).map(|_| (pick(), pick())));
        let (ends, ticks) = walk(reads, &trips, 256, 3000);
        let lost: Vec<_> = trips
            .iter()
            .zip(&ends)
            .filter(|((_, goal), end)| goal != *end)
            .collect();
        assert!(
            lost.is_empty(),
            "{} lost, e.g. {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
        assert!(ticks < 3000);
    }

    #[test]
    fn walkers_find_their_way_down_sixty_four_levels() {
        let mut seed = 11;
        let levels: Vec<Vec<String>> = (0..64).map(|_| level(32, 16, &mut seed)).collect();
        // Three stairs from each level to the next, where both are open.
        let mut stairs = Vec::new();
        for z in 0..63 {
            let mut found = 0;
            while found < 3 {
                let (x, y) = (next(&mut seed) as usize % 32, next(&mut seed) as usize % 32);
                let open = |z: usize| levels[z].as_bytes_at(x, y) == b'.';
                if open(z) && open(z + 1) && !stairs.contains(&(x as i32, y as i32, z as i32)) {
                    stairs.push((x as i32, y as i32, z as i32));
                    found += 1;
                }
            }
        }
        let reads = charted(&levels, &stairs);
        let open: Vec<Spot> = (0..64)
            .flat_map(|z| (0..32).flat_map(move |y| (0..32).map(move |x| (x, y, z))))
            .filter(|&(x, y, z)| levels[z].as_bytes_at(x, y) == b'.')
            .map(|(x, y, z)| (x as i32, y as i32, z as i32))
            .collect();
        let mut pick = |low: i32, high: i32| loop {
            let at = open[next(&mut seed) as usize % open.len()];
            if (low..=high).contains(&at.2) {
                break at;
            }
        };
        // A few go from the top to the bottom; most a few levels.
        let mut trips: Vec<(Spot, Spot)> = (0..12).map(|_| (pick(0, 1), pick(62, 63))).collect();
        trips.extend((0..120).map(|_| {
            let from = pick(0, 63);
            (from, pick((from.2 - 3).max(0), (from.2 + 3).min(63)))
        }));
        let (ends, ticks) = walk(reads, &trips, 64, 20_000);
        let lost: Vec<_> = trips
            .iter()
            .zip(&ends)
            .filter(|((_, goal), end)| goal != *end)
            .collect();
        assert!(
            lost.is_empty(),
            "{} lost, e.g. {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
        assert!(ticks < 20_000);
    }

    /// The byte at column `x` of row `y` of a level.
    trait At {
        fn as_bytes_at(&self, x: usize, y: usize) -> u8;
    }

    impl At for Vec<String> {
        fn as_bytes_at(&self, x: usize, y: usize) -> u8 {
            self[y].as_bytes()[x]
        }
    }

    /// A chasm two tiles wide across a corridor, over a floor below,
    /// and a hole at (3, 1) over rock.
    fn chasm() -> Vec<SparseSet> {
        let top = [
            "####################",
            "#..~.....~~........#",
            "####################",
        ];
        let floor = [
            "####################",
            "#..#...............#",
            "####################",
        ];
        let rows = |level: [&str; 3]| level.iter().map(|line| line.to_string()).collect();
        charted(&[rows(top), rows(floor)], &[])
    }

    #[test]
    fn walkers_fall_through_air_and_fliers_fly_over_it() {
        // Walker 0 stands on air and falls; walker 1, winged, does not;
        // walker 2 has one wing only, and falls; walker 3 is over the
        // hole above rock, and stays.
        let trips = [
            ((9, 1, 0), (9, 1, 0)),
            ((9, 1, 0), (9, 1, 0)),
            ((10, 1, 0), (10, 1, 0)),
            ((3, 1, 0), (3, 1, 0)),
        ];
        let (ends, _) = walk(winged(chasm(), &[1], 2), &trips, 4, 10);
        assert_eq!(ends[..2], [(9, 1, 1), (9, 1, 0)]);
        let (ends, _) = walk(winged(chasm(), &[2], 1), &trips, 4, 10);
        assert_eq!(ends[2..], [(10, 1, 1), (3, 1, 0)]);
        // Something solid under it, it lands beside that (D-537).
        let mut reads = winged(chasm(), &[1], 2);
        reads[1] = column(Solid::WORDS as u32, &[(90, &[])]);
        let under = Tile { x: 9, y: 1, z: 1 }.to_words();
        reads[2] = column(Tile::WORDS as u32, &[(90, &under)]);
        let (ends, _) = walk(reads, &trips[..1], 4, 10);
        assert_eq!((ends[0].2, ends[0].0.abs_diff(9)), (1, 1));
        // Across the chasm: on foot there is no way; on wings, straight.
        let across = [((1, 1, 0), (18, 1, 0)); 2];
        let (ends, _) = walk(winged(chasm(), &[1], 2), &across, 4, 100);
        assert_eq!(ends, vec![(1, 1, 0), (18, 1, 0)]);
        // Down into it and along the floor below.
        let (ends, _) = walk(winged(chasm(), &[0], 2), &[((1, 1, 0), (17, 1, 1))], 4, 100);
        assert_eq!(ends, vec![(17, 1, 1)]);
    }

    #[test]
    fn flying_is_harder_work_than_walking() {
        let system = system("walk");
        let reads = winged(chasm(), &[1], 2);
        let mut reads = reads;
        let to = Destination::to(5, 1).to_words();
        reads[0] = column(Destination::WORDS as u32, &[(0, &to), (1, &to)]);
        let walker = Walker {
            x: 1,
            y: 1,
            period: 1,
            ..Walker::default()
        }
        .to_words();
        let mut writes = writes(&[(0, &walker), (1, &walker)]);
        writes[1] = column(1, &[(0, &[0]), (1, &[0])]);
        let config = BTreeMap::from([("step".to_string(), 3)]);
        run_system(system.as_ref(), &reads, &mut writes, 2, &config).unwrap();
        assert_eq!([0, 1].map(|slot| writes[1].get(slot).unwrap()[0]), [3, 6]);
    }

    #[test]
    fn many_fliers_cross_a_deep_sky_and_walkers_keep_to_the_floor() {
        // Sixteen levels of sky, 32 by 32, with islands of rock floating
        // in it, over a floor.
        let level = |z: usize| -> Vec<String> {
            (0..32)
                .map(|y| {
                    (0..32)
                        .map(|x| {
                            let edge = x == 0 || y == 0 || x == 31 || y == 31;
                            let island =
                                (x / 6 + y / 6 + z).is_multiple_of(4) && x % 6 > 1 && y % 6 > 1;
                            match (edge || island, z == 15) {
                                (true, _) => '#',
                                (_, true) => '.',
                                _ => '~',
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let levels: Vec<Vec<String>> = (0..16).map(level).collect();
        let open: Vec<Spot> = (0..16)
            .flat_map(|z| (0..32).flat_map(move |y| (0..32).map(move |x| (x, y, z))))
            .filter(|&(x, y, z)| levels[z][y].as_bytes()[x] != b'#')
            .map(|(x, y, z)| (x as i32, y as i32, z as i32))
            .collect();
        let floor: Vec<Spot> = open.iter().copied().filter(|at| at.2 == 15).collect();
        let mut seed = 5;
        let mut trips: Vec<(Spot, Spot)> = (0..150)
            .map(|_| {
                let from = open[next(&mut seed) as usize % open.len()];
                (from, open[next(&mut seed) as usize % open.len()])
            })
            .collect();
        trips.extend((0..30).map(|_| {
            let from = floor[next(&mut seed) as usize % floor.len()];
            (from, floor[next(&mut seed) as usize % floor.len()])
        }));
        let fliers: Vec<u32> = (0..150).collect();
        let reads = winged(charted(&levels, &[]), &fliers, 2);
        let (ends, ticks) = walk(reads.clone(), &trips, 64, 5000);
        // Keeping nothing from tick to tick, the same (D-86).
        assert_eq!(
            walk_kept(reads, &trips, 64, 5000, false),
            (ends.clone(), ticks)
        );
        let lost: Vec<_> = trips
            .iter()
            .zip(&ends)
            .filter(|((_, goal), end)| goal != *end)
            .collect();
        assert!(
            lost.is_empty(),
            "{} lost, e.g. {:?}",
            lost.len(),
            &lost[..lost.len().min(5)]
        );
        assert!(ticks < 5000);
    }

    #[test]
    fn bodies_walk_on_the_feet_that_work_and_a_fall_bruises_them() {
        // Bodies 0 to 2 at (1, 1) head for (2, 1): 0 on two good feet, 1
        // on one, 2 on none. Body 3 stands over the chasm, and falls.
        let system = system("walk");
        let mut reads = chasm();
        let to = Destination::to(2, 1).to_words();
        reads[0] = column(Destination::WORDS as u32, &[(0, &to), (1, &to), (2, &to)]);
        let feet = [
            (0, 10),
            (0, 11),
            (1, 12),
            (1, 13),
            (2, 14),
            (2, 15),
            (3, 16),
            (3, 17),
        ];
        let links: Vec<(u32, Vec<u32>)> = feet
            .iter()
            .map(|&(body, foot)| {
                let link = Attached {
                    to: antwika_domain::entity::Entity::new(body, 0),
                    how: common_components::hold::PART,
                };
                (foot, link.to_words())
            })
            .collect();
        let links: Vec<(u32, &[u32])> = links
            .iter()
            .map(|(slot, words)| (*slot, words.as_slice()))
            .collect();
        reads[10] = column(Attached::WORDS as u32, &links);
        let marks: Vec<(u32, &[u32])> = feet.iter().map(|&(_, foot)| (foot, &[][..])).collect();
        reads.push(column(0, &marks));
        let broken = Health {
            amount: 0,
            most: 50,
        }
        .to_words();
        reads.push(column(
            Health::WORDS as u32,
            &[(13, &broken), (14, &broken), (15, &broken)],
        ));
        let walker = |x| {
            Walker {
                x,
                y: 1,
                period: 3,
                ..Walker::default()
            }
            .to_words()
        };
        let mut writes = writes(&[
            (0, &walker(1)),
            (1, &walker(1)),
            (2, &walker(1)),
            (3, &walker(9)),
        ]);
        writes[3] = column(
            Harm::WORDS as u32,
            &feet.map(|(_, foot)| (foot, &[0u32][..])),
        );
        let commands =
            run_system(system.as_ref(), &reads, &mut writes, 20, &BTreeMap::new()).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            ((walker.x, walker.z), walker.wait)
        };
        assert_eq!(
            [0, 1, 2, 3].map(at),
            [((2, 0), 3), ((2, 0), 6), ((1, 0), 0), ((9, 1), 1)]
        );
        let harm = |foot| writes[3].get(foot).unwrap()[0];
        assert_eq!([10, 16, 17].map(harm), [0; 3], "not landed yet");
        assert!(antwika_test_kit::spawned(&commands).is_empty());
        let commands =
            run_system(system.as_ref(), &reads, &mut writes, 21, &BTreeMap::new()).unwrap();
        let harm = |foot| writes[3].get(foot).unwrap()[0];
        assert_eq!([10, 16, 17].map(harm), [0, 5, 5]);
        // The fall is noted, of body 3, and how far it was (D-102, D-694).
        let fell: Vec<(u32, u32)> = antwika_test_kit::spawned(&commands)
            .iter()
            .map(|(_, words)| common_components::Note::read(words))
            .map(|note| {
                assert_eq!(note.amount, 1);
                (note.who.slot, note.what)
            })
            .collect();
        assert_eq!(fell, vec![(3, FELL)]);
    }

    #[test]
    fn the_dead_walk_nowhere_but_fall() {
        // Bodies 0 and 1, each with a broken heart, 20 and 21: body 0 heads
        // for (5, 1), body 1 stands over the chasm.
        let system = system("walk");
        let mut reads = chasm();
        let to = Destination::to(5, 1).to_words();
        reads[0] = column(Destination::WORDS as u32, &[(0, &to)]);
        let link = |body| {
            Attached {
                to: antwika_domain::entity::Entity::new(body, 0),
                how: common_components::hold::PART,
            }
            .to_words()
        };
        reads[10] = column(Attached::WORDS as u32, &[(20, &link(0)), (21, &link(1))]);
        reads.push(column(0, &[]));
        let broken = Health { amount: 0, most: 9 }.to_words();
        reads.push(column(
            Health::WORDS as u32,
            &[(20, &broken), (21, &broken)],
        ));
        reads.push(column(0, &[(20, &[]), (21, &[])]));
        let walker = |x| {
            Walker {
                x,
                y: 1,
                period: 1,
                ..Walker::default()
            }
            .to_words()
        };
        let mut writes = writes(&[(0, &walker(1)), (1, &walker(9))]);
        run_system(system.as_ref(), &reads, &mut writes, 30, &BTreeMap::new()).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            (walker.x, walker.z)
        };
        assert_eq!([0, 1].map(at), [(1, 0), (9, 1)]);
    }

    #[test]
    fn a_shove_moves_a_body_a_tile_and_over_air_it_falls() {
        // Body 0 at (8, 1) is shoved east, onto the chasm; body 1 at
        // (2, 1) north, into rock.
        let system = system("walk");
        let mut reads = chasm();
        reads.extend([
            column(0, &[]),
            column(Health::WORDS as u32, &[]),
            column(0, &[]),
        ]);
        let shove = |dx, dy| Shove { dx, dy, dz: 0 }.to_words();
        reads.push(column(
            Shove::WORDS as u32,
            &[(0, &shove(3, 0)), (1, &shove(0, -1))],
        ));
        let walker = |x| {
            Walker {
                x,
                y: 1,
                period: 2,
                ..Walker::default()
            }
            .to_words()
        };
        let mut writes = writes(&[(0, &walker(8)), (1, &walker(2))]);
        run_system(system.as_ref(), &reads, &mut writes, 30, &BTreeMap::new()).unwrap();
        let at = |slot| {
            let walker = Walker::read(writes[0].get(slot).unwrap());
            (walker.x, walker.y, walker.z)
        };
        assert_eq!([0, 1].map(at), [(9, 1, 1), (2, 1, 0)]);
    }
}
