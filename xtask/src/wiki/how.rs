//! How the colony works, from the data that makes it work (D-302): how
//! each species makes up its mind, from its rules, senses and habits and
//! the comment above each (`minds/NAME.ron`); what each role does, from
//! the vocabulary; and the colony's settings, system by system, from the
//! composition. As the rest of the wiki, nothing in it is written by
//! hand: what a page says is what the data's comments say.

use super::{
    Entry, Value, Wiki, annotations, cap, clean, esc, human, items, page, parse, plain, prose, text,
};
use std::collections::BTreeMap;

/// What a species' mind is made of, each with the comment above it.
pub(super) struct Mind {
    pub(super) species: String,
    /// The paragraphs of the comment at the head of its file.
    paragraphs: Vec<String>,
    senses: Vec<Entry>,
    pub(super) rules: Vec<Entry>,
    habits: Vec<Entry>,
}

impl Mind {
    pub(super) fn read(species: &str, text: &str) -> Result<Mind, String> {
        let value = parse(text, species)?;
        Ok(Mind {
            species: species.to_string(),
            paragraphs: paragraphs(text),
            senses: entries_in(text, &value, "senses")?,
            rules: entries_in(text, &value, "rules")?,
            habits: entries_in(text, &value, "habits")?,
        })
    }
}

/// A word of the vocabulary a formula may read (D-468).
pub(super) struct Word {
    name: String,
    /// The list it is in: `sensors`, `place_sensors` or `settings`.
    list: &'static str,
    note: String,
}

/// The lists of the vocabulary whose words formulas read, each with what
/// its words are, as a mind's page heads them.
const READ: &[(&str, &str, &str)] = &[
    (
        "sensors",
        "What it senses of itself",
        "What its formulas are worked out from: read off its body, what it carries and what it knows, each time it thinks. Whether something is so counts as 1 or 0.",
    ),
    (
        "place_sensors",
        "What it senses of a place",
        "Read off each place it weighs a task at; 0 of a place there is nothing of the kind to sense of.",
    ),
    (
        "settings",
        "What its formulas weigh by",
        "Set for the whole colony, the same for all its dwarves.",
    ),
];

/// The words of the vocabulary formulas read, each with the comment above
/// it.
pub(super) fn words(vocabulary: &str) -> Result<Vec<Word>, String> {
    let mut found = Vec::new();
    for (list, ..) in READ {
        let named = noted(vocabulary, list)?;
        found.extend(
            named
                .into_iter()
                .map(|(name, note)| Word { name, list, note }),
        );
    }
    Ok(found)
}

/// A formula in its parts: each name in it, and what is between them.
fn parts(formula: &str) -> Vec<(bool, &str)> {
    let named = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut rest = formula;
    while let Some(first) = rest.chars().next() {
        let name = named(first);
        let end = rest.find(|c| named(c) != name).unwrap_or(rest.len());
        found.push((name, &rest[..end]));
        rest = &rest[end..];
    }
    found
}

/// Where what `name` names is told of on a mind's page.
fn entry(name: &str) -> String {
    format!("is-{name}")
}

impl Mind {
    /// Where the page tells of `name`, a name in a formula: what it makes
    /// of what it senses, a word of the vocabulary, or the task of a rule;
    /// none of a number, nor of `min` and `max`.
    fn told(&self, words: &[Word], name: &str) -> Option<String> {
        let known = self.senses.iter().any(|sense| sense.name() == name)
            || words.iter().any(|word| word.name == name);
        if known {
            return Some(entry(name));
        }
        self.rules
            .iter()
            .find(|rule| text(&rule.fields, "task") == name)
            .map(|rule| super::topics::anchor(rule.name()))
    }

