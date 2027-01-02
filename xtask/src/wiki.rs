//! The colony's wiki (D-272): a page for every kind of thing, workshop,
//! role and creature, and one for the rock, made from the colony's data as
//! it is, each drawn by its tile of the atlas as the colony draws it
//! (`appearance.ron`, `tilesets/colony.ron`).
//!
//! Nothing in it is written by hand. Every field of an entry shows on its
//! page, a field the wiki does not know by its own name; a name of a kind,
//! a workshop or a role, wherever it appears, links to its page, with its
//! sprite; the comment above an entry is its description, and a
//! `// ---- Heading ----` comment the section the entries under it are
//! listed in.

use ron::Value;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod home;
mod how;
mod scenes;
mod topics;

/// The texts the wiki is made of, as read from the colony's data folder.
pub struct Sources {
    pub kinds: String,
    pub recipes: String,
    pub apart: String,
    pub workshops: String,
    pub builds: String,
    pub strata: String,
    pub appearance: String,
    pub tileset: String,
    /// Each creature's name and its body, from `creatures/NAME.ron`.
    pub creatures: Vec<(String, String)>,
    /// The minds' vocabulary: the roles, each with what it does.
    pub vocabulary: String,
    /// Each species' name and its mind, from `minds/NAME.ron`.
    pub minds: Vec<(String, String)>,
    /// The colony's composition, with its systems' settings.
    pub composition: String,
    /// The colony's tuning, the settings all its systems are given
    /// (D-390).
    pub tuning: String,
    /// Each component's schema, by its file's name.
    pub schemas: Vec<(String, String)>,
    /// The overviews' topics, `wiki/topics.ron`.
    pub topics: String,
    /// Each scene test file's name and its text (D-316).
    pub scene_tests: Vec<(String, String)>,
    /// The names of the scene tests' recordings, if known: each test
    /// links to each of its plays, else to its first.
    pub recordings: Option<Vec<String>>,
}

impl Sources {
    /// The sources in the colony's data folder `dir`.
    pub fn read(dir: &Path) -> Result<Sources, String> {
        // Each file's lines ending in a newline alone, as a Windows
        // checkout ends them in a carriage return too (D-317).
        let read = |path: &str| read_text(&dir.join(path), path);
        let kinds = read("content/kinds.ron")?;
        let listing = std::fs::read_dir(dir.join("creatures")).map_err(|e| e.to_string())?;
        let mut creatures = Vec::new();
        for path in listing.flatten().map(|entry| entry.path()) {
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            let name = name.unwrap_or_default();
            creatures.push((name.clone(), read(&format!("creatures/{name}.ron"))?));
        }
        creatures.sort();
        let vocabulary = read("minds/vocabulary.ron")?;
        let species = how::species(&vocabulary)?;
        let mut minds = Vec::new();
        for name in species {
            let text = read(&format!("minds/{name}.ron"))?;
            minds.push((name, text));
        }
        let listing = std::fs::read_dir(dir.join("schemas")).map_err(|e| e.to_string())?;
        let mut schemas = Vec::new();
        for path in listing.flatten().map(|entry| entry.path()) {
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            let name = name.unwrap_or_default();
            schemas.push((name.clone(), read(&format!("schemas/{name}.ron"))?));
        }
        schemas.sort();
        let tests_dir = dir.join("../../../../apps/cli/tests/games/scenes");
        let listing = std::fs::read_dir(&tests_dir).map_err(|e| format!("scene tests: {e}"))?;
        let mut scene_tests = Vec::new();
        for path in listing.flatten().map(|entry| entry.path()) {
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            let name = name.unwrap_or_default();
            if name == "mod" || name == "record" {
                continue;
            }
            let text = read_text(&path, &name)?;
            scene_tests.push((name, text));
        }
        scene_tests.sort();
        Ok(Sources {
            kinds,
            recipes: read("content/recipes.ron")?,
            apart: read("content/apart.ron")?,
            workshops: read("content/workshops.ron")?,
            builds: read("content/builds.ron")?,
            strata: read("content/strata.ron")?,
            appearance: read("appearance.ron")?,
            tileset: read("tilesets/colony.ron")?,
            creatures,
            vocabulary,
            minds,
            composition: read("../compositions/colony.ron")?,
            tuning: read("tuning.ron")?,
            schemas,
            topics: read("wiki/topics.ron")?,
            scene_tests,
            recordings: None,
        })
    }
}

/// The text of the file at `path`, its lines ending as [`lf`] has them;
/// an error names it `name`.
fn read_text(path: &Path, name: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map(|text| lf(&text))
        .map_err(|error| format!("{name}: {error}"))
}

/// `text` with each line ending in a newline alone: a Windows checkout
/// ends them in a carriage return too, and the wiki finds lists by their
/// lines (D-317).
fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The wiki: its files by name, and the atlas image of the tileset, which
/// its sprites are drawn from, to be copied beside them.
pub struct Site {
    pub atlas: String,
    pub files: Vec<(String, String)>,
}

/// The wiki of `sources`.
pub fn generate(sources: &Sources) -> Result<Site, String> {
    let wiki = Wiki::new(sources)?;
    let mut files = vec![
        (
            "style.css".to_string(),
            STYLE.replace("ATLAS", &wiki.atlas.image),
        ),
        ("index.html".to_string(), wiki.home()),
        ("catalogue.html".to_string(), wiki.index()),
        ("rock.html".to_string(), wiki.rock()),
        ("settings.html".to_string(), wiki.settings()?),
        ("scenes.html".to_string(), wiki.scenes()),
        // What each scene test shows, for the web app to caption its
        // plays with.
        ("scene-notes.ron".to_string(), wiki.scene_notes()),
    ];
    for mind in &wiki.minds {
        files.push((format!("mind-{}.html", mind.species), wiki.mind(mind)));
    }
    wiki.check_topics()?;
    for topic in &wiki.topics {
        files.push((format!("topic-{}.html", topic.name), wiki.topic(topic)?));
    }
    for kind in &wiki.kinds {
        files.push((format!("kind-{}.html", kind.name()), wiki.kind(kind)));
    }
    for workshop in &wiki.workshops {
        let name = workshop.name();
        files.push((format!("workshop-{name}.html"), wiki.workshop(workshop)));
    }
    for role in &wiki.roles {
        files.push((format!("role-{role}.html"), wiki.role(role)));
    }
    for creature in &wiki.creatures {
        let name = &creature.name;
        files.push((format!("creature-{name}.html"), wiki.creature(creature)));
    }
    Ok(Site {
        atlas: wiki.atlas.image,
        files,
    })
}

/// The section of the kinds before the first heading.
const FIRST: &str = "The first catalogue";

/// What a field is called on a page, in the order the fields are listed;
/// fields not here follow, by their own names.
/// The kind the `blocks` of workshops and builds count: stone blocks.
const BLOCKS: &str = "stone-block";

const LABELS: &[(&str, &str)] = &[
    ("label", "Called"),
    ("role", "Role"),
    ("blocks", "Stone blocks"),
    ("mark", "Built at"),
    ("weight", "Weight"),
    ("stacks", "Stacks"),
    ("worth", "Worth"),
    ("edible", "Food"),
    ("drink", "Quenches"),
    ("cheer", "Cheer"),
    ("rots", "Rots"),
    ("sprouts", "Sprouts"),
    ("digs", "Digs"),
    ("tool", "Tool for"),
    ("lasts", "Lasts"),
    ("scrap", "Worn through, leaves"),
    ("mend", "Mended with"),
    ("sharpen", "Sharpened on"),
    ("garb", "Worn"),
    ("pastime", "Pastime"),
    ("decor", "Decor"),
    ("bed", "A bed"),
    ("offers", "Offers"),
    ("holds", "Holds"),
    ("soaks", "Soaks up"),
    ("timber", "Felled for"),
    ("bears", "Bears"),
    ("water", "Holds water"),
    ("seep", "Seeps"),
    ("look", "Drawn as"),
    ("tile", "Drawn as"),
];

type Fields = BTreeMap<String, Value>;

/// An entry of a list of content: its fields, the section it is under,
/// and the comment above it.
struct Entry {
    fields: Fields,
    section: String,
    note: String,
}

impl Entry {
    fn name(&self) -> &str {
        text(&self.fields, "name")
    }

    fn int(&self, key: &str) -> Option<i64> {
        self.fields.get(key).and_then(int)
    }
}

/// A recipe, or a way apart: what it takes, what it gives, where, by
/// whom, in how many ticks of work.
struct Craft {
    apart: bool,
    at: String,
    role: String,
    takes: Vec<(String, i64)>,
    gives: Vec<(String, i64)>,
    work: i64,
    note: String,
    /// Which of the recipe test's plays makes it, a recipe's place in
    /// the recipes counted from one (D-376).
    demo: Option<usize>,
}

/// The scene test that plays each recipe made, one play a recipe in the
/// recipes' order (D-376).
const RECIPE_DEMOS: &str = "scenes.recipes.every_recipe_is_made_by_a_dwarf_of_its_trade";

/// A kind and a count of it, as a recipe takes or gives them.
type Amount = (String, i64);

impl Craft {
    /// What it takes and what it gives; or, not `forward`, the other way.
    fn way(&self, forward: bool) -> (&[Amount], &[Amount]) {
        if forward {
            (&self.takes, &self.gives)
        } else {
            (&self.gives, &self.takes)
        }
    }
}

struct Stratum {
    level: i64,
    /// Each list of what the rock leaves: stones, ores, gems.
    finds: Vec<(String, Vec<String>)>,
}

struct Creature {
    name: String,
    fields: Fields,
    tile: String,
    /// The comment at the head of its file.
    note: String,
    /// The comment above each of its fields.
    notes: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Tileset {
    tile_size: u32,
    columns: u32,
    image: String,
    tiles: Vec<TileInfo>,
}

#[derive(Deserialize)]
struct TileInfo {
    name: String,
    cell: Option<u32>,
}

#[derive(Deserialize)]
struct Appearance {
    tiles: Vec<Rule>,
    inspect: Option<Inspect>,
}

#[derive(Deserialize)]
struct Inspect {
    names: Vec<Rule>,
}

/// A rule of the appearance by a component, with the tile, or the name,
/// of each of its values.
#[derive(Deserialize)]
struct Rule {
    component: String,
    #[serde(default)]
    values: Vec<String>,
}

fn values<'a>(rules: &'a [Rule], component: &str) -> &'a [String] {
    rules
        .iter()
        .find(|rule| rule.component == component && !rule.values.is_empty())
        .map_or(&[], |rule| &rule.values)
}

/// Where each tile is in the atlas: a tile drawn alike with another is in
/// that one's cell (D-243).
struct Atlas {
    image: String,
    size: u32,
    columns: u32,
    cells: BTreeMap<String, u32>,
}

impl Atlas {
    fn new(tileset: Tileset) -> Atlas {
        let mut cells = BTreeMap::new();
        for (index, tile) in (0..).zip(tileset.tiles) {
            cells.entry(tile.name).or_insert(tile.cell.unwrap_or(index));
        }
        Atlas {
            image: tileset.image,
            size: tileset.tile_size,
            columns: tileset.columns,
            cells,
        }
    }

