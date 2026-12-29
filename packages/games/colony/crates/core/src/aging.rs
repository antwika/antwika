//! Growing old (D-523): every dwarf has its years, and when they are up its
//! heart gives out. A colony lives on in its children.

use super::*;

antwika_abi::reads! {
    /// The components `aging` reads.
    pub struct AgingReads {
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
        species: crate::Species,
    }
}

antwika_abi::writes! {
    /// The components `aging` writes, and spawns.
    pub struct AgingWrites {
        age: crate::Age,
        harm: crate::Harm,
        temper: crate::Temper,
        brawn: crate::Brawn,
        stiff: crate::Stiff,
    }
    spawns {
        note: crate::Note,
    }
}

/// How long dwarves live, as the settings say: the ticks of a `year`, and
/// the years the shortest lived and the longest lived have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Years {
    pub year: u32,
    pub least: u32,
    pub most: u32,
}

impl Years {
    /// The age of one `years` old at `now`, to live by the draw `roll`.
    pub fn aged(&self, years: u32, now: u32, roll: u32) -> Age {
        let span = self.most.saturating_sub(self.least).saturating_add(1);
        let lives = self
            .least
            .saturating_add(roll.checked_rem(span).unwrap_or(0))
            .max(years.saturating_add(1));
        let ticks = |years: u32| years.saturating_mul(self.year);
        let signed = |ticks: u32| i32::try_from(ticks).unwrap_or(i32::MAX);
        Age {
            born: signed(now).saturating_sub(signed(ticks(years))),
            years,
            dies: now.saturating_add(ticks(lives.saturating_sub(years))),
        }
    }

    /// How many years old one `born` then is at `now`.
    pub fn at(&self, born: i32, now: u32) -> u32 {
        let lived = i64::from(now).saturating_sub(i64::from(born)).max(0);
        u32::try_from(lived)
            .unwrap_or(u32::MAX)
            .checked_div(self.year)
            .unwrap_or(0)
    }
}

/// What the years take of a dwarf (D-536): past `from`, `wanes` tenths of a
/// hundredth a year of its strength and its pace at work, down to `least`
/// hundredths, and `stiffens` hundredths a year more for each step it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frailty {
    pub from: u32,
    pub wanes: u32,
    pub least: u32,
    pub stiffens: u32,
}

impl Frailty {
    /// As the settings `get` gives say.
    ///
    /// # Errors
    ///
    /// One missing.
    pub fn of(get: impl Fn(&str) -> Result<u32, u32>) -> Result<Self, u32> {
        Ok(Self {
            from: get("frail_from")?,
            wanes: get("wanes")?,
            least: get("frail_least")?,
            stiffens: get("stiffens")?,
        })
    }

    /// The years one of `years` is past its prime.
    pub fn past(&self, years: u32) -> u32 {
        years.saturating_sub(self.from)
    }

    /// Its strength and pace at work, in hundredths of its prime.
    pub fn vigour(&self, years: u32) -> u32 {
        nature::PLAIN
            .saturating_sub(self.past(years).saturating_mul(self.wanes) / 10)
            .max(self.least)
    }

    /// How much longer it takes a step, in hundredths.
    pub fn stiffness(&self, years: u32) -> u32 {
        self.past(years).saturating_mul(self.stiffens)
    }
}

/// How a birthday past its prime shifts a dwarf's temper (D-536), by the
/// draw `roll`: not at all, a little, `light` hundredths of a trait, or, one
/// in `heavy_odds`, by `heavy` hundredths. The older the harder to move: it
/// works less, cares less or more, and talks less or more; what it was
/// changed, and whether heavily.
pub fn shifted(
    temper: Temper,
    roll: u32,
    (light, heavy, heavy_odds): (u32, u32, u32),
) -> (Temper, Option<bool>) {
    let hard = roll.checked_rem(heavy_odds.max(1)) == Some(0);
    let by = if hard { heavy } else { light };
    let more = |value: u32| value.saturating_add(value.saturating_mul(by) / 100);
    let less = |value: u32| value.saturating_sub(value.saturating_mul(by) / 100).max(1);
    let mut now = temper;
    match (roll >> 8) % 7 {
        0 => now.work = less(temper.work),
        1 => now.sloth = more(temper.sloth),
        2 => now.care = less(temper.care),
        3 => now.care = more(temper.care),
        4 => now.talk = less(temper.talk),
        5 => now.talk = more(temper.talk),
        _ => now.thrift = more(temper.thrift),
    }
    // Two birthdays in three leave it as it was, but for a heavy blow.
    let moved = hard || (roll >> 16).is_multiple_of(3);
    if moved {
        (now, Some(hard))
    } else {
        (temper, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_its_prime_a_dwarf_wanes_and_stiffens_a_little_a_year() {
        let frailty = Frailty {
            from: 50,
            wanes: 12,
            least: 50,
            stiffens: 1,
        };
        assert_eq!((frailty.vigour(30), frailty.stiffness(30)), (100, 0));
        assert_eq!((frailty.vigour(80), frailty.stiffness(80)), (64, 30));
        assert_eq!(frailty.vigour(200), 50, "no less");
        assert!(Frailty::of(|_| Err(2)).is_err());
    }

    #[test]
    fn a_birthday_shifts_a_temper_lightly_seldom_heavily_and_most_often_not() {
        let even = Temper {
            work: 200,
            care: 200,
            thrift: 200,
            sloth: 200,
            talk: 200,
        };
        let by = (5, 30, 20);
        // A draw's low part says how heavily, the next what, the last if.
        let light = |what: u32| shifted(even, 1 + (what << 8), by).0;
        assert_eq!(light(0).work, 190);
        assert_eq!(light(1).sloth, 210);
        assert_eq!((light(2).care, light(3).care), (190, 210));
        assert_eq!((light(4).talk, light(5).talk), (190, 210));
        assert_eq!(light(6).thrift, 210);
        let heavy = shifted(even, 1 << 16, by);
        assert_eq!(heavy.1, None, "one of the two in three");
        let heavy = shifted(even, 0, by);
        assert_eq!((heavy.0.work, heavy.1), (140, Some(true)));
    }

    #[test]
    fn a_dwarf_has_its_years_and_no_more() {
        let years = Years {
            year: 100,
            least: 60,
            most: 69,
        };
        let age = years.aged(20, 1000, 3);
        assert_eq!((age.born, age.years, age.dies), (-1000, 20, 5300));
        assert_eq!(years.at(age.born, 1000), 20);
        assert_eq!(years.at(age.born, 1099), 20);
        assert_eq!(years.at(age.born, 1100), 21);
        // One that comes older than it was drawn to live has a year yet.
        assert_eq!(years.aged(90, 0, 0).dies, 100);
        assert_eq!(years.at(500, 0), 0);
    }
}
