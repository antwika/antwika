//! Growing old (D-523): every dwarf has its years, and when they are up its
//! heart gives out. A colony lives on in its children.

use super::*;

antwika_abi::reads! {
    /// The components `aging` reads.
    pub struct AgingReads {
        attached: crate::Attached,
        health: crate::Health,
        vital: crate::Vital,
    }
}

antwika_abi::writes! {
    /// The components `aging` writes, and spawns.
    pub struct AgingWrites {
        age: crate::Age,
        harm: crate::Harm,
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

#[cfg(test)]
mod tests {
    use super::*;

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
