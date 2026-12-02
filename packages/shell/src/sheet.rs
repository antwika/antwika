//! Character sheets (D-93): what an entity is, read from the world as a
//! game's appearance says to show it, and drawn over the world.

use antwika_domain::entity::Entity;
use antwika_domain::schema::FieldKind;
use antwika_domain::world::World;
use antwika_render_wgpu::appearance::{Field, Inspect, Rows};
use antwika_render_wgpu::overlay::{CELL, Overlay};
use std::collections::BTreeMap;

/// One line of a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What it says.
    pub text: String,
    /// Whether it heads a section, or the sheet.
    pub heading: bool,
}

impl Line {
    fn heading(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            heading: true,
        }
    }

    fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into().trim_end().to_string(),
            heading: false,
        }
    }
}

/// Reads a world the way an inspect section names things.
struct Reader<'a> {
    world: &'a World,
    inspect: &'a Inspect,
}

impl Reader<'_> {
    /// The words of `component` on `slot`, and the component's schema.
    fn value(&self, component: &str, slot: u32) -> Option<(&[u32], usize)> {
        let id = self.world.component_id(component)?;
        let words = self.world.set(id)?.get(slot)?;
        Some((words, usize::try_from(id).ok()?))
    }

    /// The field `field` of `component` on `slot`, and its kind.
    fn raw(&self, component: &str, slot: u32, field: &str) -> Option<(Vec<u32>, FieldKind)> {
        let (words, id) = self.value(component, slot)?;
        let (offset, kind) = self.world.schemas().get(id)?.field(field)?;
        let start = usize::try_from(offset).ok()?;
        let length = usize::try_from(kind.words()).ok()?;
        Some((words.get(start..start.checked_add(length)?)?.to_vec(), kind))
    }

    /// A field as the sheet shows it, then what follows it.
    fn show(&self, component: &str, slot: u32, field: &Field) -> Option<String> {
        let (words, kind) = self.raw(component, slot, &field.field)?;
        let word = *words.first()?;
        let pick = |index: usize| field.values.get(index).or(field.values.last()).cloned();
        let text = match kind {
            FieldKind::Entity => self.name(Entity::from_words([word, *words.get(1)?])),
            FieldKind::I32 => word.cast_signed().to_string(),
            FieldKind::Fx => (word.cast_signed() >> 16).to_string(),
            FieldKind::Bool | FieldKind::U32 => usize::try_from(word)
                .ok()
                .and_then(pick)
                .unwrap_or_else(|| word.to_string()),
        };
        Some(format!("{text}{}", field.then))
    }

    /// The fields of `component` on `slot` in a row; none if it has not
    /// the component.
    fn fields(&self, component: &str, slot: u32, fields: &[Field]) -> Option<String> {
        self.value(component, slot)?;
        Some(
            fields
                .iter()
                .filter_map(|field| self.show(component, slot, field))
                .collect(),
        )
    }

    /// What an entity is called.
    fn name(&self, entity: Entity) -> String {
        if entity == Entity::NONE {
            return "nobody".into();
        }
        if !self.world.entities().is_alive(entity) {
            return "gone".into();
        }
        let slot = entity.slot;
        self.inspect
            .names
            .iter()
            .find_map(|naming| {
                self.value(&naming.component, slot)?;
                let named = if naming.values.is_empty() {
                    naming.name.clone()
                } else {
                    let field = Field {
                        field: naming.field.clone(),
                        values: naming.values.clone(),
                        then: String::new(),
                    };
                    self.show(&naming.component, slot, &field)?
                };
                Some(named)
            })
            .unwrap_or_else(|| format!("#{slot}"))
    }

    /// Every entity hanging from `slot` by `how`, in slot order.
    fn hanging(&self, slot: u32, how: u32) -> Vec<u32> {
        let links = &self.inspect.links;
        let Some(set) = self
            .world
            .component_id(&links.component)
            .and_then(|id| self.world.set(id))
        else {
            return Vec::new();
        };
        set.slots()
            .iter()
            .copied()
            .filter(|&thing| {
                let to = self.raw(&links.component, thing, &links.to);
                let manner = self.raw(&links.component, thing, &links.how);
                to.is_some_and(|(words, _)| words.first() == Some(&slot))
                    && manner.is_some_and(|(words, _)| words.first() == Some(&how))
            })
            .collect()
    }

    /// The parts of `slot`, and theirs, in slot order.
    fn parts(&self, slot: u32) -> Vec<u32> {
        let part = self.inspect.links.part;
        let mut parts = Vec::new();
        let mut next = vec![slot];
        while !next.is_empty() {
            next = next
                .iter()
                .flat_map(|&at| self.hanging(at, part))
                .filter(|found| !parts.contains(found))
                .collect();
            parts.extend(&next);
        }
        parts.sort_unstable();
        parts
    }

    /// Every entity with `component` whose field `by` names `entity`.
    fn referring(&self, component: &str, by: &str, entity: Entity) -> Vec<u32> {
        let Some(set) = self
            .world
            .component_id(component)
            .and_then(|id| self.world.set(id))
        else {
            return Vec::new();
        };
        let named = entity.to_words();
        set.slots()
            .iter()
            .copied()
            .filter(|&slot| {
                self.raw(component, slot, by)
                    .is_some_and(|(words, _)| words[..] == named[..])
            })
            .collect()
    }

    /// One section's lines.
    fn section(&self, rows: &Rows, entity: Entity) -> Vec<Line> {
        let slot = entity.slot;
        match rows {
            Rows::Fields(rows) => rows
                .iter()
                .filter_map(|row| {
                    let shown = self.fields(&row.component, slot, &row.fields)?;
                    Some(Line::text(format!("{}: {shown}", row.label)))
                })
                .collect(),
            Rows::Parts {
                component,
                fields,
                less,
            } => self
                .parts(slot)
                .into_iter()
                .filter(|&part| {
                    less.as_ref().is_none_or(|(low, high)| {
                        let value = |field: &str| {
                            self.raw(component, part, field)
                                .and_then(|(words, _)| words.first().copied())
                        };
                        value(low) < value(high)
                    })
                })
                .filter_map(|part| {
                    let shown = self.fields(component, part, fields)?;
                    Some(Line::text(format!(
                        "{}: {shown}",
                        self.name(self.entity(part))
                    )))
                })
                .collect(),
            Rows::Held => {
                let links = &self.inspect.links;
                let mut lines = Vec::new();
                for part in self.parts(slot) {
                    for item in self.hanging(part, links.held) {
                        let holder = self.name(self.entity(part));
                        lines.push(Line::text(format!(
                            "{holder}: {}",
                            self.name(self.entity(item))
                        )));
                        let mut inside: BTreeMap<String, usize> = BTreeMap::new();
                        for thing in self.hanging(item, links.inside) {
                            *inside.entry(self.name(self.entity(thing))).or_default() += 1;
                        }
                        lines.extend(
                            inside
                                .into_iter()
                                .map(|(name, count)| Line::text(format!("  {count} {name}"))),
                        );
                    }
                }
                lines
            }
            Rows::Refers {
                component,
                by,
                fields,
                newest,
                last,
            } => {
                let mut found: Vec<(u32, u32)> = self
                    .referring(component, by, entity)
                    .into_iter()
                    .map(|slot| {
                        let order = self
                            .raw(component, slot, newest)
                            .and_then(|(words, _)| words.first().copied())
                            .unwrap_or(0);
                        (order, slot)
                    })
                    .collect();
                found.sort_unstable_by(|a, b| b.cmp(a));
                let most = if *last == 0 { found.len() } else { *last };
                found
                    .into_iter()
                    .take(most)
                    .filter_map(|(_, slot)| self.fields(component, slot, fields))
                    .map(Line::text)
                    .collect()
            }
        }
    }

    /// The entity in `slot` now.
    fn entity(&self, slot: u32) -> Entity {
        self.world
            .entities()
            .entity_at(slot)
            .unwrap_or(Entity::NONE)
    }
}

