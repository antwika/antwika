//! What sticks to a body of what it does and gets into (D-609).

use super::*;
use common_components::chronicle;

antwika_abi::reads! {
    /// The components `grime` reads.
    pub struct GrimeReads {
        dwarf: crate::Mind,
        walker: crate::Walker,
        attached: crate::Attached,
        tile: crate::Tile,
        blood: crate::Blood,
        soil: crate::Soil,
        puddle: crate::Puddle,
        wound: crate::Wound,
        fighter: crate::Fighter,
        note: crate::Note,
        species: crate::Species,
        dead: crate::Dead,
        pool: crate::Pool,
    }
}

antwika_abi::writes! {
    /// The components `grime` writes.
    pub struct GrimeWrites {
        grime: crate::Grime,
    }
}

/// The most there is of any.
pub const MOST: u32 = 1000;

/// What one is at and in, a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Into {
    /// Its task, if it is at it where it is.
    pub at: Option<u32>,
    /// What it just stepped in: blood, and soil; and water it stands in.
    pub blood: bool,
    pub soil: bool,
    pub water: bool,
    /// Whether there is a pool or a well by it.
    pub by_pool: bool,
    /// How many of its wounds bleed, a deep one three.
    pub bleeds: u32,
    /// A blow landed on it just now, or one of its own did.
    pub hit: bool,
    pub hits: bool,
    /// What happened to it just now, by a note's number.
    pub told: Option<u32>,
}

/// How stained one with `grime` is, in thousandths (D-644): as it looks, by the worst
/// of what it is stained with (D-697), or by all of it, blood whole and dirt and dust by
/// half. Before, one grey with dust from head to foot was but half stained.
#[must_use]
pub fn stains(grime: Grime) -> u32 {
    let ground = grime.dirt.saturating_add(grime.dust) / 2;
    let worst = grime.blood.max(grime.dirt).max(grime.dust);
    grime.blood.saturating_add(ground).max(worst).min(MOST)
}

/// `grime` after such a moment, of `rate` ticks.
#[must_use]
pub fn soiled(grime: Grime, into: Into, rate: u32) -> Grime {
    let (mut blood, mut dirt, mut dust) = (0_u32, 0_u32, 0_u32);
    let more = |to: &mut u32, much: u32| *to = to.saturating_add(much);
    match into.at {
        Some(MINE) => more(&mut dust, rate / 3),
        Some(BUILD) => more(&mut dust, rate / 3),
        Some(SOW | BURY | CHOP) => more(&mut dirt, rate),
        Some(HEAL | SCRUB) => more(&mut blood, rate),
        _ => {}
    }
    more(&mut blood, if into.blood { 14 } else { 0 });
    more(&mut dirt, if into.soil { 12 } else { 0 });
    more(&mut blood, into.bleeds.saturating_mul(rate) / 5);
    more(&mut blood, if into.hit { 50 } else { 0 });
    more(&mut blood, if into.hits { 25 } else { 0 });
    match into.told {
        Some(chronicle::SLIPPED | chronicle::FELL | chronicle::SHOVED) => more(&mut dirt, 220),
        Some(chronicle::CAVED_IN) => {
            more(&mut dust, MOST);
            more(&mut blood, 350);
        }
        Some(chronicle::ATTACKED) => more(&mut blood, 200),
        Some(chronicle::SLEW) => more(&mut blood, 600),
        _ => {}
    }
    // Washing, it is clean in some seconds (D-644); wading it takes longer, and as
    // it drinks no more than its hands and its face get wet.
    let washes = match (into.at, into.water) {
        (Some(WASH), _) if into.by_pool => rate.saturating_mul(8),
        // Far from any, it wipes itself as it can (D-697).
        (Some(WASH), _) => rate.saturating_mul(2),
        (_, true) => rate.saturating_mul(3),
        (Some(DRINK), _) => rate,
        _ => 0,
    };
    let of = |had: u32, more: u32| had.saturating_add(more).min(MOST).saturating_sub(washes);
    Grime {
        blood: of(grime.blood, blood),
        dirt: of(grime.dirt, dirt),
        dust: of(grime.dust, dust),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blood_stains_more_than_the_ground_does() {
        let of = |blood, dirt, dust| stains(Grime { blood, dirt, dust });
        assert_eq!((of(400, 0, 0), of(200, 400, 200)), (400, 500));
        assert_eq!(of(0, 0, 700), 700, "grey with dust");
        assert_eq!(of(900, 900, 900), MOST);
    }

    #[test]
    fn each_thing_one_does_and_gets_into_leaves_its_own_mark_and_water_takes_it_off() {
        let clean = Grime::default();
        let at = |task: u32| Into {
            at: Some(task),
            ..Into::default()
        };
        assert!(soiled(clean, at(MINE), 6).dust > 0);
        assert!(soiled(clean, at(BUILD), 6).dust > 0);
        assert!(soiled(clean, at(SOW), 6).dirt > 0);
        assert!(soiled(clean, at(SCRUB), 6).blood > 0);
        assert_eq!(soiled(clean, at(EAT), 6), clean);
        let told = |what: u32| Into {
            told: Some(what),
            ..Into::default()
        };
        assert!(soiled(clean, told(chronicle::SLIPPED), 6).dirt > 100);
        let roof = soiled(clean, told(chronicle::CAVED_IN), 6);
        assert!(roof.dust == MOST && roof.blood > 0);
        assert!(soiled(clean, told(chronicle::ATTACKED), 6).blood > 0);
        assert!(soiled(clean, told(chronicle::SLEW), 6).blood > 500);
        let fight = Into {
            blood: true,
            soil: true,
            bleeds: 3,
            hit: true,
            hits: true,
            ..Into::default()
        };
        let worn = soiled(clean, fight, 6);
        assert!(worn.blood > 80 && worn.dirt > 0 && worn.dust == 0);
        let wades = Into {
            water: true,
            ..Into::default()
        };
        let washes = Into {
            by_pool: true,
            ..at(WASH)
        };
        let [wet, sips, washed, wiped] =
            [wades, at(DRINK), washes, at(WASH)].map(|into| soiled(worn, into, 6).blood);
        assert!(washed < wet && wet < wiped && wiped < sips && sips < worn.blood);
    }
}