    /// `formula` as HTML, each name in it leading to where the page tells
    /// of it (D-468).
    fn formula(&self, words: &[Word], formula: &str) -> String {
        let shown: String = parts(formula)
            .into_iter()
            .map(|(name, part)| {
                let told = self.told(words, part).filter(|_| name);
                told.map_or_else(
                    || esc(part),
                    |at| format!(r##"<a href="#{at}">{}</a>"##, esc(part)),
                )
            })
            .collect();
        format!("<code>{shown}</code>")
    }

    /// Whether any formula the page shows reads `name`.
    fn reads(&self, name: &str) -> bool {
        let senses = self.senses.iter().map(|sense| text(&sense.fields, "is"));
        let rules = self.rules.iter().flat_map(|rule| {
            ["when", "score", "pays"]
                .into_iter()
                .map(|key| text(&rule.fields, key))
        });
        senses
            .chain(rules)
            .flat_map(parts)
            .any(|(named, part)| named && part == name)
    }
}

/// The groups a mind page lists its rules in, by the task each offers;
/// a task named in none is under "Other".
const GROUPS: &[(&str, &[&str])] = &[
    (
        "Its needs",
        &["drink", "eat", "sleep", "rough", "chat", "unwind"],
    ),
    (
        "Its work",
        &[
            "mine", "craft", "build", "draft", "haul", "help", "stock", "forage", "chop",
            "furnish", "store", "return",
        ],
    ),
    ("Trade", &["sell", "buy", "deal", "tend"]),
    (
        "The colony and the others",
        &["feed", "direct", "settle", "pay", "try", "steal"],
    ),
    ("Keeping dry", &["mop", "wring", "wipe"]),
];

fn group_of(task: &str) -> &'static str {
    GROUPS
        .iter()
        .find(|(_, tasks)| tasks.contains(&task))
        .map_or("Other", |(group, _)| group)
}

impl Wiki {
    pub(super) fn creature_tile(&self, species: &str) -> &str {
        self.creatures
            .iter()
            .find(|creature| creature.name == species)
            .map_or("", |creature| creature.tile.as_str())
    }

    /// The cards of the pages on how the colony works, for the index.
    pub(super) fn how_cards(&self) -> String {
        let minds: String = self
            .minds
            .iter()
            .map(|mind| {
                let species = &mind.species;
                self.card(
                    &format!("mind-{species}.html"),
                    self.creature_tile(species),
                    &format!("how a {species} decides"),
                    "mind rules senses habits needs",
                )
            })
            .collect();
        minds
            + &self.card(
                "settings.html",
                self.drawn(&self.settings_tile),
                "the colony's settings",
                "systems",
            )
            + &self.topic_cards()
    }

