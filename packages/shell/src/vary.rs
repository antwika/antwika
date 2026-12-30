//! Many ways of saying one thing (D-555). A text may leave a choice open:
//! `[digs|hacks away|chips] at the rock` is three texts, and one with four
//! such choices some hundreds; which it is, is drawn by a number.

/// `text` with one of each choice it leaves open, as `lot` has it.
pub(crate) fn varied(text: &str, lot: u32) -> String {
    let mut told = String::with_capacity(text.len());
    let mut rest = text;
    let mut draw = mixed(lot);
    while let Some((before, choice)) = rest.split_once('[') {
        told.push_str(before);
        let Some((ways, after)) = choice.split_once(']') else {
            told.push('[');
            rest = choice;
            break;
        };
        let ways: Vec<&str> = ways.split('|').collect();
        draw = mixed(draw);
        told.push_str(ways[draw as usize % ways.len()]);
        rest = after;
    }
    told.push_str(rest);
    // A choice of nothing leaves two spaces.
    told.replace("  ", " ").trim().to_string()
}

/// `lot` well stirred, so that one lot after another draws other things.
pub(crate) fn mixed(lot: u32) -> u32 {
    let lot = (lot ^ (lot >> 16))
        .wrapping_add(0x9e37_79b9)
        .wrapping_mul(0x85eb_ca6b);
    let lot = (lot ^ (lot >> 13)).wrapping_mul(0xc2b2_ae35);
    lot ^ (lot >> 16)
}

/// How many texts `text` stands for.
#[cfg(test)]
pub(crate) fn ways(text: &str) -> usize {
    let choices = text.split('[').skip(1);
    choices
        .map(|it| it.split(']').next().unwrap_or("").split('|').count())
        .product()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn a_choice_left_open_is_made_another_way_each_time() {
        let text = "{who} [digs|hacks|chips] at [the|this] rock[| again].";
        let told: BTreeSet<String> = (0..200).map(|lot| varied(text, lot)).collect();
        assert_eq!((told.len(), ways(text)), (12, 12));
        assert!(told.contains("{who} digs at the rock."), "{told:?}");
        assert_eq!(varied(text, 7), varied(text, 7));
        assert_eq!(varied("As it is.", 3), "As it is.");
        assert!(varied("[|Well,] so [it goes", 0).contains("[it goes"));
    }
}
