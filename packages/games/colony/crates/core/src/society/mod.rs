//! The colony's society (D-164 to D-171): what its dwarves own, the
//! treasury that keeps their accounts and pays their wages, and how
//! they govern themselves. `tasks` decides what each dwarf does about
//! it; `society` keeps the books by what was done.
//!
//! Each tick it reads what every hand did the tick before: coins put
//! into the coffer by a dwarf paying its dues are put to its account;
//! coins the treasurer put into a dwarf's purse, from the coffer, are
//! taken from what the colony owes it; and of coins any other dwarf put
//! into another's purse, the payee owes the colony the tax. Each tick a
//! dwarf works for the colony counts toward its wage; at each payday the
//! treasury shares out what gold it holds free, less what it keeps in
//! reserve, by the work done since the last. What a dwarf makes for
//! itself is its own, and no work for the colony: it pays the colony
//! what its makings are worth when it is done.
//!
//! At the start, and each term after, the colony votes (D-165): on the
//! tax, the reserve and the rent, each the middle of what its grown
//! dwarves would have; and for its treasurer and its judge, each the
//! dwarf most of them feel warmest to. An office that stands empty, its
//! holder dead, it fills at once. A new treasurer has the coffer's lock
//! changed, and the old key, handed in, cut again for it, into its pack
//! (D-194).
//!
//! Now and then it finds the rooms there are (D-168), settles who lives
//! in each at each payday (D-169), tries the thieves its judge goes to
//! (D-170), and passes what the dead owned to their heirs (D-171).

use super::*;

pub mod heirs;
pub mod housing;
pub mod rooms;
pub mod treasury;
pub mod vote;

/// A sentence for debt not paid off: to work it off, without leisure,
/// till it is paid (D-330).
/// Not tuning: a number that names it (D-390).
pub const SENTENCE_WORK: u32 = 1;
/// A sentence for debt not paid off: chained in the colony's cell, for a
/// time by the debt (D-331).
/// Not tuning: a number that names it (D-390).
pub const SENTENCE_CELL: u32 = 2;

antwika_abi::reads! {
    /// The components `society` reads.
    pub struct SocietyReads {
        dwarf: crate::Mind,
        attached: crate::Attached,
        kind: crate::Kind,
        stack: crate::Stack,
        edible: crate::Edible,
        digs: crate::Digs,
        deed: crate::Deed,
        coffer: crate::Coffer,
        health: crate::Health,
        vital: crate::Vital,
        recipe: crate::Recipe,
        bed: crate::Bed,
        worth: crate::Worth,
        crafting: crate::Crafting,
        temper: crate::Temper,
        natures: crate::Natures,
        regard: crate::Regard,
        youth: crate::Youth,
        container: crate::Container,
        holds: crate::Holds,
        door: crate::Door,
        mark: crate::Mark,
        tile: crate::Tile,
        chunk: crate::Chunk,
        air: crate::Air,
        stair: crate::Stair,
        walker: crate::Walker,
        kin: crate::Kin,
        wall: crate::Wall,
        workshop: crate::Workshop,
        water: crate::Water,
        buried: crate::Buried,
        note: crate::Note,
        species: crate::Species,
    }
}

antwika_abi::writes! {
    /// The components `society` writes, and those it spawns with.
    pub struct SocietyWrites {
        account: crate::Account,
        owner: crate::Owner,
        polity: crate::Polity,
        lock: crate::Lock,
        opens: crate::Opens,
        room: crate::Room,
        lease: crate::Lease,
        crime: crate::Crime,
        pool: crate::Pool,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        note: crate::Note,
    }
}

/// A key cut for the lock on `lock`, into `pack` (D-165), the key of
/// `owner`, if anyone's (D-167).
pub fn key_for(generations: &[u32], lock: u32, pack: u32, owner: Option<u32>) -> PluginCommand {
    let owned = owner.map(|by| {
        (
            SocietyWrites::owner,
            Owner {
                by: entity(generations, by),
            }
            .to_words(),
        )
    });
    let parts = vec![
        (
            SocietyWrites::stack,
            Stack {
                kind: content::kinds::KEY,
                count: 1,
            }
            .to_words(),
        ),
        (
            SocietyWrites::attached,
            Attached {
                to: entity(generations, pack),
                how: INSIDE,
            }
            .to_words(),
        ),
        (SocietyWrites::tile, Tile::default().to_words()),
        (SocietyWrites::position, Position::hidden().to_words()),
        (
            SocietyWrites::opens,
            Opens {
                lock: entity(generations, lock),
            }
            .to_words(),
        ),
    ];
    PluginCommand::Spawn(parts.into_iter().chain(owned).collect())
}

