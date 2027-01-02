//! Character sheets (D-93): what an entity is, read from the world as a
//! game's appearance says to show it, and drawn over the world. Any
//! thing a sheet selects can be looked at, every name in one leads to
//! what it names, and boards list the world (D-146).

use antwika_domain::entity::Entity;
use antwika_domain::schema::FieldKind;
use antwika_domain::storage::SparseSet;
use antwika_domain::world::World;
use antwika_gui::{Item, Paint, Panel, Side};
use antwika_render_wgpu::appearance::{Board, Field, Inspect, Order, Row, Rows, Section, Stat};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::tongue::{fill, say, settle};
use std::collections::{BTreeMap, BTreeSet};

/// One line of a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What it says.
    pub text: String,
    /// Whether it heads a section, or the sheet.
    pub heading: bool,
    /// What it leads to, if anything (D-146).
    pub link: Option<Entity>,
    /// A bar after `text`, its label: how full, in thousandths, and what
    /// follows it (D-291).
    pub gauge: Option<(u16, String)>,
}

impl Line {
    pub(crate) fn heading(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            heading: true,
            link: None,
            gauge: None,
        }
    }

    pub(crate) fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into().trim_end().to_string(),
            heading: false,
            link: None,
            gauge: None,
        }
    }

    fn to(mut self, link: Option<Entity>) -> Self {
        self.link = link;
        self
    }
}

/// The first word of `field` in each row of `component`, in slot order:
/// none if the world has no such component or field. Read from the
/// column at once (D-455), where a lookup by name for each row took, in
/// a crowd, longer than its tick.
fn field_words(world: &World, component: &str, field: &str) -> Vec<u32> {
    let found = world.component_id(component).and_then(|id| {
        let schema = world.schemas().get(usize::try_from(id).ok()?)?;
        let (offset, _) = schema.field(field)?;
        Some((world.set(id)?, usize::try_from(offset).ok()?))
    });
    found.map_or_else(Vec::new, |(set, offset)| {
        let words = usize::try_from(set.words()).unwrap_or(1);
        set.values()
            .chunks_exact(words)
            .filter_map(|row| row.get(offset).copied())
            .collect()
    })
}

/// What hangs from each thing, and how: the links of a world, sorted by
/// what they hang from, with the column they were read from.
#[derive(Default)]
struct Hung {
    /// The component and its fields, as the appearance names them.
    names: (String, String, String),
    /// The column's slots and words when read.
    slots: Vec<u32>,
    values: Vec<u32>,
    /// What each thing hangs from and how, and the thing, in order.
    sorted: Vec<((u32, u32), u32)>,
}

thread_local! {
    /// The links last sorted (D-455): a frame reads a world many times,
    /// and every reader sorted all its links again, which for a crowd
    /// took longer than the frame.
    static HUNG: std::cell::RefCell<std::rc::Rc<Hung>> = std::cell::RefCell::default();
}

/// `parts` one after another; where one says `{rest}`, what comes after it goes there,
/// for a language that has its verbs last (D-711).
fn phrase(parts: &[String]) -> String {
    let mut told = String::new();
    for part in parts.iter().rev() {
        told = match part.split_once("{rest}") {
            // Nothing goes there: nor does what ties it to the words about it.
            Some((before, after)) if told.trim().is_empty() => {
                let after = after.split_once(' ').map_or("", |it| it.1);
                let before = before.trim_end_matches([' ', ',', ':']);
                format!("{before}{after}")
            }
            Some((before, after)) => format!("{before}{}{after}", told.trim_end()),
            None => format!("{part}{told}"),
        };
    }
    settle(told)
}

/// The links of `world`, sorted: those kept, if they were read from the
/// same column, word for word, so that a world changed in place is read
/// anew.
fn hung(world: &World, links: &antwika_render_wgpu::appearance::Links) -> std::rc::Rc<Hung> {
    let set = world
        .component_id(&links.component)
        .and_then(|id| world.set(id));
    let (slots, values) = set.map_or((&[][..], &[][..]), |set| (set.slots(), set.values()));
    let names = (&links.component, &links.to, &links.how);
    HUNG.with_borrow_mut(|kept| {
        let (component, to, how) = &kept.names;
        let same = (component, to, how) == names && kept.slots == slots && kept.values == values;
        if !same {
            let to = field_words(world, &links.component, &links.to);
            let how = field_words(world, &links.component, &links.how);
            let mut sorted: Vec<((u32, u32), u32)> = slots
                .iter()
                .zip(to.iter().zip(&how))
                .map(|(&thing, (&to, &how))| ((to, how), thing))
                .collect();
            sorted.sort_unstable();
            *kept = std::rc::Rc::new(Hung {
                names: (names.0.clone(), names.1.clone(), names.2.clone()),
                slots: slots.to_vec(),
                values: values.to_vec(),
                sorted,
            });
        }
        std::rc::Rc::clone(kept)
    })
}

/// Reads a world the way an inspect section names things.
struct Reader<'a> {
    world: &'a World,
    inspect: &'a Inspect,
    /// What hangs from each thing, and how, in slot order: sorted when
    /// first asked for (D-455), as most readers never ask.
    hung: std::cell::OnceCell<std::rc::Rc<Hung>>,
}

impl<'a> Reader<'a> {
    fn new(world: &'a World, inspect: &'a Inspect) -> Self {
        Self {
            world,
            inspect,
            hung: std::cell::OnceCell::new(),
        }
    }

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

    /// The words of `component` on `slot` from the field `field` on.
    fn words_from(&self, component: &str, slot: u32, field: &str) -> Vec<u32> {
        let from = || {
            let (words, id) = self.value(component, slot)?;
            let (offset, _) = self.world.schemas().get(id)?.field(field)?;
            Some(words.get(usize::try_from(offset).ok()?..)?.to_vec())
        };
        from().unwrap_or_default()
    }

    /// The first word of a field, if there is one.
    fn word(&self, component: &str, slot: u32, field: &str) -> Option<u32> {
        self.raw(component, slot, field)?.0.first().copied()
    }

    /// How many things `slot` stands for, if it is counted (D-106).
    fn counted(&self, slot: u32) -> Option<u32> {
        let counting = self.inspect.count.as_ref()?;
        self.word(&counting.component, slot, &counting.field)
    }

    /// A field as the sheet shows it, then what follows it; and the
    /// entity it names, if it names one.
    fn show(&self, component: &str, slot: u32, field: &Field) -> Option<(String, Option<Entity>)> {
        // Of another component, only while another field says, through
        // the entity a field names, or by a number looked up (D-410).
        let component = if field.component.is_empty() {
            component
        } else {
            &field.component
        };
        let slot = match &field.through {
            Some((of, by)) => {
                let (words, _) = self.raw(of, slot, by)?;
                let named = Entity::from_words([*words.first()?, *words.get(1)?]);
                self.world
                    .entities()
                    .is_alive(named)
                    .then_some(named.slot)?
            }
            None => slot,
        };
        for (of, by, values) in &field.when {
            values.contains(&self.word(of, slot, by)?).then_some(())?;
        }
        let (mut words, mut kind) = self.raw(component, slot, &field.field)?;
        if let Some((of, number, shown)) = &field.via {
            let wanted = *words.first()?;
            let id = self.world.component_id(of)?;
            let found = self
                .world
                .set(id)?
                .slots()
                .iter()
                .copied()
                .find(|&thing| self.word(of, thing, number) == Some(wanted))?;
            (words, kind) = self.raw(of, found, shown)?;
        }
        let word = *words.first()?;
        let values = if field.values.is_empty() && !field.named.is_empty() {
            self.inspect
                .names
                .iter()
                .find(|naming| naming.component == field.named)
                .map_or(&field.values, |naming| &naming.values)
        } else {
            &field.values
        };
        let pick = |index: usize| values.get(index).or(values.last()).cloned();
        let banded = |value: i64| {
            field
                .bands
                .iter()
                .find(|(least, _)| value >= i64::from(*least))
                .map(|(_, band)| {
                    if field.exact {
                        format!("{band} ({value})")
                    } else {
                        band.clone()
                    }
                })
        };
        let mut link = None;
        let text = match kind {
            // A field naming nothing shows nothing (D-146).
            FieldKind::Entity => {
                let named = Entity::from_words([word, *words.get(1)?]);
                link = self.world.entities().is_alive(named).then_some(named);
                if named == Entity::NONE {
                    String::new()
                } else {
                    self.name(named)
                }
            }
            FieldKind::I32 => {
                let value = word.cast_signed();
                banded(i64::from(value)).unwrap_or_else(|| value.to_string())
            }
            FieldKind::Fx => (word.cast_signed() >> 16).to_string(),
            // Each bit set, by its word (D-152).
            FieldKind::U32 if field.flags => {
                let set: Vec<&str> = (0..u32::BITS)
                    .filter(|&bit| word & 1_u32.checked_shl(bit).unwrap_or(0) != 0)
                    .map(|bit| {
                        usize::try_from(bit)
                            .ok()
                            .and_then(|at| field.values.get(at))
                            .map_or("?", String::as_str)
                    })
                    .collect();
                set.join(", ")
            }
            FieldKind::U32 if field.clock > 0 => {
                let seconds = word / field.clock;
                format!("{}:{:02}", seconds / 60, seconds % 60)
            }
            FieldKind::Bool | FieldKind::U32 => usize::try_from(word)
                .ok()
                .and_then(pick)
                .or_else(|| banded(i64::from(word)))
                .unwrap_or_else(|| word.to_string()),
        };
        // A field that shows nothing shows nothing after it (D-410).
        if text.is_empty() {
            return Some((String::new(), link));
        }
        Some((format!("{text}{}", field.then), link))
    }

    /// The fields of `component` on `slot` in a row, and the first entity
    /// they name; none if it has not the component.
    fn fields(
        &self,
        component: &str,
        slot: u32,
        fields: &[Field],
    ) -> Option<(String, Option<Entity>)> {
        self.value(component, slot)?;
        let mut link = None;
        let texts = fields
            .iter()
            .filter_map(|field| self.show(component, slot, field))
            .map(|(text, named)| {
                link = link.or(named);
                text
            });
        Some((phrase(&texts.collect::<Vec<_>>()), link))
    }

    /// The kind entity of the thing in `slot`, if it has one (D-146).
    fn kind_of(&self, slot: u32) -> Option<u32> {
        let kinds = self.inspect.kinds.as_ref()?;
        let number = self.word(&kinds.component, slot, &kinds.field)?;
        let id = self.world.component_id(&kinds.kind)?;
        self.world
            .set(id)?
            .slots()
            .iter()
            .copied()
            .find(|&kind| self.word(&kinds.kind, kind, &kinds.number) == Some(number))
    }

    /// A row's fields on `slot`, or on its kind; none if it has not the
    /// component.
    fn row(&self, row: &Row, slot: u32) -> Option<(String, Option<Entity>)> {
        let on = if row.kind { self.kind_of(slot)? } else { slot };
        self.row_on(row, on)
    }

    /// A row's fields on `on`, the entity that has them: the thing, or
    /// its kind.
    fn row_on(&self, row: &Row, on: u32) -> Option<(String, Option<Entity>)> {
        let (shown, link) = self.fields(&row.component, on, &row.fields)?;
        // A labelled row that says nothing is left out (D-291).
        if !row.label.is_empty() && shown.trim().is_empty() {
            return None;
        }
        let text = if row.label.is_empty() {
            shown
        } else {
            format!("{}: {shown}", row.label)
        };
        Some((text, link))
    }

    /// A row's line on `slot`: its text, or, if it is a gauge, its
    /// label and a bar as full as its first field is of its second, the
    /// fields after it (D-291).
    fn line(&self, row: &Row, slot: u32) -> Option<Line> {
        let Some((amount, most)) = &row.gauge else {
            let (text, link) = self.row(row, slot)?;
            return Some(Line::text(text).to(link));
        };
        let on = if row.kind { self.kind_of(slot)? } else { slot };
        let number = |field| {
            let (words, kind) = self.raw(&row.component, on, field)?;
            let word = *words.first()?;
            Some(match kind {
                FieldKind::I32 => i64::from(word.cast_signed()),
                _ => i64::from(word),
            })
        };
        let (amount, most) = (number(amount)?, number(most)?);
        // A gauge of nothing is no gauge: a job not worked at (D-424).
        if most <= 0 {
            return None;
        }
        let fill = u16::try_from((amount.clamp(0, most) * 1000) / most).unwrap_or(1000);
        let (note, link) = self.fields(&row.component, on, &row.fields)?;
        let mut line = Line::text(row.label.clone()).to(link);
        line.gauge = Some((fill, note.trim().to_string()));
        Some(line)
    }

    /// What an entity is called.
    /// Whether `section` is for `entity`: it has none of what it is without.
    fn shows(&self, section: &Section, entity: Entity) -> bool {
        let has = |component: &String| self.value(component, entity.slot).is_some();
        !section.without.iter().any(has)
    }

    fn name(&self, entity: Entity) -> String {
        if entity == Entity::NONE {
            return say("nobody");
        }
        if !self.world.entities().is_alive(entity) {
            return say("gone");
        }
        let slot = entity.slot;
        self.inspect
            .names
            .iter()
            .find_map(|naming| {
                self.value(&naming.component, slot)?;
                let alike = self.inspect.names.iter();
                let values = alike
                    .filter(|other| other.component == naming.like)
                    .map(|other| &other.values)
                    .next()
                    .unwrap_or(&naming.values);
                let named = if values.is_empty() {
                    naming.name.clone()
                } else {
                    let field = Field {
                        field: naming.field.clone(),
                        values: values.clone(),
                        ..Field::default()
                    };
                    self.show(&naming.component, slot, &field)?.0
                };
                Some(named)
            })
            .unwrap_or_else(|| format!("#{slot}"))
    }