    /// The tile `tile`, `scale` times its size; a picture of three by
    /// three cells, `tile.0` to `tile.8`, as a workshop's is (D-315), in
    /// the same square; an empty square if the atlas has neither.
    fn sprite(&self, tile: &str, scale: u32) -> String {
        let side = self.size * scale;
        let cell_of = |side: f64, cell: u32| {
            let (x, y) = (
                f64::from(cell % self.columns) * side,
                f64::from(cell / self.columns) * side,
            );
            let width = f64::from(self.columns) * side;
            format!(
                r#"<span class="sprite" style="width:{side:.2}px;height:{side:.2}px;background-size:{width:.2}px auto;background-position:-{x:.2}px -{y:.2}px"></span>"#
            )
        };
        // Ground laid in a pattern is drawn by the first tile of it (D-706).
        let first = || self.cells.get(&format!("{tile}-0-0"));
        if let Some(&cell) = self.cells.get(tile).or_else(first) {
            return cell_of(f64::from(side), cell);
        }
        let parts: Option<Vec<u32>> = (0..9)
            .map(|part| self.cells.get(&format!("{tile}.{part}")).copied())
            .collect();
        match parts {
            Some(parts) => {
                let cells: String = parts
                    .into_iter()
                    .map(|cell| cell_of(f64::from(side) / 3.0, cell))
                    .collect();
                format!(
                    r#"<span class="sprite group" style="width:{side}px;height:{side}px">{cells}</span>"#
                )
            }
            None => format!(
                r#"<span class="sprite none" style="width:{side}px;height:{side}px"></span>"#
            ),
        }
    }
}

struct Wiki {
    atlas: Atlas,
    kinds: Vec<Entry>,
    kind_tiles: BTreeMap<String, String>,
    workshops: Vec<Entry>,
    workshop_tiles: BTreeMap<String, String>,
    builds: Vec<Entry>,
    crafts: Vec<Craft>,
    strata: Vec<Stratum>,
    creatures: Vec<Creature>,
    roles: BTreeSet<String>,
    /// What each role does, from the comment above it in the vocabulary.
    role_notes: BTreeMap<String, String>,
    minds: Vec<how::Mind>,
    /// The words the minds' formulas read, from the vocabulary (D-468).
    words: Vec<how::Word>,
    composition: String,
    tuning: String,
    /// What the roles with no workshop are drawn by, and the settings.
    role_tiles: BTreeMap<String, String>,
    settings_tile: String,
    scene_tests: Vec<scenes::SceneTest>,
    /// How many times each scene test played, if known.
    recordings: Option<BTreeMap<String, u32>>,
    /// What each component is, by its schema's name.
    schemas: BTreeMap<String, String>,
    topics: Vec<topics::Topic>,
}

impl Wiki {
    fn new(sources: &Sources) -> Result<Wiki, String> {
        let tileset: Tileset = parse(&sources.tileset, "tileset")?;
        let appearance: Appearance = parse(&sources.appearance, "appearance")?;
        let kinds = entries(&sources.kinds, "kinds", FIRST)?;
        let workshops = entries(&sources.workshops, "workshops", "")?;
        let builds = entries(&sources.builds, "builds", "")?;
        let mut crafts: Vec<Craft> = entries(&sources.recipes, "recipes", "")?
            .iter()
            .map(made)
            .enumerate()
            .map(|(at, craft)| Craft {
                demo: Some(at + 1),
                ..craft
            })
            .collect();
        crafts.extend(entries(&sources.apart, "apart", "")?.iter().map(parted));
        let strata = items(&parse(&sources.strata, "strata")?, "strata")?
            .into_iter()
            .map(stratum)
            .collect();
        let named = |entries: &[Entry], component: &str| -> BTreeMap<String, String> {
            let tiles = values(&appearance.tiles, component);
            entries
                .iter()
                .zip(tiles)
                .map(|(entry, tile)| (entry.name().to_string(), tile.clone()))
                .collect()
        };
        let kind_tiles = named(&kinds, "Stack");
        let workshop_tiles = named(&workshops, "Workshop");
        let species = appearance
            .inspect
            .as_ref()
            .map_or(&[][..], |inspect| values(&inspect.names, "Species"));
        let species_tiles = values(&appearance.tiles, "Species");
        let mut creatures = Vec::new();
        for (name, text) in &sources.creatures {
            // By the last word of what it is called: a stalker is a gloom
            // stalker (D-538).
            let named = |called: &String| called.rsplit(' ').next() == Some(name.as_str());
            let place = species.iter().position(named);
            let tile = place.and_then(|place| species_tiles.get(place));
            creatures.push(Creature {
                name: name.clone(),
                fields: fields(&parse(text, name)?).unwrap_or_default(),
                tile: tile.cloned().unwrap_or_default(),
                note: how::header(text),
                notes: how::field_notes(text),
            });
        }
        let role_notes = how::roles(&sources.vocabulary)?;
        let mut minds = Vec::new();
        for (species, text) in &sources.minds {
            minds.push(how::Mind::read(species, text)?);
        }
        let roles = workshops
            .iter()
            .map(|workshop| text(&workshop.fields, "role").to_string())
            .chain(crafts.iter().map(|craft| craft.role.clone()))
            .chain(role_notes.keys().cloned())
            .filter(|role| !role.is_empty())
            .collect();
        Ok(Wiki {
            atlas: Atlas::new(tileset),
            kinds,
            kind_tiles,
            workshops,
            workshop_tiles,
            builds,
            crafts,
            strata,
            creatures,
            roles,
            role_notes,
            minds,
            words: how::words(&sources.vocabulary)?,
            composition: sources.composition.clone(),
            tuning: sources.tuning.clone(),
            schemas: topics::schema_notes(&sources.schemas),
            topics: topics::read(&sources.topics)?.topics,
            role_tiles: topics::read(&sources.topics)?.role_tiles(),
            settings_tile: topics::read(&sources.topics)?.settings,
            scene_tests: sources
                .scene_tests
                .iter()
                .flat_map(|(module, text)| scenes::tests(module, text))
                .collect(),
            recordings: sources.recordings.as_deref().map(scenes::plays),
        })
    }

    fn is_kind(&self, name: &str) -> bool {
        self.kind_tiles.contains_key(name) || self.kinds.iter().any(|k| k.name() == name)
    }

    fn is_workshop(&self, name: &str) -> bool {
        self.workshops.iter().any(|w| w.name() == name)
    }

    fn kind_tile(&self, name: &str) -> &str {
        self.kind_tiles.get(name).map_or("", String::as_str)
    }

    /// A workshop's picture; one with none, as felling, the trees
    /// themselves, is drawn by the first tool for it (D-315).
    fn workshop_tile(&self, name: &str) -> &str {
        self.workshop_tiles.get(name).map_or_else(
            || {
                self.kinds
                    .iter()
                    .find(|kind| {
                        kind.fields
                            .get("tool")
                            .and_then(pair)
                            .is_some_and(|(at, _)| at == name)
                    })
                    .map_or("", |kind| self.kind_tile(kind.name()))
            },
            String::as_str,
        )
    }

    /// What `name` is drawn by: a kind's tile, a workshop's picture, or
    /// the atlas's tile of that name (D-315).
    fn drawn<'a>(&'a self, name: &'a str) -> &'a str {
        if self.is_kind(name) {
            self.kind_tile(name)
        } else if self.is_workshop(name) {
            self.workshop_tile(name)
        } else {
            name
        }
    }

    /// What a role is drawn by: its first workshop's picture, or else
    /// what the wiki's topics name for it (D-315).
    fn role_tile(&self, role: &str) -> &str {
        self.workshops
            .iter()
            .find(|workshop| text(&workshop.fields, "role") == role)
            .map(|workshop| self.workshop_tile(workshop.name()))
            .or_else(|| self.role_tiles.get(role).map(|tile| self.drawn(tile)))
            .unwrap_or("")
    }

