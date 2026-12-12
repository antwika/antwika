//! The wiki's home page (D-315): where to start, how the colony works,
//! and things worth a look, each picked from the data by a rule: the
//! finest things by what they fetch, those longest in the making, what the
//! deepest rock leaves, the workshops with the most recipes, and the
//! creatures. Nothing on it is written by hand but the rules' titles.

use super::{Wiki, esc, page};
use std::collections::{BTreeMap, BTreeSet};

/// How many of each list the home page shows.
const FEW: usize = 8;

impl Wiki {
    /// A section of the home page: a title, why these, and their cards.
    pub(super) fn shelf(title: &str, why: &str, cards: &str) -> String {
        if cards.is_empty() {
            return String::new();
        }
        format!(
            r#"<section class="group"><h2>{}</h2><p class="muted">{}</p><div class="cards">{cards}</div></section>"#,
            esc(title),
            esc(why)
        )
    }

    fn kind_card(&self, name: &str) -> String {
        self.card(&format!("kind-{name}.html"), self.kind_tile(name), name, "")
    }

    pub(super) fn home(&self) -> String {
        let mut body = format!(
            r#"<h1>Colony wiki</h1><p class="muted">{} things, {} workshops, {} roles, {} creatures and how they all work, made from the colony's data.</p>"#,
            self.kinds.len(),
            self.workshops.len(),
            self.roles.len(),
            self.creatures.len()
        );
        let start = [
            self.card(
                "mind-dwarf.html",
                self.creature_tile("dwarf"),
                "how a dwarf decides",
                "",
            ),
            self.card("rock.html", "ore", "the rock", ""),
            self.card(
                "settings.html",
                self.drawn(&self.settings_tile),
                "the colony's settings",
                "",
            ),
            self.card("catalogue.html", self.drawn("pick"), "every thing", ""),
            self.card(
                "scenes.html",
                self.drawn("hourglass"),
                "the scene tests",
                "",
            ),
        ]
        .concat();
        body += &Self::shelf(
            "Start here",
            "How a dwarf makes up its mind, what the rock holds, the settings, the catalogue of everything, and the scene tests to watch.",
            &start,
        );
        body += &Self::shelf(
            "How the colony works",
            "Each part of the colony: what runs it, what it keeps track of, and what the dwarves do about it.",
            &self.topic_cards(),
        );
        // The finest things: what they fetch.
        let mut finest: Vec<(i64, &str)> = self
            .kinds
            .iter()
            .filter_map(|kind| Some((kind.int("worth")?, kind.name())))
            .collect();
        finest.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let cards: String = finest
            .iter()
            .take(FEW)
            .map(|&(_, name)| self.kind_card(name))
            .collect();
        body += &Self::shelf("The finest things", "What fetches the most coins.", &cards);
        // Longest in the making: the most steps from what the rock and the
        // cave give.
        let mut longest: Vec<(usize, &str)> = self
            .kinds
            .iter()
            .map(|kind| {
                let steps = self
                    .chain(kind.name(), false)
                    .keys()
                    .max()
                    .copied()
                    .unwrap_or(0);
                (steps, kind.name())
            })
            .filter(|&(steps, _)| steps > 0)
            .collect();
        longest.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let cards: String = longest
            .iter()
            .take(FEW)
            .map(|&(_, name)| self.kind_card(name))
            .collect();
        body += &Self::shelf(
            "Longest in the making",
            "The most steps of work from what is dug or grown.",
            &cards,
        );
        // What the deepest rock leaves.
        let deepest: BTreeSet<&str> = self
            .strata
            .last()
            .into_iter()
            .flat_map(|stratum| stratum.finds.iter())
            .flat_map(|(_, kinds)| kinds.iter().map(String::as_str))
            .collect();
        let cards: String = deepest.iter().map(|name| self.kind_card(name)).collect();
        let deep = self
            .strata
            .len()
            .checked_sub(1)
            .map(|place| self.levels(place));
        body += &Self::shelf(
            "Found deepest",
            &format!("What the rock leaves on {}.", deep.unwrap_or_default()),
            &cards,
        );
        // The workshops with the most recipes.
        let mut recipes: BTreeMap<&str, usize> = BTreeMap::new();
        for craft in self.crafts.iter().filter(|craft| !craft.apart) {
            *recipes.entry(craft.at.as_str()).or_insert(0) += 1;
        }
        let mut busiest: Vec<(usize, &str)> = recipes.into_iter().map(|(at, n)| (n, at)).collect();
        busiest.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        let cards: String = busiest
            .iter()
            .filter(|&&(_, at)| self.is_workshop(at))
            .take(FEW)
            .map(|&(_, at)| {
                self.card(
                    &format!("workshop-{at}.html"),
                    self.workshop_tile(at),
                    at,
                    "",
                )
            })
            .collect();
        body += &Self::shelf(
            "The busiest workshops",
            "Where the most things are made.",
            &cards,
        );
        let creatures: String = self
            .creatures
            .iter()
            .map(|c| self.card(&format!("creature-{}.html", c.name), &c.tile, &c.name, ""))
            .collect();
        body += &Self::shelf("Creatures", "Who lives in the colony.", &creatures);
        page("home", &body)
    }
}