/// The sheet of `entity`: its name, then each section, with a word for
/// one that lists nothing; none if it is gone.
#[must_use]
pub fn sheet(world: &World, inspect: &Inspect, entity: Entity) -> Option<Vec<Line>> {
    if !world.entities().is_alive(entity) {
        return None;
    }
    let reader = Reader { world, inspect };
    let mut lines = vec![Line::heading(reader.name(entity))];
    for section in &inspect.sections {
        lines.push(Line::heading(section.title.clone()));
        let found = reader.section(&section.rows, entity);
        if found.is_empty() {
            lines.push(Line::text("-"));
        }
        lines.extend(found);
    }
    Some(lines)
}

/// What a click on the tile `tile` of level `level` picks: the first
/// entity there, by its `position`, that the sheet can show.
#[must_use]
pub fn pick(
    world: &World,
    inspect: &Inspect,
    position: &str,
    tile: (i32, i32),
    level: i32,
) -> Option<Entity> {
    let reader = Reader { world, inspect };
    let id = world.component_id(position)?;
    world.set(id)?.slots().iter().copied().find_map(|slot| {
        let at = |field| {
            reader
                .raw(position, slot, field)
                .and_then(|(words, _)| words.first().map(|word| word.cast_signed()))
        };
        let here = (at("x")?, at("y")?) == tile && at("z").unwrap_or(0) == level;
        let shown = inspect
            .select
            .iter()
            .any(|component| reader.value(component, slot).is_some());
        (here && shown).then(|| reader.entity(slot))
    })
}

