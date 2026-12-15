//! The colony's tuning (D-390): every weight, rate, threshold and odds its
//! code reads comes from the composition's settings, `data/tuning.ron` and
//! each system's own, none written in the code. A setting the composition
//! does not give stops the system that reads it, with [`UNTUNED`].

use antwika_abi::kernel::Kernel;

/// What a system stops with when the composition gives no setting it
/// reads, or one out of its range.
/// Not tuning: the error a system gives a setting missing (D-390).
pub(crate) const UNTUNED: u32 = 2;

/// The setting `key`, as `T`; [`UNTUNED`] if the composition gives none,
/// or one that does not fit.
pub(crate) fn tuned<T: TryFrom<i64>>(kernel: &Kernel<'_>, key: &str) -> Result<T, u32> {
    kernel
        .setting_given(key)
        .and_then(|value| T::try_from(value).ok())
        .ok_or(UNTUNED)
}

/// The colony's tuning as the composition gives a system, for unit tests:
/// read from the same files the game plays, so that no number is written
/// twice.
#[cfg(test)]
pub(crate) mod given {
    const TUNING: &str = include_str!("../data/tuning.ron");
    const COMPOSITION: &str = include_str!("../compositions/colony.ron");

    /// The number after `"key":` in `text`, if any.
    fn number_in(text: &str, key: &str) -> Option<i64> {
        let at = text.find(&format!("\"{key}\":"))?;
        let rest = text[at.saturating_add(key.len()).saturating_add(3)..].trim_start();
        let end = rest
            .char_indices()
            .find(|&(i, c)| !(c.is_ascii_digit() || (i == 0 && c == '-')))
            .map_or(rest.len(), |(i, _)| i);
        rest[..end].parse().ok()
    }

    /// The setting `key` the system `system` is given: its own, or else
    /// the tuning's.
    pub(crate) fn setting(system: &str, key: &str) -> Option<i64> {
        let own = COMPOSITION
            .find(&format!("(name: \"{system}\""))
            .map(|at| &COMPOSITION[at..])
            .map(|from| &from[..from.find("}),").unwrap_or(from.len())])
            .and_then(|block| number_in(block, key));
        own.or_else(|| number_in(TUNING, key))
    }

    /// Every `"key": number` in `text`.
    fn pairs(text: &str) -> Vec<(String, i64)> {
        text.split('"')
            .collect::<Vec<_>>()
            .windows(3)
            .filter(|w| w[2].trim_start().starts_with(':'))
            .filter_map(|w| Some((w[1].to_string(), number_in(text, w[1])?)))
            .collect()
    }

    /// The settings `system` is given, all of them: the tuning's, and
    /// over them its own, for running it alone in a test.
    pub(crate) fn config(system: &str) -> std::collections::BTreeMap<String, i64> {
        let own = COMPOSITION
            .find(&format!("(name: \"{system}\""))
            .map(|at| &COMPOSITION[at..])
            .map(|from| &from[..from.find("}),").unwrap_or(from.len())])
            .map(pairs)
            .unwrap_or_default();
        pairs(TUNING).into_iter().chain(own).collect()
    }

    /// `setting` for `system`, as a getter.
    pub(crate) fn of(system: &'static str) -> impl Fn(&str) -> Option<i64> {
        move |key| setting(system, key)
    }

    #[test]
    fn a_system_is_given_its_own_setting_over_the_tuning() {
        assert_eq!(setting("feel", "fade"), Some(600));
        assert_eq!(setting("heed", "fade"), Some(10));
        assert_eq!(setting("feel", "hard"), Some(400));
        assert_eq!(setting("feel", "nope"), None);
        assert_eq!(config("heed").get("fade"), Some(&10));
        assert_eq!(config("heed").get("hard"), Some(&400));
    }
}