    /// `name` linked to its page, a kind's or a workshop's with its sprite,
    /// or as it is if it names none.
    fn link(&self, name: &str) -> String {
        let title = esc(&human(name));
        if self.is_kind(name) {
            let sprite = self.atlas.sprite(self.kind_tile(name), 1);
            format!(r#"<a class="ref" href="kind-{name}.html">{sprite}{title}</a>"#)
        } else if self.is_workshop(name) {
            let sprite = self.atlas.sprite(self.workshop_tile(name), 1);
            format!(r#"<a class="ref" href="workshop-{name}.html">{sprite}{title}</a>"#)
        } else if self.roles.contains(name) {
            format!(r#"<a href="role-{name}.html">{title}</a>"#)
        } else {
            esc(name)
        }
    }

    /// A value of the content as it reads: names linked, a pair of a kind
    /// and a number as so many of the kind.
    fn show(&self, value: &Value) -> String {
        match value {
            Value::String(text) => self.link(text),
            Value::Bool(yes) => (if *yes { "yes" } else { "no" }).to_string(),
            Value::Seq(items) => match pair(value) {
                Some((kind, count)) if self.is_kind(&kind) => self.amount(&kind, count),
                _ => items
                    .iter()
                    .map(|item| self.show(item))
                    .collect::<Vec<_>>()
                    .join(", "),
            },
            Value::Map(map) => map
                .iter()
                .map(|(key, value)| match value {
                    Value::Seq(_) => format!("{} ({})", plain(key), self.show(value)),
                    _ => format!("{} {}", plain(key), self.show(value)),
                })
                .collect::<Vec<_>>()
                .join("; "),
            Value::Option(Some(value)) => self.show(value),
            other => plain(other),
        }
    }

    fn amount(&self, kind: &str, count: i64) -> String {
        match count {
            1 => self.link(kind),
            // On one line, the count with what it counts.
            _ => format!(
                r#"<span class="amount">{count} × {}</span>"#,
                self.link(kind)
            ),
        }
    }

    /// A field's value on a page, in words where the wiki knows the field.
    fn fact(&self, key: &str, value: &Value) -> String {
        let shown = self.show(value);
        let items = match value {
            Value::Seq(items) => items.as_slice(),
            _ => &[],
        };
        let at = |place: usize| items.get(place).map(|v| self.show(v)).unwrap_or_default();
        let yes = |place: usize| matches!(items.get(place), Some(Value::Bool(true)));
        match key {
            "weight" => format!("{shown} g"),
            "worth" => coins(&shown),
            "digs" => format!("{shown}, to a plain pick's 100"),
            "rots" => format!("a point every {shown} ticks"),
            "lasts" => format!("{shown} ticks of work"),
            "tool" => format!("{}, at {} hundredths of bare hands' pace", at(0), at(1)),
            "garb" => format!("on the {}, finery {}", at(0), at(1)),
            "pastime" => format!("{}, joy {}", at(0), at(1)),
            "holds" => format!("{} things{}", at(0), if yes(1) { ", locked" } else { "" }),
            "soaks" => format!(
                "{} water; grips {} thousandths better than bare feet{}",
                at(0),
                at(1),
                if yes(2) { "; mops floors" } else { "" }
            ),
            "timber" => format!("{} × {}, in {} ticks of work", at(1), at(0), at(2)),
            "look" => {
                let colours: String = items.iter().skip(1).map(swatch).collect();
                let shape = items.first().map(plain).unwrap_or_default();
                format!("<code>{shape}</code> {colours}")
            }
            _ => shown,
        }
    }

    /// A table of every field of `fields` but those in `skip`.
    fn facts(&self, fields: &Fields, skip: &[&str]) -> String {
        let known = LABELS.iter().filter_map(|(key, label)| {
            fields
                .get(*key)
                .map(|value| (key.to_string(), label.to_string(), value))
        });
        let rest = fields
            .iter()
            .filter(|(key, _)| !LABELS.iter().any(|(known, _)| known == key))
            .map(|(key, value)| (key.clone(), cap(&human(key)), value));
        let rows: String = known
            .chain(rest)
            .filter(|(key, _, _)| !skip.contains(&key.as_str()))
            .map(|(key, label, value)| {
                format!(
                    "<tr><th>{}</th><td>{}</td></tr>",
                    esc(&label),
                    self.fact(&key, value)
                )
            })
            .collect();
        format!(r#"<table class="facts">{rows}</table>"#)
    }

    /// What `build` is built of (D-508): its stone blocks and its parts,
    /// each linked, or that it takes nothing but the work.
    fn takes(&self, build: &Entry) -> String {
        let blocks = build.fields.get("blocks").and_then(int).unwrap_or(0);
        let mut takes: Vec<String> = (blocks > 0)
            .then(|| format!("{blocks} × {}", self.link(BLOCKS)))
            .into_iter()
            .collect();
        takes.extend(
            build
                .fields
                .get("parts")
                .map(|parts| self.fact("parts", parts)),
        );
        let takes = if takes.is_empty() {
            "nothing but the work".to_string()
        } else {
            takes.join(", ")
        };
        format!(r#"<table class="facts"><tr><th>Built of</th><td>{takes}</td></tr></table>"#)
    }

    /// A card for the index: a sprite, a name, a link.
    fn card(&self, href: &str, tile: &str, name: &str, search: &str) -> String {
        let sprite = self.atlas.sprite(tile, 2);
        let search = esc(&format!("{} {}", human(name), search).to_lowercase());
        format!(
            r#"<a class="card" href="{href}" data-search="{search}">{sprite}<span>{}</span></a>"#,
            esc(&human(name))
        )
    }

    /// The top of a page: its sprite, its title, what it is, its
    /// description.
    fn head(&self, tile: &str, title: &str, kind: &str, note: &str) -> String {
        let sprite = self.atlas.sprite(tile, 4);
        let note = if note.is_empty() {
            String::new()
        } else {
            format!(r#"<p class="note">{}</p>"#, prose(note))
        };
        format!(
            r#"<div class="head">{sprite}<div><p class="kind">{kind}</p><h1>{}</h1>{note}</div></div>"#,
            esc(&cap(&human(title)))
        )
    }

    /// A link to watch the recipe made, in the web app, if its play was
    /// recorded, or if the recordings are not known (D-376).
    fn demo(&self, craft: &Craft) -> String {
        let recorded = |play: usize| {
            self.recordings.as_ref().is_none_or(|known| {
                known
                    .get(RECIPE_DEMOS)
                    .is_some_and(|&plays| usize::try_from(plays).unwrap_or(0) >= play)
            })
        };
        craft.demo.filter(|&play| recorded(play)).map_or_else(String::new, |play| {
            format!(
                r#" <a class="watch" href="../index.html#scene={RECIPE_DEMOS}.{play}">watch it made</a>"#
            )
        })
    }

    fn crafts<'a>(&self, title: &str, crafts: impl Iterator<Item = &'a Craft>) -> String {
        self.crafts_without(title, crafts, &[])
    }

    /// The recipes or ways apart of `crafts` as a table, without the
    /// columns `skip` names: a workshop's page says neither where, nor by
    /// whom, as its head does, a role's not by whom (D-315).
    fn crafts_without<'a>(
        &self,
        title: &str,
        crafts: impl Iterator<Item = &'a Craft>,
        skip: &[&str],
    ) -> String {
        let shown = |label: &str| !skip.contains(&label);
        let rows: String = crafts
            .map(|craft| {
                let amounts = |list: &[(String, i64)]| {
                    let shown: Vec<String> = list.iter().map(|(k, n)| self.amount(k, *n)).collect();
                    shown.join("<br>")
                };
                // Each cell labelled, for the narrow screen, where a row
                // is a card of labelled lines.
                let cells = [
                    ("Takes", amounts(&craft.takes)),
                    ("Gives", amounts(&craft.gives)),
                    ("At", self.link(&craft.at)),
                    ("By", self.link(&craft.role)),
                    ("Ticks", craft.work.to_string()),
                ];
                let cells: String = cells
                    .iter()
                    .filter(|(label, _)| shown(label))
                    .map(|(label, cell)| {
                        format!("<td data-label=\"{label}\"><div>{cell}</div></td>")
                    })
                    .collect();
                format!(
                    "<tr>{cells}<td class=\"why\">{}{}</td></tr>",
                    prose(&craft.note),
                    self.demo(craft)
                )
            })
            .collect();
        if rows.is_empty() {
            return String::new();
        }
        let heads: String = ["Takes", "Gives", "At", "By", "Ticks"]
            .iter()
            .filter(|label| shown(label))
            .map(|label| format!("<th>{label}</th>"))
            .collect();
        format!(
            "<h2>{title}</h2><table class=\"crafts\"><thead><tr>{heads}<th></th></tr></thead><tbody>{rows}</tbody></table>"
        )
    }

    fn kind(&self, kind: &Entry) -> String {
        let name = kind.name();
        let mut body = self.head(self.kind_tile(name), name, &esc(&kind.section), &kind.note);
        body += &self.facts(&kind.fields, &["name"]);
        body += &self.about(kind);
        body += &self.chains(name);
        let takes = |craft: &Craft| craft.takes.iter().any(|(k, _)| k == name);
        let gives = |craft: &Craft| craft.gives.iter().any(|(k, _)| k == name);
        let first = |craft: &Craft| craft.takes.first().is_some_and(|(k, _)| k == name);
        let crafts = self.crafts.iter();
        body += &self.crafts("Made", crafts.clone().filter(|c| !c.apart && gives(c)));
        body += &self.crafts("Made into", crafts.clone().filter(|c| !c.apart && takes(c)));
        body += &self.crafts(
            "Taken apart",
            crafts.clone().filter(|c| c.apart && first(c)),
        );
        body += &self.crafts(
            "Used to take apart",
            crafts.clone().filter(|c| c.apart && takes(c) && !first(c)),
        );
        body += &self.crafts(
            "Left by taking apart",
            crafts.filter(|c| c.apart && gives(c)),
        );
        body += &self.found(name);
        body += &self.mentions(name);
        page(&human(name), &body)
    }

    /// What `kind` is for, as a few paragraphs: how it comes about, what
    /// it does, and where it goes. Each sentence is made of the relations
    /// the data holds, a field of its own or another entry that names it,
    /// said the same way for every kind.
    fn about(&self, kind: &Entry) -> String {
        let name = kind.name();
        let fields = &kind.fields;
        let num = |key: &str| fields.get(key).and_then(int);
        let at = |key: &str, place: usize| match fields.get(key) {
            Some(Value::Seq(items)) => items.get(place).cloned(),
            _ => None,
        };
        let shown =
            |key: &str, place: usize| at(key, place).map(|v| self.show(&v)).unwrap_or_default();
        // `the a`, `the b` and `the c`, linked.
        let the = |names: &[String]| {
            let linked: Vec<String> = names
                .iter()
                .map(|name| format!("the {}", self.link(name)))
                .collect();
            and(&linked)
        };
        let bare = |names: &[String]| {
            let linked: Vec<String> = names.iter().map(|name| self.link(name)).collect();
            and(&linked)
        };
        let made: Vec<&Craft> = self.crafts.iter().filter(|c| !c.apart).collect();
        let naming = |key: &str| -> Vec<String> {
            self.kinds
                .iter()
                .filter(|other| {
                    other
                        .fields
                        .get(key)
                        .is_some_and(|value| names(value, name))
                })
                .map(|other| other.name().to_string())
                .collect()
        };
        let mut paragraphs = Vec::new();

        // How it comes about: made, found, felled, borne, left.
        let mut comes = Vec::new();
        let mut makers: Vec<(String, String, Vec<String>)> = Vec::new();
        for craft in made
            .iter()
            .filter(|c| c.gives.iter().any(|(k, _)| k == name))
        {
            let of: Vec<String> = craft.takes.iter().map(|(k, _)| k.clone()).collect();
            let of = bare(&of);
            match makers
                .iter_mut()
                .find(|(at, by, _)| *at == craft.at && *by == craft.role)
            {
                Some((_, _, ofs)) => ofs.push(of),
                None => makers.push((craft.at.clone(), craft.role.clone(), vec![of])),
            }
        }
        let made_at: Vec<String> = makers
            .iter()
            .map(|(at, by, ofs)| {
                let ofs: Vec<String> = ofs.iter().map(|of| format!("of {of}")).collect();
                format!(
                    "at the {} by the {}, {}",
                    self.link(at),
                    self.link(by),
                    or(&ofs)
                )
            })
            .collect();
        if !made_at.is_empty() {
            comes.push(format!("is made {}", made_at.join("; and ")));
        }
        let found_in = |place: usize| {
            self.strata[place]
                .finds
                .iter()
                .any(|(_, kinds)| kinds.iter().any(|kind| kind == name))
        };
        // Strata one after another, as one run of levels.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for place in (0..self.strata.len()).filter(|&place| found_in(place)) {
            match runs.last_mut() {
                Some((_, last)) if *last + 1 == place => *last = place,
                _ => runs.push((place, place)),
            }
        }
        let levels: Vec<String> = runs
            .into_iter()
            .map(|(first, last)| {
                let from = self.strata[first].level;
                match self.strata.get(last + 1) {
                    Some(next) => format!("levels {from} to {}", next.level - 1),
                    None => format!("level {from} and down"),
                }
            })
            .collect();
        if !levels.is_empty() {
            comes.push(format!(
                "is found in <a href=\"rock.html\">the rock</a>, on {}",
                and(&levels)
            ));
        }
        let felled = naming("timber");
        if !felled.is_empty() {
            comes.push(format!("is felled from {}", the(&felled)));
        }
        let borne = naming("bears");
        if !borne.is_empty() {
            comes.push(format!("grows on {}", the(&borne)));
        }
        let worn = naming("scrap");
        if !worn.is_empty() {
            comes.push(format!("is left when {} wears through", the(&worn)));
        }
        let parted: BTreeSet<String> = self
            .crafts
            .iter()
            .filter(|c| c.apart && c.gives.iter().any(|(k, _)| k == name))
            .filter_map(|c| c.takes.first().map(|(k, _)| k.clone()))
            .collect();
        if !parted.is_empty() {
            let from = if parted.len() <= 3 {
                the(&parted.into_iter().collect::<Vec<_>>())
            } else {
                count(parted.len(), "thing")
            };
            comes.push(format!("comes back from taking apart {from}"));
        }
        paragraphs.push(sentences(&comes));

        // What it does, of its own fields and of what names it.
        let mut does = Vec::new();
        if let Some(energy) = fields
            .get("edible")
            .and_then(|food| get(food, "energy"))
            .and_then(int)
        {
            does.push(format!("is eaten for {energy} energy"));
        }
        if let Some(water) = num("drink") {
            does.push(format!("quenches {water} water"));
        }
        if let Some(cheer) = num("cheer") {
            does.push(format!("cheers whoever eats it by {cheer}"));
        }
        if let Some(speed) = num("digs") {
            does.push(format!("digs rock at {speed} to a plain pick's 100"));
        }
        if let Some(Value::String(workshop)) = at("tool", 0) {
            let there: Vec<&Craft> = made.iter().copied().filter(|c| c.at == workshop).collect();
            let roles: BTreeSet<String> = there.iter().map(|c| c.role.clone()).collect();
            does.push(format!(
                "is a tool at the {}, where it speeds {} of the {} to {} hundredths of bare hands' pace",
                self.link(&workshop),
                count(there.len(), "recipe"),
                bare(&roles.into_iter().collect::<Vec<_>>()),
                shown("tool", 1)
            ));
        }
        if fields.contains_key("garb") {
            does.push(format!("is worn on the {}", shown("garb", 0)));
        }
        if fields.contains_key("pastime") {
            does.push(format!(
                "passes the time, played {}, for {} joy",
                shown("pastime", 0),
                shown("pastime", 1)
            ));
        }
        if let Some(beauty) = num("decor") {
            does.push(format!(
                "lifts the mood of whoever sees it lying by {beauty}"
            ));
        }
        if truthy(fields, "bed") {
            does.push("is slept in".to_string());
        }
        if fields.contains_key("holds") {
            does.push(format!("holds {}", count_text(&shown("holds", 0), "thing")));
        }
        if fields.contains_key("soaks") {
            does.push(format!("soaks up {} water", shown("soaks", 0)));
        }
        if let Some(odds) = num("sprouts") {
            does.push(format!(
                "sprouts on open floor as a crop, one time in {odds}"
            ));
        }
        if let Some(Value::String(log)) = at("timber", 0) {
            does.push(format!(
                "is felled for {} × {}",
                shown("timber", 1),
                self.link(&log)
            ));
        }
        if let Some(Value::String(fruit)) = fields.get("bears") {
            does.push(format!("bears {}", self.link(fruit)));
        }
        for (key, verb) in [("mend", "mends"), ("sharpen", "sharpens")] {
            let others = naming(key);
            if !others.is_empty() {
                does.push(format!("{verb} {}", the(&others)));
            }
        }
        // The stone blocks workshops and builds take.
        if name == BLOCKS {
            let built: Vec<String> = self
                .workshops
                .iter()
                .chain(&self.builds)
                .filter_map(|entry| {
                    let blocks = entry.fields.get("blocks").and_then(int)?;
                    Some(format!("the {} ({blocks})", self.link(entry.name())))
                })
                .collect();
            does.push(format!("builds {}", and(&built)));
        }
        paragraphs.push(sentences(&does));

        // Where it goes: the recipes it goes into, what it ends up in, what
        // it comes from in the end, and what the trader pays.
        let mut goes = Vec::new();
        let into: Vec<&Craft> = made
            .iter()
            .copied()
            .filter(|c| c.takes.iter().any(|(k, _)| k == name))
            .collect();
        if !into.is_empty() {
            let at: BTreeSet<String> = into.iter().map(|c| c.at.clone()).collect();
            let by: BTreeSet<String> = into.iter().map(|c| c.role.clone()).collect();
            goes.push(format!(
                "It goes into {} at {}, worked by {}.",
                count(into.len(), "recipe"),
                the(&at.into_iter().collect::<Vec<_>>()),
                the(&by.into_iter().collect::<Vec<_>>())
            ));
        }
        let ends: Vec<String> = self.chain(name, true).into_values().flatten().collect();
        if !ends.is_empty() {
            // The dearest of them, by what the trader pays.
            let mut dearest = ends.clone();
            dearest.sort_by_key(|kind| (std::cmp::Reverse(self.worth(kind)), kind.clone()));
            dearest.truncate(3);
            goes.push(if ends.len() <= 3 {
                format!("Through recipe after recipe it ends up in {}.", the(&dearest))
            } else {
                format!(
                    "Through recipe after recipe it ends up in {} made into nothing further; the dearest are {}.",
                    count(ends.len(), "thing"),
                    the(&dearest)
                )
            });
        }
        let raw: Vec<String> = self.chain(name, false).into_values().flatten().collect();
        if !raw.is_empty() {
            let mut raw = raw;
            raw.sort();
            goes.push(format!("In the end it comes from {}.", bare(&raw)));
        }
        if let Some(coins) = num("worth") {
            goes.push(format!(
                "The trader pays {} for one.",
                self::coins(&coins.to_string())
            ));
        }
        paragraphs.push(goes.join(" "));

        let text: String = paragraphs
            .into_iter()
            .filter(|paragraph| !paragraph.is_empty())
            .map(|paragraph| format!("<p>{paragraph}</p>"))
            .collect();
        if text.is_empty() {
            return text;
        }
        format!(r#"<h2>What it is for</h2><div class="about">{text}</div>"#)
    }

    /// What the trader pays for a thing of the kind `name`.
    fn worth(&self, name: &str) -> i64 {
        self.kinds
            .iter()
            .find(|kind| kind.name() == name)
            .and_then(|kind| kind.fields.get("worth"))
            .and_then(int)
            .unwrap_or(0)
    }

    /// The kinds `name` ends up in through the recipes that make things,
    /// those made into nothing further, by the fewest steps away; or,
    /// not `forward`, those it is made of in the end, made of nothing.
    fn chain(&self, name: &str, forward: bool) -> BTreeMap<usize, Vec<String>> {
        let made: Vec<&Craft> = self.crafts.iter().filter(|c| !c.apart).collect();
        let mut steps: BTreeMap<String, usize> = BTreeMap::new();
        let mut edge = vec![name.to_string()];
        let mut step = 0;
        while !edge.is_empty() {
            step += 1;
            let mut next = Vec::new();
            for kind in &edge {
                for craft in &made {
                    let (from, to) = craft.way(forward);
                    if from.iter().any(|(k, _)| k == kind) {
                        for (k, _) in to {
                            if k != name && !steps.contains_key(k) {
                                steps.insert(k.clone(), step);
                                next.push(k.clone());
                            }
                        }
                    }
                }
            }
            edge = next;
        }
        let last = |kind: &str| {
            !made
                .iter()
                .any(|craft| craft.way(forward).0.iter().any(|(k, _)| k == kind))
        };
        let mut by_step: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for (kind, step) in steps {
            if last(&kind) {
                by_step.entry(step).or_default().push(kind);
            }
        }
        by_step
    }

    /// The whole of what `name` ends up in and is made of, by steps away,
    /// each step a fold.
    fn chains(&self, name: &str) -> String {
        let section = |title: &str, by_step: BTreeMap<usize, Vec<String>>| {
            if by_step.is_empty() {
                return String::new();
            }
            let groups: String = by_step
                .into_iter()
                .map(|(step, kinds)| {
                    let linked: Vec<String> = kinds.iter().map(|kind| self.link(kind)).collect();
                    format!(
                        r#"<details class="chain"><summary>{} on: {}</summary><p>{}</p></details>"#,
                        count(step, "step"),
                        count(kinds.len(), "thing"),
                        linked.join(" · ")
                    )
                })
                .collect();
            format!("<h2>{title}</h2>{groups}")
        };
        section("Ends up in", self.chain(name, true))
            + &section("Made, in the end, of", self.chain(name, false))
    }

    /// Where in the rock `name` is found, and how often.
    fn found(&self, name: &str) -> String {
        let mut rows = String::new();
        for (place, stratum) in self.strata.iter().enumerate() {
            for (list, kinds) in &stratum.finds {
                let count = kinds.iter().filter(|kind| *kind == name).count();
                if count > 0 {
                    rows += &format!(
                        "<tr><th>{}</th><td>{} {count} in {}</td></tr>",
                        self.levels(place),
                        esc(list),
                        kinds.len()
                    );
                }
            }
        }
        if rows.is_empty() {
            return rows;
        }
        format!(
            r#"<h2>Found in <a href="rock.html">the rock</a></h2><table class="facts">{rows}</table>"#
        )
    }

    /// The levels the stratum at `place` runs through.
    fn levels(&self, place: usize) -> String {
        let level = self.strata[place].level;
        match self.strata.get(place + 1) {
            Some(next) => format!("levels {level} to {}", next.level - 1),
            None => format!("level {level} and down"),
        }
    }

    /// The kinds, workshops and creatures whose fields name `name`.
    fn mentions(&self, name: &str) -> String {
        let mut items = Vec::new();
        for kind in self.kinds.iter().chain(&self.workshops) {
            for (key, value) in &kind.fields {
                // A look's shape, or a tile, is not the kind it is named alike.
                let drawn = ["name", "look", "tile"].contains(&key.as_str());
                if !drawn && names(value, name) {
                    items.push(format!("{} ({})", self.link(kind.name()), esc(&human(key))));
                }
            }
        }
        for creature in &self.creatures {
            let pieces = items_of(&creature.fields, "pieces");
            for piece in pieces.iter().filter(|piece| text(piece, "kind") == name) {
                items.push(format!(
                    r#"<a href="creature-{0}.html">{0}</a>: its {1}, {2}"#,
                    esc(&creature.name),
                    esc(text(piece, "name")),
                    esc(text(piece, "how"))
                ));
            }
        }
        list("Named by", &items)
    }

    fn workshop(&self, workshop: &Entry) -> String {
        let name = workshop.name();
        let tile = self.workshop_tile(name);
        let mut body = self.head(tile, name, "Workshop", &workshop.note);
        body += &self.facts(&workshop.fields, &["name"]);
        let tools: Vec<String> = self
            .kinds
            .iter()
            .filter_map(|kind| {
                let tool = kind.fields.get("tool").and_then(pair);
                let (_, pace) = tool.filter(|(at, _)| at == name)?;
                let link = self.link(kind.name());
                Some(format!("{link}, at {pace} hundredths of bare hands' pace"))
            })
            .collect();
        body += &list("Tools", &tools);
        let crafts = self.crafts.iter().filter(|craft| craft.at == name);
        let here = ["At", "By"];
        body += &self.crafts_without("Made here", crafts.clone().filter(|c| !c.apart), &here);
        body += &self.crafts_without("Taken apart here", crafts.filter(|c| c.apart), &here);
        page(&human(name), &body)
    }

    fn role(&self, role: &str) -> String {
        let note = self.role_notes.get(role).map_or("", String::as_str);
        let mut body = self.head(self.role_tile(role), role, "Role", note);
        let workshops: Vec<String> = self
            .workshops
            .iter()
            .filter(|workshop| text(&workshop.fields, "role") == role)
            .map(|workshop| self.link(workshop.name()))
            .collect();
        body += &list("Works at", &workshops);
        let crafts = self.crafts.iter().filter(|craft| craft.role == role);
        let by = ["By"];
        body += &self.crafts_without("Makes", crafts.clone().filter(|c| !c.apart), &by);
        body += &self.crafts_without("Takes apart", crafts.filter(|c| c.apart), &by);
        page(&human(role), &body)
    }

    fn creature(&self, creature: &Creature) -> String {
        let mut body = self.head(&creature.tile, &creature.name, "Creature", &creature.note);
        if self.minds.iter().any(|mind| mind.species == creature.name) {
            body += &format!(
                r#"<p>How it makes up its mind: <a href="mind-{0}.html">how a {0} decides</a>.</p>"#,
                esc(&creature.name)
            );
        }
        for (key, value) in &creature.fields {
            body += &format!("<h2>{}</h2>", esc(&cap(&human(key))));
            if let Some(note) = creature.notes.get(key).filter(|_| key != "pieces") {
                body += &format!(r#"<p class="note">{}</p>"#, prose(note));
            }
            body += &match (key.as_str(), value) {
                ("pieces", _) => self.body(&items_of(&creature.fields, "pieces"), "body"),
                ("holds" | "nature", Value::Map(_)) => how::amounts(key, value),
                (_, Value::Map(_)) => self.facts(&fields(value).unwrap_or_default(), &[]),
                _ => format!("<p>{}</p>", self.show(value)),
            };
        }
        page(&human(&creature.name), &body)
    }

    /// The pieces of a body on `on`, each with those on it.
    fn body(&self, pieces: &[Fields], on: &str) -> String {
        let items: String = pieces
            .iter()
            .filter(|piece| text(piece, "on") == on)
            .map(|piece| {
                let name = text(piece, "name");
                let details: Vec<String> = piece
                    .iter()
                    .filter(|(key, _)| *key != "name" && *key != "on")
                    .map(|(key, value)| format!("{} {}", esc(key), self.show(value)))
                    .collect();
                format!(
                    r#"<li><b>{}</b> <span class="muted">{}</span>{}</li>"#,
                    esc(name),
                    details.join(", "),
                    self.body(pieces, name)
                )
            })
            .collect();
        if items.is_empty() {
            return items;
        }
        format!(r#"<ul class="body">{items}</ul>"#)
    }

    fn rock(&self) -> String {
        let mut body = self.head(
            "ore",
            "the rock",
            "Strata",
            "What each level's rock leaves when it is dug, by how many of each list's draws it is.",
        );
        for (place, stratum) in self.strata.iter().enumerate() {
            body += &format!("<h2>{}</h2>", cap(&self.levels(place)));
            for (list, kinds) in &stratum.finds {
                let mut counts: Vec<(&String, usize)> = Vec::new();
                for kind in kinds {
                    match counts.iter_mut().find(|(k, _)| *k == kind) {
                        Some((_, count)) => *count += 1,
                        None => counts.push((kind, 1)),
                    }
                }
                let items: Vec<String> = counts
                    .iter()
                    .map(|(kind, count)| format!("{} {count} in {}", self.link(kind), kinds.len()))
                    .collect();
                body += &format!("<h3>{}</h3>{}", esc(&cap(list)), list_of(&items));
            }
        }
        page("The rock", &body)
    }

    fn index(&self) -> String {
        let mut body = format!(
            r#"<h1>Catalogue</h1><p class="muted">{} things, {} workshops, {} recipes, {} ways apart, {} creatures, {} roles, made from the colony's data.</p>
<input id="q" type="search" placeholder="Search" autofocus>"#,
            self.kinds.len(),
            self.workshops.len(),
            self.crafts.iter().filter(|c| !c.apart).count(),
            self.crafts.iter().filter(|c| c.apart).count(),
            self.creatures.len(),
            self.roles.len()
        );
        let mut sections: Vec<(&str, String)> = vec![("How the colony works", self.how_cards())];
        for kind in &self.kinds {
            let name = kind.name();
            let search = format!("{} {}", text(&kind.fields, "label"), kind.section);
            let card = self.card(
                &format!("kind-{name}.html"),
                self.kind_tile(name),
                name,
                &search,
            );
            match sections
                .iter_mut()
                .find(|(section, _)| *section == kind.section)
            {
                Some((_, cards)) => *cards += &card,
                None => sections.push((kind.section.as_str(), card)),
            }
        }
        let workshops: String = self
            .workshops
            .iter()
            .map(|w| {
                let (name, role) = (w.name(), text(&w.fields, "role"));
                self.card(
                    &format!("workshop-{name}.html"),
                    self.workshop_tile(name),
                    name,
                    role,
                )
            })
            .collect();
        let builds: String = self
            .builds
            .iter()
            .map(|build| {
                let name = build.name();
                // Drawn as itself: each has a picture of its name, a
                // build named as the kind it stands as once built that
                // kind's, as a coffer (D-459).
                let tile = name;
                let facts = self.facts(&build.fields, &["name", "mark", "blocks", "parts"]);
                let takes = self.takes(build);
                format!(
                    r#"<div class="card wide" data-search="{0}">{1}<span>{0}</span>{takes}{facts}</div>"#,
                    esc(&human(name)),
                    self.atlas.sprite(tile, 2)
                )
            })
            .collect();
        let creatures: String = self
            .creatures
            .iter()
            .map(|c| self.card(&format!("creature-{}.html", c.name), &c.tile, &c.name, ""))
            .collect();
        let roles: String = self
            .roles
            .iter()
            .map(|role| self.card(&format!("role-{role}.html"), self.role_tile(role), role, ""))
            .collect();
        sections.push(("Workshops", workshops));
        sections.push(("Built where the plan says", builds));
        sections.push(("Creatures", creatures));
        sections.push(("Roles", roles));
        for (title, cards) in sections {
            body += &format!(
                r#"<section class="group"><h2>{}</h2><div class="cards">{cards}</div></section>"#,
                esc(title)
            );
        }
        body += SEARCH;
        page("catalogue", &body)
    }
}

const SEARCH: &str = r#"<script>
const q = document.getElementById("q");
q.addEventListener("input", () => {
  const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
  for (const card of document.querySelectorAll(".card")) {
    card.hidden = !words.every((word) => card.dataset.search.includes(word));
  }
  for (const group of document.querySelectorAll("section.group")) {
    group.hidden = !group.querySelector(".card:not([hidden])");
  }
});
</script>"#;

const STYLE: &str = r#":root { color-scheme: dark; --bg: #2a221c; --panel: #3a2f27; --line: #56463a; --text: #eadfcf; --muted: #b3a491; --link: #f0c26a; }
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font: 15px/1.5 system-ui, sans-serif; }
header { display: flex; flex-wrap: wrap; gap: .5rem 1.5rem; padding: .75rem 1.5rem; background: var(--panel); border-bottom: 1px solid var(--line); }
header a { font-weight: 600; }
main { max-width: 72rem; margin: 0 auto; padding: 1.5rem; }
footer { color: var(--muted); text-align: center; padding: 2rem; font-size: .85rem; }
a { color: var(--link); text-decoration: none; }
a:hover { text-decoration: underline; }
h1 { margin: .2rem 0; }
h2 { margin-top: 2rem; border-bottom: 1px solid var(--line); padding-bottom: .25rem; }
.muted, .kind { color: var(--muted); }
.kind { margin: 0; text-transform: uppercase; letter-spacing: .08em; font-size: .8rem; }
.note { max-width: 46rem; }
.sprite { display: inline-block; vertical-align: middle; background-image: url(ATLAS); background-repeat: no-repeat; image-rendering: pixelated; flex: none; }
.sprite.none { background: none; }
.sprite.group { background: none; display: inline-grid; grid-template-columns: repeat(3, 1fr); }
.head { display: flex; gap: 1.25rem; align-items: center; }
.head > .sprite { background-color: var(--panel); border: 1px solid var(--line); border-radius: 8px; }
.ref { white-space: nowrap; }
table { border-collapse: collapse; margin: .5rem 0; }
th, td { text-align: left; vertical-align: top; padding: .3rem .75rem .3rem 0; border-bottom: 1px solid var(--line); }
.facts th { color: var(--muted); font-weight: normal; white-space: nowrap; }
.crafts { width: 100%; }
.amount { white-space: nowrap; }
.about { max-width: 46rem; }
.chain summary { cursor: pointer; padding: .2rem 0; }
.chain p { margin: .2rem 0 .6rem 1rem; line-height: 1.9; }
.crafts .why { color: var(--muted); }
@media (max-width: 40rem) {
  header, main { padding-left: 1rem; padding-right: 1rem; }
  .crafts, .crafts tbody, .crafts tr, .crafts td { display: block; }
  .crafts thead { display: none; }
  .crafts tr { margin: .6rem 0; padding: .5rem .75rem; background: var(--panel); border: 1px solid var(--line); border-radius: 6px; }
  .crafts td { display: grid; grid-template-columns: 4rem 1fr; column-gap: .5rem; padding: .15rem 0; border: none; }
  .crafts td::before { content: attr(data-label); color: var(--muted); }
  .crafts td.why { display: block; padding-top: .35rem; }
  .crafts td.why::before { content: none; }
  .crafts td.why:empty { display: none; }
}
.swatch { display: inline-block; width: 1em; height: 1em; vertical-align: middle; border: 1px solid #0006; border-radius: 3px; }
#q { width: 100%; padding: .6rem .8rem; font-size: 1rem; background: var(--panel); color: var(--text); border: 1px solid var(--line); border-radius: 6px; }
.cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr)); gap: .5rem; }
.card { display: flex; flex-direction: column; align-items: center; gap: .2rem; padding: .5rem; background: var(--panel); border: 1px solid var(--line); border-radius: 6px; text-align: center; color: var(--text); font-size: .85rem; }
.card:hover { border-color: var(--link); text-decoration: none; }
.card.wide { grid-column: span 2; }
.card[hidden], section[hidden] { display: none; }
ul.body { margin: 0; padding-left: 1.25rem; }
code { color: var(--muted); }
.rule { margin: 1rem 0 1.5rem; }
.rule h3 { margin: 0; }
.rule p { margin: .25rem 0; max-width: 46rem; }
details summary { cursor: pointer; color: var(--muted); }
td code { overflow-wrap: anywhere; }
code a { color: var(--link); }
.terms th { white-space: normal; overflow-wrap: anywhere; min-width: 7rem; }
.terms td { max-width: 46rem; }
:target { scroll-margin-top: 1rem; }
tr:target, .rule:target { background: #6b4e2466; outline: 2px solid var(--link); }
"#;

/// A page of the wiki.
fn page(title: &str, body: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{} · Colony wiki</title><link rel="stylesheet" href="style.css"></head>
<body><header><a href="index.html">Colony wiki</a><a href="catalogue.html">Catalogue</a><a href="mind-dwarf.html">How a dwarf decides</a><a href="settings.html">Settings</a><a href="rock.html">The rock</a></header>
<main>{body}</main>
<footer>Made by <code>cargo xtask wiki</code> from the colony's data.</footer>
</body>
</html>
"#,
        esc(&cap(title))
    )
}

fn parse<T: serde::de::DeserializeOwned>(text: &str, what: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|error| format!("{what}: {error}"))
}

/// The entries of the list `list` of `value`, each a struct.
fn items(value: &Value, list: &str) -> Result<Vec<Fields>, String> {
    let Some(Value::Seq(entries)) = get(value, list) else {
        return Err(format!("{list}: no list `{list}`"));
    };
    let entries: Option<Vec<Fields>> = entries.iter().map(fields).collect();
    entries.ok_or_else(|| format!("{list}: an entry that is not a struct"))
}

/// The entries of the list `list` of `text`, each on a line of its own,
/// with the section it is under (`first` before any heading) and the
/// comment above it.
fn entries(text: &str, list: &str, first: &str) -> Result<Vec<Entry>, String> {
    let fields = items(&parse(text, list)?, list)?;
    let notes = annotations(text, first);
    if notes.len() != fields.len() {
        return Err(format!(
            "{list}: {} entries on {} lines; each must be on a line of its own",
            fields.len(),
            notes.len()
        ));
    }
    let entries = fields.into_iter().zip(notes);
    Ok(entries
        .map(|(fields, (section, note))| Entry {
            fields,
            section,
            note,
        })
        .collect())
}

/// For each entry of a list of content, an entry a line indented eight
/// spaces: the section it is under, and the comment just above it.
fn annotations(text: &str, first: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut section = first.to_string();
    let mut heading: Option<String> = None;
    let mut note: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(comment) = line.trim().strip_prefix("//").map(str::trim) {
            match (comment.strip_prefix("----"), heading.as_mut()) {
                (Some(rest), _) => heading = Some(rest.trim().to_string()),
                (None, Some(open)) => *open = format!("{open} {comment}"),
                (None, None) => note.push(comment),
            }
            if heading.as_ref().is_some_and(|open| open.ends_with("----")) {
                section = title(&heading.take().unwrap_or_default());
            }
            continue;
        }
        if let Some(open) = heading.take() {
            section = title(&open);
        }
        if line.starts_with("        (") {
            found.push((section.clone(), clean(&note.join(" "))));
        }
        note.clear();
    }
    found
}

/// The title of a heading: up to its decisions, a colon or a comma.
fn title(heading: &str) -> String {
    let heading = heading.trim_end_matches('-').trim();
    let end = [" (D-", ":", ","]
        .iter()
        .filter_map(|stop| heading.find(stop))
        .min()
        .unwrap_or(heading.len());
    cap(heading[..end].trim())
}

/// A comment without the decisions it cites, ` (D-12)`, for readers.
fn clean(text: &str) -> String {
    let mut text = text.to_string();
    while let Some(at) = text.find(" (D-") {
        let end = text[at..].find(')').map_or(text.len(), |end| at + end + 1);
        text.replace_range(at..end, "");
    }
    text
}

fn made(entry: &Entry) -> Craft {
    let takes = match entry.fields.get("takes") {
        Some(Value::String(kind)) => vec![(kind.clone(), entry.int("count").unwrap_or(1))],
        other => other.map(pairs).unwrap_or_default(),
    };
    let kept = if truthy(&entry.fields, "keeps") {
        "Kept by its maker.".to_string()
    } else {
        entry
            .int("most")
            .map_or_else(String::new, |most| format!("Stored, up to {most}."))
    };
    Craft {
        apart: false,
        at: text(&entry.fields, "at").to_string(),
        role: text(&entry.fields, "role").to_string(),
        takes,
        gives: vec![(
            text(&entry.fields, "makes").to_string(),
            entry.int("yields").unwrap_or(1),
        )],
        work: entry.int("work").unwrap_or(0),
        note: format!("{kept} {}", entry.note).trim().to_string(),
        demo: None,
    }
}

fn parted(entry: &Entry) -> Craft {
    let mut takes = vec![(
        text(&entry.fields, "takes").to_string(),
        entry.int("count").unwrap_or(1),
    )];
    takes.extend(entry.fields.get("with").map(pairs).unwrap_or_default());
    let wears = entry.int("wears").map_or_else(String::new, |wears| {
        format!("A part comes back worn {wears} hundredths of its life more.")
    });
    Craft {
        apart: true,
        at: text(&entry.fields, "at").to_string(),
        role: text(&entry.fields, "role").to_string(),
        takes,
        gives: entry.fields.get("gives").map(pairs).unwrap_or_default(),
        work: entry.int("work").unwrap_or(0),
        note: format!("{wears} {}", entry.note).trim().to_string(),
        demo: None,
    }
}

fn stratum(fields: Fields) -> Stratum {
    let level = fields.get("level").and_then(int).unwrap_or(0);
    let finds = fields
        .into_iter()
        .filter_map(|(list, value)| match value {
            Value::Seq(kinds) => Some((list, kinds.iter().map(plain).collect())),
            _ => None,
        })
        .collect();
    Stratum { level, finds }
}

fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Map(map) => map.get(&Value::String(key.to_string())),
        _ => None,
    }
}