/// Whose the thing in `slot` is, by its own Owner or that of a container
/// it lies in (D-164); none, the colony's.
pub fn owner_of(links: &Links, owned: &dyn Fn(u32) -> Option<u32>, slot: u32) -> Option<u32> {
    std::iter::successors(Some(slot), |&at| {
        links
            .of(at)
            .filter(|link| link.how == INSIDE)
            .map(|link| link.to.slot)
    })
    .find_map(owned)
}

/// A room, by its `door`, of `tiles`, `worth` so much (D-168).
pub fn room_of(generations: &[u32], door: u32, tiles: &[Spot], worth: u32) -> Room {
    let ((x0, y0, z), (x1, y1, _)) = rooms::bounds(tiles).unwrap_or_default();
    Room {
        door: entity(generations, door),
        z,
        x0,
        y0,
        x1,
        y1,
        tiles: u32::try_from(tiles.len()).unwrap_or(u32::MAX),
        worth,
    }
}

/// The rooms the doors of the colony close (D-168): each its door, its
/// tiles, and what it is worth: `floor` a tile, and the worth of each
/// thing lying in it.
pub fn find_rooms(
    reading: &SocietyReads<'_>,
    catalogue: &Catalogue<'_>,
    links: &Links,
    (width, height): (i32, i32),
    floor: u32,
) -> Vec<(u32, Vec<Spot>, u32)> {
    let place_of = |slot: u32| {
        let tile = Tile::read(reading.tile.get(slot)?);
        Some((tile.x, tile.y, tile.z))
    };
    let doors: Vec<(u32, Spot)> = reading
        .door
        .slots
        .iter()
        .filter_map(|&slot| Some((slot, place_of(slot)?)))
        .collect();
    let levels: Vec<i32> = doors
        .iter()
        .map(|&(_, (_, _, z))| z)
        .collect::<BTreeSet<i32>>()
        .into_iter()
        .collect();
    let spots =
        |bits: Vec<(u32, Spot)>| -> BTreeSet<Spot> { bits.into_iter().map(|(_, at)| at).collect() };
    let rock = spots(bits_in(on_levels(reading.chunk, &levels), 4));
    let air = spots(bits_in(on_levels(reading.air, &levels), 3));
    let stairs: BTreeSet<Spot> = reading
        .stair
        .slots
        .iter()
        .filter_map(|&slot| place_of(slot))
        .collect();
    let inside = |(x, y, _): Spot| {
        x > 0 && y > 0 && x < width.saturating_sub(1) && y < height.saturating_sub(1)
    };
    // A wall built is no floor (D-172).
    let walls: BTreeSet<Spot> = reading
        .wall
        .slots
        .iter()
        .filter_map(|&slot| place_of(slot))
        .collect();
    let floor_at = |at: Spot| inside(at) && !rock.contains(&at) && !walls.contains(&at);
    let leaks = |at: Spot| air.contains(&at) || stairs.contains(&at);
    // What each thing lying loose is worth, where.
    let mut lying: BTreeMap<Spot, u32> = BTreeMap::new();
    for &item in reading.stack.slots {
        let loose = links.of(item).is_some_and(|link| link.how == LOOSE);
        let worth = catalogue
            .kind(item)
            .and_then(|kind| catalogue.entity(kind))
            .and_then(|kind| reading.worth.get(kind))
            .map_or(0, |words| Worth::read(words).coins);
        if let Some(at) = place_of(item).filter(|_| loose && worth > 0) {
            let count = catalogue
                .count(item, catalogue.kind(item).unwrap_or(0))
                .unwrap_or(1);
            let held = lying.entry(at).or_insert(0);
            *held = held.saturating_add(worth.saturating_mul(count));
        }
    }
    rooms::rooms(&doors, &floor_at, &leaks)
        .into_iter()
        .map(|(door, tiles)| {
            let things = tiles
                .iter()
                .filter_map(|at| lying.get(at))
                .fold(0, |all: u32, &worth| all.saturating_add(worth));
            let worth = floor
                .saturating_mul(u32::try_from(tiles.len()).unwrap_or(u32::MAX))
                .saturating_add(things);
            (door, tiles, worth)
        })
        .collect()
}