/// Where `entity` is by its `position`: its tile, nudged by `dx` and
/// `dy` if it has them, and its level.
#[must_use]
pub fn place(
    world: &World,
    inspect: &Inspect,
    position: &str,
    entity: Entity,
) -> Option<((f32, f32), i32)> {
    let reader = Reader { world, inspect };
    let at = |field| {
        reader
            .raw(position, entity.slot, field)
            .and_then(|(words, _)| words.first().map(|word| word.cast_signed()))
    };
    // Nudges are fixed point, sixteen bits of fraction.
    let nudge = |field| at(field).map_or(0.0, |bits| bits as f32 / 65536.0);
    Some((
        (at("x")? as f32 + nudge("dx"), at("y")? as f32 + nudge("dy")),
        at("z").unwrap_or(0),
    ))
}

/// A frame round the tile at `corner`, `size` pixels a side, in
/// `overlay`.
pub fn frame(overlay: &mut Overlay, corner: (f32, f32), size: f32) {
    let line = (size / 16.0).max(1.0);
    let gold = [240, 200, 90, 255];
    let (x, y) = corner;
    overlay.fill((x, y), (size, line), gold);
    overlay.fill((x, y + size - line), (size, line), gold);
    overlay.fill((x, y), (line, size), gold);
    overlay.fill((x + size - line, y), (line, size), gold);
}

/// The widest a line of a sheet is drawn, in characters.
const WIDTH: usize = 34;