/// The fields of a struct, by name.
fn fields(value: &Value) -> Option<Fields> {
    match value {
        Value::Map(map) => Some(
            map.iter()
                .map(|(key, value)| (plain(key), value.clone()))
                .collect(),
        ),
        _ => None,
    }
}

/// The structs of the list `key` of `fields`.
fn items_of(fields: &Fields, key: &str) -> Vec<Fields> {
    match fields.get(key) {
        Some(Value::Seq(items)) => items.iter().filter_map(self::fields).collect(),
        _ => Vec::new(),
    }
}

fn text<'a>(fields: &'a Fields, key: &str) -> &'a str {
    match fields.get(key) {
        Some(Value::String(text)) => text,
        _ => "",
    }
}

fn truthy(fields: &Fields, key: &str) -> bool {
    matches!(fields.get(key), Some(Value::Bool(true)))
}

fn int(value: &Value) -> Option<i64> {
    value.clone().into_rust().ok()
}

/// A pair of a name and a number, `("iron-bar", 2)`, and what follows.
fn pair(value: &Value) -> Option<(String, i64)> {
    match value {
        Value::Seq(items) => match items.as_slice() {
            [Value::String(name), count, ..] => Some((name.clone(), int(count)?)),
            _ => None,
        },
        _ => None,
    }
}