    /// Every entity hanging from `slot` by `how`, in slot order.
    fn hanging(&self, slot: u32, how: u32) -> Vec<u32> {
        let hung = self
            .hung
            .get_or_init(|| hung(self.world, &self.inspect.links));
        let from = hung.sorted.partition_point(|(key, _)| *key < (slot, how));
        hung.sorted[from..]
            .iter()
            .take_while(|(key, _)| *key == (slot, how))
            .map(|&(_, thing)| thing)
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

    /// The parts of `slot` as a tree, each with how deep it is: parts
    /// hang from one body, so it ends.
    fn tree(&self, slot: u32, depth: usize, into: &mut Vec<(u32, usize)>) {
        for part in self.hanging(slot, self.inspect.links.part) {
            into.push((part, depth));
            self.tree(part, depth + 1, into);
        }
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

    /// A thing as a line: its count, if it is not one, and its name.
    fn thing(&self, prefix: &str, item: u32) -> Line {
        let name = self.name(self.entity(item));
        let text = match self.counted(item).filter(|&count| count != 1) {
            Some(count) => format!("{prefix}{count} {name}"),
            None => format!("{prefix}{name}"),
        };
        Line::text(text).to(Some(self.entity(item)))
    }

    /// One section's lines.
    #[allow(clippy::too_many_lines)]
    fn section(&self, rows: &Rows, entity: Entity) -> Vec<Line> {
        let slot = entity.slot;
        let links = &self.inspect.links;
        match rows {
            Rows::Fields(rows) => rows.iter().filter_map(|row| self.line(row, slot)).collect(),
            Rows::Parts {
                component,
                fields,
                less,
            } => self
                .parts(slot)
                .into_iter()
                .filter(|&part| {
                    less.as_ref().is_none_or(|(low, high)| {
                        self.word(component, part, low) < self.word(component, part, high)
                    })
                })
                .filter_map(|part| {
                    let (shown, _) = self.fields(component, part, fields)?;
                    let name = self.name(self.entity(part));
                    Some(Line::text(format!("{name}: {shown}")).to(Some(self.entity(part))))
                })
                .collect(),
            Rows::Body(columns) => {
                let mut parts = Vec::new();
                self.tree(slot, 0, &mut parts);
                // Only what has any of the columns: no face or mark.
                parts
                    .into_iter()
                    .filter_map(|(part, depth)| {
                        let shown: Vec<String> = columns
                            .iter()
                            .filter_map(|row| Some(self.row(row, part)?.0))
                            .collect();
                        let name = self.name(self.entity(part));
                        let text = format!("{}{name}: {}", "  ".repeat(depth), shown.join(", "));
                        (!shown.is_empty()).then(|| Line::text(text).to(Some(self.entity(part))))
                    })
                    .collect()
            }
            Rows::Held => {
                let mut lines = Vec::new();
                // What each part holds, then what the body wears (D-111).
                let held = self.parts(slot).into_iter().flat_map(|part| {
                    let holder = self.name(self.entity(part));
                    self.hanging(part, links.held)
                        .into_iter()
                        .map(move |item| (holder.clone(), item))
                });
                let worn = self
                    .hanging(slot, links.worn)
                    .into_iter()
                    .map(|item| (say("worn"), item));
                for (holder, item) in held.chain(worn) {
                    // A thing alone is no count; how full it is, if it
                    // says (D-424).
                    let mut line = self.thing(&format!("{holder}: "), item);
                    if let Some(full) = self
                        .inspect
                        .fill
                        .as_ref()
                        .and_then(|(component, field)| self.word(component, item, field))
                    {
                        line.text
                            .push_str(&fill(" ({full}% full)", &[("full", &full.to_string())]));
                    }
                    lines.push(line);
                    // Things inside by name, a stack as many.
                    let mut inside: BTreeMap<String, (u64, u32)> = BTreeMap::new();
                    for thing in self.hanging(item, links.inside) {
                        let entry = inside
                            .entry(self.name(self.entity(thing)))
                            .or_insert((0, thing));
                        entry.0 += u64::from(self.counted(thing).unwrap_or(1));
                    }
                    lines.extend(inside.into_iter().map(|(name, (count, thing))| {
                        Line::text(format!("  {count} {name}")).to(Some(self.entity(thing)))
                    }));
                }
                lines
            }
            Rows::Inside => [
                (links.held, say("held: ")),
                (links.worn, say("worn: ")),
                (links.inside, String::new()),
            ]
            .into_iter()
            .flat_map(|(how, prefix)| {
                self.hanging(slot, how)
                    .into_iter()
                    .map(move |item| self.thing(&prefix, item))
            })
            .collect(),
            Rows::Holder => {
                let mut lines = Vec::new();
                let mut at = slot;
                while lines.len() < 16 {
                    let to = self.raw(&links.component, at, &links.to);
                    let how = self.word(&links.component, at, &links.how);
                    let Some((to, Some(how))) = to.map(|(words, _)| (words, how)) else {
                        break;
                    };
                    let holder = Entity::from_words([
                        to.first().copied().unwrap_or(u32::MAX),
                        to.get(1).copied().unwrap_or(0),
                    ]);
                    if holder == Entity::NONE || !self.world.entities().is_alive(holder) {
                        break;
                    }
                    // Lying loose, it hangs from nothing, whatever its link
                    // names (D-424): before, "in #0".
                    let word = match how {
                        h if h == links.part => "part of {name}",
                        h if h == links.held => "held by {name}",
                        h if h == links.worn => "worn by {name}",
                        h if h == links.inside => "in {name}",
                        _ => break,
                    };
                    let text = fill(word, &[("name", &self.name(holder))]);
                    lines.push(Line::text(text).to(Some(holder)));
                    at = holder.slot;
                }
                if lines.is_empty() {
                    lines.push(Line::text(say("lying loose")));
                }
                lines
            }
            Rows::Refers {
                component,
                by,
                fields,
                newest,
                last,
                own,
            } => {
                let mut found: Vec<(u32, u32)> = self
                    .referring(component, by, entity)
                    .into_iter()
                    .map(|slot| (self.word(component, slot, newest).unwrap_or(0), slot))
                    .collect();
                found.sort_unstable_by(|a, b| b.cmp(a));
                let most = if *last == 0 { found.len() } else { *last };
                found
                    .into_iter()
                    .take(most)
                    .filter_map(|(_, slot)| {
                        let (shown, link) = self.fields(component, slot, fields)?;
                        if *own {
                            let who = self.entity(slot);
                            let name = self.name(who);
                            let text = if shown.is_empty() {
                                name
                            } else {
                                format!("{name}: {shown}")
                            };
                            Some(Line::text(text).to(Some(who)))
                        } else {
                            Some(Line::text(shown).to(link))
                        }
                    })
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

    /// Whether `slot` has any of `components`.
    fn has_any(&self, slot: u32, components: &[String]) -> bool {
        components
            .iter()
            .any(|component| self.value(component, slot).is_some())
    }

    /// The sheet `slot` has, its sections and what a glance shows: the
    /// first's, or else the first of the others that selects it.
    fn sheet_of(&self, slot: u32) -> Option<(&'a [Section], &'a [Row])> {
        let inspect = self.inspect;
        if self.has_any(slot, &inspect.select) {
            return Some((&inspect.sections, &inspect.brief));
        }
        inspect
            .sheets
            .iter()
            .find(|sheet| self.has_any(slot, &sheet.select))
            .map(|sheet| (&sheet.sections[..], &sheet.brief[..]))
    }

    /// How many tiles each way round its place `slot` is found (D-292).
    fn span(&self, slot: u32) -> i32 {
        self.sheet_rank(slot)
            .and_then(|rank| self.inspect.sheets.get(rank.checked_sub(1)?))
            .map_or(0, |sheet| i32::try_from(sheet.span).unwrap_or(0))
    }

    /// Which sheet selects `slot`: the first 0, the others in turn.
    fn sheet_rank(&self, slot: u32) -> Option<usize> {
        if self.has_any(slot, &self.inspect.select) {
            return Some(0);
        }
        self.inspect
            .sheets
            .iter()
            .position(|sheet| self.has_any(slot, &sheet.select))
            .map(|at| at + 1)
    }
}

/// The sheet of `entity`: its name, then each section of the tab `tab`,
/// or of all if none, but those that list nothing (D-291); none if it is
/// gone or has no sheet.
#[must_use]
pub fn sheet(
    world: &World,
    inspect: &Inspect,
    entity: Entity,
    tab: Option<&str>,
) -> Option<Vec<Line>> {
    if !world.entities().is_alive(entity) {
        return None;
    }
    let reader = Reader::new(world, inspect);
    let (sections, _) = reader.sheet_of(entity.slot)?;
    let mut lines = vec![Line::heading(reader.name(entity))];
    for section in sections
        .iter()
        .filter(|section| tab.is_none_or(|tab| section.tab.is_empty() || section.tab == tab))
    {
        let found = reader.section(&section.rows, entity);
        if found.is_empty() || !reader.shows(section, entity) {
            continue;
        }
        lines.push(Line::heading(section.title.clone()));
        lines.extend(found);
    }
    Some(lines)
}

/// How many tiles each way round its place `entity` covers, as its sheet
/// says (D-292).
#[must_use]
pub fn span_of(world: &World, inspect: &Inspect, entity: Entity) -> i32 {
    Reader::new(world, inspect).span(entity.slot)
}

/// Where `entity` is headed, as the appearance's aim reads it: its tile
/// and level, while it is set (D-291).
#[must_use]
pub fn aim(world: &World, inspect: &Inspect, entity: Entity) -> Option<((i32, i32), i32)> {
    let aim = inspect.aim.as_ref()?;
    let reader = Reader::new(world, inspect);
    let word = |field| reader.word(&aim.component, entity.slot, field);
    (word(&aim.set)? != 0).then_some(())?;
    let signed = |field| word(field).map(u32::cast_signed);
    Some(((signed("x")?, signed("y")?), signed("z").unwrap_or(0)))
}

/// Where what `entity` is headed for is drawn, as `drawn` says, if its
/// aim names what it is headed for (D-466) and that is alive, on the
/// level it heads for and within a tile of where it heads: a dwarf it
/// walks up to, pointed at as it moves. Else none, and its aim's tile
/// is where it is headed.
#[must_use]
pub fn aim_drawn(
    world: &World,
    inspect: &Inspect,
    position: &str,
    entity: Entity,
    drawn: &dyn Fn(Entity) -> Option<(f32, f32)>,
) -> Option<(f32, f32)> {
    let ((x, y), z) = aim(world, inspect, entity)?;
    let (of, by) = inspect.aim.as_ref()?.toward.as_ref()?;
    let words = Reader::new(world, inspect).raw(of, entity.slot, by)?.0;
    let named = Entity::from_words([*words.first()?, *words.get(1)?]);
    world.entities().is_alive(named).then_some(())?;
    let (holder, ((tx, ty), on)) = locate(world, inspect, position, named)?;
    let near = on == z && (tx - x as f32).abs() <= 1.0 && (ty - y as f32).abs() <= 1.0;
    near.then(|| drawn(holder)).flatten()
}

/// A tie drawn on the map (D-467): from where the tied is drawn to where
/// who carries the `thing` it is tied by is, in `color`.
#[derive(Clone, Debug, PartialEq)]
pub struct Tied {
    /// Where the tied is drawn: a deal's buyer.
    pub from: (f32, f32),
    /// Where who carries the thing is drawn: its seller.
    pub to: (f32, f32),
    /// The thing.
    pub thing: Entity,
    /// The line's colour.
    pub color: [u8; 4],
}

/// The ties of the appearance to draw on `level` (D-467): for each
/// entity a tie's field ties, drawn where `drawn` says, the thing its
/// `toward` names, if that is alive and another carries it on the level.
#[must_use]
pub fn ties(
    world: &World,
    inspect: &Inspect,
    position: &str,
    level: i32,
    drawn: &dyn Fn(Entity) -> Option<(f32, f32)>,
) -> Vec<Tied> {
    let reader = Reader::new(world, inspect);
    let on_level = |entity: Entity| {
        let (holder, (_, on)) = locate(world, inspect, position, entity)?;
        (on == level)
            .then(|| Some((holder, drawn(holder)?)))
            .flatten()
    };
    let tied = |tie: &antwika_render_wgpu::appearance::Tie, slot: u32| {
        let (component, field, values) = &tie.when;
        let value = reader.word(component, slot, field)?;
        values.contains(&value).then_some(())?;
        let words = reader.raw(component, slot, &tie.toward)?.0;
        let thing = Entity::from_words([*words.first()?, *words.get(1)?]);
        world.entities().is_alive(thing).then_some(())?;
        let (holder, from) = on_level(world.entities().entity_at(slot)?)?;
        let (other, to) = on_level(thing)?;
        let (r, g, b) = tie.color;
        (other != holder).then_some(Tied {
            from,
            to,
            thing,
            color: [r, g, b, 255],
        })
    };
    inspect
        .ties
        .iter()
        .flat_map(|tie| {
            world
                .component_id(&tie.when.0)
                .and_then(|id| world.set(id))
                .into_iter()
                .flat_map(|set| set.slots().iter().copied())
                .filter_map(move |slot| tied(tie, slot))
        })
        .collect()
}

/// The tabs of `entity`'s sheet that show something, in the order its
/// sections first name them (D-291).
#[must_use]
pub fn tabs(world: &World, inspect: &Inspect, entity: Entity) -> Vec<String> {
    if !world.entities().is_alive(entity) {
        return Vec::new();
    }
    let reader = Reader::new(world, inspect);
    let Some((sections, _)) = reader.sheet_of(entity.slot) else {
        return Vec::new();
    };
    let mut tabs: Vec<String> = Vec::new();
    for section in sections {
        if section.tab.is_empty() || tabs.contains(&section.tab) {
            continue;
        }
        if reader.shows(section, entity) && !reader.section(&section.rows, entity).is_empty() {
            tabs.push(section.tab.clone());
        }
    }
    tabs
}

/// The slots of what has `component`, and the first word of its field
/// `field` for each, in the order of the slots (D-541).
pub(crate) fn column(world: &World, component: &str, field: &str) -> Vec<(u32, u32)> {
    let slots = world
        .component_id(component)
        .and_then(|id| world.set(id))
        .map_or(&[][..], |set| set.slots());
    let words = field_words(world, component, field);
    slots.iter().copied().zip(words).collect()
}

/// The first word of the field `field` of `component` on `slot` (D-545).
pub(crate) fn word(world: &World, component: &str, slot: u32, field: &str) -> Option<u32> {
    let id = world.component_id(component)?;
    let (offset, _) = world
        .schemas()
        .get(usize::try_from(id).ok()?)?
        .field(field)?;
    let words = world.set(id)?.get(slot)?;
    words.get(usize::try_from(offset).ok()?).copied()
}

/// The entity the field `field` of `component` on `slot` names, if it names
/// one that is there (D-541).
pub(crate) fn named(world: &World, component: &str, slot: u32, field: &str) -> Option<Entity> {
    let id = world.component_id(component)?;
    let (offset, _) = world
        .schemas()
        .get(usize::try_from(id).ok()?)?
        .field(field)?;
    let start = usize::try_from(offset).ok()?;
    let words = world
        .set(id)?
        .get(slot)?
        .get(start..start.checked_add(2)?)?;
    let named = Entity::from_words([*words.first()?, *words.get(1)?]);
    world.entities().is_alive(named).then_some(named)
}

/// What `entity` is called (D-541).
pub(crate) fn name(world: &World, inspect: &Inspect, entity: Entity) -> String {
    Reader::new(world, inspect).name(entity)
}

/// The parts of the body `slot`, and theirs (D-554).
pub(crate) fn parts(world: &World, inspect: &Inspect, slot: u32) -> Vec<u32> {
    Reader::new(world, inspect).parts(slot)
}

/// What `slot`'s `component` says in the words of the section that lists
/// such, its field `without` left out (D-541): a thought, without when.
pub(crate) fn told(
    world: &World,
    inspect: &Inspect,
    component: &str,
    slot: u32,
    without: &str,
) -> Option<String> {
    let sections = inspect.sections.iter();
    let sheets = inspect.sheets.iter().flat_map(|sheet| &sheet.sections);
    let fields = sections
        .chain(sheets)
        .find_map(|section| match &section.rows {
            Rows::Refers {
                component: of,
                fields,
                ..
            } if of == component => Some(fields),
            _ => None,
        })?;
    let fields: Vec<Field> = fields
        .iter()
        .filter(|field| field.field != without)
        .cloned()
        .collect();
    let (text, _) = Reader::new(world, inspect).fields(component, slot, &fields)?;
    Some(text.trim().to_string()).filter(|text| !text.is_empty())
}

/// What a glance at `entity` shows: its name, then each row of its
/// sheet's brief that it has (D-146).
#[must_use]
pub fn brief(world: &World, inspect: &Inspect, entity: Entity) -> Vec<String> {
    if !world.entities().is_alive(entity) {
        return Vec::new();
    }
    let reader = Reader::new(world, inspect);
    let rows = reader
        .sheet_of(entity.slot)
        .map_or(&[][..], |(_, brief)| brief);
    let mut lines = vec![reader.name(entity)];
    lines.extend(
        rows.iter()
            .filter_map(|row| Some(reader.row(row, entity.slot)?.0)),
    );
    lines
}

/// Everything on the tile `tile` of level `level`, by its `position`,
/// that a sheet can show: what the first sheet selects first, then the
/// others' in turn, each in slot order (D-146).
#[must_use]
pub fn pick_all(
    world: &World,
    inspect: &Inspect,
    position: &str,
    tile: (i32, i32),
    level: i32,
) -> Vec<Entity> {
    let reader = Reader::new(world, inspect);
    let Some(set) = world.component_id(position).and_then(|id| world.set(id)) else {
        return Vec::new();
    };
    // What is on the tile first, then what spans it (D-292).
    let mut found: Vec<(bool, usize, u32)> = set
        .slots()
        .iter()
        .copied()
        .filter_map(|slot| {
            let at = |field| reader.word(position, slot, field).map(u32::cast_signed);
            let (x, y) = (at("x")?, at("y")?);
            let span = reader.span(slot);
            let here = (x - tile.0).abs() <= span
                && (y - tile.1).abs() <= span
                && at("z").unwrap_or(0) == level;
            here.then(|| Some(((x, y) != tile, reader.sheet_rank(slot)?, slot)))?
        })
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|(_, _, slot)| reader.entity(slot))
        .collect()
}

/// What a thing carried shows held under the pointer (D-461): its name,
/// then every line its sheet has of its own components, whatever section
/// they are in: how many, how worn, what it holds, weighs and is worth.
#[must_use]
pub fn details(world: &World, inspect: &Inspect, entity: Entity) -> Vec<String> {
    if !world.entities().is_alive(entity) {
        return Vec::new();
    }
    let reader = Reader::new(world, inspect);
    let sections = reader
        .sheet_of(entity.slot)
        .map_or(&[][..], |(sections, _)| sections);
    let rows = sections.iter().filter_map(|section| match &section.rows {
        Rows::Fields(rows) => Some(rows),
        _ => None,
    });
    let mut lines = vec![reader.name(entity)];
    lines.extend(
        rows.flatten()
            .filter_map(|row| Some(reader.row(row, entity.slot)?.0)),
    );
    lines
}

/// What things of the kind numbered `kind` are called, as the
/// inspection names things by their kind's number; "kind N" if it names
/// none so, or reads no kinds.
#[must_use]
pub fn kind_name(inspect: &Inspect, kind: u32) -> String {
    let named = inspect.kinds.as_ref().and_then(|kinds| {
        inspect
            .names
            .iter()
            .filter(|naming| naming.component == kinds.component && naming.field == kinds.field)
            .find_map(|naming| naming.values.get(usize::try_from(kind).ok()?))
    });
    named.map_or_else(
        || fill("kind {kind}", &[("kind", &kind.to_string())]),
        String::clone,
    )
}

/// What a kind of thing shows held under the pointer, `count` of the
/// kind numbered `kind`, where no thing of it is there to look at, as in
/// what a workshop makes (D-466): its name, how many if more than one,
/// then every line the things' sheet has of the kind itself: what one
/// weighs, is worth, digs or feeds. Nothing, if the inspection reads no
/// kinds.
#[must_use]
pub fn kind_details(world: &World, inspect: &Inspect, kind: u32, count: u32) -> Vec<String> {
    let Some(kinds) = inspect.kinds.as_ref() else {
        return Vec::new();
    };
    let reader = Reader::new(world, inspect);
    let named = kind_name(inspect, kind);
    let heading = if count > 1 {
        format!("{count} {named}")
    } else {
        named
    };
    // The kind itself, and the rows of the things' sheet that are of it.
    let of_kind = world
        .component_id(&kinds.kind)
        .and_then(|id| world.set(id))
        .into_iter()
        .flat_map(|set| set.slots().iter().copied())
        .find(|&slot| reader.word(&kinds.kind, slot, &kinds.number) == Some(kind));
    let sheets = std::iter::once((&inspect.select, &inspect.sections)).chain(
        inspect
            .sheets
            .iter()
            .map(|sheet| (&sheet.select, &sheet.sections)),
    );
    let rows = sheets
        .filter(|(select, _)| select.contains(&kinds.component))
        .flat_map(|(_, sections)| sections.iter())
        .filter_map(|section| match &section.rows {
            Rows::Fields(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .filter(|row| row.kind);
    let lines = rows.filter_map(|row| Some(reader.row_on(row, of_kind?)?.0));
    std::iter::once(heading).chain(lines).collect()
}

/// A place a thing carries something in (D-427): a hand, holding one
/// thing, or what it wears, holding so many, each with its things.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carrier {
    /// What it is called: the hand's name, or what is worn.
    pub label: String,
    /// The hand's thing, or what is worn itself.
    pub item: Option<Entity>,
    /// How many things fit in it; none for a hand.
    pub room: u32,
    /// What is in it, each with how many it is.
    pub inside: Vec<(Entity, u32)>,
}

/// The places `picked` carries things in, as the inspection's inventory
/// reads them (D-427): its hands first, each with what it holds, then
/// what it wears, each with what is in it. None if the inspection draws
/// no inventory, or it has no hands and wears nothing.
#[must_use]
pub fn inventory(world: &World, inspect: &Inspect, picked: Entity) -> Option<Vec<Carrier>> {
    let setting = inspect.inventory.as_ref()?;
    let reader = Reader::new(world, inspect);
    let links = &inspect.links;
    let slot = picked.slot;
    let many = |thing: u32| reader.counted(thing).unwrap_or(1);
    let mut places: Vec<Carrier> = reader
        .parts(slot)
        .into_iter()
        .filter(|&part| reader.value(&setting.hand, part).is_some())
        .map(|part| {
            let held = reader.hanging(part, links.held).first().copied();
            Carrier {
                label: reader.name(reader.entity(part)),
                item: held.map(|thing| reader.entity(thing)),
                room: 0,
                inside: held
                    .map(|thing| vec![(reader.entity(thing), many(thing))])
                    .unwrap_or_default(),
            }
        })
        .collect();
    places.extend(reader.hanging(slot, links.worn).into_iter().map(|worn| {
        let (component, field) = &setting.capacity;
        Carrier {
            label: reader.name(reader.entity(worn)),
            item: Some(reader.entity(worn)),
            room: reader.word(component, worn, field).unwrap_or(0),
            inside: reader
                .hanging(worn, links.inside)
                .into_iter()
                .map(|thing| (reader.entity(thing), many(thing)))
                .collect(),
        }
    }));
    (!places.is_empty()).then_some(places)
}

/// What a thing at work makes (D-442): what goes in and what comes out,
/// each a kind and how many, and how far along it is, in thousandths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Making {
    /// The kinds it takes, each with how many.
    pub takes: Vec<(u32, u32)>,
    /// The kinds it makes, each with how many.
    pub makes: Vec<(u32, u32)>,
    /// How far along, in thousandths, if the inspection says.
    pub done: Option<u16>,
    /// What it is called, if not by what it makes: work with no recipe,
    /// digging or felling (D-477).
    pub title: Option<String>,
}

/// What `picked` makes, as the inspection's making reads it (D-442): none
/// if it reads none, or `picked` is at no task it names, or no recipe has
/// the number it makes.
#[must_use]
pub fn making(world: &World, inspect: &Inspect, picked: Entity) -> Option<Making> {
    let setting = inspect.making.as_ref()?;
    let reader = Reader::new(world, inspect);
    let slot = picked.slot;
    let (component, field, tasks) = &setting.when;
    let task = reader.word(component, slot, field)?;
    // How far along, by a component's `progress` of its `needs`; none
    // while it needs none.
    let along = |(component, progress, needs): &(String, String, String), of: u32| {
        let needs = reader
            .word(component, of, needs)
            .filter(|&needs| needs > 0)?;
        let progress = reader.word(component, of, progress)?.min(needs);
        u16::try_from(u64::from(progress) * 1000 / u64::from(needs)).ok()
    };
    // Work with no recipe, while it is at it (D-477).
    if let Some(job) = setting.jobs.iter().find(|job| job.task == task) {
        let at_it = |(component, field, is): &(String, String, u32)| {
            reader.word(component, slot, field) == Some(*is)
        };
        let of = match &job.through {
            Some((component, field)) => reader.word(component, slot, field)?,
            None => slot,
        };
        job.when.as_ref().is_none_or(at_it).then_some(())?;
        return along(&job.progress, of).map(|done| Making {
            takes: Vec::new(),
            makes: Vec::new(),
            done: Some(done),
            title: Some(job.title.clone()),
        });
    }
    if !tasks.contains(&task) {
        return None;
    }
    let number = reader.word(component, slot, &setting.recipe)?;
    let (of, by) = &setting.of;
    let recipe = world
        .component_id(of)
        .and_then(|id| world.set(id))?
        .slots()
        .iter()
        .copied()
        .find(|&recipe| reader.word(of, recipe, by) == Some(number))?;
    let pairs = |fields: &[(String, String)]| -> Vec<(u32, u32)> {
        fields
            .iter()
            .filter_map(|(kind, count)| {
                Some((
                    reader.word(of, recipe, kind)?,
                    reader.word(of, recipe, count)?,
                ))
            })
            .filter(|&(_, count)| count > 0)
            .collect()
    };
    Some(Making {
        takes: pairs(&setting.takes),
        makes: pairs(&setting.makes),
        done: setting.progress.as_ref().and_then(|of| along(of, slot)),
        title: None,
    })
}

/// The lights on level `level`, as the inspection's lighting reads them
/// (D-427): each entity with a light, and its radius in tiles. None if the
/// level is not dark.
#[must_use]
pub fn lights(world: &World, inspect: &Inspect, position: &str, level: i32) -> Vec<(Entity, u32)> {
    let Some(lighting) = inspect
        .lighting
        .as_ref()
        .filter(|lighting| level > lighting.below)
    else {
        return Vec::new();
    };
    let reader = Reader::new(world, inspect);
    let Some(set) = world
        .component_id(&lighting.component)
        .and_then(|id| world.set(id))
    else {
        return Vec::new();
    };
    set.slots()
        .iter()
        .copied()
        .filter(|&slot| {
            reader
                .word(position, slot, "z")
                .is_some_and(|z| z.cast_signed() == level)
        })
        // Burning, if it burns (D-428).
        .filter(|&slot| {
            lighting.fuel.is_empty()
                || reader
                    .word(&lighting.component, slot, &lighting.fuel)
                    .is_some_and(|fuel| fuel > 0)
        })
        .filter_map(|slot| {
            let radius = reader.word(&lighting.component, slot, &lighting.radius)?;
            Some((reader.entity(slot), radius))
        })
        .collect()
}

/// Everything a click at the point `at` of level `level` hits, as
/// [`pick_all`] finds it, but where each is `drawn`, if it is drawn
/// between two tiles (D-427): a dwarf sliding from its tile to the next
/// is hit where it is seen, not where it already stands, so that a
/// click need not lead it. What is on the clicked tile first, then
/// what is drawn over it from a tile beside.
#[must_use]
pub fn pick_drawn(
    world: &World,
    inspect: &Inspect,
    position: &str,
    at: (f32, f32),
    level: i32,
    drawn: impl Fn(Entity) -> Option<(f32, f32)>,
) -> Vec<Entity> {
    let tile = (at.0.floor() as i32, at.1.floor() as i32);
    // Drawn between tiles, and so hit where it is drawn, or not.
    let between =
        |entity: Entity| drawn(entity).filter(|&(x, y)| x.fract() != 0.0 || y.fract() != 0.0);
    let hit = |(x, y): (f32, f32)| at.0 >= x && at.0 < x + 1.0 && at.1 >= y && at.1 < y + 1.0;
    let mut found: Vec<Entity> = pick_all(world, inspect, position, tile, level)
        .into_iter()
        .filter(|&entity| between(entity).is_none_or(hit))
        .collect();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            for entity in pick_all(world, inspect, position, (tile.0 + dx, tile.1 + dy), level) {
                if between(entity).is_some_and(hit) && !found.contains(&entity) {
                    found.push(entity);
                }
            }
        }
    }
    found
}

/// What a click on the tile `tile` of level `level` picks: the first
/// entity there, by its `position`, that a sheet can show.
#[must_use]
pub fn pick(
    world: &World,
    inspect: &Inspect,
    position: &str,
    tile: (i32, i32),
    level: i32,
) -> Option<Entity> {
    pick_all(world, inspect, position, tile, level)
        .first()
        .copied()
}

/// A place: a tile, perhaps between tiles, and a level.
pub type Place = ((f32, f32), i32);

/// Where `entity` is by its `position`: its tile, nudged by `dx` and
/// `dy` if it has them, and its level.
#[must_use]
pub fn place(
    world: &World,
    inspect: &Inspect,
    position: &str,
    entity: Entity,
) -> Option<((f32, f32), i32)> {
    let reader = Reader::new(world, inspect);
    let at = |field| {
        reader
            .word(position, entity.slot, field)
            .map(u32::cast_signed)
    };
    // Nudges are fixed point, sixteen bits of fraction.
    let nudge = |field| at(field).map_or(0.0, |bits| bits as f32 / 65536.0);
    Some((
        (at("x")? as f32 + nudge("dx"), at("y")? as f32 + nudge("dy")),
        at("z").unwrap_or(0),
    ))
}

/// Where `entity` is, or, if it has no place of its own, where what it
/// hangs from is, up to what holds it all (D-146).
#[must_use]
pub fn whereabouts(
    world: &World,
    inspect: &Inspect,
    position: &str,
    entity: Entity,
) -> Option<((f32, f32), i32)> {
    locate(world, inspect, position, entity).map(|(_, at)| at)
}

/// As [`whereabouts`], with the entity whose place it is: `entity`, or
/// what holds it.
#[must_use]
pub fn locate(
    world: &World,
    inspect: &Inspect,
    position: &str,
    entity: Entity,
) -> Option<(Entity, Place)> {
    let reader = Reader::new(world, inspect);
    let links = &inspect.links;
    let mut at = entity;
    // Things hang from one another as a tree, so this ends.
    loop {
        let found = place(world, inspect, position, at).filter(|((_, y), _)| *y > -1000.0);
        if let Some(found) = found {
            return Some((at, found));
        }
        let to = reader.raw(&links.component, at.slot, &links.to)?.0;
        at = Entity::from_words([*to.first()?, *to.get(1)?]);
    }
}

/// Where in the words of `component` each of `fields` begins, and its rows: read
/// by name once, and not for each thing asked of each (D-586).
fn rows<'a, const N: usize>(
    world: &'a World,
    component: &str,
    fields: [&str; N],
) -> Option<([usize; N], std::slice::ChunksExact<'a, u32>, &'a SparseSet)> {
    let id = world.component_id(component)?;
    let schema = world.schemas().get(usize::try_from(id).ok()?)?;
    let set = world.set(id)?;
    let at = fields.map(|field| schema.field(field).map(|(offset, _)| offset as usize));
    let known = at.iter().all(Option::is_some);
    let rows = set.values().chunks_exact((set.words() as usize).max(1));
    known.then(|| (at.map(Option::unwrap_or_default), rows, set))
}

/// How many tiles a chunk of bits is across and down.
const SIDE: i32 = 16;

/// The chunks of bits of `component` on `level`, each where it is and its rows
/// of bits.
pub(crate) fn chunks(world: &World, component: &str, level: i32) -> Vec<((i32, i32), Vec<u32>)> {
    let found = rows(world, component, ["cx", "cy", "z", "row0"]);
    let all = found.into_iter().flat_map(|([cx, cy, z, first], rows, _)| {
        let here = rows.filter(move |row| row[z].cast_signed() == level);
        here.map(move |row| {
            let bits = row.iter().skip(first).take(SIDE as usize);
            let at = (row[cx].cast_signed(), row[cy].cast_signed());
            (at, bits.copied().collect())
        })
    });
    all.collect()
}

/// Whether the tile `(x, y)` has its bit set in `chunks`.
pub(crate) fn bit(chunks: &[((i32, i32), Vec<u32>)], (x, y): (i32, i32)) -> bool {
    let at = (x.div_euclid(SIDE), y.div_euclid(SIDE));
    let (across, down) = (x.rem_euclid(SIDE), y.rem_euclid(SIDE) as usize);
    let mut here = chunks.iter().filter(|chunk| chunk.0 == at);
    here.any(|(_, rows)| rows.get(down).is_some_and(|row| row >> across & 1 == 1))
}

/// Whether the tile `at` of `level` has its bit set in the chunks of bits of
/// `component`.
fn set_in(world: &World, component: &str, at: (i32, i32), level: i32) -> bool {
    bit(&chunks(world, component, level), at)
}

impl crate::Eyes<'_> {
    /// Whether the tile `at` of `level` is seen, not under fog (D-575): with
    /// nothing said of fog, all are.
    pub(crate) fn known(&self, at: (i32, i32), level: i32) -> bool {
        let known = self.cast.known.as_ref();
        known.is_none_or(|component| set_in(self.world, component, at, level))
    }

    /// The tiles no more than `far` from `at` on `level` that nothing flies
    /// through: rock, and what is built up as a wall.
    pub(crate) fn solids(&self, at: (i32, i32), far: i32, level: i32) -> BTreeSet<(i32, i32)> {
        let bits = self.inspect.ground.iter().flat_map(|ground| &ground.bits);
        let bits = bits.flat_map(|(component, _)| chunks(self.world, component, level));
        let bits: Vec<_> = bits.collect();
        let around = (at.0 - far..=at.0 + far).flat_map(|x| {
            let down = at.1 - far..=at.1 + far;
            down.map(move |y| (x, y))
        });
        let mut solid: BTreeSet<(i32, i32)> = around.filter(|&at| bit(&bits, at)).collect();
        for (component, place) in self.cast.walls.iter() {
            let set = self.world.component_id(component);
            let set = set.and_then(|id| self.world.set(id));
            let slots = set.map_or(&[][..], |set| set.slots()).iter();
            let place = rows(self.world, place, ["x", "y", "z"]);
            let place = place.into_iter().flat_map(|(at, _, places)| {
                let its = slots.clone().filter_map(|&slot| places.get(slot));
                its.map(move |row| at.map(|at| row[at].cast_signed()))
            });
            let near = place.filter(|&[x, y, z]| {
                let off = x.abs_diff(at.0).max(y.abs_diff(at.1));
                z == level && off <= far.unsigned_abs()
            });
            solid.extend(near.map(|[x, y, _]| (x, y)));
        }
        solid
    }
}

/// What the ground of the tile `at` on level `level` is called, as the
/// appearance's `ground` says, if it says (D-424): "rock, granite".
#[must_use]
pub fn ground(world: &World, inspect: &Inspect, at: (i32, i32), level: i32) -> Option<String> {
    let naming = inspect.ground.as_ref()?;
    let reader = Reader::new(world, inspect);
    let (x, y) = at;
    let set_in = |component: &str| set_in(world, component, at, level);
    if let Some((known, unknown)) = &naming.known
        && !set_in(known)
    {
        return Some(unknown.clone());
    }
    let what = naming
        .bits
        .iter()
        .find(|(component, _)| set_in(component))
        .map_or(naming.open.clone(), |(_, word)| word.clone());
    let stuff = naming
        .stuff
        .as_ref()
        .and_then(|(component, field, named, named_field)| {
            let set = world.component_id(component).and_then(|id| world.set(id))?;
            let slot = set.slots().iter().copied().find(|&slot| {
                let word = |field: &str| reader.word(component, slot, field).map(u32::cast_signed);
                matches!(
                    (word("x"), word("y"), word("z"), word("size")),
                    (Some(px), Some(py), Some(pz), Some(size))
                        if pz == level && (px..px + size).contains(&x) && (py..py + size).contains(&y)
                )
            })?;
            let value = usize::try_from(reader.word(component, slot, field)?).ok()?;
            let names = inspect
                .names
                .iter()
                .find(|naming| &naming.component == named && &naming.field == named_field)?;
            names.values.get(value).cloned()
        });
    Some(stuff.map_or(what.clone(), |stuff| format!("{what}, {stuff}")))
}

/// What the map `heat` tints on level `level` (D-420): each tile with
/// anything, and its value there, summed over what is there; an entity
/// counts one if the map tints by being there; or each tile of a chunk of
/// them with more or less than nothing (D-499).
#[must_use]
pub fn heat_tiles(
    world: &World,
    inspect: &Inspect,
    heat: &antwika_render_wgpu::appearance::Heat,
    level: i32,
) -> BTreeMap<(i32, i32), i64> {
    let reader = Reader::new(world, inspect);
    let mut tiles: BTreeMap<(i32, i32), i64> = BTreeMap::new();
    let Some(set) = world
        .component_id(&heat.component)
        .and_then(|id| world.set(id))
    else {
        return tiles;
    };
    let place = if heat.place.is_empty() {
        &heat.component
    } else {
        &heat.place
    };
    if heat.chunk {
        const SIDE: i32 = 16;
        const EVEN: i64 = 128;
        for &slot in set.slots() {
            let word = |field: &str| reader.word(&heat.component, slot, field);
            let at = |field: &str| word(field).unwrap_or(0).cast_signed();
            if at("z") != level {
                continue;
            }
            let from = (at("cx").saturating_mul(SIDE), at("cy").saturating_mul(SIDE));
            let cells = reader.words_from(&heat.component, slot, &heat.field);
            let bytes = cells.iter().flat_map(|cell| cell.to_le_bytes());
            for (tile, byte) in (0..SIDE.saturating_mul(SIDE)).zip(bytes) {
                let even = if heat.kinds.is_empty() { EVEN } else { 0 };
                let value = i64::from(byte).saturating_sub(even);
                if byte > 0 && value != 0 {
                    let x = from.0.saturating_add(tile.rem_euclid(SIDE));
                    let y = from.1.saturating_add(tile.div_euclid(SIDE));
                    tiles.insert((x, y), value);
                }
            }
        }
        return tiles;
    }
    for &slot in set.slots() {
        let at = |field: &str| reader.word(place, slot, field).map(u32::cast_signed);
        let (Some(x), Some(y)) = (at("x"), at("y")) else {
            continue;
        };
        if at("z").unwrap_or(0) != level {
            continue;
        }
        let value = if heat.field.is_empty() {
            1
        } else {
            reader.word(&heat.component, slot, &heat.field).unwrap_or(0)
        };
        if value > 0 {
            let had = tiles.entry((x, y)).or_insert(0);
            *had = had.saturating_add(i64::from(value));
        }
    }
    tiles
}

/// The lines of `board`: each entity it lists, by name if it says,
/// then its columns, each leading where the board says (D-146).
#[must_use]
pub fn board(world: &World, inspect: &Inspect, board: &Board) -> Vec<Line> {
    let reader = Reader::new(world, inspect);
    let Some(set) = world
        .component_id(&board.select)
        .and_then(|id| world.set(id))
    else {
        return Vec::new();
    };
    let skipped = |slot: u32| {
        board.skip.iter().any(|skip| {
            reader
                .word(&skip.component, slot, &skip.field)
                .is_some_and(|value| skip.values.contains(&value))
        })
    };
    // Summed by a field, a line a value, the most first (D-420).
    if let Some(group) = &board.group {
        let mut sums: BTreeMap<u32, u64> = BTreeMap::new();
        for &slot in set.slots().iter().filter(|&&slot| !skipped(slot)) {
            let Some(value) = reader.word(&board.select, slot, &group.field) else {
                continue;
            };
            let count = if group.count.is_empty() {
                1
            } else {
                reader.word(&board.select, slot, &group.count).unwrap_or(0)
            };
            let sum = sums.entry(value).or_insert(0);
            *sum = sum.saturating_add(u64::from(count));
        }
        let naming = inspect
            .names
            .iter()
            .find(|naming| naming.component == board.select && naming.field == group.field);
        let names = if group.values.is_empty() {
            naming.map_or(&[][..], |naming| &naming.values[..])
        } else {
            &group.values[..]
        };
        let named = |value: u32| {
            usize::try_from(value)
                .ok()
                .and_then(|at| names.get(at).or(names.last()).cloned())
                .unwrap_or_else(|| value.to_string())
        };
        let mut lines: Vec<(u64, u32)> =
            sums.into_iter().map(|(value, sum)| (sum, value)).collect();
        lines.sort_unstable_by_key(|&(sum, value)| (std::cmp::Reverse(sum), value));
        let most = if board.last == 0 {
            lines.len()
        } else {
            board.last
        };
        return lines
            .into_iter()
            .take(most)
            .map(|(sum, value)| Line::text(format!("{sum}  {}", named(value))))
            .collect();
    }
    let mut found: Vec<(i64, u32)> = set
        .slots()
        .iter()
        .copied()
        .filter(|&slot| !skipped(slot))
        .map(|slot| {
            let key = match &board.order {
                None => 0,
                Some(Order::Newest(component, field)) => {
                    -i64::from(reader.word(component, slot, field).unwrap_or(0))
                }
                Some(Order::Strongest(component, field)) => -reader
                    .word(component, slot, field)
                    .map_or(0, |word| i64::from(word.cast_signed()).abs()),
            };
            (key, slot)
        })
        .collect();
    found.sort_unstable();
    let most = if board.last == 0 {
        found.len()
    } else {
        board.last
    };
    found
        .into_iter()
        .take(most)
        .map(|(_, slot)| {
            let entity = reader.entity(slot);
            let mut link = board.own.then_some(entity);
            let mut shown: Vec<String> =
                board.own.then(|| reader.name(entity)).into_iter().collect();
            for row in &board.columns {
                if let Some((text, named)) = reader.row(row, slot) {
                    link = link.or(named);
                    shown.push(text);
                }
            }
            Line::text(shown.join("  ")).to(link)
        })
        .collect()
}

/// What the bar along the top counts, each `label value` (D-146).
#[must_use]
pub fn status(world: &World, inspect: &Inspect) -> Vec<String> {
    figures(world, inspect)
        .into_iter()
        .map(|(label, value)| format!("{label} {value}"))
        .collect()
}

/// The season, as it is called (D-662), if the world has one.
#[must_use]
pub fn season(world: &World, inspect: &Inspect) -> Option<String> {
    let (component, field, called) = inspect.season.as_ref()?;
    let number = field_words(world, component, field).first().copied()?;
    called.get(usize::try_from(number).ok()?).cloned()
}

/// What the bar along the top counts, each its label and its value, as
/// a number, to show and to draw over time (D-420).
#[must_use]
pub fn figures(world: &World, inspect: &Inspect) -> Vec<(String, i64)> {
    counted(world, inspect.status.iter())
}

/// Each of `stats`, its label and its value (D-545).
pub(crate) fn counted<'a>(
    world: &World,
    stats: impl Iterator<Item = &'a Stat>,
) -> Vec<(String, i64)> {
    // Each read from its columns at once (D-455).
    let set = |component: &String| world.component_id(component).and_then(|id| world.set(id));
    let whole = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
    stats
        .map(|stat| match stat {
            Stat::Count {
                label,
                with,
                without,
            } => {
                let with: Vec<_> = with.iter().map(set).collect();
                let without: Vec<_> = without.iter().filter_map(set).collect();
                let has = |slot: u32| {
                    with.iter()
                        .all(|set| set.is_some_and(|set| set.contains(slot)))
                };
                let lacks = |slot: u32| !without.iter().any(|set| set.contains(slot));
                let first = with.first().copied().flatten();
                let slots = first.map_or(&[][..], |first| first.slots());
                let count = slots.iter().filter(|&&slot| has(slot) && lacks(slot));
                (label.clone(), whole(count.count()))
            }
            Stat::Sum {
                label,
                component,
                field,
                only,
            } => {
                let only = only
                    .as_ref()
                    .map(|(field, value)| (field_words(world, component, field), *value));
                let sum: u64 = field_words(world, component, field)
                    .into_iter()
                    .enumerate()
                    .filter(|(row, _)| {
                        only.as_ref()
                            .is_none_or(|(words, value)| words.get(*row) == Some(value))
                    })
                    .map(|(_, word)| u64::from(word))
                    .sum();
                (label.clone(), i64::try_from(sum).unwrap_or(i64::MAX))
            }
            Stat::Mean {
                label,
                component,
                field,
            } => {
                let values = field_words(world, component, field);
                let sum: i64 = values
                    .iter()
                    .map(|word| i64::from(word.cast_signed()))
                    .sum();
                (label.clone(), sum / whole(values.len()).max(1))
            }
        })
        .collect()
}

