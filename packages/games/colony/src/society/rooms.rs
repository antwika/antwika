//! Rooms (D-168): floor walled in all round, by rock and by doors.
//! From each door, the floor on each side of it is flooded, through
//! neither rock nor another door; a side that floods no further than
//! itself, with no hole nor stair out of it, and is not the largest of
//! those beside the door, is a room. A room with two doors is one room,
//! the door it is known by its first.

use common_components::terrain::Spot;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The four tiles beside `at`, on its level.
pub(crate) fn sides((x, y, z): Spot) -> [Spot; 4] {
    [
        (x, y.saturating_sub(1), z),
        (x.saturating_sub(1), y, z),
        (x.saturating_add(1), y, z),
        (x, y.saturating_add(1), z),
    ]
}

/// The rooms `doors` close: each the slot of the first door it has, and
/// its tiles. `floor` says what is floor to walk on, besides doors;
/// `leaks`, a hole or a stair, which no room has in it.
pub(crate) fn rooms(
    doors: &[(u32, Spot)],
    floor: &dyn Fn(Spot) -> bool,
    leaks: &dyn Fn(Spot) -> bool,
) -> Vec<(u32, Vec<Spot>)> {
    let door_at: BTreeSet<Spot> = doors.iter().map(|&(_, at)| at).collect();
    let open = |at: Spot| floor(at) && !door_at.contains(&at);
    // Each tile flooded, by the region it is in; and each region, its
    // tiles and whether it leaks.
    let mut region_of: BTreeMap<Spot, usize> = BTreeMap::new();
    let mut regions: Vec<(Vec<Spot>, bool)> = Vec::new();
    let mut found: BTreeMap<usize, u32> = BTreeMap::new();
    for &(door, at) in doors {
        let mut beside: BTreeSet<usize> = BTreeSet::new();
        for from in sides(at).into_iter().filter(|&side| open(side)) {
            if let Some(&region) = region_of.get(&from) {
                beside.insert(region);
                continue;
            }
            let region = regions.len();
            let mut tiles = vec![from];
            let mut leaky = leaks(from);
            region_of.insert(from, region);
            let mut queue = VecDeque::from([from]);
            while let Some(at) = queue.pop_front() {
                for next in sides(at) {
                    if open(next) && !region_of.contains_key(&next) {
                        region_of.insert(next, region);
                        leaky = leaky || leaks(next);
                        tiles.push(next);
                        queue.push_back(next);
                    }
                }
            }
            regions.push((tiles, leaky));
            beside.insert(region);
        }
        if beside.len() < 2 {
            continue;
        }
        let size = |region: usize| regions.get(region).map_or(0, |(tiles, _)| tiles.len());
        let leaks_out = |region: usize| regions.get(region).is_none_or(|&(_, leaky)| leaky);
        let largest = beside
            .iter()
            .copied()
            .max_by_key(|&region| (size(region), std::cmp::Reverse(region)));
        for region in beside {
            if Some(region) != largest && !leaks_out(region) {
                found.entry(region).or_insert(door);
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(region, door)| {
            let mut tiles = regions.get(region)?.0.clone();
            tiles.sort_unstable();
            Some((door, tiles))
        })
        .collect()
}

/// The corners of the box round `tiles`, least and most, on its level.
pub(crate) fn bounds(tiles: &[Spot]) -> Option<(Spot, Spot)> {
    let first = *tiles.first()?;
    Some(
        tiles
            .iter()
            .fold((first, first), |(least, most), &(x, y, z)| {
                (
                    (least.0.min(x), least.1.min(y), z),
                    (most.0.max(x), most.1.max(y), z),
                )
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map as rows of text: `#` rock, `D` a door, `H` a hole, `.`
    /// floor; its doors, numbered in reading order.
    fn map(rows: &[&str]) -> (BTreeSet<Spot>, Vec<(u32, Spot)>, BTreeSet<Spot>) {
        let mut floor = BTreeSet::new();
        let mut doors = Vec::new();
        let mut holes = BTreeSet::new();
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                let at = (i32::try_from(x).unwrap(), i32::try_from(y).unwrap(), 0);
                match c {
                    'D' => doors.push((u32::try_from(doors.len()).unwrap(), at)),
                    'H' => {
                        holes.insert(at);
                        floor.insert(at);
                    }
                    '.' => {
                        floor.insert(at);
                    }
                    _ => {}
                }
            }
        }
        for &(_, at) in &doors {
            floor.insert(at);
        }
        (floor, doors, holes)
    }

    fn found(rows: &[&str]) -> Vec<(u32, usize)> {
        let (floor, doors, holes) = map(rows);
        rooms(&doors, &|at| floor.contains(&at), &|at| holes.contains(&at))
            .into_iter()
            .map(|(door, tiles)| (door, tiles.len()))
            .collect()
    }

    #[test]
    fn floor_walled_in_but_for_a_door_is_a_room() {
        let hall = [
            "#######", //
            "#.....#", //
            "###D###", //
            "#.....#", //
            "#.....#", //
            "#######",
        ];
        assert_eq!(found(&hall), vec![(0, 5)]);
        // A gap in its wall, and it is no room.
        let open = [
            "#######", //
            "#.....#", //
            "###D.##", //
            "#.....#", //
            "#######",
        ];
        assert_eq!(found(&open), vec![]);
    }

    #[test]
    fn a_room_with_a_hole_or_two_doors_is_one_room_or_none() {
        let holed = [
            "#######", //
            "#..H..#", //
            "###D###", //
            "#.....#", //
            "#.....#", //
            "#######",
        ];
        assert_eq!(found(&holed), vec![]);
        // Two doors out of one room into the hall: one room, by its first.
        let two = [
            "#######", //
            "#.....#", //
            "#D###D#", //
            "#.....#", //
            "#.....#", //
            "#######",
        ];
        assert_eq!(found(&two), vec![(0, 5)]);
        assert_eq!(
            bounds(&[(3, 1, 0), (1, 4, 0)]),
            Some(((1, 1, 0), (3, 4, 0)))
        );
        assert_eq!(bounds(&[]), None);
    }
}