fn pairs(value: &Value) -> Vec<(String, i64)> {
    match value {
        Value::Seq(items) => items.iter().filter_map(pair).collect(),
        _ => Vec::new(),
    }
}

/// Whether `value` is, or holds, the string `name`.
fn names(value: &Value, name: &str) -> bool {
    match value {
        Value::String(text) => text == name,
        Value::Seq(items) => items.iter().any(|item| names(item, name)),
        Value::Map(map) => map.values().any(|item| names(item, name)),
        _ => false,
    }
}

/// A value as plain, escaped text: a string as it is, else as RON.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => esc(text),
        other => esc(&ron::to_string(other).unwrap_or_default()),
    }
}

/// A square of a colour of a look, `(r, g, b)`.
fn swatch(value: &Value) -> String {
    let rgb: Vec<String> = match value {
        Value::Seq(parts) => parts.iter().map(plain).collect(),
        _ => Vec::new(),
    };
    let rgb = rgb.join(",");
    format!(r#"<span class="swatch" title="rgb({rgb})" style="background:rgb({rgb})"></span>"#)
}

/// `a`, `a and b`, `a, b and c`.
fn and(items: &[String]) -> String {
    joined(items, "and")
}

/// `a`, `a or b`, `a, b or c`.
fn or(items: &[String]) -> String {
    joined(items, "or")
}

fn joined(items: &[String], word: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {word} {last}", rest.join(", ")),
    }
}

