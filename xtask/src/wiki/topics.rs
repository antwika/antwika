//! The wiki's overviews of how the colony works (D-303), one page a
//! topic of `data/wiki/topics.ron`. A topic only names what it is about:
//! systems, components, tasks and roles. What its page says comes from
//! their comments: each system's above it in the composition, each
//! component's at the head of its schema, each rule's in the dwarf's
//! mind, each role's in the vocabulary.

use super::how::header;
use super::{Wiki, esc, human, page, parse, prose, text};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(super) struct Topics {
    pub(super) topics: Vec<Topic>,
    /// What the settings page is drawn by (D-315).
    pub(super) settings: String,
    /// What each role that works at no workshop is drawn by.
    roles: Vec<RoleTile>,
}

#[derive(Deserialize)]
struct RoleTile {
    role: String,
    tile: String,
}

impl Topics {
    pub(super) fn role_tiles(&self) -> BTreeMap<String, String> {
        self.roles
            .iter()
            .map(|role| (role.role.clone(), role.tile.clone()))
            .collect()
    }
}

/// What a topic is about.
#[derive(Deserialize)]
pub(super) struct Topic {
    pub(super) name: String,
    /// The thing or workshop it is drawn by (D-315).
    pub(super) tile: String,
    pub(super) title: String,
    pub(super) systems: Vec<String>,
    pub(super) schemas: Vec<String>,
    tasks: Vec<String>,
    roles: Vec<String>,
}

/// The topics of `text`, and what the pages with nothing of their own
/// are drawn by.
pub(super) fn read(text: &str) -> Result<Topics, String> {
    parse::<Topics>(text, "wiki/topics.ron")
}

/// The description of each component, from the comment its schema opens
/// with, by the schema's file name.
pub(super) fn schema_notes(schemas: &[(String, String)]) -> BTreeMap<String, String> {
    schemas
        .iter()
        .map(|(name, text)| (name.clone(), header(text)))
        .collect()
}

/// A rule's anchor on its mind's page.
pub(super) fn anchor(name: &str) -> String {
    format!("rule-{}", name.replace(' ', "-"))
}

impl Wiki {
    /// That every topic names only systems, components, tasks and roles
    /// there are: a name gone stale is an error, not a hole in a page.
    pub(super) fn check_topics(&self) -> Result<(), String> {
        let systems = self.system_notes()?;
        let tasks: Vec<&str> = self
            .minds
            .iter()
            .flat_map(|mind| mind.rules.iter())
            .map(|rule| text(&rule.fields, "task"))
            .collect();
        for topic in &self.topics {
            let unknown = |what: &str, names: &[String], known: &dyn Fn(&str) -> bool| {
                names
                    .iter()
                    .find(|name| !known(name))
                    .map(|name| format!("wiki/topics.ron: {} names no {what} `{name}`", topic.name))
            };
            let found = unknown("system", &topic.systems, &|name| systems.contains_key(name))
                .or_else(|| {
                    unknown("schema", &topic.schemas, &|name| {
                        self.schemas.contains_key(name)
                    })
                })
                .or_else(|| unknown("task", &topic.tasks, &|name| tasks.contains(&name)))
                .or_else(|| unknown("role", &topic.roles, &|name| self.roles.contains(name)));
            if let Some(error) = found {
                return Err(error);
            }
        }
        Ok(())
    }

    /// Each system of the composition, with the comment above it.
    pub(super) fn system_notes(&self) -> Result<BTreeMap<String, String>, String> {
        let value = parse(&self.composition, "composition")?;
        let systems = super::how::entries_in(&self.composition, &value, "systems")?;
        Ok(systems
            .into_iter()
            .map(|system| (system.name().to_string(), system.note))
            .collect())
    }