/// The sheet's lines in a panel at the right of a screen of `screen`
/// pixels, twice size on a wide one.
#[must_use]
pub fn panel(lines: &[Line], screen: (u32, u32)) -> Overlay {
    let scale = if screen.0 >= 900 { 2.0 } else { 1.0 };
    let (cell, row) = (CELL.0 * scale, (CELL.1 + 2.0) * scale);
    let margin = 4.0 * scale;
    let width = cell * WIDTH as f32 + margin * 2.0;
    let height = row * lines.len() as f32 + margin * 2.0;
    let left = screen.0 as f32 - width - margin;
    let mut overlay = Overlay::default();
    // A little space before each heading but the first.
    let gaps = lines.iter().skip(1).filter(|line| line.heading).count();
    let height = height + row / 2.0 * gaps as f32;
    overlay.fill((left, margin), (width, height), [18, 18, 26, 230]);
    let mut top = margin * 2.0;
    for (index, line) in lines.iter().enumerate() {
        let color = if line.heading {
            [240, 200, 90, 255]
        } else {
            [230, 230, 225, 255]
        };
        if line.heading && index > 0 {
            top += row / 2.0;
        }
        let text: String = line.text.chars().take(WIDTH).collect();
        overlay.text((left + margin, top), scale, color, &text);
        top += row;
    }
    overlay
}

#[cfg(test)]
#[allow(clippy::too_many_lines)]
mod tests {
    use super::*;
    use antwika_domain::command::Command;
    use antwika_domain::schema::{ComponentSchema, FieldSchema};
    use antwika_render_wgpu::appearance::{Links, Naming, Row, Section};

    fn schema(name: &str, fields: &[(&str, FieldKind)]) -> ComponentSchema {
        ComponentSchema {
            name: name.into(),
            version: 1,
            fields: fields
                .iter()
                .map(|(name, kind)| FieldSchema {
                    name: (*name).into(),
                    kind: *kind,
                    merge: None,
                    conserved: false,
                })
                .collect(),
        }
    }

    fn field(name: &str, values: &[&str], then: &str) -> Field {
        Field {
            field: name.into(),
            values: values.iter().map(|value| (*value).into()).collect(),
            then: then.into(),
        }
    }