/// A frame round the tile at `corner`, `size` pixels a side, in
/// `overlay`, of `color`.
pub fn frame_in(overlay: &mut Overlay, corner: (f32, f32), size: f32, color: [u8; 4]) {
    let line = (size / 16.0).max(1.0);
    let (x, y) = corner;
    overlay.fill((x, y), (size, line), color);
    overlay.fill((x, y + size - line), (size, line), color);
    overlay.fill((x, y), (line, size), color);
    overlay.fill((x + size - line, y), (line, size), color);
}

/// A gold frame round the tile at `corner`, `size` pixels a side, in
/// `overlay`.
pub fn frame(overlay: &mut Overlay, corner: (f32, f32), size: f32) {
    frame_in(overlay, corner, size, [240, 200, 90, 255]);
}

/// The sheet's lines as a panel: the first its title, then `tabs` with
/// `shown` the one shown if there are two or more (D-291), the rest its
/// headings and text, a line that leads somewhere a link to its place in
/// the list returned (D-94, D-146).
#[must_use]
pub fn panel(lines: &[Line], tabs: &[String], shown: usize) -> (Panel, Vec<Entity>) {
    let mut lines = lines.iter();
    let title = lines
        .next()
        .map(|line| line.text.clone())
        .unwrap_or_default();
    let mut targets = Vec::new();
    let mut items = Vec::new();
    if tabs.len() > 1 {
        items.push(Item::Tabs(tabs.to_vec(), shown));
    }
    items.extend(
        lines.map(|line| match (line.heading, line.link, &line.gauge) {
            (false, _, Some((fill, note))) => Item::Gauge {
                label: line.text.clone(),
                fill: *fill,
                note: note.clone(),
            },
            (true, _, _) => Item::Heading(line.text.clone()),
            (false, Some(entity), None) => {
                targets.push(entity);
                Item::Link(line.text.clone(), targets.len() - 1)
            }
            (false, None, None) => Item::Text(line.text.clone()),
        }),
    );
    (
        Panel {
            title,
            items,
            side: Side::Right,
        },
        targets,
    )
}