/// `1 thing` or `3 things`.
fn count(n: usize, what: &str) -> String {
    count_text(&n.to_string(), what)
}

fn count_text(n: &str, what: &str) -> String {
    if n == "1" {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// What a thing does or how it comes about, as sentences, `It …`: two
/// short ones joined with `and`, one with commas of its own alone; each
/// after the first `It also …`.
fn sentences(predicates: &[String]) -> String {
    let mut groups: Vec<Vec<String>> = Vec::new();
    for predicate in predicates {
        let short = !predicate.contains(',');
        match groups.last_mut() {
            Some(group) if short && group.len() == 1 && !group[0].contains(',') => {
                group.push(predicate.clone());
            }
            _ => groups.push(vec![predicate.clone()]),
        }
    }
    let said: Vec<String> = groups
        .iter()
        .enumerate()
        .map(|(place, group)| {
            let subject = if place == 0 { "It" } else { "It also" };
            format!("{subject} {}.", and(group))
        })
        .collect();
    said.join(" ")
}

/// A count of coins, `1 coin` or `6 coins`.
fn coins(count: &str) -> String {
    if count == "1" {
        "1 coin".to_string()
    } else {
        format!("{count} coins")
    }
}

fn list(title: &str, items: &[String]) -> String {
    if items.is_empty() {
        return String::new();
    }
    format!("<h2>{title}</h2>{}", list_of(items))
}

fn list_of(items: &[String]) -> String {
    let items: String = items
        .iter()
        .map(|item| format!("<li>{item}</li>"))
        .collect();
    format!("<ul>{items}</ul>")
}

/// A name as words: `steel-pick` as `steel pick`.
fn human(name: &str) -> String {
    name.replace(['-', '_'], " ")
}

fn cap(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A comment as HTML: escaped, its `code` in backquotes as code.
fn prose(text: &str) -> String {
    esc(text)
        .split('`')
        .enumerate()
        .map(|(place, part)| match place % 2 {
            1 => format!("<code>{part}</code>"),
            _ => part.to_string(),
        })
        .collect()
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colony() -> Sources {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages/games/colony/data");
        Sources::read(&dir).expect("the colony's data is there")
    }

    fn file<'a>(site: &'a Site, name: &str) -> &'a str {
        let found = site.files.iter().find(|(file, _)| file == name);
        found.map(|(_, text)| text.as_str()).expect(name)
    }

    /// The workshops a colony never comes to build, each with the parts it
    /// lacks, from what nature gives and what the workshops it has make of that
    /// (D-582): what the rock holds, what sprouts, what is felled and what trees
    /// bear. Nothing made by taking things apart, nor off a creature, counts.
    fn out_of_reach(wiki: &Wiki) -> BTreeMap<String, Vec<String>> {
        let found = wiki.strata.iter().flat_map(|stratum| &stratum.finds);
        let mut has: BTreeSet<String> = found.flat_map(|(_, kinds)| kinds).cloned().collect();
        for kind in &wiki.kinds {
            let grows = kind.fields.contains_key("sprouts");
            has.extend(grows.then(|| kind.name().to_string()));
            let gives = ["timber", "bears"].map(|key| kind.fields.get(key));
            for gives in gives.into_iter().flatten() {
                let named = wiki.kinds.iter().filter(|it| names(gives, it.name()));
                has.extend(named.map(|it| it.name().to_string()));
            }
        }
        let parts = |shop: &Entry| -> Vec<String> {
            let blocks = shop.fields.get("blocks").and_then(int).unwrap_or(0);
            let blocks = (blocks > 0).then(|| "stone-block".to_string());
            let parts = shop.fields.get("parts").map(pairs).unwrap_or_default();
            parts.into_iter().map(|it| it.0).chain(blocks).collect()
        };
        // Felling is no workshop: nobody builds it.
        let mut waits: Vec<&Entry> = wiki.workshops.iter().collect();
        waits.retain(|shop| !parts(shop).is_empty());
        let mut stands: BTreeSet<&str> = BTreeSet::new();
        loop {
            let before = (stands.len(), has.len());
            for shop in &waits {
                let whole = parts(shop).iter().all(|part| has.contains(part));
                stands.extend(whole.then(|| shop.name()));
            }
            for craft in wiki.crafts.iter().filter(|craft| !craft.apart) {
                let can = stands.contains(craft.at.as_str())
                    && craft.takes.iter().all(|(kind, _)| has.contains(kind));
                let gives = craft.gives.iter().filter(|_| can);
                has.extend(gives.map(|(kind, _)| kind.clone()));
            }
            if before == (stands.len(), has.len()) {
                break;
            }
        }
        let never = waits
            .into_iter()
            .filter(|shop| !stands.contains(shop.name()));
        let lacks = |shop: &Entry| {
            let parts = parts(shop).into_iter();
            parts.filter(|part| !has.contains(part)).collect()
        };
        never
            .map(|shop| (shop.name().to_string(), lacks(shop)))
            .collect()
    }

    #[test]
    fn every_workshop_can_be_built_from_what_nature_gives() {
        let mut sources = colony();
        let never = out_of_reach(&Wiki::new(&sources).unwrap());
        assert!(never.is_empty(), "never built, for want of: {never:?}");
        // The table the plan is drawn at, of what there is before anybody digs:
        // two stones in it, and no colony ever dug one (D-583).
        let wiki = Wiki::new(&sources).unwrap();
        let mut shops = wiki.workshops.iter();
        let table = shops.find(|shop| shop.name() == "drafting-table").unwrap();
        assert_eq!(table.fields.get("blocks").and_then(int), Some(0));
        let parts = pairs(&table.fields["parts"]);
        assert!(parts.iter().all(|(kind, _)| kind == "log"), "{parts:?}");
        // A loom of the cloth it weaves is one nobody builds; nor, then, a
        // tailor's table, to cut it on.
        let loom = r#"("moss-thread", 4), ("stalk-shuttle""#;
        assert_eq!(sources.workshops.matches(loom).count(), 1);
        let own = loom.replace("moss-thread", "cloth");
        sources.workshops = sources.workshops.replace(loom, &own);
        let never = out_of_reach(&Wiki::new(&sources).unwrap());
        let cloth = vec!["cloth".to_string()];
        assert_eq!(never["loom"], cloth);
        assert_eq!(never["tailors-table"], cloth);
        assert!(!never.contains_key("spinning-wheel"), "{never:?}");
    }

    #[test]
    fn every_kind_workshop_role_and_creature_has_a_page_drawn_from_the_atlas() {
        let sources = colony();
        let site = generate(&sources).expect("the wiki is made");
        assert_eq!(site.atlas, "colony.png");
        let wiki = Wiki::new(&sources).unwrap();
        assert_eq!(wiki.kinds.len(), 535);
        // Every kind and creature has its tile, and every workshop but
        // felling, which is the trees themselves.
        assert_eq!(wiki.kind_tiles.len(), wiki.kinds.len());
        assert!(
            wiki.kind_tiles
                .values()
                .all(|tile| wiki.atlas.cells.contains_key(tile))
        );
        assert_eq!(wiki.workshop_tiles.len(), wiki.workshops.len() - 1);
        assert!(
            wiki.creatures
                .iter()
                .all(|c| wiki.atlas.cells.contains_key(&c.tile))
        );
        let pages = wiki.kinds.len() + wiki.workshops.len() + wiki.roles.len();
        // Besides, each mind, the style, the index, the rock and the
        // settings.
        assert_eq!(wiki.roles.len(), 24, "every role of the vocabulary");
        assert_eq!(wiki.minds.len(), 10);
        // Besides, the home page and the catalogue.
        // And the scene tests, and their notes for the web app (D-402).
        let all = pages + wiki.creatures.len() + wiki.minds.len() + wiki.topics.len() + 7;
        assert_eq!(site.files.len(), all);
        assert!(file(&site, "style.css").contains("url(colony.png)"));
        for (name, text) in &site.files {
            // Every link is to a page of the wiki, and to a place on it
            // that is there.
            for href in text.split("href=\"").skip(1) {
                let target = &href[..href.find('"').unwrap()];
                // The web app beside the wiki, out of it (D-316).
                if target.starts_with("../") {
                    continue;
                }
                let (target, place) = target.split_once('#').unwrap_or((target, ""));
                // A place on the page itself (D-468).
                let target = if target.is_empty() { name } else { target };
                let found = site.files.iter().find(|(file, _)| file == target);
                assert!(
                    found.is_some(),
                    "{name} links to {target}, which is not a page"
                );
                let (_, page) = found.unwrap();
                assert!(
                    place.is_empty() || page.contains(&format!("id=\"{place}\"")),
                    "{name} links to {target}#{place}, which is not on it"
                );
            }
        }
    }

    #[test]
    fn every_name_in_a_minds_formulas_leads_to_an_entry_that_says_what_it_is() {
        // D-468.
        let site = generate(&colony()).unwrap();
        for species in ["dwarf", "goat"] {
            let page = file(&site, &format!("mind-{species}.html"));
            for link in page.split(r##"<a href="#"##).skip(1) {
                let at = link.split('"').next().unwrap();
                assert_eq!(page.matches(&format!(r#"id="{at}""#)).count(), 1, "{at}");
            }
            for row in page.split(r#"<tr id="is-"#).skip(1) {
                let (name, rest) = row.split_once('"').unwrap();
                assert!(
                    !rest.contains("<td><"),
                    "{species}: `{name}` is not told of"
                );
            }
        }
        let dwarf = file(&site, "mind-dwarf.html");
        assert!(dwarf.contains(r##"<a href="#is-thirst_empty">thirst_empty</a>"##));
        assert!(dwarf.contains(r#"<tr id="is-thirst_empty">"#));
        assert!(dwarf.contains(r#"<tr id="is-water_held">"#));
        assert!(dwarf.contains("Set</a> to <code>1000</code>"));
    }

    #[test]
    fn a_kinds_page_says_what_it_is_for_from_what_names_it() {
        let site = generate(&colony()).unwrap();
        let text = |name: &str| {
            let page = file(&site, &format!("kind-{name}.html"));
            let start = page.find(r#"<div class="about">"#).unwrap();
            let about = &page[start..start + page[start..].find("</div>").unwrap()];
            // As it reads: the tags of links and sprites taken out.
            let mut plain = String::new();
            let mut in_tag = false;
            for c in about.chars() {
                match c {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    _ if !in_tag => plain.push(c),
                    _ => {}
                }
            }
            plain
        };
        // How it comes about: made, of one making or another; found in the
        // rock, its strata as one run; left when another is taken apart.
        let ale = text("ale");
        assert!(ale.contains("It is made at the still by the brewer, of mushroom."));
        // What it does, of its own fields: two short ones in a sentence.
        assert!(ale.contains("It is eaten for 800 energy and quenches 600 water."));
        assert!(ale.contains("It also cheers whoever eats it by 300."));
        assert!(text("coal").contains("It is found in the rock, on levels 0 to 119."));
        assert!(text("sand").contains("It also comes back from taking apart the hourglass."));
        assert!(text("bronze-tongs").contains("It is a tool at the smelter, where it speeds"));
        // What other kinds say of it: mended or sharpened with it.
        assert!(text("iron-bar").contains("It mends the pick, the iron pick,"));
        assert!(text("stone").contains("It sharpens the pick,"));
        // What is built of stone blocks, and the recipes it goes into.
        let blocks = text("stone-block");
        assert!(blocks.contains("It builds the forge (4),"));
        assert!(blocks.contains("It goes into 2 recipes at the mason bench"));
        assert!(blocks.contains("it ends up in the stone pipe and the stool."));
        // What it ends up in, the dearest named, and what it comes from.
        assert!(text("sand").contains("the dearest are the illuminated codex,"));
        let spectacles = text("spectacles");
        assert!(spectacles.contains("In the end it comes from brass scrap,"));
        assert!(spectacles.contains("The trader pays 6 coins for one."));
        assert!(text("iron-bar").contains("The trader pays 1 coin for one."));
        // The whole of each, by steps, folded away.
        assert!(file(&site, "kind-sand.html").contains("<h2>Ends up in</h2>"));
        assert!(file(&site, "kind-spectacles.html").contains("<h2>Made, in the end, of</h2>"));
    }

    #[test]
    fn a_kinds_page_shows_its_fields_how_it_is_made_and_where_it_is_found() {
        let site = generate(&colony()).unwrap();
        let pick = file(&site, "kind-steel-pick.html");
        assert!(pick.contains("<h1>Steel pick</h1>"));
        assert!(pick.contains("2000 g"));
        assert!(pick.contains("150, to a plain pick's 100"));
        assert!(pick.contains(r#"<h2>Made</h2>"#));
        assert!(pick.contains(r#"href="workshop-anvil.html""#));
        assert!(pick.contains(r#"href="kind-steel-bar.html""#));
        assert!(pick.contains("background-position"));
        // A look's shape is no link to the kind of the same name.
        let iron = file(&site, "kind-iron-pick.html");
        assert!(iron.contains("<code>pick</code>"));
        assert!(!file(&site, "kind-pick.html").contains("iron pick</a> (look)"));
        let copper = file(&site, "kind-copper-ore.html");
        assert!(copper.contains("levels 0 to 7"));
        assert!(copper.contains("ores 3 in 7"));
        assert!(copper.contains("<h2>Made into</h2>"));
        // The section a kind is under, and the comment above it.
        let belt = file(&site, "kind-leather-belt.html");
        assert!(belt.contains(FIRST));
        assert!(belt.contains("A belt worn to hang a hand tool from"));
        assert!(!belt.contains("(D-151)"));
        // What carries it, and what names it.
        // The dwarves come with nothing (D-516): one that wore a belt.
        let mut worn = colony();
        for (_, body) in worn
            .creatures
            .iter_mut()
            .filter(|(name, _)| name == "dwarf")
        {
            let belt =
                r#"(name: "belt", on: "body", is: "thing", kind: "leather-belt", how: "worn"),"#;
            *body = body.replacen("pieces: [", &format!("pieces: [{belt}"), 1);
        }
        let worn = generate(&worn).unwrap();
        let belt = file(&worn, "kind-leather-belt.html");
        assert!(belt.contains(r#"<a href="creature-dwarf.html">dwarf</a>: its belt, worn"#));
        let dwarf = file(&worn, "creature-dwarf.html");
        assert!(dwarf.contains(r#"href="kind-leather-belt.html""#));
        assert!(file(&site, "kind-iron-scrap.html").contains("(scrap)"));
        let log = file(&site, "kind-log.html");
        assert!(log.contains("<p class=\"kind\">Timber</p>"));
        assert!(file(&site, "kind-electrum-bar.html").contains("<h2>Taken apart</h2>"));
        assert!(file(&site, "kind-salt.html").contains("<h2>Used to take apart</h2>"));
        assert!(file(&site, "kind-iron-scrap.html").contains("<h2>Left by taking apart</h2>"));
        let mop = file(&site, "kind-mop.html");
        assert!(mop.contains("; mops floors"));
        assert!(mop.contains(r#"class="swatch""#));
        assert!(file(&site, "kind-timber-chest.html").contains("8 things"));
        assert!(file(&site, "kind-iron-lock.html").contains("1000 ticks of work"));
        assert!(file(&site, "kind-plum-tree.html").contains("3 × "));
        let deep = file(&site, "kind-deepsilver-ore.html");
        assert!(deep.contains("level 120 and down"));
    }

    #[test]
    fn workshops_roles_creatures_and_the_rock_have_pages() {
        let site = generate(&colony()).unwrap();
        let smelter = file(&site, "workshop-smelter.html");
        assert!(smelter.contains("<h2>Tools</h2>"));
        assert!(smelter.contains("hundredths of bare hands' pace"));
        assert!(smelter.contains("<h2>Made here</h2>"));
        assert!(smelter.contains("<h2>Taken apart here</h2>"));
        assert!(smelter.contains(r#"href="role-smith.html""#));
        let smith = file(&site, "role-smith.html");
        assert!(smith.contains("<h2>Works at</h2>"));
        assert!(smith.contains("<h2>Makes</h2>"));
        // A workshop's tables say neither where nor by whom, as its head
        // does; a role's not by whom; a thing's both (D-315).
        assert!(!smelter.contains("<th>At</th>") && !smelter.contains("<th>By</th>"));
        assert!(smith.contains("<th>At</th>") && !smith.contains("<th>By</th>"));
        let pick = file(&site, "kind-steel-pick.html");
        assert!(pick.contains("<th>At</th>") && pick.contains("<th>By</th>"));
        let dwarf = file(&site, "creature-dwarf.html");
        assert!(dwarf.contains("<h2>Pieces</h2>"));
        assert!(dwarf.contains("<b>hand-1</b>"));
        assert!(dwarf.contains("<h2>Nature</h2>"));
        // What a role does, from the comment above it in the vocabulary;
        // a role with no workshop has its page too.
        let manager = file(&site, "role-manager.html");
        assert!(manager.contains("tells dwarves which roles to take up or drop"));
        // A creature: what it is, its mind, and what it holds, in words.
        assert!(dwarf.contains("A dwarf&#x27;s body") || dwarf.contains("A dwarf's body"));
        assert!(dwarf.contains(r#"href="mind-dwarf.html""#));
        assert!(dwarf.contains("energy 2000 of 3000"));
        assert!(dwarf.contains("80 to 240"));
        // How a dwarf decides: its rules by what they are for, with the
        // comment above each, its senses and its habits.
        let mind = file(&site, "mind-dwarf.html");
        assert!(mind.contains("<h2>Its needs</h2>"));
        assert!(mind.contains("<h2>Its work</h2>"));
        assert!(mind.contains("<h3>Steal</h3>"));
        assert!(mind.contains("Only for a gain"));
        assert!(mind.contains("<summary>How a mind is written</summary>"));
        assert!(mind.contains("<code>caught</code>"));
        assert!(mind.contains("<b>eating</b>"));
        assert!(file(&site, "mind-goat.html").contains("<h3>Graze</h3>"));
        // The settings: the pace, each system with its comment, and each
        // setting with the comment above its line.
        let settings = file(&site, "settings.html");
        assert!(settings.contains("<code>ticks_per_second</code></th><td>15</td>"));
        assert!(settings.contains(r#"<h2 id="society">society</h2>"#));
        assert!(settings.contains("How far a dwarf sees a theft."));
        assert!(settings.contains(r#"<td rowspan="2">How many of a kind the trader holds"#));
        let rock = file(&site, "rock.html");
        assert!(rock.contains("<h2>Levels 8 to 39</h2>"));
        let index = file(&site, "catalogue.html");
        assert!(index.contains("<h2>Metal</h2>"));
        assert!(index.contains("<h2>Built where the plan says</h2>"));
        assert!(index.contains("data-search=\"steel pick steel pick the first catalogue\""));
        assert!(index.contains(r#"<input id="q""#));
        assert!(index.contains("<h2>How the colony works</h2>"));
        assert!(index.contains(r#"href="settings.html""#));
    }

    #[test]
    fn every_system_and_component_belongs_to_a_topic_whose_page_says_what_they_are() {
        let sources = colony();
        let wiki = Wiki::new(&sources).unwrap();
        let systems = wiki.system_notes().unwrap();
        for name in systems.keys().chain(wiki.schemas.keys()) {
            assert!(
                wiki.topics
                    .iter()
                    .any(|topic| topic.systems.contains(name) || topic.schemas.contains(name)),
                "{name} belongs to no topic in wiki/topics.ron"
            );
        }
        // Every system is described where it is composed.
        let bare: Vec<&String> = systems
            .iter()
            .filter(|(_, note)| note.is_empty())
            .map(|(name, _)| name)
            .collect();
        assert!(bare.is_empty(), "{bare:?} undescribed");
        let site = generate(&sources).unwrap();
        let society = file(&site, "topic-society.html");
        assert!(society.contains("<h1>Society and government</h1>"));
        assert!(society.contains(r#"<a href="settings.html#society"><b>society</b></a>"#));
        // A component's plain first paragraph, not the detail below it.
        assert!(society.contains("<b>Polity</b>: How the colony governs itself: the tax"));
        assert!(!society.contains("in thousandths"));
        assert!(society.contains(r#"href="role-manager.html""#));
        assert!(society.contains(r#"<a href="mind-dwarf.html#rule-steal">Steal</a>"#));
        assert!(file(&site, "mind-dwarf.html").contains(r#"<div class="rule" id="rule-steal">"#));
        assert!(file(&site, "settings.html").contains(r#"Part of: <a href="topic-society.html">"#));
        assert!(file(&site, "catalogue.html").contains(r#"href="topic-water.html""#));
        // A topic naming what is not there is an error.
        for (from, to) in [
            (r#"systems: ["society"]"#, r#"systems: ["gone"]"#),
            (
                r#"schemas: ["pool", "soaks", "grime"]"#,
                r#"schemas: ["gone"]"#,
            ),
            (r#"tasks: ["sell""#, r#"tasks: ["gone""#),
            (r#"roles: ["woodcutter"]"#, r#"roles: ["gone"]"#),
        ] {
            let mut stale = colony();
            stale.topics = stale.topics.replacen(from, to, 1);
            let error = generate(&stale).err().unwrap();
            assert!(
                error.contains("names no") && error.contains("`gone`"),
                "{error}"
            );
        }
    }

    #[test]
    fn the_home_page_links_to_where_to_start_and_things_picked_by_rules() {
        let site = generate(&colony()).unwrap();
        let home = file(&site, "index.html");
        for section in [
            "Start here",
            "How the colony works",
            "The finest things",
            "Longest in the making",
            "Found deepest",
            "The busiest workshops",
            "Creatures",
        ] {
            assert!(home.contains(&format!("<h2>{section}</h2>")), "{section}");
        }
        assert!(home.contains(r#"href="catalogue.html""#));
        assert!(
            home.contains(r#"href="kind-ruby-crown.html""#),
            "the finest"
        );
        assert!(home.contains("level 120 and down"));
        assert!(home.contains(r#"href="workshop-carpenters-bench.html""#));
        assert!(Wiki::shelf("Nothing", "None", "").is_empty());
    }

    #[test]
    fn each_scene_tests_title_and_comment_are_written_for_the_web_app() {
        // The web app captions a play with them: a RON map by the name a
        // recording carries.
        let site = generate(&colony()).unwrap();
        let notes: std::collections::BTreeMap<String, (String, String)> =
            ron::from_str(file(&site, "scene-notes.ron")).unwrap();
        let (title, note) =
            &notes["scenes.work.two_dwarves_carry_together_a_load_too_heavy_for_one"];
        assert_eq!(title, "Two dwarves carry together a load too heavy for one");
        assert!(note.contains("A stalk, six kilograms"));
    }

    #[test]
    fn the_scene_tests_are_listed_each_linked_to_its_plays() {
        // Without the recordings, each test links to its first play; with
        // them, to each it played, or none (D-316).
        let site = generate(&colony()).unwrap();
        let scenes = file(&site, "scenes.html");
        assert!(scenes.contains("<h2>Work</h2>"));
        assert!(scenes.contains(
            r#"href="../index.html#scene=scenes.work.two_dwarves_carry_together_a_load_too_heavy_for_one.1""#
        ));
        assert!(scenes.contains("A stalk, six kilograms"));
        assert!(file(&site, "index.html").contains(r#"href="scenes.html""#));
        let mut sources = colony();
        sources.recordings = Some(vec![
            "scenes.work.two_dwarves_carry_together_a_load_too_heavy_for_one.1.ron".to_string(),
            "scenes.work.two_dwarves_carry_together_a_load_too_heavy_for_one.2.ron".to_string(),
        ]);
        let recorded = generate(&sources).unwrap();
        let scenes = file(&recorded, "scenes.html");
        assert!(scenes.contains("_too_heavy_for_one.2\">play 2</a>"));
        assert!(scenes.contains("plays no scene"));
    }

    #[test]
    fn each_recipe_links_to_its_play_watched_made() {
        // A recipe's row links to the recipe test's play of it, the
        // recipe's place counted from one; with the recordings, only
        // those played; the scenes page lists a few of many (D-376).
        let link = |play: usize| format!("#scene={RECIPE_DEMOS}.{play}\">watch it made</a>");
        let site = generate(&colony()).unwrap();
        assert!(file(&site, "kind-steel-pick.html").contains(&link(1)));
        let mut sources = colony();
        sources.recordings = Some(
            (1..=25)
                .map(|play| format!("{RECIPE_DEMOS}.{play}.ron"))
                .collect(),
        );
        let recorded = generate(&sources).unwrap();
        let workshop = file(&recorded, "workshop-smelter.html");
        assert!(workshop.contains(&link(8)));
        let made_late = recorded
            .files
            .iter()
            .filter(|(name, _)| name.ends_with(".html"))
            .any(|(_, text)| text.contains(&link(26)));
        assert!(!made_late, "a recipe past the plays recorded links to none");
        assert!(file(&recorded, "scenes.html").contains("and 22 more"));
    }

    #[test]
    fn every_page_and_card_has_a_picture() {
        // Each page's head and each card drawn from the atlas: a
        // workshop's picture of three by three cells, felling by its axe,
        // a role by its workshop or what the topics name for it (D-315).
        let site = generate(&colony()).unwrap();
        for (name, text) in site
            .files
            .iter()
            .filter(|(name, _)| name.ends_with(".html"))
        {
            let at = text.find("sprite none").unwrap_or(0);
            assert!(
                !text.contains("sprite none"),
                "{name} has a picture missing: {}",
                &text[at.saturating_sub(300)..(at + 50).min(text.len())]
            );
        }
        assert!(file(&site, "workshop-forge.html").contains("sprite group"));
        let wiki = Wiki::new(&colony()).unwrap();
        assert_eq!(wiki.drawn("nothing-at-all"), "nothing-at-all");
        assert!(
            wiki.atlas
                .sprite("nothing-at-all", 1)
                .contains("sprite none")
        );
        assert_ne!(wiki.workshop_tile("felling"), "");
        assert_ne!(wiki.role_tile("trader"), "");
        assert_eq!(wiki.role_tile("nobody"), "");
    }

    #[test]
    fn headings_and_comments_name_the_sections_and_describe_the_entries() {
        let text = "// The file.\n(\n    list: [\n        (name: \"a\"),\n\n        // ---- Metal (D-1): bars,\n        // and alloys ----\n        // A bar `x` (D-2, D-3).\n        (name: \"b\"),\n        // ---- Trees, never a thing\n        (name: \"c\"),\n    ],\n)\n";
        let notes = annotations(text, "First");
        assert_eq!(
            notes,
            [
                ("First".to_string(), String::new()),
                ("Metal".to_string(), "A bar `x`.".to_string()),
                ("Trees".to_string(), String::new()),
            ]
        );
        assert_eq!(prose("a `x` <b>"), "a <code>x</code> &lt;b&gt;");
        assert_eq!(clean("open (D-4"), "open");
        let entries = entries(text, "list", "First").unwrap();
        assert_eq!(entries[1].name(), "b");
    }

    #[test]
    fn files_checked_out_with_carriage_returns_read_as_any() {
        // As a Windows checkout has them: the roles found all the same
        // (D-317).
        assert_eq!(lf("a\r\nb\n"), "a\nb\n");
        let windows = colony().vocabulary.replace('\n', "\r\n");
        assert_eq!(how::roles(&lf(&windows)).unwrap().len(), 24);
    }

    #[test]
    fn content_it_cannot_read_is_an_error() {
        let missing = Sources::read(Path::new("/no/such/folder")).err().unwrap();
        assert!(missing.starts_with("content/kinds.ron"));
        assert!(entries("(", "list", "").err().unwrap().starts_with("list:"));
        assert_eq!(
            entries("(other: [])", "list", "").err().unwrap(),
            "list: no list `list`"
        );
        let not_struct = entries("(list: [\n        1,\n])", "list", "")
            .err()
            .unwrap();
        assert_eq!(not_struct, "list: an entry that is not a struct");
        let two_on_a_line = entries("(list: [(a: 1), (a: 2)])", "list", "")
            .err()
            .unwrap();
        assert!(two_on_a_line.contains("each must be on a line of its own"));
        let mut sources = colony();
        sources
            .creatures
            .push(("ghost".to_string(), "(".to_string()));
        assert!(generate(&sources).err().unwrap().starts_with("ghost:"));
    }

    #[test]
    fn values_read_as_words() {
        let mut sources = colony();
        sources.creatures.push((
            "ghost".to_string(),
            "(pieces: 3, sighs: true, size: (tall: 3))".to_string(),
        ));
        let wiki = Wiki::new(&sources).unwrap();
        let ghost = wiki.creatures.iter().find(|c| c.name == "ghost").unwrap();
        assert_eq!(ghost.tile, "");
        let page = wiki.creature(ghost);
        assert!(page.contains("<p>yes</p>"));
        assert!(page.contains("<th>Tall</th>"));
        assert!(page.contains(r#"class="sprite none""#));
        let value: Value =
            ron::from_str("(a: Some(2), b: None, c: [1, 2], d: \"elsewhere\")").unwrap();
        assert_eq!(wiki.show(&value), "a 2; b None; c (1, 2); d elsewhere");
        assert_eq!(
            wiki.show(&ron::from_str("(\"pick\", 2)").unwrap())
                .matches("2 × ")
                .count(),
            1
        );
        assert_eq!(swatch(&Value::Unit), swatch(&Value::Seq(Vec::new())));
        assert!(!names(&Value::Unit, "pick"));
        assert!(get(&Value::Unit, "list").is_none());
        assert!(pair(&Value::Unit).is_none());
        assert!(pair(&ron::from_str("[1, 2]").unwrap()).is_none());
        assert!(pairs(&Value::Unit).is_empty());
        assert!(items_of(&Fields::new(), "pieces").is_empty());
        assert_eq!(cap(""), "");
    }
}
