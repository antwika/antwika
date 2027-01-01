//! Digging (D-100): what a dwarf the tasks set to mining, and found at
//! its rock with its pick in hand, does to the rock, on any level; and
//! the ways between levels (D-116): channelling a floor, which opens the
//! tile to the level below and digs out the rock there, channelling a
//! roof from a stool, which digs out the rock above and opens its floor,
//! and building a stair, of stone blocks from the dwarf's pack, where a
//! tile was opened. `tasks` decides;
//! `dig` does it a tick later, and keeps the colony's counts. A cut
//! hand, a mined tile and gold struck are each noted (D-102).

use super::*;

antwika_abi::reads! {
    /// The components `dig` reads.
    pub struct DigReads {
        maimed: crate::Maimed,
        dwarf: crate::Mind,
        destination: crate::Destination,
        energy: crate::Energy,
        attached: crate::Attached,
        hand: crate::Hand,
        health: crate::Health,
        kind: crate::Kind,
        stack: crate::Stack,
        market: crate::Market,
        tile: crate::Tile,
        edible: crate::Edible,
        digs: crate::Digs,
        container: crate::Container,
        stratum: crate::Stratum,
        nature: crate::Nature,
        age: crate::Age,
        workshop: crate::Workshop,
        stair: crate::Stair,
        bed: crate::Bed,
        wall: crate::Wall,
        door: crate::Door,
        coffer: crate::Coffer,
        pool: crate::Pool,
        basin: crate::Basin,
        pump: crate::Pump,
        pipe: crate::Pipe,
        valve: crate::Valve,
        soil: crate::Soil,
        torch: crate::Torch,
        fitted: crate::Fitted,
        skill: crate::Skill,
        mark: crate::Mark,
        vein: crate::Vein,
        strain: crate::Strain,
        limb: crate::Limb,
        walker: crate::Walker,
    }
}

antwika_abi::writes! {
    /// The components `dig` writes, and those it spawns with.
    pub struct DigWrites {
        toil: crate::Toil,
        dent: crate::Dent,
        chunk: crate::Chunk,
        lode: crate::Lode,
        colony: crate::Colony,
        number: crate::Number,
        exertion: crate::Exertion,
        harm: crate::Harm,
        air: crate::Air,
    }
    spawns {
        stack: crate::Stack,
        attached: crate::Attached,
        tile: crate::Tile,
        position: crate::Position,
        energy: crate::Energy,
        grow: crate::Grow,
        note: crate::Note,
        stair: crate::Stair,
        vein: crate::Vein,
    }
}

/// What a tile of rock is made of: the stone, the ore and the gem it
/// leaves (D-137).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadeOf {
    pub stone: u32,
    pub ore: u32,
    pub gem: u32,
}

/// What the rock of the tile `at` is made of, by its level's strata and
/// the patch it lies in: of the kinds they name, the one the patch draws;
/// with none, the catalogue's stone, ore and rough gem (D-137). A patch
/// of one stone is `stone_patch` tiles across and down, of one ore or gem
/// `ore_patch`.
pub fn rock_of(
    strata: &[Stratum],
    (x, y, z): Spot,
    (stone_patch, ore_patch): (i32, i32),
) -> MadeOf {
    let plain = MadeOf {
        stone: STONE,
        ore: ORE,
        gem: ROUGH_GEM,
    };
    // A stratum runs from its level down to the next's (D-150): every
    // stratum of the deepest level at or above this one adds its kinds.
    let top = strata
        .iter()
        .map(|stratum| stratum.level)
        .filter(|&level| level <= z)
        .max();
    let level: Vec<&Stratum> = strata
        .iter()
        .filter(|stratum| Some(stratum.level) == top)
        .collect();
    // The same draw everywhere in a patch, a different one from patch to
    // patch.
    let draw = |size: i32, salt: u32, kinds: &dyn Fn(&Stratum) -> [u32; 3]| {
        let named: Vec<u32> = level
            .iter()
            .flat_map(|stratum| kinds(stratum))
            .filter(|&kind| kind != u32::MAX)
            .collect();
        let patch = (x.div_euclid(size), y.div_euclid(size));
        let random = random_u32(
            u64::from(salt),
            u64::from(z.cast_unsigned()),
            patch.0.cast_unsigned().wrapping_mul(73_856_093) ^ patch.1.cast_unsigned(),
            5,
        );
        let count = u32::try_from(named.len()).unwrap_or(1).max(1);
        named
            .get(usize::try_from(random.checked_rem(count).unwrap_or(0)).unwrap_or(0))
            .copied()
    };
    MadeOf {
        stone: draw(stone_patch, 1, &|s| [s.stone, s.stone2, s.stone3]).unwrap_or(plain.stone),
        ore: draw(ore_patch, 2, &|s| [s.ore, s.ore2, s.ore3]).unwrap_or(plain.ore),
        gem: draw(ore_patch, 3, &|s| [s.gem, s.gem2, s.gem3]).unwrap_or(plain.gem),
    }
}

#[cfg(test)]
mod strata_tests {
    use super::*;

    /// The patches `dig`'s settings give (D-390).
    fn patches() -> (i32, i32) {
        let patch =
            |key| i32::try_from(crate::tuning::given::setting("dig", key).unwrap()).unwrap();
        (patch("stone_patch"), patch("ore_patch"))
    }

    #[test]
    fn rock_is_made_of_what_its_levels_strata_name_by_patch() {
        let none = u32::MAX;
        let stratum = |level, stone, stone2| Stratum {
            level,
            stone,
            stone2,
            stone3: none,
            ore: 40,
            ore2: none,
            ore3: none,
            gem: none,
            gem2: none,
            gem3: none,
        };
        let strata = [
            stratum(0, 30, 31),
            stratum(0, 32, none),
            stratum(1, 33, none),
        ];
        let plain = rock_of(&[], (0, 0, 0), patches());
        assert_eq!((plain.stone, plain.ore, plain.gem), (STONE, ORE, ROUGH_GEM));
        // On level 0, stones of the three named, the same across a patch.
        let stones: BTreeSet<u32> = (0..40)
            .flat_map(|x| (0..40).map(move |y| (x, y)))
            .map(|(x, y)| rock_of(&strata, (x, y, 0), patches()).stone)
            .collect();
        assert_eq!(stones, BTreeSet::from([30, 31, 32]));
        assert_eq!(
            rock_of(&strata, (0, 0, 0), patches()),
            rock_of(&strata, (7, 7, 0), patches())
        );
        let deep = rock_of(&strata, (3, 3, 1), patches());
        assert_eq!((deep.stone, deep.ore, deep.gem), (33, 40, ROUGH_GEM));
        // A stratum runs down to the next (D-150): level 9 is level 1's,
        // and above the first, the catalogue's plain rock.
        assert_eq!(rock_of(&strata, (3, 3, 9), patches()), deep);
        assert_eq!(rock_of(&strata, (3, 3, -1), patches()), plain);
    }
}
