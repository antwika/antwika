//! Plots to kill (D-693): who would plot one, when its chance has come, and what
//! comes of it. `melee` keeps them and strikes the first blow; `tasks` has the one
//! that plots creep up; `society` brings it before the judge.

use super::*;

/// What it takes to plot, as the settings say: `hate`, the least warmth, ill as it
/// is; `turns`, how many ill turns there were; `lasted`, for how long it has felt
/// anything for that one; and `cold`, the most it cares for others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malice {
    pub hate: i32,
    pub turns: u32,
    pub lasted: u32,
    pub cold: u32,
}

impl Malice {
    /// Whether one that cares so much for others, `care`, would kill whom it feels
    /// `regard` for.
    #[must_use]
    pub fn would(&self, regard: &Regard, care: u32, now: u32) -> bool {
        regard.warmth <= self.hate
            && regard.bad >= self.turns
            && now.wrapping_sub(regard.since) >= self.lasted
            && care <= self.cold
    }
}

/// How near anybody awake is too near for it, in tiles; how far off it sets out from, on whatever level;
/// and for how many ticks it lets it be once it has called it off.
pub const ALONE: u32 = 7;
pub const STALKS: u32 = 40;
pub const AGAIN: u32 = 1350;
/// Within how many tiles one awake may notice it.
pub const NOTICES: u32 = 3;
/// For how many ticks it is still found out after it struck, or the other dies of it.
pub const AFTER: u32 = 1800;
/// And for how many one that lives on says nothing yet.
pub const SPEAKS: u32 = 600;

/// What comes of one that has struck, a tick after (D-693).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Nothing yet.
    Waits,
    /// Somebody that saw it, or the one it went for, tells of it.
    Told,
    /// That one is dead, of it.
    Killed,
    /// Over and done with.
    Over,
}

/// What comes of `plot` at `now`, whom it was against alive or not, `lives`.
#[must_use]
pub fn fate(plot: &Plot, lives: bool, now: u32) -> Fate {
    let past = now.saturating_sub(plot.struck);
    let speaks = plot.seen > 0 && past >= SPEAKS / 10 || lives && past >= SPEAKS;
    match (lives, plot.told) {
        (_, false) if speaks => Fate::Told,
        (false, _) => Fate::Killed,
        _ if past >= AFTER => Fate::Over,
        _ => Fate::Waits,
    }
}

/// The plots of the column `plots`, by whom.
pub fn plots(plots: ColumnRef<'_>) -> BTreeMap<u32, Plot> {
    let all = plots.slots.iter().copied();
    all.zip(plots.values.chunks(Plot::WORDS).map(Plot::read))
        .collect()
}

/// Whom one that grieves for somebody killed unseen thinks it was: whoever hated that
/// one the most of `hated`, each and how it felt, but itself; right or wrong.
#[must_use]
pub fn suspect(hated: &[(u32, i32)], not: &[u32]) -> Option<u32> {
    let all = hated
        .iter()
        .filter(|(who, warmth)| *warmth < 0 && !not.contains(who));
    all.min_by_key(|&&(who, warmth)| (warmth, who))
        .map(|&(who, _)| who)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_cold_with_an_old_deep_hatred_would_kill() {
        let malice = Malice {
            hate: -600,
            turns: 3,
            lasted: 9000,
            cold: 350,
        };
        let regard = Regard {
            warmth: -700,
            bad: 4,
            since: 1000,
            ..Regard::default()
        };
        let would = |regard: Regard, care, now| malice.would(&regard, care, now);
        assert!(would(regard, 300, 20_000));
        assert!(!would(regard, 300, 5000), "it is new");
        assert!(!would(regard, 500, 20_000), "it cares");
        let of = |warmth, bad| Regard {
            warmth,
            bad,
            ..regard
        };
        assert!(!would(of(-400, 4), 300, 20_000) && !would(of(-700, 1), 300, 20_000));
    }

    #[test]
    fn it_is_told_by_who_saw_it_or_lives_and_else_it_is_found_dead() {
        let plot = Plot {
            struck: 1000,
            ..Plot::default()
        };
        let seen = Plot { seen: 2, ..plot };
        assert_eq!(fate(&plot, true, 1100), Fate::Waits);
        assert_eq!(fate(&plot, true, 1600), Fate::Told);
        assert_eq!(fate(&seen, true, 1060), Fate::Told);
        assert_eq!(fate(&plot, false, 1100), Fate::Killed);
        let told = Plot { told: true, ..seen };
        assert_eq!(fate(&told, true, 2000), Fate::Waits);
        assert_eq!(fate(&told, false, 2000), Fate::Killed);
        assert_eq!(fate(&told, true, 2800), Fate::Over);
    }

    #[test]
    fn one_that_grieves_suspects_whoever_hated_the_dead_the_most() {
        let hated = [(3, -200), (5, -700), (6, -700), (7, 300)];
        assert_eq!(suspect(&hated, &[9]), Some(5));
        assert_eq!(suspect(&hated, &[5, 6]), Some(3));
        assert_eq!(suspect(&hated[3..], &[]), None);
    }
}