    /// How a species makes up its mind: its rules, by what they are for,
    /// what it senses, and its habits.
    pub(super) fn mind(&self, mind: &Mind) -> String {
        let species = &mind.species;
        let lead = mind.paragraphs.first().map_or("", String::as_str);
        let mut body = self.head(
            self.creature_tile(species),
            &format!("how a {species} decides"),
            "Mind",
            lead,
        );
        // How a rule is weighed, and, folded away, how the rest is written.
        if let Some(rules) = mind.paragraphs.get(1) {
            body += &format!(r#"<p class="note">{}</p>"#, prose(rules));
        }
        let rest: String = mind
            .paragraphs
            .iter()
            .skip(2)
            .map(|paragraph| format!("<p>{}</p>", prose(paragraph)))
            .collect();
        if !rest.is_empty() {
            body += &format!(
                r#"<details class="note"><summary>How a mind is written</summary>{rest}</details>"#
            );
        }
        let groups = GROUPS
            .iter()
            .map(|(group, _)| *group)
            .chain(std::iter::once("Other"));
        for group in groups {
            let rules: String = mind
                .rules
                .iter()
                .filter(|rule| group_of(text(&rule.fields, "task")) == group)
                .map(|entry| rule(entry, mind, &self.words))
                .collect();
            if !rules.is_empty() {
                body += &format!("<h2>{group}</h2>{rules}");
            }
        }
        let senses: String = mind
            .senses
            .iter()
            .map(|sense| {
                format!(
                    r#"<tr id="{}"><th><code>{}</code></th><td>{}<br>{}</td></tr>"#,
                    entry(sense.name()),
                    esc(sense.name()),
                    prose(&sense.note),
                    mind.formula(&self.words, text(&sense.fields, "is"))
                )
            })
            .collect();
        body += &format!(
            r#"<h2>What it makes of what it senses</h2><p class="muted">Worked out in order, before it weighs its rules; each may read those above it. A name in a formula, here and above, leads to what it is.</p><table class="facts terms">{senses}</table>"#
        );
        body += &self.read_by(mind);
        let habits: String = mind.habits.iter().map(habit).collect();
        body += &format!(
            r#"<h2>How it goes about it</h2><p class="muted">What each part of its body does while a habit holds: the first of its own that holds.</p><ul>{habits}</ul>"#
        );
        page(&format!("how a {species} decides"), &body)
    }

    /// The words of the vocabulary the formulas of `mind` read, list by
    /// list, each with what it is, and a setting's value (D-468).
    fn read_by(&self, mind: &Mind) -> String {
        let tuning = parse::<Value>(&self.tuning, "tuning").unwrap_or(Value::Unit);
        let value = |name: &str| {
            // The urges are tuned by the needs' own names (D-132).
            let key = name.strip_suffix("_urge").unwrap_or(name);
            super::get(&tuning, key).map(plain)
        };
        READ.iter()
            .map(|(list, title, about)| {
                let rows: String = self
                    .words
                    .iter()
                    .filter(|word| word.list == *list && mind.reads(&word.name))
                    .map(|word| {
                        let set = value(&word.name)
                            .filter(|_| *list == "settings")
                            .map(|value| {
                                format!(r#"<br><a href="settings.html#tuning">Set</a> to <code>{value}</code>."#)
                            })
                            .unwrap_or_default();
                        format!(
                            r#"<tr id="{}"><th><code>{}</code></th><td>{}{set}</td></tr>"#,
                            entry(&word.name),
                            esc(&word.name),
                            prose(&word.note)
                        )
                    })
                    .collect();
                format!(
                    r#"<h2>{title}</h2><p class="muted">{about}</p><table class="facts terms">{rows}</table>"#
                )
            })
            .collect()
    }

    /// The tuning every system is given (D-390): each setting with the
    /// comment above its line.
    fn tuning_rows(&self) -> Result<String, String> {
        let value = parse(&self.tuning, "tuning")?;
        let value = &value;
        // As a system's settings are written, a block of their own.
        let block: String = std::iter::once("        (\n".to_string())
            .chain(self.tuning.lines().map(|line| format!("        {line}\n")))
            .collect();
        let rows: String = setting_lines(&block)
            .into_iter()
            .flatten()
            .flat_map(|(keys, note)| {
                let count = keys.len();
                keys.into_iter().enumerate().map(move |(place, key)| {
                    let shown = super::get(value, &key).map(plain).unwrap_or_default();
                    let note = match place {
                        0 => format!(r#"<td rowspan="{count}">{}</td>"#, prose(&note)),
                        _ => String::new(),
                    };
                    format!(
                        "<tr><th><code>{}</code></th><td>{shown}</td>{note}</tr>",
                        esc(&key)
                    )
                })
            })
            .collect();
        Ok(format!(
            r#"<h2 id="tuning">Shared by all its systems</h2><p class="note">{}</p><table class="facts">{rows}</table>"#,
            prose(&header(&self.tuning))
        ))
    }

    /// The colony's settings: its pace, and each system with what it is
    /// for and the settings it is given.
    pub(super) fn settings(&self) -> Result<String, String> {
        let composition = &self.composition;
        let value = parse(composition, "composition")?;
        let systems = entries_in(composition, &value, "systems")?;
        let lines = setting_lines(list_slice(composition, "systems").unwrap_or_default());
        let mut body = self.head(
            self.drawn(&self.settings_tile),
            "the colony's settings",
            "Settings",
            &header(composition),
        );
        let top = field_notes(composition);
        let rows: String = ["ticks_per_second", "seed"]
            .iter()
            .filter_map(|key| {
                let shown = super::get(&value, key).map(plain)?;
                let note = top.get(*key).map_or(String::new(), |note| prose(note));
                Some(format!(
                    "<tr><th><code>{key}</code></th><td>{shown}</td><td>{note}</td></tr>"
                ))
            })
            .collect();
        body += &format!(r#"<table class="facts">{rows}</table>"#);
        body += &self.tuning_rows()?;
        body += r#"<p class="muted">The systems, in the order they run each tick, each given the tuning above and, over it, its own settings. The game's code holds none (D-390).</p>"#;
        for (system, lines) in systems.iter().zip(lines) {
            let name = system.name();
            body += &format!(r#"<h2 id="{0}">{0}</h2>"#, esc(name));
            body += &self.topics_of(name);
            // Every system has its comment, as the wiki's test asks.
            body += &format!(r#"<p class="note">{}</p>"#, prose(&system.note));
            let config = match system.fields.get("config") {
                Some(Value::Map(map)) => Some(map),
                _ => None,
            };
            let rows: String = lines
                .iter()
                .flat_map(|(keys, note)| {
                    keys.iter().enumerate().map(move |(place, key)| {
                        let shown = config
                            .and_then(|map| map.get(&Value::String(key.clone())))
                            .map(plain)
                            .unwrap_or_default();
                        let note = match place {
                            0 => format!(r#"<td rowspan="{}">{}</td>"#, keys.len(), prose(note)),
                            _ => String::new(),
                        };
                        format!(
                            "<tr><th><code>{}</code></th><td>{shown}</td>{note}</tr>",
                            esc(key)
                        )
                    })
                })
                .collect();
            if !rows.is_empty() {
                body += &format!(r#"<table class="facts">{rows}</table>"#);
            }
        }
        Ok(page("the colony's settings", &body))
    }
}

/// A rule: what it is called and for, the task it offers and where, and,
/// folded away, how it is weighed.
fn rule(entry: &Entry, mind: &Mind, words: &[Word]) -> String {
    let fields = &entry.fields;
    let mut does = format!("Does: <b>{}</b>", esc(&human(text(fields, "task"))));
    let places = text(fields, "places");
    if !places.is_empty() && places != "nowhere" {
        does += &format!(" · at: {}", esc(&human(places)));
    }
    let rows: String = [("when", "When"), ("score", "Scores"), ("pays", "Pays")]
        .iter()
        .filter(|(key, _)| !text(fields, key).is_empty())
        .map(|(key, label)| {
            format!(
                "<tr><th>{label}</th><td>{}</td></tr>",
                mind.formula(words, text(fields, key))
            )
        })
        .collect();
    let note = if entry.note.is_empty() {
        String::new()
    } else {
        format!("<p>{}</p>", prose(&entry.note))
    };
    format!(
        r#"<div class="rule" id="{}"><h3>{}</h3>{note}<p class="muted">{does}</p><details><summary>Weighed as</summary><table class="facts">{rows}</table></details></div>"#,
        super::topics::anchor(entry.name()),
        esc(&cap(entry.name()))
    )
}

/// A habit: what it is called, the part it drives, and what it is for.
fn habit(entry: &Entry) -> String {
    let part = text(&entry.fields, "part");
    let part = if part.is_empty() {
        String::new()
    } else {
        format!(r#" <span class="muted">(its {})</span>"#, esc(part))
    };
    let note = if entry.note.is_empty() {
        String::new()
    } else {
        format!(": {}", prose(&entry.note))
    };
    format!("<li><b>{}</b>{part}{note}</li>", esc(entry.name()))
}

/// A creature's `holds` or `nature`, in words: a pair of numbers as so
/// much of the most it holds, or as the bounds it is drawn within.
pub(super) fn amounts(key: &str, value: &Value) -> String {
    let words = |value: &Value| -> String {
        match value {
            Value::Seq(pair) if pair.len() == 2 => {
                let (first, second) = (plain(&pair[0]), plain(&pair[1]));
                match key {
                    "nature" => format!("{first} to {second}"),
                    _ => format!("{first} of {second}"),
                }
            }
            Value::Map(map) => map
                .iter()
                .map(|(name, value)| match value {
                    Value::Seq(pair) if pair.len() == 2 => {
                        let (first, second) = (plain(&pair[0]), plain(&pair[1]));
                        format!("{} {first} of {second}", plain(name))
                    }
                    _ => format!("{} {}", plain(name), plain(value)),
                })
                .collect::<Vec<_>>()
                .join("; "),
            other => plain(other),
        }
    };
    let rows: String = match value {
        Value::Map(map) => map
            .iter()
            .map(|(name, value)| {
                format!(
                    "<tr><th>{}</th><td>{}</td></tr>",
                    esc(&cap(&human(&plain(name)))),
                    esc(&words(value))
                )
            })
            .collect(),
        _ => String::new(),
    };
    format!(r#"<table class="facts">{rows}</table>"#)
}

/// The species with a mind, from the vocabulary's `species`.
pub(super) fn species(vocabulary: &str) -> Result<Vec<String>, String> {
    let value = parse(vocabulary, "minds/vocabulary.ron")?;
    match super::get(&value, "species") {
        Some(Value::Seq(names)) => Ok(names.iter().map(plain).collect()),
        _ => Err("minds/vocabulary.ron: no list `species`".to_string()),
    }
}

/// Each role of the vocabulary, with the comment above it.
pub(super) fn roles(vocabulary: &str) -> Result<BTreeMap<String, String>, String> {
    Ok(noted(vocabulary, "roles")?.into_iter().collect())
}

/// Each name of the vocabulary's list `list`, in its order, with the
/// comment above it.
fn noted(vocabulary: &str, list: &str) -> Result<Vec<(String, String)>, String> {
    let slice = list_slice(vocabulary, list)
        .ok_or_else(|| format!("minds/vocabulary.ron: no list `{list}`"))?;
    let mut found = Vec::new();
    let mut note: Vec<&str> = Vec::new();
    for line in slice.lines() {
        if let Some(comment) = line.trim().strip_prefix("//") {
            note.push(comment.trim());
            continue;
        }
        let names = line.split('"').skip(1).step_by(2);
        found.extend(names.map(|name| (name.to_string(), clean(&note.join(" ")))));
        note.clear();
    }
    Ok(found)
}

/// The entries of the list `list` of a file, `value` as parsed from its
/// `text`, each with the comment above it.
pub(super) fn entries_in(text: &str, value: &Value, list: &str) -> Result<Vec<Entry>, String> {
    let fields = items(value, list)?;
    let slice = list_slice(text, list).ok_or_else(|| format!("{list}: no list `{list}`"))?;
    let notes = annotations(slice, "");
    if notes.len() != fields.len() {
        return Err(format!(
            "{list}: {} entries on {} lines; each must be on a line of its own",
            fields.len(),
            notes.len()
        ));
    }
    Ok(fields
        .into_iter()
        .zip(notes)
        .map(|(fields, (section, note))| Entry {
            fields,
            section,
            note,
        })
        .collect())
}

/// The lines of the list `list` of a file, a field indented four spaces:
/// from its opening to its closing bracket.
fn list_slice<'a>(text: &'a str, list: &str) -> Option<&'a str> {
    let open = format!("\n    {list}: [\n");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find("\n    ]")?;
    Some(&text[start..end])
}

/// The paragraphs of the comment a file opens with, each without the
/// decisions it cites.
fn paragraphs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    for line in text.lines() {
        let Some(comment) = line.trim().strip_prefix("//") else {
            break;
        };
        let comment = comment.trim();
        if comment.is_empty() {
            found.push(clean(&paragraph.join(" ")));
            paragraph.clear();
        } else {
            paragraph.push(comment);
        }
    }
    found.push(clean(&paragraph.join(" ")));
    found.retain(|paragraph| !paragraph.is_empty());
    found
}

/// The first paragraph of the comment a file opens with.
pub(super) fn header(text: &str) -> String {
    paragraphs(text).into_iter().next().unwrap_or_default()
}

/// The comment above each field of a file's outer struct, a field
/// indented four spaces.
pub(super) fn field_notes(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut note: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(comment) = line.trim().strip_prefix("//") {
            note.push(comment.trim());
            continue;
        }
        let field = line
            .strip_prefix("    ")
            .filter(|rest| rest.starts_with(|c: char| c.is_ascii_lowercase()))
            .and_then(|rest| rest.split_once(':'))
            .map(|(name, _)| name);
        if let Some(name) =
            field.filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        {
            found.insert(name.to_string(), clean(&note.join(" ")));
        }
        note.clear();
    }
    found
}

/// The settings of each system of the composition's list, line by line:
/// the keys on a line, and the comment above them, if inside the
/// system's settings.
fn setting_lines(slice: &str) -> Vec<Vec<(Vec<String>, String)>> {
    let mut systems: Vec<Vec<(Vec<String>, String)>> = Vec::new();
    let mut note: Vec<&str> = Vec::new();
    for line in slice.lines() {
        if let Some(comment) = line.trim().strip_prefix("//") {
            if line.starts_with("            ") {
                note.push(comment.trim());
            } else {
                note.clear();
            }
            continue;
        }
        if line.starts_with("        (") {
            systems.push(Vec::new());
        }
        let parts: Vec<&str> = line.split('"').collect();
        let keys: Vec<String> = (1..parts.len())
            .step_by(2)
            .filter(|&at| {
                parts
                    .get(at + 1)
                    .is_some_and(|after| after.trim_start().starts_with(':'))
            })
            .map(|at| parts[at].to_string())
            .collect();
        if let Some(lines) = systems.last_mut().filter(|_| !keys.is_empty()) {
            lines.push((keys, clean(&note.join(" "))));
        }
        note.clear();
    }
    systems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_file_are_read_with_their_comments() {
        let text = "// A file.\n//\n// Its second paragraph.\n(\n    // The list.\n    list: [\n        // An entry.\n        (name: \"a\"),\n        (name: \"b\"),\n    ],\n    other: 3,\n)\n";
        assert_eq!(paragraphs(text), ["A file.", "Its second paragraph."]);
        assert_eq!(header(text), "A file.");
        assert_eq!(header("(a: 1)"), "");
        let notes = field_notes(text);
        assert_eq!(notes["list"], "The list.");
        assert_eq!(notes["other"], "");
        assert!(list_slice(text, "none").is_none());
        let value = parse(text, "file").unwrap();
        let entries = entries_in(text, &value, "list").unwrap();
        assert_eq!(entries[0].note, "An entry.");
        assert_eq!(entries[1].note, "");
        assert_eq!(
            entries_in("(list: [])", &parse("(list: [])", "f").unwrap(), "list")
                .err()
                .unwrap(),
            "list: no list `list`"
        );
        let crowded = "(\n    list: [\n        (name: \"a\"), (name: \"b\"),\n    ],\n)";
        assert!(
            entries_in(crowded, &parse(crowded, "f").unwrap(), "list")
                .err()
                .unwrap()
                .contains("each must be on a line of its own")
        );
    }

    #[test]
    fn roles_species_and_settings_are_read_with_their_comments() {
        let vocabulary = "(\n    species: [\"dwarf\"],\n    roles: [\n        // Digs (D-1).\n        \"miner\",\n        \"cook\", \"brewer\",\n    ],\n)";
        assert_eq!(species(vocabulary).unwrap(), ["dwarf"]);
        assert!(species("(roles: [])").err().unwrap().contains("species"));
        assert!(species("(").is_err());
        let roles = roles(vocabulary).unwrap();
        assert_eq!(roles["miner"], "Digs.");
        assert_eq!(roles["brewer"], "");
        assert!(
            super::roles("(species: [])")
                .err()
                .unwrap()
                .contains("roles")
        );
        let systems = "        // The first.\n        (name: \"a\", config: {\"x\": 1,\n            // The y and z.\n            \"y\": 2, \"z\": 3,\n        }),\n        (name: \"b\"),\n";
        let lines = setting_lines(systems);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0][0], (vec!["x".to_string()], String::new()));
        assert_eq!(
            lines[0][1],
            (
                vec!["y".to_string(), "z".to_string()],
                "The y and z.".to_string()
            )
        );
        assert!(lines[1].is_empty());
    }

    #[test]
    fn a_name_in_a_formula_leads_to_what_it_is() {
        // D-468.
        let vocabulary = "(\n    sensors: [\n        // The water it holds.\n        \"held\", \"most\",\n    ],\n    place_sensors: [\n        \"away\",\n    ],\n    settings: [\n        \"urge\",\n    ],\n)";
        let words = words(vocabulary).unwrap();
        assert_eq!(words.len(), 4);
        assert_eq!(
            (words[0].list, words[0].note.as_str()),
            ("sensors", "The water it holds.")
        );
        assert!(super::words("(sensors: [])").is_err());
        let mind = "// A mind.\n(\n    senses: [\n        (name: \"thirst\", is: \"max(most - held, 0) * 2\"),\n    ],\n    rules: [\n        (name: \"have a drink\", task: \"drink\", when: \"task == drink && thirst > 0\"),\n    ],\n    habits: [\n        (name: \"rest\"),\n    ],\n)";
        let mind = Mind::read("dwarf", mind).unwrap();
        assert_eq!(
            mind.formula(&words, "max(most - held, 0) * 2"),
            r##"<code>max(<a href="#is-most">most</a> - <a href="#is-held">held</a>, 0) * 2</code>"##
        );
        assert_eq!(
            mind.formula(&words, "drink && thirst > 0"),
            r##"<code><a href="#rule-have-a-drink">drink</a> &amp;&amp; <a href="#is-thirst">thirst</a> &gt; 0</code>"##
        );
        assert!(mind.reads("held") && mind.reads("thirst"));
        assert!(!mind.reads("away"), "in no formula of its own");
    }

    #[test]
    fn amounts_read_as_words() {
        let holds: Value =
            ron::from_str("(body: (energy: (2, 3), sweat: 1), stomach: 4, fat: (1, 5))").unwrap();
        let shown = amounts("holds", &holds);
        assert!(shown.contains("energy 2 of 3; sweat 1"));
        assert!(shown.contains("<th>Stomach</th><td>4</td>"));
        assert!(shown.contains("1 of 5"));
        let nature: Value = ron::from_str("(work: (100, 220))").unwrap();
        assert!(amounts("nature", &nature).contains("100 to 220"));
        assert_eq!(
            amounts("nature", &Value::Unit),
            r#"<table class="facts"></table>"#
        );
        assert_eq!(group_of("mine"), "Its work");
        assert_eq!(group_of("dance"), "Other");
    }
}