/// What a laid panel paints, drawn into `overlay`.
pub fn paint(overlay: &mut Overlay, paints: &[Paint]) {
    for paint in paints {
        match paint {
            Paint::Fill { rect, color } => overlay.fill((rect.x, rect.y), (rect.w, rect.h), *color),
            Paint::Text {
                at,
                scale,
                color,
                text,
            } => {
                // On a whole pixel, as sharp as it can be (D-473).
                overlay.text((at.0.round(), at.1.round()), *scale, *color, text);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::too_many_lines)]
mod tests {
    use super::*;

    use antwika_domain::command::Command;
    use antwika_domain::schema::{ComponentSchema, FieldSchema};
    use antwika_render_wgpu::appearance::{Counting, Links, Naming, Row, Section};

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
            ..Field::default()
        }
    }

    /// Dorna, 0, with a hand, 2, hurt, holding purse 4 with two coins
    /// and a stack of five in it, and a whole arm, 3, holding a stack of
    /// four; Brakk, 1; three things Dorna said; a thing with no name,
    /// gone.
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
                schema("Stack", &[("kind", U32), ("count", U32)]),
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
        let stack = id("Stack");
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
        let arm = spawn(
            &mut world,
            vec![(attached, link(dorna, 1)), (health, vec![9, 9])],
        );
        let bag = spawn(&mut world, vec![(attached, link(hurt, 2)), (purse, vec![])]);
        for _ in 0..2 {
            spawn(&mut world, vec![(attached, link(bag, 3)), (coin, vec![])]);
        }
        // And a pouch it wears, with a coin in it (D-111).
        let pouch = spawn(
            &mut world,
            vec![(attached, link(dorna, 4)), (purse, vec![])],
        );
        spawn(&mut world, vec![(attached, link(pouch, 3)), (coin, vec![])]);
        for (to, how, count) in [(bag, 3, 5), (arm, 2, 4)] {
            spawn(
                &mut world,
                vec![
                    (attached, link(to, how)),
                    (coin, vec![]),
                    (stack, vec![0, count]),
                ],
            );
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
            like: String::new(),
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
                    without: Vec::new(),
                    tab: String::new(),
                    title: "Vitals".into(),
                    rows: Rows::Fields(vec![
                        Row {
                            gauge: None,
                            label: "Stat".into(),
                            component: "Stat".into(),
                            kind: false,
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
                            gauge: Some(("amount".into(), "most".into())),
                            label: "Bar".into(),
                            component: "Stat".into(),
                            kind: false,
                            fields: vec![field("asleep", &["awake", "asleep"], "")],
                        },
                        Row {
                            gauge: Some(("amount".into(), "level".into())),
                            label: "Below".into(),
                            component: "Stat".into(),
                            kind: false,
                            fields: Vec::new(),
                        },
                        Row {
                            gauge: Some(("amount".into(), "most".into())),
                            label: "No bar".into(),
                            component: "Water".into(),
                            kind: false,
                            fields: Vec::new(),
                        },
                        Row {
                            gauge: None,
                            label: "Empty".into(),
                            component: "Stat".into(),
                            kind: false,
                            fields: vec![field("nothing", &[], "")],
                        },
                        Row {
                            gauge: None,
                            label: "Missing".into(),
                            component: "Water".into(),
                            kind: false,
                            fields: vec![field("amount", &[], "")],
                        },
                    ]),
                },
                Section {
                    without: Vec::new(),
                    tab: String::new(),
                    title: "Injuries".into(),
                    rows: Rows::Parts {
                        component: "Health".into(),
                        fields: vec![field("amount", &[], "/"), field("most", &[], "")],
                        less: Some(("amount".into(), "most".into())),
                    },
                },
                Section {
                    without: Vec::new(),
                    tab: String::new(),
                    title: "Body".into(),
                    rows: Rows::Parts {
                        component: "Health".into(),
                        fields: vec![field("amount", &[], "")],
                        less: None,
                    },
                },
                Section {
                    without: Vec::new(),
                    tab: String::new(),
                    title: "Carrying".into(),
                    rows: Rows::Held,
                },
                Section {
                    without: Vec::new(),
                    tab: String::new(),
                    title: "Said".into(),
                    rows: Rows::Refers {
                        component: "Talk".into(),
                        by: "by".into(),
                        fields: vec![field("topic", &["hello", "news"], "")],
                        newest: "said".into(),
                        last: 2,
                        own: false,
                    },
                },
                Section {
                    without: Vec::new(),
                    tab: "Talk".into(),
                    title: "All said".into(),
                    rows: Rows::Refers {
                        component: "Talk".into(),
                        by: "by".into(),
                        fields: vec![field("said", &[], "")],
                        newest: String::new(),
                        last: 0,
                        own: false,
                    },
                },
                Section {
                    without: Vec::new(),
                    tab: "Empty".into(),
                    title: "Nothing".into(),
                    rows: Rows::Refers {
                        component: "Missing".into(),
                        by: "by".into(),
                        fields: Vec::new(),
                        newest: String::new(),
                        last: 0,
                        own: false,
                    },
                },
            ],
            links: Links::default(),
            count: Some(Counting {
                component: "Stack".into(),
                field: "count".into(),
            }),
            ..Inspect::default()
        }
    }

    #[test]
    fn what_comes_after_goes_where_a_word_says() {
        // D-711.
        let told =
            |parts: &[&str]| phrase(&parts.iter().map(ToString::to_string).collect::<Vec<_>>());
        assert_eq!(told(&["digging ", "granite "]), "digging granite ");
        assert_eq!(
            told(&["9:00  ", "{rest} dug ", "granite "]),
            "9:00  granite dug "
        );
        // And with nothing to come after, what would have tied it is not there either.
        assert_eq!(told(&["{rest}(x)y dug"]), "dug");
        assert_eq!(told(&["looks for: {rest}"]), "looks for");
    }

    #[test]
    fn a_task_says_what_it_is_of_through_other_components_and_lookups() {
        // D-410: what a dwarf crafts, by its recipe's number, named as its
        // things are; what it builds, read on the mark it names; each only
        // while its task says, and nothing after a field that shows none.
        use FieldKind::{Entity as Ref, U32};
        let mut world = World::new(
            vec![
                schema("Mind", &[("task", U32), ("make", U32), ("aid", Ref)]),
                schema("Recipe", &[("number", U32), ("makes", U32)]),
                schema("Mark", &[("kind", U32), ("what", U32)]),
                schema("Stack", &[("kind", U32)]),
                schema("Dwarf", &[]),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (mind, recipe, mark, dwarf) = (id("Mind"), id("Recipe"), id("Mark"), id("Dwarf"));
        world.spawn(vec![(recipe, vec![7, 2])]).unwrap();
        let site = world.spawn(vec![(mark, vec![2, 1])]).unwrap();
        let mut dwarf_doing = |task: u32, aid: Entity| {
            let value = [vec![task, 7], aid.to_words().to_vec()].concat();
            world.spawn(vec![(mind, value), (dwarf, vec![])]).unwrap()
        };
        let crafter = dwarf_doing(0, Entity::NONE);
        let builder = dwarf_doing(1, site);
        let idler = dwarf_doing(2, Entity::NONE);
        let named = |component: &str, field: &str, values: &[&str]| Naming {
            component: component.into(),
            field: field.into(),
            values: values.iter().map(|value| (*value).into()).collect(),
            name: String::new(),
            like: String::new(),
        };
        let on_mark = |name: &str, values: &[&str], when: &[u32]| Field {
            component: "Mark".into(),
            through: Some(("Mind".into(), "aid".into())),
            when: if when.is_empty() {
                Vec::new()
            } else {
                vec![("Mark".into(), "kind".into(), when.to_vec())]
            },
            named: if values.is_empty() {
                "Workshop".into()
            } else {
                String::new()
            },
            ..field(name, values, " ")
        };
        let inspect = Inspect {
            select: vec!["Dwarf".into()],
            names: vec![
                named("Stack", "kind", &["coins", "log", "plank"]),
                named("Workshop", "number", &["anvil", "forge"]),
            ],
            sections: vec![Section {
                without: Vec::new(),
                tab: String::new(),
                title: "Doing".into(),
                rows: Rows::Fields(vec![Row {
                    label: "Task".into(),
                    component: "Mind".into(),
                    fields: vec![
                        field("task", &["crafting", "building", "idling"], " "),
                        Field {
                            when: vec![("Mind".into(), "task".into(), vec![0])],
                            via: Some(("Recipe".into(), "number".into(), "makes".into())),
                            named: "Stack".into(),
                            ..field("make", &[], " ")
                        },
                        on_mark("kind", &["rock", "a bed", "a"], &[]),
                        on_mark("what", &[], &[2]),
                        field("task", &["", "", ""], "!"),
                    ],
                    ..Row::default()
                }]),
            }],
            ..Inspect::default()
        };
        let task = |entity| {
            sheet(&world, &inspect, entity, None).unwrap()[2]
                .text
                .clone()
        };
        assert_eq!(task(crafter), "Task: crafting plank");
        assert_eq!(task(builder), "Task: building a forge");
        assert_eq!(task(idler), "Task: idling");
    }

    #[test]
    fn a_sheet_shows_fields_parts_what_is_held_and_what_refers_to_it() {
        let (world, entities) = world();
        let lines: Vec<String> = sheet(&world, &inspect(), entities[0], None)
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
                // A bar, its fields after it; a row that says nothing,
                // left out.
                "Bar",
                "# Injuries",
                "hand: 3/9",
                "# Body",
                "hand: 3",
                "#3: 9",
                "# Carrying",
                "hand: purse",
                "  7 coin",
                "#3: 4 coin",
                "worn: purse",
                "  1 coin",
                "# Said",
                "news",
                "news",
                // In no order but their own: the last made first.
                "# All said",
                "2",
                "3",
                "1",
            ]
        );
        // The bar, as full as its first field is of its second.
        let sheet_of = |tab| sheet(&world, &inspect(), entities[0], tab).unwrap();
        let bar = sheet_of(None).into_iter().find(|line| line.text == "Bar");
        assert_eq!(bar.unwrap().gauge, Some((555, "asleep".into())));
        // Of a most of nothing or below, no gauge at all (D-424).
        let below = sheet_of(None).into_iter().find(|line| line.text == "Below");
        assert_eq!(below, None);
        // How full what it holds is, as the appearance reads it (D-424):
        // here, by how the purse hangs, the hand's word for held.
        let filled = Inspect {
            fill: Some(("Attached".into(), "how".into())),
            ..inspect()
        };
        let held: Vec<String> = sheet(&world, &filled, entities[0], None)
            .unwrap()
            .into_iter()
            .map(|line| line.text)
            .filter(|text| text.starts_with("hand: purse"))
            .collect();
        assert_eq!(held.len(), 1);
        assert!(held[0].ends_with("% full)"), "{held:?}");
        // A section that lists nothing is left out, and its tab too; a tab
        // shows its own sections and those of none (D-291).
        assert_eq!(tabs(&world, &inspect(), entities[0]), vec!["Talk"]);
        let talk = sheet_of(Some("Talk"));
        assert!(talk.iter().any(|line| line.text == "All said"));
        assert!(talk.iter().any(|line| line.text == "Vitals"));
        assert!(
            !sheet_of(Some("Else"))
                .iter()
                .any(|line| line.text == "All said")
        );
        let ghost = Entity::new(entities[0].slot, 9);
        assert!(tabs(&world, &inspect(), ghost).is_empty());
        assert!(tabs(&world, &inspect(), entities[1]).is_empty(), "no sheet");
        // Counting nothing, a stack is one thing like any other.
        let uncounted = Inspect {
            count: None,
            ..inspect()
        };
        let lines: Vec<String> = sheet(&world, &uncounted, entities[0], None)
            .unwrap()
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert!(lines.contains(&"  3 coin".to_string()), "{lines:?}");
        assert!(lines.contains(&"#3: coin".to_string()), "{lines:?}");
        // Brakk's name is past the end of the names: the last one; its
        // friend is gone.
        // Brakk is no dwarf: only a sheet that selects what it has shows it.
        assert_eq!(sheet(&world, &inspect(), entities[1], None), None);
        let named = Inspect {
            select: vec!["Name".into()],
            ..inspect()
        };
        let brakk = sheet(&world, &named, entities[1], None).unwrap();
        assert_eq!(brakk[0].text, "Brakk");
        assert!(brakk[2].text.ends_with("gone"), "{:?}", brakk[2]);
        let ghost = *entities.last().unwrap();
        assert_eq!(sheet(&world, &inspect(), ghost, None), None);
        let inspected = inspect();
        let reader = Reader::new(&world, &inspected);
        assert_eq!(reader.name(Entity::NONE), "nobody");
        // Without links, nothing hangs from anything.
        let mut unlinked = inspect();
        unlinked.links.component = "Nowhere".into();
        let reader = Reader::new(&world, &unlinked);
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
    fn what_a_thing_carries_is_its_hands_and_what_it_wears() {
        // D-427: Dorna's hand holds the bag, the arm is no hand; it wears
        // the pouch with a coin in it, room for as many as its Stack's
        // count says, none here. No inventory read, none.
        let (world, entities) = world();
        let mut inspect = inspect();
        assert_eq!(inventory(&world, &inspect, entities[0]), None);
        inspect.inventory = Some(antwika_render_wgpu::appearance::Inventory {
            hand: "Hand".into(),
            capacity: ("Stack".into(), "count".into()),
        });
        let places = inventory(&world, &inspect, entities[0]).unwrap();
        let (bag, pouch) = (entities[4], entities[7]);
        assert_eq!(places.len(), 2, "{places:?}");
        assert_eq!(places[0].item, Some(bag));
        assert_eq!(places[0].inside, vec![(bag, 1)]);
        assert_eq!(places[0].room, 0);
        assert_eq!(places[1].item, Some(pouch));
        assert_eq!(places[1].inside, vec![(entities[8], 1)]);
        // Brakk has no hands and wears nothing.
        assert_eq!(inventory(&world, &inspect, entities[1]), None);
    }

    #[test]
    fn what_a_crafter_makes_is_its_recipes_ins_and_outs_and_how_far_along() {
        // D-442: a dwarf crafting recipe 7, which takes two of kind 3 and
        // makes six of kind 9, thirty ticks of 120 in; another recipe, 5.
        let u = FieldKind::U32;
        let mut world = World::new(
            vec![
                schema("Mind", &[("task", u), ("make", u)]),
                schema(
                    "Recipe",
                    &[
                        ("number", u),
                        ("takes", u),
                        ("count", u),
                        ("takes2", u),
                        ("count2", u),
                        ("makes", u),
                        ("yields", u),
                    ],
                ),
                schema("Crafting", &[("progress", u), ("needs", u)]),
            ],
            1,
        )
        .unwrap();
        let id = |name: &str| world.component_id(name).unwrap();
        let (mind, recipe, crafting) = (id("Mind"), id("Recipe"), id("Crafting"));
        let crafter = world
            .spawn(vec![(mind, vec![6, 7]), (crafting, vec![30, 120])])
            .unwrap();
        let idle = world.spawn(vec![(mind, vec![0, 7])]).unwrap();
        let lost = world.spawn(vec![(mind, vec![6, 8])]).unwrap();
        world
            .spawn(vec![(recipe, vec![5, 1, 1, 0, 0, 2, 1])])
            .unwrap();
        world
            .spawn(vec![(recipe, vec![7, 3, 2, 0, 0, 9, 6])])
            .unwrap();
        let mut inspect = inspect();
        assert_eq!(making(&world, &inspect, crafter), None, "none read");
        let pair = |a: &str, b: &str| (String::from(a), String::from(b));
        inspect.making = Some(antwika_render_wgpu::appearance::Making {
            when: ("Mind".into(), "task".into(), vec![6]),
            recipe: "make".into(),
            of: pair("Recipe", "number"),
            takes: vec![pair("takes", "count"), pair("takes2", "count2")],
            makes: vec![pair("makes", "yields")],
            kind: pair("Stack", "kind"),
            progress: Some(("Crafting".into(), "progress".into(), "needs".into())),
            jobs: Vec::new(),
        });
        assert_eq!(
            making(&world, &inspect, crafter),
            Some(Making {
                title: None,
                takes: vec![(3, 2)],
                makes: vec![(9, 6)],
                done: Some(250),
            })
        );
        // At no craft, or a recipe there is none of: nothing.
        assert_eq!(making(&world, &inspect, idle), None);
        assert_eq!(making(&world, &inspect, lost), None);
        // Work with no recipe (D-477): how far along it is, and no more;
        // one that needs nothing now is not at it.
        let job = |needs: &str| antwika_render_wgpu::appearance::Job {
            task: 6,
            title: "digging".into(),
            progress: ("Crafting".into(), "progress".into(), needs.into()),
            when: None,
            through: None,
        };
        let mut told = |needs: &str| {
            inspect.making.as_mut().unwrap().jobs = vec![job(needs)];
            making(&world, &inspect, crafter)
        };
        let digging = told("needs").unwrap();
        assert_eq!(
            (digging.title.as_deref(), digging.done),
            (Some("digging"), Some(250))
        );
        assert!(digging.takes.is_empty() && digging.makes.is_empty());
        assert_eq!(told("nope"), None);
        // Of the thing it works on, as a cask it fills (D-519), and only at
        // that step of the work.
        let filler = world.spawn(vec![(mind, vec![6, crafter.slot])]).unwrap();
        let mut filling = |step: u32| {
            inspect.making.as_mut().unwrap().jobs = vec![antwika_render_wgpu::appearance::Job {
                when: Some(("Mind".into(), "make".into(), step)),
                through: Some(("Mind".into(), "make".into())),
                ..job("needs")
            }];
            making(&world, &inspect, filler).map(|it| it.done)
        };
        assert_eq!(filling(crafter.slot), Some(Some(250)));
        assert_eq!(filling(crafter.slot + 1), None);
    }

    #[test]
    fn lights_are_found_only_on_a_dark_level_by_a_component_there_is() {
        // D-427: Dorna's and Brakk's Stat as lights, by its amount, burning
        // by its most; on the surface, below which none is dark, none;
        // with no such component, none.
        let (world, entities) = world();
        let mut inspect = inspect();
        assert!(
            lights(&world, &inspect, "Position", 0).is_empty(),
            "no lighting"
        );
        inspect.lighting = Some(antwika_render_wgpu::appearance::Lighting {
            component: "Stat".into(),
            radius: "amount".into(),
            below: -1,
            dark: 200,
            fuel: "most".into(),
        });
        let lit = lights(&world, &inspect, "Position", 0);
        assert!(lit.contains(&(entities[0], 5)), "{lit:?}");
        assert!(
            lights(&world, &inspect, "Position", -1).is_empty(),
            "not dark"
        );
        inspect.lighting.as_mut().unwrap().component = "Nope".into();
        assert!(
            lights(&world, &inspect, "Position", 0).is_empty(),
            "no such light"
        );
    }

    #[test]
    fn a_thing_drawn_between_tiles_is_picked_where_it_is_drawn() {
        // D-427: Dorna at (2, 3), drawn half way to (3, 3): a click on
        // (3.2, 3.5) hits it, one on (2.2, 3.5) does not; standing, on
        // its tile, it is hit there.
        let (world, entities) = world();
        let inspect = inspect();
        let sliding = |entity: Entity| (entity == entities[0]).then_some((2.5, 3.0));
        assert_eq!(
            pick_drawn(&world, &inspect, "Position", (3.2, 3.5), 0, sliding),
            vec![entities[0]]
        );
        assert!(pick_drawn(&world, &inspect, "Position", (2.2, 3.5), 0, sliding).is_empty());
        let standing = |entity: Entity| (entity == entities[0]).then_some((2.0, 3.0));
        assert_eq!(
            pick_drawn(&world, &inspect, "Position", (2.2, 3.5), 0, standing),
            vec![entities[0]]
        );
        assert!(pick_drawn(&world, &inspect, "Position", (3.2, 3.5), 0, standing).is_empty());
    }

    #[test]
    fn a_thing_with_a_span_is_picked_from_any_tile_round_it() {
        // D-292: a workshop three by three is picked from any of its
        // tiles; here Brakk, at (5, 3), given a sheet a tile each way.
        let (world, entities) = world();
        let mut inspect = inspect();
        inspect.sheets.push(antwika_render_wgpu::appearance::Sheet {
            select: vec!["Name".into()],
            sections: Vec::new(),
            brief: Vec::new(),
            span: 1,
        });
        for tile in [(5, 3), (4, 2), (6, 4)] {
            assert_eq!(
                pick(&world, &inspect, "Position", tile, 0),
                Some(entities[1]),
                "{tile:?}"
            );
        }
        assert_eq!(
            pick(&world, &inspect, "Position", (7, 3), 0),
            None,
            "two tiles off"
        );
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
    fn a_sheet_is_a_panel_titled_by_its_first_line_and_painted_into_the_overlay() {
        let lines = [
            Line::heading("Dorna"),
            Line::heading("Vitals"),
            Line::text("Energy: 5"),
        ];
        let (panel, _) = panel(&lines, &[], 0);
        assert_eq!(panel.title, "Dorna");
        assert_eq!(
            panel.items,
            vec![
                Item::Heading("Vitals".into()),
                Item::Text("Energy: 5".into())
            ]
        );
        assert_eq!(super::panel(&[], &[], 0).0.title, "");
        let laid = antwika_gui::lay(&panel, (1000.0, 600.0), &mut antwika_gui::Scroll::default());
        let mut overlay = Overlay::default();
        paint(&mut overlay, &laid.paints);
        assert!(overlay.quads().len() > 10);
        // The gui lays text out in the overlay's own font.
        assert_eq!(antwika_gui::CELL, antwika_render_wgpu::overlay::CELL);
    }

    const ROWS: [&str; 16] = [
        "row0", "row1", "row2", "row3", "row4", "row5", "row6", "row7", "row8", "row9", "row10",
        "row11", "row12", "row13", "row14", "row15",
    ];

    #[test]
    fn the_ground_under_the_pointer_is_named_by_its_bits_and_its_patch() {
        use FieldKind::{I32, U32};
        use antwika_render_wgpu::appearance::{GroundNaming, Naming};
        let bits = |name: &'static str| {
            let mut fields = vec![("cx", I32), ("cy", I32), ("z", I32)];
            fields.extend(ROWS.iter().map(|&row| (row, U32)));
            schema(name, &fields)
        };
        let mut world = World::new(
            vec![
                bits("Chunk"),
                bits("Known"),
                schema(
                    "Vein",
                    &[
                        ("x", I32),
                        ("y", I32),
                        ("z", I32),
                        ("size", I32),
                        ("stone", U32),
                    ],
                ),
            ],
            0,
        )
        .unwrap();
        let id = |name| world.component_id(name).unwrap();
        let (chunk, known, vein) = (id("Chunk"), id("Known"), id("Vein"));
        // Rock at (1, 0) of chunk (0, 0) on level 0; (0, 0) and (1, 0)
        // known; the patch of 8 from (0, 0) of stone 1 (D-424).
        let row0 = |row: u32| {
            let mut words = vec![0, 0, 0, row];
            words.extend([0; 15]);
            words
        };
        world.spawn(vec![(chunk, row0(0b10))]).unwrap();
        world.spawn(vec![(known, row0(0b11))]).unwrap();
        world.spawn(vec![(vein, vec![0, 0, 0, 8, 1])]).unwrap();
        let inspect = Inspect {
            names: vec![Naming {
                component: "Stack".into(),
                field: "kind".into(),
                values: vec!["clay".into(), "chalk".into()],
                name: String::new(),
                like: String::new(),
            }],
            ground: Some(GroundNaming {
                bits: vec![("Chunk".into(), "rock".into())],
                open: "floor".into(),
                known: Some(("Known".into(), "unknown".into())),
                stuff: Some(("Vein".into(), "stone".into(), "Stack".into(), "kind".into())),
            }),
            ..Inspect::default()
        };
        let named = |at, level| ground(&world, &inspect, at, level);
        assert_eq!(named((1, 0), 0).as_deref(), Some("rock, chalk"));
        assert_eq!(named((0, 0), 0).as_deref(), Some("floor, chalk"));
        assert_eq!(named((2, 0), 0).as_deref(), Some("unknown"));
        // Past every patch, and with nothing said of the ground, less.
        let unpatched = Inspect {
            ground: Some(GroundNaming {
                known: None,
                ..inspect.ground.clone().unwrap()
            }),
            ..inspect.clone()
        };
        assert_eq!(
            ground(&world, &unpatched, (9, 0), 0).as_deref(),
            Some("floor")
        );
        assert_eq!(ground(&world, &Inspect::default(), (1, 0), 0), None);
    }

    #[test]
    fn a_map_over_the_ground_sums_what_lies_on_each_tile_of_the_level() {
        use FieldKind::{I32, U32};
        use antwika_render_wgpu::appearance::Heat;
        let mut world = World::new(
            vec![
                schema("Stat", &[("amount", U32)]),
                schema("Position", &[("x", I32), ("y", I32), ("z", I32)]),
            ],
            0,
        )
        .unwrap();
        let (stat, position) = (
            world.component_id("Stat").unwrap(),
            world.component_id("Position").unwrap(),
        );
        // Stats of 3 and 4 at (1, 2) on level 0, of 5 at (1, 2) on level 1,
        // and of 0 at (2, 2) on level 0 (D-420).
        let words = |amount: u32| vec![amount];
        for (amount, z) in [(3, 0), (4, 0), (5, 1)] {
            world
                .spawn(vec![(stat, words(amount)), (position, vec![1, 2, z])])
                .unwrap();
        }
        world
            .spawn(vec![(stat, words(0)), (position, vec![2, 2, 0])])
            .unwrap();
        let inspect = Inspect::default();
        let by_amount = Heat {
            title: "amount".into(),
            key: "t".into(),
            component: "Stat".into(),
            field: "amount".into(),
            place: "Position".into(),
            color: (0, 0, 0),
            ..Heat::default()
        };
        let level = |heat: &Heat, z| heat_tiles(&world, &inspect, heat, z);
        assert_eq!(level(&by_amount, 0), BTreeMap::from([((1, 2), 7)]));
        assert_eq!(level(&by_amount, 1), BTreeMap::from([((1, 2), 5)]));
        // By being there, each counts one; a component with no place, none.
        let there = Heat {
            field: String::new(),
            ..by_amount.clone()
        };
        assert_eq!(level(&there, 0), BTreeMap::from([((1, 2), 2), ((2, 2), 1)]));
        let unplaced = Heat {
            place: String::new(),
            ..by_amount.clone()
        };
        assert!(level(&unplaced, 0).is_empty());
        let missing = Heat {
            component: "Nowhere".into(),
            ..by_amount
        };
        assert!(level(&missing, 0).is_empty());
    }

    #[test]
    fn a_map_of_chunks_tells_each_tile_more_or_less_than_nothing() {
        // D-499: a chunk one across and one up of the first, two of its
        // cells: 138, 128, none and 100 along its top, 129 next.
        use FieldKind::{I32, U32};
        use antwika_render_wgpu::appearance::Heat;
        let fields = [("cx", I32), ("cy", I32), ("z", I32), ("a", U32), ("b", U32)];
        let mut world = World::new(vec![schema("Tint", &fields)], 0).unwrap();
        let cells = [u32::from_le_bytes([138, 128, 0, 100]), 129];
        let words = vec![1, u32::MAX, 2, cells[0], cells[1]];
        world.spawn(vec![(0, words)]).unwrap();
        let heat = Heat {
            component: "Tint".into(),
            field: "a".into(),
            chunk: true,
            ..Heat::default()
        };
        let inspect = Inspect::default();
        assert_eq!(
            heat_tiles(&world, &inspect, &heat, 2),
            BTreeMap::from([((16, -16), 10), ((19, -16), -28), ((20, -16), 1)])
        );
        assert!(heat_tiles(&world, &inspect, &heat, 0).is_empty());
        let nowhere = Heat {
            field: "c".into(),
            ..heat
        };
        assert!(heat_tiles(&world, &inspect, &nowhere, 2).is_empty());
    }

    #[test]
    #[allow(clippy::similar_names)]
    fn where_a_thing_is_what_names_it_boards_and_the_bar() {
        use antwika_render_wgpu::appearance::{Board, Order, Skip, Stat};
        let (mut world, entities) = world();
        let attached = world.component_id("Attached").unwrap();
        let coin = world.component_id("Coin").unwrap();
        let nothing = [Entity::NONE.to_words().to_vec(), vec![0]].concat();
        let loose = world
            .spawn(vec![(attached, nothing), (coin, vec![])])
            .unwrap();
        // One loose whose link still names the first entity, as a thing
        // set down keeps it (D-424).
        let named_first = [entities[0].to_words().to_vec(), vec![0]].concat();
        let set_down = world
            .spawn(vec![(attached, named_first), (coin, vec![])])
            .unwrap();
        let section = |rows: Rows| Section {
            without: Vec::new(),
            tab: String::new(),
            title: "S".into(),
            rows,
        };
        let talk = |fields: Vec<Field>| Rows::Refers {
            component: "Talk".into(),
            by: "by".into(),
            fields,
            newest: String::new(),
            last: 1,
            own: true,
        };
        let looked = Inspect {
            select: vec!["Dwarf".into(), "Coin".into(), "Purse".into()],
            sections: vec![
                section(Rows::Holder),
                section(talk(vec![field("said", &[], "")])),
                section(talk(Vec::new())),
                section(Rows::Inside),
            ],
            brief: vec![
                Row {
                    gauge: None,
                    label: "is".into(),
                    component: "Stat".into(),
                    fields: vec![field("amount", &[], "")],
                    kind: false,
                },
                // As bits: 5 is the first and third (D-152).
                Row {
                    gauge: None,
                    label: "of".into(),
                    component: "Stat".into(),
                    fields: vec![Field {
                        flags: true,
                        ..field("amount", &["one", "two", "three"], "")
                    }],
                    kind: false,
                },
            ],
            ..inspect()
        };
        let texts = |entity: Entity| -> Vec<String> {
            sheet(&world, &looked, entity, None)
                .unwrap()
                .into_iter()
                .filter(|line| !line.heading)
                .map(|line| line.text)
                .collect()
        };
        // A coin in the purse in Dorna's hand, one in the pouch it wears,
        // and one lying loose.
        assert_eq!(
            texts(entities[5])[..3],
            ["in purse", "held by hand", "part of Dorna"]
        );
        assert_eq!(texts(entities[8])[..2], ["in purse", "worn by Dorna"]);
        assert_eq!(texts(loose)[0], "lying loose");
        assert_eq!(texts(set_down)[0], "lying loose");
        // What a purse holds, as its own sheet has it.
        assert!(
            texts(entities[4]).iter().any(|text| text.contains("coin")),
            "{:?}",
            texts(entities[4])
        );
        // Dorna lies nowhere; what it said last, by what names it.
        let dorna = texts(entities[0]);
        assert_eq!(dorna[0], "lying loose");
        assert!(
            dorna[1].starts_with('#') && dorna[1].ends_with(": 2"),
            "{dorna:?}"
        );
        assert!(!dorna[2].contains(':'), "{dorna:?}");
        // A glance; none at what is gone.
        assert_eq!(
            brief(&world, &looked, entities[0]),
            vec!["Dorna", "is: 5", "of: one, three"]
        );
        assert!(brief(&world, &looked, *entities.last().unwrap()).is_empty());
        // What a thing carried is, held under the pointer (D-461): its
        // name, then the lines of its own in every section of its sheet,
        // none of those that list its parts or what holds it.
        assert_eq!(details(&world, &looked, entities[0]), ["Dorna"]);
        let mut fielded = looked.clone();
        let own = Rows::Fields(vec![looked.brief[0].clone()]);
        fielded.sections.push(section(own));
        assert_eq!(details(&world, &fielded, entities[0]), ["Dorna", "is: 5"]);
        assert!(details(&world, &looked, *entities.last().unwrap()).is_empty());
        // Where a thing is: where what holds it is; loose with no place,
        // nowhere.
        assert_eq!(
            whereabouts(&world, &looked, "Position", entities[5]),
            Some(((2.0, 3.0), 0))
        );
        assert_eq!(whereabouts(&world, &looked, "Position", loose), None);
        assert!(pick_all(&world, &looked, "Nowhere", (2, 3), 0).is_empty());
        // Boards: what was said, newest first, the greetings left out, as a
        // clock; how each feels, strongest first, in words.
        let said = Board {
            title: "Said".into(),
            key: "s".into(),
            select: "Talk".into(),
            columns: vec![Row {
                gauge: None,
                label: String::new(),
                component: "Talk".into(),
                fields: vec![Field {
                    clock: 1,
                    ..field("said", &[], "")
                }],
                kind: false,
            }],
            own: false,
            order: Some(Order::Newest("Talk".into(), "said".into())),
            skip: vec![Skip {
                component: "Talk".into(),
                field: "topic".into(),
                values: vec![0],
            }],
            last: 0,
            group: None,
        };
        // Summed by kind, a line a kind, named (D-420): the coins, nine.
        let inventory = Board {
            select: "Stack".into(),
            skip: Vec::new(),
            group: Some(antwika_render_wgpu::appearance::Group {
                field: "kind".into(),
                count: "count".into(),
                values: vec!["coins".into()],
            }),
            ..said.clone()
        };
        let summed: Vec<String> = board(&world, &looked, &inventory)
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert_eq!(summed, vec!["9  coins"]);
        // Counted, unnamed, at most one line.
        let counted = Board {
            group: Some(antwika_render_wgpu::appearance::Group {
                field: "kind".into(),
                count: String::new(),
                values: Vec::new(),
            }),
            last: 1,
            ..inventory
        };
        let lines: Vec<String> = board(&world, &looked, &counted)
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        // By a field its things lack, nothing.
        let fieldless = Board {
            group: Some(antwika_render_wgpu::appearance::Group {
                field: "nope".into(),
                count: String::new(),
                values: Vec::new(),
            }),
            ..counted
        };
        assert!(board(&world, &looked, &fieldless).is_empty());
        let lines: Vec<String> = board(&world, &looked, &said)
            .into_iter()
            .map(|line| line.text)
            .collect();
        assert_eq!(lines, vec!["0:03", "0:02"]);
        let felt = Board {
            select: "Stat".into(),
            columns: vec![Row {
                gauge: None,
                label: String::new(),
                component: "Stat".into(),
                fields: vec![Field {
                    bands: vec![(0, "high".into()), (-10, "low".into())],
                    exact: true,
                    ..field("level", &[], "")
                }],
                kind: false,
            }],
            own: true,
            order: Some(Order::Strongest("Stat".into(), "level".into())),
            skip: Vec::new(),
            last: 1,
            ..said.clone()
        };
        let lines = board(&world, &looked, &felt);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Dorna  low (-3)");
        assert_eq!(lines[0].link, Some(entities[0]));
        let unordered = Board {
            order: None,
            last: 0,
            ..felt.clone()
        };
        assert_eq!(board(&world, &looked, &unordered).len(), 2);
        let nowhere = Board {
            select: "Nowhere".into(),
            ..said
        };
        assert!(board(&world, &looked, &nowhere).is_empty());
        // The bar: counts, a sum and a mean.
        let stats = Inspect {
            status: vec![
                Stat::Count {
                    label: "dwarves".into(),
                    with: vec!["Dwarf".into()],
                    without: Vec::new(),
                },
                Stat::Count {
                    label: "nothing".into(),
                    with: Vec::new(),
                    without: Vec::new(),
                },
                Stat::Count {
                    label: "loose coins".into(),
                    with: vec!["Coin".into()],
                    without: vec!["Stack".into()],
                },
                Stat::Sum {
                    label: "coins".into(),
                    component: "Stack".into(),
                    field: "count".into(),
                    only: Some(("kind".into(), 0)),
                },
                Stat::Sum {
                    label: "all".into(),
                    component: "Stack".into(),
                    field: "count".into(),
                    only: None,
                },
                Stat::Mean {
                    label: "level".into(),
                    component: "Stat".into(),
                    field: "level".into(),
                },
            ],
            ..looked.clone()
        };
        assert_eq!(
            status(&world, &stats),
            vec![
                "dwarves 1",
                "nothing 0",
                "loose coins 5",
                "coins 9",
                "all 9",
                "level -3"
            ]
        );
        // What a player looks at: gone, nothing.
        let camera = antwika_render_wgpu::camera::Camera {
            center: (0.0, 0.0),
            zoom: 16.0,
        };
        let mut ui = crate::ui::Ui::default();
        ui.go(*entities.last().unwrap());
        ui.overlay(
            &world,
            Some(&looked),
            "Position",
            &camera,
            (200, 100),
            0,
            "",
        );
        assert_eq!(ui.picked(), None);
        // A board with nothing to list says so.
        let listing = Inspect {
            boards: vec![Board {
                select: "Nowhere".into(),
                ..felt
            }],
            ..looked.clone()
        };
        ui.toggle(crate::ui::Open::Board(0));
        ui.overlay(
            &world,
            Some(&listing),
            "Position",
            &camera,
            (400, 300),
            0,
            "",
        );
        assert_eq!(ui.board_laid().map(|laid| laid.rows), Some(1));
        // A map over the ground shown: its tiles tinted, its name on the
        // bar, and in help (D-420).
        let mapped = Inspect {
            heats: vec![antwika_render_wgpu::appearance::Heat {
                title: "amount".into(),
                key: "t".into(),
                component: "Stat".into(),
                field: "amount".into(),
                place: "Position".into(),
                color: (1, 2, 3),
                ..Default::default()
            }],
            ..listing
        };
        ui.toggle(crate::ui::Open::Help);
        let drawn = |ui: &mut crate::ui::Ui| {
            ui.overlay(
                &world,
                Some(&mapped),
                "Position",
                &camera,
                (400, 300),
                0,
                "",
            )
        };
        let plain = drawn(&mut ui);
        ui.heat = Some(0);
        assert_ne!(drawn(&mut ui), plain);
        // The bar's figures over time, sampled and drawn (D-420).
        let figured = Inspect {
            graphs: "g".into(),
            ..stats.clone()
        };
        let graphed = |ui: &mut crate::ui::Ui| {
            ui.overlay(
                &world,
                Some(&figured),
                "Position",
                &camera,
                (400, 300),
                0,
                "",
            )
        };
        // A fresh look: nothing sampled yet draws nothing; then the
        // figures, sampled, drawn.
        let mut ui = crate::ui::Ui::default();
        ui.graphs = true;
        let empty = ui.overlay(&world, None, "Position", &camera, (400, 300), 0, "");
        let unshown = {
            let mut plain = crate::ui::Ui::default();
            graphed(&mut plain)
        };
        assert_ne!(graphed(&mut ui), unshown);
        assert_ne!(empty, unshown);
        // The pointer over bare ground: what it is, said (D-424).
        let grounded = Inspect {
            ground: Some(antwika_render_wgpu::appearance::GroundNaming {
                bits: Vec::new(),
                open: "floor".into(),
                known: None,
                stuff: None,
            }),
            ..figured.clone()
        };
        let mut pointing = crate::ui::Ui::default();
        let bare = pointing.overlay(
            &world,
            Some(&grounded),
            "Position",
            &camera,
            (400, 300),
            0,
            "",
        );
        pointing.offer(&crate::controls::Input::Hover((390.0, 290.0)));
        let said = pointing.overlay(
            &world,
            Some(&grounded),
            "Position",
            &camera,
            (400, 300),
            0,
            "",
        );
        assert_ne!(said, bare);
        // D-466: a seeker at (4, 3) headed for where it stands, and for
        // Brakk, a tile off at (5, 3): pointed at where Brakk is drawn.
        // Headed for Dorna, two tiles off, or for one gone, or its aim
        // naming nobody, at its aim's tile.
        let (stat, at) = (
            world.component_id("Stat").unwrap(),
            world.component_id("Position").unwrap(),
        );
        let mut seeking = |friend: Entity| {
            let friend = [vec![0, 0, 0, 0, 0], friend.to_words().to_vec()].concat();
            world
                .spawn(vec![(at, vec![4, 3, 0]), (stat, friend)])
                .unwrap()
        };
        let gone = *entities.last().unwrap();
        let (to_brakk, to_dorna, to_gone) =
            (seeking(entities[1]), seeking(entities[0]), seeking(gone));
        let aiming = |toward: Option<(String, String)>| Inspect {
            aim: Some(antwika_render_wgpu::appearance::Aim {
                component: "Position".into(),
                set: "y".into(),
                toward,
            }),
            ..looked.clone()
        };
        let by_friend = aiming(Some(("Stat".into(), "friend".into())));
        let drawn = |held: Entity| Some((held.slot as f32, 0.5));
        let pointed =
            |inspect: &Inspect, seeker| aim_drawn(&world, inspect, "Position", seeker, &drawn);
        assert_eq!(
            pointed(&by_friend, to_brakk),
            Some((entities[1].slot as f32, 0.5))
        );
        assert_eq!(pointed(&by_friend, to_dorna), None);
        assert_eq!(pointed(&by_friend, to_gone), None);
        assert_eq!(pointed(&aiming(None), to_brakk), None);
        // D-467: tied, each seeker to the friend its Stat names, while
        // the first word of its Stat is 0: to Brakk and to Dorna, drawn
        // where each is, not to one gone; none on another level, nor
        // with another value.
        use antwika_render_wgpu::appearance::Tie;
        let tying = |values: Vec<u32>| Inspect {
            ties: vec![Tie {
                when: ("Stat".into(), "amount".into(), values),
                toward: "friend".into(),
                color: (240, 200, 60),
            }],
            ..looked.clone()
        };
        let tied = |inspect: &Inspect, level| ties(&world, inspect, "Position", level, &drawn);
        let found = tied(&tying(vec![0]), 0);
        let ends: Vec<(f32, f32)> = found.iter().map(|tie| (tie.from.0, tie.to.0)).collect();
        assert_eq!(
            ends,
            vec![
                (to_brakk.slot as f32, entities[1].slot as f32),
                (to_dorna.slot as f32, entities[0].slot as f32)
            ]
        );
        assert_eq!(found[0].thing, entities[1]);
        assert_eq!(found[0].color, [240, 200, 60, 255]);
        assert_eq!(tied(&tying(vec![0]), 1), vec![]);
        assert_eq!(tied(&tying(vec![7]), 0), vec![]);
        // Drawn: dots in its colour between the two, and the thing as
        // its tile, 5, part of the way along; one with no tile, the dots
        // alone.
        let gold = |overlay: &Overlay| {
            let dots = overlay.quads().iter();
            dots.filter(|quad| quad.color == [240, 200, 60, 255])
                .count()
        };
        let tiles = |overlay: &Overlay| {
            let drawn = overlay.quads().iter();
            drawn.filter(|quad| quad.tile == Some(5)).count()
        };
        let mut dealing = crate::ui::Ui::default();
        let plain = dealing.overlay(&world, None, "Position", &camera, (400, 300), 0, "");
        assert_eq!((gold(&plain), tiles(&plain)), (0, 0));
        let far = crate::sheet::Tied {
            from: (2.0, 3.0),
            to: (6.0, 3.0),
            ..found[0].clone()
        };
        dealing.ties = vec![(Some(5), far.clone()), (None, far)];
        dealing.tie_phase = 0.5;
        let shown = dealing.overlay(&world, None, "Position", &camera, (400, 300), 0, "");
        assert!(gold(&shown) > 4, "{}", gold(&shown));
        assert_eq!(tiles(&shown), 1);
        // D-466: what a kind of thing is, with none of it to look at:
        // its name by its number, how many, and the lines of the things'
        // sheet that are of the kind itself; here a kind is what has
        // Health, its number the amount, 3, and the things' sheet says
        // the most of it. A kind no entity is, its name alone; with no
        // kinds read, nothing.
        use antwika_render_wgpu::appearance::{Kinds, Naming, Sheet};
        let of_kind = |label: &str, kind: bool| Row {
            gauge: None,
            label: label.into(),
            component: "Health".into(),
            fields: vec![field("most", &[], "")],
            kind,
        };
        let mut by_kind = looked.clone();
        by_kind.kinds = Some(Kinds {
            component: "Stack".into(),
            field: "kind".into(),
            kind: "Health".into(),
            number: "amount".into(),
        });
        by_kind.names.push(Naming {
            component: "Stack".into(),
            field: "kind".into(),
            values: ["coin", "purse", "pick", "plank"]
                .map(String::from)
                .to_vec(),
            name: String::new(),
            like: String::new(),
        });
        by_kind.sheets.push(Sheet {
            select: vec!["Stack".into()],
            sections: vec![
                section(Rows::Fields(vec![
                    of_kind("most", true),
                    of_kind("own", false),
                ])),
                section(Rows::Holder),
            ],
            brief: Vec::new(),
            span: 0,
        });
        assert_eq!(kind_details(&world, &by_kind, 3, 1), ["plank", "most: 9"]);
        assert_eq!(kind_details(&world, &by_kind, 2, 5), ["5 pick"]);
        assert_eq!(kind_details(&world, &by_kind, 77, 1), ["kind 77"]);
        assert!(kind_details(&world, &looked, 3, 1).is_empty());
    }
}