    /// The topics a system belongs to, linked.
    pub(super) fn topics_of(&self, system: &str) -> String {
        let links: Vec<String> = self
            .topics
            .iter()
            .filter(|topic| topic.systems.iter().any(|name| name == system))
            .map(|topic| {
                format!(
                    r#"<a href="topic-{}.html">{}</a>"#,
                    topic.name,
                    esc(&topic.title)
                )
            })
            .collect();
        // Every system belongs to a topic at least, as the wiki's test asks.
        format!(r#"<p class="muted">Part of: {}.</p>"#, links.join(", "))
    }

    /// A topic's page: the systems that run it, what the colony keeps of
    /// it, who does it, and what a dwarf does about it.
    pub(super) fn topic(&self, topic: &Topic) -> Result<String, String> {
        let systems = self.system_notes()?;
        let note = |name: &str| systems.get(name).map_or("", String::as_str);
        let lead = topic
            .systems
            .iter()
            .map(|name| note(name))
            .find(|note| !note.is_empty())
            .unwrap_or_default();
        let mut body = self.head(
            self.drawn(&topic.tile),
            &topic.title,
            "How the colony works",
            lead,
        );
        let item = |link: String, note: &str| match note {
            "" => format!("<li>{link}</li>"),
            _ => format!("<li>{link}: {}</li>", prose(note)),
        };
        let runs: String = topic
            .systems
            .iter()
            .map(|name| {
                let link = format!(r#"<a href="settings.html#{0}"><b>{0}</b></a>"#, esc(name));
                // The lead is said once, at the top.
                item(
                    link,
                    Some(note(name)).filter(|n| *n != lead).unwrap_or_default(),
                )
            })
            .collect();
        body += &format!(
            r#"<h2>What runs it</h2><p class="muted">The systems that run it each tick, linked to their settings.</p><ul>{runs}</ul>"#
        );
        let kept: String = topic
            .schemas
            .iter()
            .map(|name| {
                let link = format!("<b>{}</b>", esc(&super::cap(&human(name))));
                item(link, self.schemas.get(name).map_or("", String::as_str))
            })
            .collect();
        body += &format!("<h2>What the colony keeps track of</h2><ul>{kept}</ul>");
        let roles: String = topic
            .roles
            .iter()
            .map(|role| {
                item(
                    self.link(role),
                    self.role_notes.get(role).map_or("", String::as_str),
                )
            })
            .collect();
        if !roles.is_empty() {
            body += &format!("<h2>Who does it</h2><ul>{roles}</ul>");
        }
        let rules: String = self
            .minds
            .iter()
            .filter(|mind| mind.species == "dwarf")
            .flat_map(|mind| mind.rules.iter())
            .filter(|rule| {
                topic
                    .tasks
                    .iter()
                    .any(|task| task == text(&rule.fields, "task"))
            })
            .map(|rule| {
                let name = rule.name();
                let link = format!(
                    r#"<a href="mind-dwarf.html#{}">{}</a>"#,
                    anchor(name),
                    esc(&super::cap(name))
                );
                item(link, &rule.note)
            })
            .collect();
        if !rules.is_empty() {
            body += &format!(
                r#"<h2>What a dwarf does about it</h2><p class="muted">The rules of <a href="mind-dwarf.html">how a dwarf decides</a> that offer this work.</p><ul>{rules}</ul>"#
            );
        }
        Ok(page(&topic.title, &body))
    }

    /// The cards of the topics, for the index.
    pub(super) fn topic_cards(&self) -> String {
        self.topics
            .iter()
            .map(|topic| {
                let search = format!("{} {}", topic.systems.join(" "), topic.schemas.join(" "));
                self.card(
                    &format!("topic-{}.html", topic.name),
                    self.drawn(&topic.tile),
                    &topic.title,
                    &search,
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_are_read_and_name_their_anchors() {
        let topics = read(
            r#"(topics: [(name: "a", tile: "t", title: "A", systems: ["s"], schemas: [], tasks: [], roles: [])], settings: "u", roles: [(role: "r", tile: "v")])"#,
        )
        .unwrap();
        assert_eq!(topics.topics[0].systems, ["s"]);
        assert_eq!(topics.role_tiles()["r"], "v");
        assert!(read("(").err().unwrap().starts_with("wiki/topics.ron"));
        assert_eq!(anchor("buy a meal"), "rule-buy-a-meal");
        let notes = schema_notes(&[(
            "bed".to_string(),
            "// A bed (D-1).\n(name: \"Bed\")".to_string(),
        )]);
        assert_eq!(notes["bed"], "A bed.");
    }
}