    /// Dorna, 0, with a hand, 2, hurt, holding purse 4 with two coins in
    /// it, and a whole arm, 3; Brakk, 1; three things Dorna said; a thing
    /// with no name, 10, gone.
    fn world() -> (World, Vec<Entity>) {
        use FieldKind::{Bool, Entity as Ref, Fx, I32, U32};
        let mut world = World::new(
            vec![
                schema("Name", &[("index", U32)]),
                schema(
                    "Stat",
                    &[
                        ("amount", U32),
                        ("most", U32),
                        ("level", I32),
                        ("speed", Fx),
                        ("asleep", Bool),
                        ("friend", Ref),
                    ],
                ),
                schema("Attached", &[("to", Ref), ("how", U32)]),
                schema("Health", &[("amount", U32), ("most", U32)]),
                schema("Talk", &[("by", Ref), ("said", U32), ("topic", U32)]),
                schema("Purse", &[]),
                schema("Coin", &[]),
                schema("Hand", &[]),
                schema("Position", &[("x", I32), ("y", I32), ("z", I32)]),
                schema("Dwarf", &[]),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (name, stat, attached, health, talk) = (
            id("Name"),
            id("Stat"),
            id("Attached"),
            id("Health"),
            id("Talk"),
        );
        let (purse, coin, hand, position, dwarf) = (
            id("Purse"),
            id("Coin"),
            id("Hand"),
            id("Position"),
            id("Dwarf"),
        );
        let link = |to: Entity, how: u32| [to.to_words().to_vec(), vec![how]].concat();
        let mut spawned = Vec::new();
        let mut spawn = |world: &mut World, parts: Vec<(u32, Vec<u32>)>| {
            let entity = world.spawn(parts).unwrap();
            spawned.push(entity);
            entity
        };
        let dorna = spawn(
            &mut world,
            vec![(name, vec![0]), (position, vec![2, 3, 0]), (dwarf, vec![])],
        );
        let brakk = spawn(&mut world, vec![(name, vec![7]), (position, vec![5, 3, 0])]);
        let hurt = spawn(
            &mut world,
            vec![
                (attached, link(dorna, 1)),
                (hand, vec![]),
                (health, vec![3, 9]),
            ],
        );
        let _arm = spawn(
            &mut world,
            vec![(attached, link(dorna, 1)), (health, vec![9, 9])],
        );
        let bag = spawn(&mut world, vec![(attached, link(hurt, 2)), (purse, vec![])]);
        for _ in 0..2 {
            spawn(&mut world, vec![(attached, link(bag, 3)), (coin, vec![])]);
        }
        for (said, topic) in [(1, 0), (3, 1), (2, 2)] {
            spawn(
                &mut world,
                vec![(
                    talk,
                    [dorna.to_words().to_vec(), vec![said, topic]].concat(),
                )],
            );
        }
        let ghost = spawn(&mut world, vec![(coin, vec![])]);
        let friend = [brakk.to_words().to_vec()].concat();
        let words = [vec![5, 9, (-3i32).cast_unsigned(), 5 << 15, 1], friend].concat();
        world.apply(vec![
            Command::Insert {
                entity: dorna,
                component: stat,
                value: words.clone(),
            },
            Command::Insert {
                entity: brakk,
                component: stat,
                value: [&words[..5], &ghost.to_words()[..]].concat(),
            },
            Command::Despawn(ghost),
        ]);
        (world, spawned)
    }

    fn inspect() -> Inspect {
        let naming = |component: &str, field: &str, values: &[&str], name: &str| Naming {
            component: component.into(),
            field: field.into(),
            values: values.iter().map(|value| (*value).into()).collect(),
            name: name.into(),
        };
        Inspect {
            select: vec!["Dwarf".into()],
            names: vec![
                naming("Name", "index", &["Dorna", "Brakk"], ""),
                naming("Hand", "", &[], "hand"),
                naming("Purse", "", &[], "purse"),
                naming("Coin", "", &[], "coin"),
            ],
            sections: vec![
                Section {
                    title: "Vitals".into(),
                    rows: Rows::Fields(vec![
                        Row {
                            label: "Stat".into(),
                            component: "Stat".into(),
                            fields: vec![
                                field("amount", &[], "/"),
                                field("most", &[], " "),
                                field("level", &[], " "),
                                field("speed", &[], " "),
                                field("asleep", &["awake", "asleep"], " "),
                                field("friend", &[], ""),
                                field("nothing", &[], "!"),
                            ],
                        },
                        Row {
                            label: "Missing".into(),
                            component: "Water".into(),
                            fields: vec![field("amount", &[], "")],
                        },
                    ]),
                },
                Section {
                    title: "Injuries".into(),
                    rows: Rows::Parts {
                        component: "Health".into(),
                        fields: vec![field("amount", &[], "/"), field("most", &[], "")],
                        less: Some(("amount".into(), "most".into())),
                    },
                },
                Section {
                    title: "Body".into(),
                    rows: Rows::Parts {
                        component: "Health".into(),
                        fields: vec![field("amount", &[], "")],
                        less: None,
                    },
                },
                Section {
                    title: "Carrying".into(),
                    rows: Rows::Held,
                },
                Section {
                    title: "Said".into(),
                    rows: Rows::Refers {
                        component: "Talk".into(),
                        by: "by".into(),
                        fields: vec![field("topic", &["hello", "news"], "")],
                        newest: "said".into(),
                        last: 2,
                    },
                },
                Section {
                    title: "All said".into(),
                    rows: Rows::Refers {
                        component: "Talk".into(),
                        by: "by".into(),
                        fields: vec![field("said", &[], "")],
                        newest: String::new(),
                        last: 0,
                    },
                },
                Section {
                    title: "Nothing".into(),
                    rows: Rows::Refers {
                        component: "Missing".into(),
                        by: "by".into(),
                        fields: Vec::new(),
                        newest: String::new(),
                        last: 0,
                    },
                },
            ],
            links: Links::default(),
        }
    }

    #[test]
    fn a_sheet_shows_fields_parts_what_is_held_and_what_refers_to_it() {
        let (world, entities) = world();
        let lines: Vec<String> = sheet(&world, &inspect(), entities[0])
            .unwrap()
            .into_iter()
            .map(|line| {
                if line.heading {
                    format!("# {}", line.text)
                } else {
                    line.text
                }
            })
            .collect();
        assert_eq!(
            lines,
            vec![
                "# Dorna",
                "# Vitals",
                "Stat: 5/9 -3 2 asleep Brakk",
                "# Injuries",
                "hand: 3/9",
                "# Body",
                "hand: 3",
                "#3: 9",
                "# Carrying",
                "hand: purse",
                "  2 coin",
                "# Said",
                "news",
                "news",
                // In no order but their own: the last made first.
                "# All said",
                "2",
                "3",
                "1",
                "# Nothing",
                "-",
            ]
        );
        // Brakk's name is past the end of the names: the last one; its
        // friend is gone.
        let brakk = sheet(&world, &inspect(), entities[1]).unwrap();
        assert_eq!(brakk[0].text, "Brakk");
        assert!(brakk[2].text.ends_with("gone"), "{:?}", brakk[2]);
        let ghost = *entities.last().unwrap();
        assert_eq!(sheet(&world, &inspect(), ghost), None);
        let reader = Reader {
            world: &world,
            inspect: &inspect(),
        };
        assert_eq!(reader.name(Entity::NONE), "nobody");
        // Without links, nothing hangs from anything.
        let mut unlinked = inspect();
        unlinked.links.component = "Nowhere".into();
        let reader = Reader {
            world: &world,
            inspect: &unlinked,
        };
        assert!(reader.parts(entities[0].slot).is_empty());
    }

    #[test]
    fn a_click_picks_what_the_sheet_can_show_on_the_level_shown() {
        let (world, entities) = world();
        let inspect = inspect();
        assert_eq!(
            pick(&world, &inspect, "Position", (2, 3), 0),
            Some(entities[0])
        );
        assert_eq!(
            pick(&world, &inspect, "Position", (2, 3), 1),
            None,
            "another level"
        );
        assert_eq!(
            pick(&world, &inspect, "Position", (5, 3), 0),
            None,
            "not a dwarf"
        );
        assert_eq!(pick(&world, &inspect, "Nowhere", (2, 3), 0), None);
    }

    #[test]
    fn what_is_picked_is_placed_by_its_position_and_framed() {
        let (world, entities) = world();
        let inspect = inspect();
        assert_eq!(
            place(&world, &inspect, "Position", entities[0]),
            Some(((2.0, 3.0), 0))
        );
        assert_eq!(
            place(&world, &inspect, "Position", entities[2]),
            None,
            "a hand has none"
        );
        let mut overlay = Overlay::default();
        frame(&mut overlay, (10.0, 20.0), 32.0);
        let sides: Vec<_> = overlay
            .quads()
            .iter()
            .map(|quad| (quad.at, quad.size))
            .collect();
        assert_eq!(
            sides,
            vec![
                ((10.0, 20.0), (32.0, 2.0)),
                ((10.0, 50.0), (32.0, 2.0)),
                ((10.0, 20.0), (2.0, 32.0)),
                ((40.0, 20.0), (2.0, 32.0)),
            ]
        );
    }

    #[test]
    fn a_panel_sits_at_the_right_twice_size_on_a_wide_screen() {
        let lines = [Line::heading("Dorna"), Line::text("x".repeat(50))];
        let wide = panel(&lines, (1000, 600));
        let narrow = panel(&lines, (400, 300));
        let background = |overlay: &Overlay| overlay.quads()[0];
        assert_eq!(
            background(&wide).at.0 + background(&wide).size.0,
            1000.0 - 8.0
        );
        assert_eq!(background(&narrow).size.0, 6.0 * 34.0 + 8.0);
        // Five letters, and the line cut to thirty-four.
        assert_eq!(wide.quads().len(), 1 + 5 + 34);
        assert_eq!(wide.quads()[1].color, [240, 200, 90, 255]);
    }
}
