//! What the channel reports in detail (D-554, D-556): what the colony has,
//! where it lies and what becomes of it; what one carries and how its body
//! fares; all that came between two; what there is to learn to make, and what
//! is new; and how the colony is governed. Each in pages, a picture and what
//! there is to say of it, one after another.

use crate::broadcast::{Eyes, ago};
use crate::card::{Bag, Card, Look, Shelf, Step};
use crate::deeper::closer;
use crate::insight::{About, Almanac, Insight, Past, joined, said};
use crate::sheet::{column, inventory, kind_name, making, named, parts, word};
use antwika_domain::entity::Entity;
use antwika_render_wgpu::appearance::{People, Report, Tone};
use antwika_render_wgpu::tongue::{counted, fill, say};
use std::collections::{BTreeMap, BTreeSet};

/// How long back what there is more or fewer of is looked at, in counts of
/// the almanac: five minutes.
const BACK: usize = 30;
/// How many sorts, kinds of one, moves and turns a picture has at the most.
const SHELVES: usize = 7;
const KINDS: usize = 6;
const MOVES: usize = 4;
const TURNS: usize = 6;
/// How many steps come of one, in a picture of what there is to learn.
const STEPS: usize = 4;
/// How long something new is news, in seconds of play.
const NEWS: u64 = 240;

pub(crate) type With<'a> = [(&'a str, String)];

/// How something is made: where, of what, and what comes of it.
pub(crate) struct Recipe {
    pub(crate) at: u32,
    pub(crate) takes: Vec<(u32, u32)>,
    makes: Vec<u32>,
}

impl Recipe {
    pub(crate) fn makes(&self, kind: u32) -> bool {
        self.makes.contains(&kind)
    }
}

/// Something new: a kind of thing, or a place where things are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Novel {
    Kind(u32),
    Shop(u32),
}

/// What is said page after page, with the picture of each.
#[derive(Default)]
pub(crate) struct Pages {
    pub(crate) lines: Vec<String>,
    cards: Vec<(usize, Card)>,
}

impl Pages {
    /// A page: `card`, and the `lines` there are of it; none, without any.
    pub(crate) fn add(&mut self, card: Card, lines: Vec<Option<String>>) {
        let lines: Vec<String> = lines.into_iter().flatten().collect();
        if !lines.is_empty() {
            self.cards.push((self.lines.len(), card));
            self.lines.extend(lines);
        }
    }

    pub(crate) fn told(
        self,
        about: About,
        who: Entity,
        title: &str,
        weight: i32,
    ) -> Option<Insight> {
        let mut cards = self.cards.into_iter();
        let (_, card) = cards.next()?;
        Some(Insight {
            about,
            who,
            title: title.to_string(),
            tone: Tone::Plain,
            lines: self.lines,
            card,
            more: cards.collect(),
            studio: true,
            heat: None,
            gift: None,
            weight,
        })
    }
}

/// What the words of a report say of `key`.
pub(crate) struct Says<'a> {
    pub(crate) report: &'a Report,
    pub(crate) lot: usize,
}

impl Says<'_> {
    pub(crate) fn of(&self, key: &str, with: &With<'_>) -> Option<String> {
        // Each its own draw, not the same way of putting all of them.
        let salt = key.bytes().fold(0_usize, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(usize::from(byte))
        });
        let lines = self.report.words.get(key)?;
        said(lines, self.lot.wrapping_add(salt), with)
    }

    pub(crate) fn title(&self, key: &str) -> String {
        self.of(key, &[]).unwrap_or_default()
    }
}

/// `count` things called `name`, as one says it.
pub(crate) fn many(count: i64, name: &str) -> String {
    let name = say(name);
    let same = name.ends_with('s') || name.ends_with("ore") || name.ends_with("ale");
    let with = [("count", &*count.to_string()), ("name", &name)];
    counted(&name, count).unwrap_or_else(|| match count {
        1 => fill("one {name}", &with),
        _ if same => fill("{count} {name}", &with),
        _ => fill("{count} {name}s", &with),
    })
}

/// `name` with `a` or `an` before it.
pub(crate) fn one(name: &str) -> String {
    let vowel = name.starts_with(['a', 'e', 'i', 'o', 'u']);
    counted(name, 1).unwrap_or_else(|| match (name.ends_with('s'), vowel) {
        (true, _) => name.to_string(),
        (_, true) => fill("an {name}", &[("name", name)]),
        _ => fill("a {name}", &[("name", name)]),
    })
}

/// How much `share` hundredths of a thing are, in words: "most" of it (D-575).
pub(crate) fn much(share: u32) -> String {
    match share {
        0..=7 => say("next to nothing"),
        8..=29 => say("only a little"),
        30..=44 => say("less than half"),
        45..=56 => say("about half"),
        57..=84 => say("most"),
        85..=99 => say("nearly all"),
        _ => say("all"),
    }
}

/// How far along something `share` hundredths done is, in words.
pub(crate) fn along(share: u32) -> String {
    match share {
        0..=11 => say("barely begun"),
        12..=37 => say("well under way"),
        38..=62 => say("about half done"),
        63..=84 => say("more than half done"),
        85..=94 => say("nearly done"),
        _ => say("as good as done"),
    }
}

/// How many kinds of things have been made here that are made at all.
pub(crate) fn learned(eyes: &Eyes<'_>, almanac: &Almanac) -> usize {
    Trades::of(eyes, almanac).map_or(0, |trades| trades.done().0)
}

impl Eyes<'_> {
    /// How much `value` is, in the words there are for what `name` measures (D-686).
    pub(crate) fn scale(&self, name: &str, value: i64) -> String {
        let words = self.report().and_then(|report| report.scales.get(name));
        let mut words = words.into_iter().flatten();
        let said = words.find(|(least, _)| value >= i64::from(*least));
        said.map_or(String::new(), |it| it.1.clone())
    }

    pub(crate) fn report(&self) -> Option<&Report> {
        self.cast.report.as_ref()
    }

    /// How many there are of each kind of thing.
    pub(crate) fn stock(&self) -> BTreeMap<u32, i64> {
        let mut stock = BTreeMap::new();
        for (_, kind, count) in self.things() {
            *stock.entry(kind).or_insert(0) += count;
        }
        stock
    }

    /// Each thing, its kind, and how many it is.
    pub(crate) fn things(&self) -> Vec<(u32, u32, i64)> {
        let read = self.inspect.kinds.as_ref().zip(self.inspect.count.as_ref());
        let read = read.into_iter().flat_map(|(kinds, count)| {
            let counts = column(self.world, &count.component, &count.field);
            let counts: BTreeMap<u32, u32> = counts.into_iter().collect();
            let kinds = column(self.world, &kinds.component, &kinds.field);
            kinds.into_iter().map(move |(slot, kind)| {
                let count = counts.get(&slot).copied().unwrap_or(1);
                (slot, kind, i64::from(count))
            })
        });
        read.collect()
    }

    /// The shops there are, by their numbers, each with how many.
    pub(crate) fn shops(&self) -> BTreeMap<u32, usize> {
        let mut shops = BTreeMap::new();
        if let Some(report) = self.report() {
            for (_, number) in column(self.world, &report.shop.0, &report.shop.1) {
                *shops.entry(number).or_insert(0) += 1;
            }
        }
        shops
    }

    /// What the shop numbered `number` is called.
    pub(crate) fn shop_name(&self, number: u32) -> String {
        let shop = self.report().map(|report| &report.shop);
        let names = shop.and_then(|(component, field)| {
            let names = self.inspect.names.iter();
            let mut names = names.filter(|it| it.component == *component && it.field == *field);
            names.find_map(|it| it.values.get(usize::try_from(number).ok()?))
        });
        names.map_or_else(
            || fill("shop {number}", &[("number", &number.to_string())]),
            |name| name.replace('-', " "),
        )
    }

    /// All there is to make anything new by.
    pub(crate) fn recipes(&self) -> Vec<Recipe> {
        let read = self.report().zip(self.inspect.making.as_ref());
        let read = read.into_iter().flat_map(|(report, making)| {
            let of = making.of.0.as_str();
            let get = move |slot: u32, field: &str| word(self.world, of, slot, field).unwrap_or(0);
            let pairs = move |slot: u32, fields: &[(String, String)]| -> Vec<(u32, u32)> {
                let all = fields.iter();
                let all = all.map(|(kind, count)| (get(slot, kind), get(slot, count)));
                all.filter(|&(_, count)| count > 0).collect()
            };
            let all = column(self.world, of, &report.at).into_iter();
            all.filter(move |&(slot, _)| report.not_new.iter().all(|field| get(slot, field) == 0))
                .map(move |(slot, at)| Recipe {
                    at,
                    takes: pairs(slot, &making.takes),
                    makes: pairs(slot, &making.makes)
                        .into_iter()
                        .map(|it| it.0)
                        .collect(),
                })
        });
        read.collect()
    }

    /// What a thing of `kind` goes into, by the first recipe that takes it.
    pub(crate) fn use_of(&self, recipes: &[Recipe], kind: u32) -> Option<u32> {
        let takes = |recipe: &&Recipe| recipe.takes.iter().any(|it| it.0 == kind);
        let made = recipes
            .iter()
            .filter(takes)
            .flat_map(|recipe| &recipe.makes);
        made.copied().find(|&it| it != kind)
    }

    pub(crate) fn kind(&self, kind: u32) -> String {
        kind_name(self.inspect, kind)
    }

    /// How worn the thing in `slot` is, in hundredths, if it wears.
    pub(crate) fn worn(&self, slot: u32) -> Option<u32> {
        let ((wear, used), (wears, lasts)) = &self.report()?.wear;
        let kinds = self.inspect.kinds.as_ref()?;
        let kind = word(self.world, &kinds.component, slot, &kinds.field)?;
        let numbers = column(self.world, &kinds.kind, &kinds.number);
        let (of, _) = numbers.into_iter().find(|&(_, number)| number == kind)?;
        let lasts = word(self.world, wears, of, lasts).filter(|&lasts| lasts > 0)?;
        let used = word(self.world, wear, slot, used).unwrap_or(0);
        Some((u64::from(used) * 100 / u64::from(lasts)).min(100) as u32)
    }

    /// The places `who` carries things in.
    pub(crate) fn bags(&self, who: Entity) -> Vec<Bag> {
        let kinds = self.inspect.kinds.as_ref();
        let kind = |it: Entity| {
            let kinds = kinds?;
            word(self.world, &kinds.component, it.slot, &kinds.field)
        };
        let places = inventory(self.world, self.inspect, who).unwrap_or_default();
        let bag = |place: crate::sheet::Carrier| {
            // A hand is nothing in itself; what is in it is its thing.
            let own = place.item.filter(|_| place.room > 0);
            Bag {
                name: place.label,
                kind: own.and_then(kind),
                worn: place.item.and_then(|item| self.worn(item.slot)),
                room: place.room,
                inside: place
                    .inside
                    .into_iter()
                    .filter_map(|(thing, count)| Some((kind(thing)?, count)))
                    .collect(),
            }
        };
        places.into_iter().map(bag).collect()
    }

    /// `who`'s hurt parts, each its name, how well it is in hundredths, and
    /// what is wrong with it.
    pub(crate) fn hurts(&self, who: u32) -> Vec<(String, u32, String)> {
        let hurt = |report: &Report, part: u32| {
            let (health, amount, most) = &report.health;
            let (wound, kind, words) = &report.wound;
            let most = word(self.world, health, part, most).filter(|&most| most > 0)?;
            let share = word(self.world, health, part, amount)?.saturating_mul(100) / most;
            let wound = word(self.world, wound, part, kind).unwrap_or(0);
            let what = words.get(usize::try_from(wound).ok()?).cloned();
            let what = what.unwrap_or_default();
            (share < 100 || wound > 0).then(|| (self.called(part), share, what))
        };
        let parts = parts(self.world, self.inspect, who).into_iter();
        let hurts = parts.filter_map(|part| hurt(self.report()?, part));
        let mut hurts: Vec<(String, u32, String)> = hurts.collect();
        hurts.sort_by_key(|hurt| hurt.1);
        hurts
    }

    /// What `who` needs, each how full, in hundredths.
    fn needs(&self, who: u32) -> Vec<(String, u32)> {
        let needs = self.report().map_or(&[][..], |report| &report.needs[..]);
        needs
            .iter()
            .filter_map(|(name, component, amount, most)| {
                let most = word(self.world, component, who, most).filter(|&most| most > 0)?;
                let has = word(self.world, component, who, amount)?;
                Some((name.clone(), has.saturating_mul(100) / most))
            })
            .collect()
    }

    /// Whom `who` feels the most for, warm or cold, and how much.
    fn strongest(&self, people: &People, who: u32, warm: bool) -> Option<(Entity, i64)> {
        let (component, from, to, warmth) = &people.ties;
        let much = column(self.world, component, warmth);
        much.into_iter()
            .map(|(row, warmth)| (row, i64::from(warmth.cast_signed())))
            .filter(|&(_, warmth)| if warm { warmth >= 100 } else { warmth <= -100 })
            .filter(|&(row, _)| word(self.world, component, row, from) == Some(who))
            .filter_map(|(row, warmth)| Some((named(self.world, component, row, to)?, warmth)))
            // Of the living: what was between it and the dead is grief now.
            .filter(|(whom, _)| self.is_one(whom.slot))
            .max_by_key(|(whom, warmth)| (warmth.abs(), whom.slot))
    }

    /// Whether `who` is one of the people, there still.
    pub(crate) fn is_one(&self, who: u32) -> bool {
        let people = self.cast.people.as_ref();
        people.is_some_and(|people| {
            self.has(&people.with, who) && !people.without.iter().any(|it| self.has(it, who))
        })
    }

    /// The row in which it is kept what `who` feels for `whom`.
    fn tie(&self, people: &People, who: u32, whom: u32) -> Option<u32> {
        let (component, from, to, _) = &people.ties;
        let rows = column(self.world, component, from).into_iter();
        rows.filter(|&(_, by)| by == who)
            .map(|(row, _)| row)
            .find(|&row| word(self.world, component, row, to) == Some(whom))
    }

    /// What `key` stands for of `who` in a line of the details (D-554), if it
    /// is so of it.
    pub(crate) fn fact(&self, key: &str, who: Entity) -> Option<String> {
        let report = self.report()?;
        let slot = who.slot;
        let bags = || self.bags(who);
        let made = || making(self.world, self.inspect, who);
        let first = |of: &[(u32, u32)]| of.first().map(|it| it.0);
        let tie = |warm: bool| {
            let (whom, _) = self.strongest(self.cast.people.as_ref()?, slot, warm)?;
            Some(self.called(whom.slot))
        };
        let purse = || {
            let coins = word(self.world, &report.purse.0, slot, &report.purse.1)?;
            Some(i64::from(coins.cast_signed()))
        };
        let practice = || {
            let schema = self.world.component_id(&report.practice)?;
            let schema = &self.world.schemas()[schema as usize];
            let jobs = schema.fields.iter().filter_map(|field| {
                let jobs = word(self.world, &report.practice, slot, &field.name)?;
                Some((jobs, field.name.clone()))
            });
            jobs.max_by_key(|it| it.0).filter(|it| it.0 > 1)
        };
        match key {
            "holds" => {
                let held = bags().into_iter().filter(|bag| bag.room == 0);
                let kinds: Vec<String> = held
                    .flat_map(|bag| bag.inside)
                    .map(|(kind, count)| match count {
                        1 => one(&self.kind(kind)),
                        _ => many(i64::from(count), &self.kind(kind)),
                    })
                    .collect();
                Some(joined(&kinds)).filter(|told| !told.is_empty())
            }
            "pack" => {
                let mut inside: Vec<(u32, u32)> = bags()
                    .into_iter()
                    .filter(|bag| bag.room > 0)
                    .flat_map(|bag| bag.inside)
                    .collect();
                inside.sort_by_key(|it| std::cmp::Reverse(it.1));
                let few = inside.iter().take(3);
                let few: Vec<String> = few
                    .map(|&(kind, count)| many(i64::from(count), &self.kind(kind)))
                    .collect();
                Some(joined(&few)).filter(|told| !told.is_empty())
            }
            "worn" | "wornby" => {
                let bags = bags().into_iter();
                let worst = bags
                    .filter_map(|bag| {
                        let kind = bag.kind.or(bag.inside.first().map(|it| it.0))?;
                        Some((bag.worn.filter(|&worn| worn >= 50)?, kind))
                    })
                    .max()?;
                Some(if key == "worn" {
                    self.kind(worst.1)
                } else {
                    much(worst.0)
                })
            }
            "making" => Some(one(&self.kind(first(&made()?.makes)?))),
            "takes" => {
                let takes = made()?.takes;
                let takes = takes
                    .iter()
                    .map(|&(kind, count)| many(i64::from(count), &self.kind(kind)));
                Some(joined(&takes.collect::<Vec<_>>())).filter(|told| !told.is_empty())
            }
            "done" => {
                let done = made()?.done? / 10;
                (1..100).contains(&done).then(|| along(u32::from(done)))
            }
            "site" => Some(one(&self.site(slot)?.name)),
            "seller" => Some(self.called(self.deal(slot)?.seller)),
            "ware" => self.deal(slot).map(|deal| deal.ware.1),
            "pays" => self.deal(slot).map(|deal| deal.pays.1),
            "use" => {
                let kind = first(&made()?.makes)?;
                Some(one(&self.kind(self.use_of(&self.recipes(), kind)?)))
            }
            "stock" => {
                let kind = first(&made()?.makes)?;
                let has = self.stock().get(&kind).copied().unwrap_or(0);
                let told = match has {
                    0 => fill("not one {name}", &[("name", &self.kind(kind))]),
                    _ => fill("only {many}", &[("many", &many(has, &self.kind(kind)))]),
                };
                (has < 10).then_some(told)
            }
            "years" => {
                let years = word(self.world, &report.years.0, slot, &report.years.1)?;
                (years > 0).then(|| years.to_string())
            }
            "trade" => Some(say(&practice()?.1)),
            "jobs" => Some(practice()?.0.to_string()),
            "coins" => Some(many(purse().filter(|&coins| coins > 1)?, "coin")),
            "debt" => Some(many(-purse().filter(|&coins| coins < -1)?, "coin")),
            "friend" => tie(true),
            "foe" => tie(false),
            "hurt" => {
                let hurts = self.hurts(slot);
                let (part, _, what) = hurts.iter().find(|hurt| !hurt.2.is_empty())?;
                let with = [("wound", &*one(what)), ("part", part)];
                Some(fill("{wound} on the {part}", &with))
            }
            _ => None,
        }
    }
}

/// What the colony has, where it lies and how that changes.
pub(crate) fn stores(eyes: &Eyes<'_>, almanac: &Almanac, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let kinds = eyes.inspect.kinds.as_ref()?;
    let (sort, field, names) = &report.sorts;
    let sorts: BTreeMap<u32, usize> = column(eyes.world, &kinds.kind, &kinds.number)
        .into_iter()
        .map(|(slot, number)| {
            let sort = word(eyes.world, sort, slot, field);
            let sort = sort.and_then(|sort| usize::try_from(sort).ok());
            (number, sort.unwrap_or(usize::MAX).min(names.len() - 1))
        })
        .collect();
    let stock = eyes.stock();
    let was = almanac.stock_before(BACK);
    let mut shelves: Vec<Shelf> = names
        .iter()
        .map(|name| Shelf {
            name: name.clone(),
            count: 0,
            change: 0,
            kinds: Vec::new(),
        })
        .collect();
    for (&kind, &count) in &stock {
        let shelf = &mut shelves[sorts.get(&kind).copied().unwrap_or(names.len() - 1)];
        shelf.count += count;
        shelf.kinds.push((kind, count));
    }
    let mut moves: Vec<(u32, String, i64)> = Vec::new();
    if let Some((was, _)) = &was {
        let all: BTreeSet<u32> = stock.keys().chain(was.keys()).copied().collect();
        for kind in all {
            let of = |stock: &BTreeMap<u32, i64>| stock.get(&kind).copied().unwrap_or(0);
            let change = of(&stock) - of(was);
            let shelf = sorts.get(&kind).copied().unwrap_or(names.len() - 1);
            shelves[shelf].change += change;
            if change.abs() > 1 {
                moves.push((kind, eyes.kind(kind), change));
            }
        }
    }
    shelves.retain(|shelf| shelf.count > 0);
    shelves.sort_by_key(|shelf| std::cmp::Reverse(shelf.count));
    let least = shelves.last()?.clone();
    shelves.truncate(SHELVES);
    for shelf in &mut shelves {
        shelf
            .kinds
            .sort_by_key(|it| (std::cmp::Reverse(it.1), it.0));
        shelf.kinds.truncate(KINDS);
    }
    let all: i64 = stock.values().sum();
    let most = shelves.first()?;
    let top = most.kinds.first()?;
    let with = [
        ("all", all.to_string()),
        ("kinds", stock.len().to_string()),
        ("sort", most.name.clone()),
        ("count", most.count.to_string()),
        ("thing", many(top.1, &eyes.kind(top.0))),
        ("least", least.name.clone()),
        ("few", least.count.to_string()),
    ];
    let mut pages = Pages::default();
    pages.add(
        Card::Shelves {
            title: says.title("stores_title"),
            shelves: shelves.clone(),
        },
        vec![
            says.of("stores", &with),
            says.of("stores_most", &with),
            says.of("stores_least", &with),
        ],
    );
    // One of the things there are the most of, closer (D-563).
    if eyes.deeper().is_some() {
        let kinds = &most.kinds;
        closer(eyes, &says, &mut pages, kinds[lot % kinds.len()].0);
    }
    pages.lie(eyes, &says);
    moves.sort_by_key(|it| (std::cmp::Reverse(it.2.abs()), it.0));
    pages.moved(eyes, &says, &moves, was.map_or(0, |it| it.1));
    let who = eyes
        .people()
        .first()
        .map_or(Entity::NONE, |&who| eyes.entity(who));
    pages.told(About::Stores, who, &says.title("stores_title"), 46)
}

impl Pages {
    /// Where things lie: on the stockpiles, in the shops, carried, or about.
    fn lie(&mut self, eyes: &Eyes<'_>, says: &Says<'_>) {
        let (world, report) = (eyes.world, says.report);
        let links = &eyes.inspect.links;
        let hows: BTreeMap<u32, u32> = column(world, &links.component, &links.how)
            .into_iter()
            .collect();
        let tos: BTreeMap<u32, u32> = column(world, &links.component, &links.to)
            .into_iter()
            .collect();
        let (place, x, y, z) = &report.place;
        let tile = |slot: u32| {
            let at = |field: &str| word(world, place, slot, field);
            Some((at(x)?, at(y)?, at(z)?))
        };
        let (pile, field, value) = &report.pile;
        let piles: BTreeSet<(u32, u32, u32)> = column(world, pile, field)
            .into_iter()
            .filter(|&(_, kind)| kind == *value)
            .filter_map(|(slot, _)| tile(slot))
            .collect();
        let mut lies = [0_i64; 4];
        for (slot, _, count) in eyes.things() {
            let mut root = slot;
            // Whatever hangs from what: not without end.
            for _ in 0..8 {
                match hows.get(&root) {
                    Some(&how) if how != 0 => root = tos.get(&root).copied().unwrap_or(root),
                    _ => break,
                }
            }
            let at = if eyes.has(&report.shop.0, root) {
                1
            } else if root != slot && !hows.contains_key(&root) {
                2
            } else if tile(root).is_some_and(|at| piles.contains(&at)) {
                0
            } else {
                3
            };
            lies[at] += count;
        }
        let all = lies.iter().sum::<i64>().max(1);
        let names = [
            say("on the stockpiles"),
            say("in the workshops"),
            say("carried"),
            say("lying about"),
        ];
        let share = |at: usize| much(u32::try_from(lies[at] * 100 / all).unwrap_or(100));
        let with = [
            ("piles", share(0)),
            ("shops", share(1)),
            ("carried", share(2)),
            ("about", share(3)),
            ("tiles", piles.len().to_string()),
        ];
        let key = match (piles.len(), lies[3] * 2 > all) {
            (0, _) => "lie_nowhere",
            (_, true) => "lie_about",
            _ => "lie_well",
        };
        let parts = names.into_iter().zip(lies);
        let mut parts: Vec<(String, i64)> = parts.filter(|part| part.1 > 0).collect();
        parts.sort_by_key(|part| std::cmp::Reverse(part.1));
        self.add(
            Card::Whole {
                title: says.title("lie_title"),
                parts,
            },
            vec![says.of("lie", &with), says.of(key, &with)],
        );
    }

    /// What there is more and fewer of than `minutes` ago, and what for.
    fn moved(
        &mut self,
        eyes: &Eyes<'_>,
        says: &Says<'_>,
        moves: &[(u32, String, i64)],
        minutes: u64,
    ) {
        let few = |up: bool| {
            let its = moves.iter().filter(move |it| (it.2 > 0) == up);
            its.take(MOVES).cloned().collect::<Vec<_>>()
        };
        let (more, less) = (few(true), few(false));
        let recipes = eyes.recipes();
        let line = |key: &str, it: Option<&(u32, String, i64)>| {
            let (kind, name, change) = it?;
            let goes = eyes.use_of(&recipes, *kind).map(|it| one(&eyes.kind(it)));
            let mut with = vec![
                ("thing", name.clone()),
                ("count", many(change.abs(), name)),
                ("number", change.abs().to_string()),
                ("minutes", minutes.max(1).to_string()),
            ];
            let used = goes.is_some();
            with.extend(goes.map(|goes| ("use", goes)));
            let told = says.of(key, &with);
            let why = used
                .then(|| says.of(&format!("{key}_use"), &with))
                .flatten();
            Some([told, why])
        };
        let lines = [line("more", more.first()), line("fewer", less.first())];
        self.add(
            Card::Moves {
                title: says.title("moves_title"),
                moves: more.iter().chain(&less).cloned().collect(),
            },
            lines.into_iter().flatten().flatten().collect(),
        );
    }
}

/// What `who` has on it.
pub(crate) fn kit(eyes: &Eyes<'_>, who: Entity, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let bags = eyes.bags(who);
    let things: i64 = bags
        .iter()
        .flat_map(|bag| &bag.inside)
        .map(|it| i64::from(it.1))
        .sum();
    let name = eyes.called(who.slot);
    let mut with = vec![("who", name.clone()), ("count", things.to_string())];
    with.extend(
        ["holds", "pack", "worn", "wornby"]
            .into_iter()
            .filter_map(|key| Some((key, eyes.fact(key, who)?))),
    );
    let has = |key: &str| with.iter().any(|it| it.0 == key);
    let lines = vec![
        says.of(if things > 0 { "kit" } else { "kit_empty" }, &with),
        has("holds").then(|| says.of("kit_holds", &with)).flatten(),
        has("pack").then(|| says.of("kit_pack", &with)).flatten(),
        has("worn").then(|| says.of("kit_worn", &with)).flatten(),
    ];
    let mut pages = Pages::default();
    // Not its empty hands.
    let shown = bags
        .iter()
        .filter(|bag| bag.room > 0 || !bag.inside.is_empty());
    pages.add(
        Card::Kit {
            who: who.slot,
            title: format!("{name}: {}", says.title("kit_title")),
            bags: shown.cloned().collect(),
        },
        lines,
    );
    // And one of its things, closer (D-563).
    let kinds = bags.iter().flat_map(|bag| &bag.inside).map(|it| it.0);
    let kinds: BTreeSet<u32> = kinds.collect();
    let picked = kinds.iter().nth(lot % kinds.len().max(1));
    if let Some(&kind) = picked.filter(|_| eyes.deeper().is_some()) {
        closer(eyes, &says, &mut pages, kind);
    }
    let told = pages.told(About::Kit, who, &says.title("kit_title"), 25)?;
    (!bags.is_empty()).then_some(Insight {
        studio: false,
        ..told
    })
}

/// How `who`'s body fares.
pub(crate) fn body(eyes: &Eyes<'_>, who: Entity, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let (needs, hurts) = (eyes.needs(who.slot), eyes.hurts(who.slot));
    let (need, share) = needs.iter().min_by_key(|need| need.1)?.clone();
    let name = eyes.called(who.slot);
    let worst = hurts.first().cloned().unwrap_or_default();
    let with = [
        ("who", name.clone()),
        ("need", need),
        ("share", much(share)),
        ("part", worst.0.clone()),
        // A sore part is never quite whole.
        ("well", much(worst.1.min(99))),
        ("wound", one(&worst.2)),
        ("count", hurts.len().to_string()),
    ];
    let hurt = match (hurts.is_empty(), worst.2.is_empty()) {
        (true, _) => "body_well",
        (_, true) => "body_sore",
        _ => "body_hurt",
    };
    // A cut that will be the death of it, if nobody sees to it (D-571).
    let bleeds = report.bleeds.as_ref().is_some_and(|(kind, tended)| {
        let (wound, field, _) = &report.wound;
        let parts = parts(eyes.world, eyes.inspect, who.slot).into_iter();
        let is = |part: u32, field: &str| word(eyes.world, wound, part, field);
        let mut cut = parts.filter(|&part| is(part, field) == Some(*kind));
        cut.any(|part| is(part, tended) == Some(0))
    });
    let low = if share < 40 { "body_low" } else { "body_fine" };
    let mut pages = Pages::default();
    let parts: Vec<_> = hurts.iter().take(6).cloned().collect();
    pages.add(
        Card::Body {
            who: who.slot,
            title: format!("{name}: {}", says.title("body_title")),
            needs,
            parts,
        },
        vec![
            says.of(hurt, &with),
            bleeds.then(|| says.of("body_bleeds", &with)).flatten(),
            says.of(low, &with),
        ],
    );
    let more = if hurts.is_empty() { 0 } else { 8 };
    let told = pages.told(About::Body, who, &says.title("body_title"), 22 + more)?;
    Some(Insight {
        studio: false,
        ..told
    })
}

/// All that came between `who` and the one it feels the most for, one way or
/// the other: how it began, how it turned, who takes whose side, and where it
/// is going.
#[allow(clippy::too_many_lines)]
pub(crate) fn thread(
    eyes: &Eyes<'_>,
    people: &People,
    past: Past<'_>,
    who: Entity,
    lot: usize,
) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let now = eyes.world.tick();
    let (cold, warm) = (
        eyes.strongest(people, who.slot, false),
        eyes.strongest(people, who.slot, true),
    );
    // A quarrel weighs more than a friendship half as strong again.
    let (other, felt) = [cold.map(|it| (it, 3)), warm.map(|it| (it, 2))]
        .into_iter()
        .flatten()
        .max_by_key(|((_, warmth), more)| warmth.abs() * more)
        .map(|(tie, _)| tie)?;
    let component = &people.ties.0;
    let row = eyes.tie(people, who.slot, other.slot)?;
    let (best, worst, good, ill, through) = &report.past;
    let get = |field: &str| {
        let word = word(eyes.world, component, row, field).unwrap_or(0);
        i64::from(word.cast_signed())
    };
    let back = eyes.tie(people, other.slot, who.slot);
    let back = back.and_then(|row| word(eyes.world, component, row, &people.ties.3));
    let back = back.map_or(0, |word| i64::from(word.cast_signed()));
    // What the notes still have of the two.
    let both = |event: &&crate::Event| {
        (event.who, event.other) == (who, other) || (event.who, event.other) == (other, who)
    };
    let events = eyes.events(0, now.saturating_add(1));
    let mut rows: Vec<(String, String, bool)> = events
        .iter()
        .filter(both)
        .filter_map(|event| {
            let story = eyes.story(event)?;
            let recap = eyes.fill(&story.recap, event).filter(|it| !it.is_empty())?;
            let good = matches!(story.tone, Tone::Warm | Tone::Grand);
            Some((ago(now, event.when, eyes.cast.clock), recap, good))
        })
        .collect();
    let over = rows.len().saturating_sub(TURNS);
    rows.drain(..over);
    let (one_, two) = (eyes.called(who.slot), eyes.called(other.slot));
    let friend = named(eyes.world, component, row, through);
    let friend = friend.filter(|friend| {
        *friend != who && *friend != other && eyes.people().contains(&friend.slot)
    });
    // Who else stands with either: those who cannot stand the other.
    let against = |whom: Entity, not: Entity| -> Vec<String> {
        let (component, from, to, warmth) = &people.ties;
        let rows = column(eyes.world, component, warmth).into_iter();
        rows.filter(|&(_, warmth)| warmth.cast_signed() <= -100)
            .filter(|&(row, _)| word(eyes.world, component, row, to) == Some(whom.slot))
            .filter_map(|(row, _)| named(eyes.world, component, row, from))
            .filter(|by| *by != not && *by != whom)
            .map(|by| eyes.called(by.slot))
            .collect()
    };
    let (for_one, for_two) = (against(other, who), against(who, other));
    let with = [
        ("who", one_.clone()),
        ("other", two.clone()),
        ("good", get(good).to_string()),
        ("bad", get(ill).to_string()),
        ("warmth", eyes.scale("warmth", felt)),
        ("back", eyes.scale("warmth", back)),
        (
            "friend",
            friend.map_or(String::new(), |it| eyes.called(it.slot)),
        ),
        ("side", joined(&for_one)),
        ("others", joined(&for_two)),
        ("count", (for_one.len() + 1).to_string()),
    ];
    let hates = felt < 0;
    let turned = if hates {
        get(best) >= 100
    } else {
        get(worst) <= -100
    };
    let kin = eyes.kin(people, who, other);
    let when = |holds: bool, key: &str| holds.then(|| says.of(key, &with)).flatten();
    let last = past(who, other).and_then(|(recap, ago)| {
        let with = [("recap", recap), ("ago", ago)];
        said(&eyes.cast.analysis.before, lot, &with)
    });
    // How it stands, how it came to it, who is in it, and what comes of it.
    let lines = vec![
        says.of(if hates { "thread_cold" } else { "thread_warm" }, &with),
        when(
            kin,
            if hates {
                "thread_kin_cold"
            } else {
                "thread_kin_warm"
            },
        ),
        when(
            turned,
            if hates {
                "thread_turned"
            } else {
                "thread_made_up"
            },
        ),
        when(get(good) + get(ill) > 1, "thread_turns"),
        last,
        when(hates && friend.is_some(), "thread_sided"),
        when(hates && !for_one.is_empty(), "thread_camp"),
        when(hates && !for_two.is_empty(), "thread_camps"),
        when((back < -100) != hates && back.abs() > 50, "thread_uneven"),
        when(!hates && back.abs() <= 50, "thread_unanswered"),
        says.of(
            match (hates, get(ill) >= 3 || felt <= -600, felt >= 600) {
                (true, true, _) => "thread_next_feud",
                (true, ..) => "thread_next_cold",
                (_, _, true) => "thread_next_dear",
                _ => "thread_next_warm",
            },
            &with,
        ),
    ];
    let told_of = rows.len().min(4) + for_one.len().min(2) + usize::from(friend.is_some());
    let mut pages = Pages::default();
    let pair = [(who.slot, one_), (other.slot, two)];
    pages.add(
        Card::Thread {
            title: says.title(if hates {
                "thread_cold_title"
            } else {
                "thread_title"
            }),
            pair,
            rows,
            warmth: (felt, back),
        },
        lines,
    );
    let title = says.title(if hates {
        "thread_cold_title"
    } else {
        "thread_title"
    });
    // The more there is to tell of it, the more it is worth: that two are fond
    // of each other, and no more, is soon told.
    let told = i32::try_from(told_of).unwrap_or(0);
    let weight = 8 + told * 6 + if hates { 12 } else { 0 } + if turned { 10 } else { 0 };
    let told = pages.told(About::Thread, who, &title, weight)?;
    Some(Insight {
        tone: if hates { Tone::Sad } else { Tone::Warm },
        ..told
    })
}

impl Eyes<'_> {
    /// Whether one of the two is the other's child, or they have one.
    fn kin(&self, people: &People, one: Entity, other: Entity) -> bool {
        let (component, parent, child) = &people.kin;
        let rows = column(self.world, component, parent).into_iter();
        let kin: Vec<(u32, u32)> = rows
            .filter_map(|(row, parent)| Some((parent, word(self.world, component, row, child)?)))
            .collect();
        let of = |who: u32| kin.iter().filter(move |it| it.0 == who).map(|it| it.1);
        kin.contains(&(one.slot, other.slot))
            || kin.contains(&(other.slot, one.slot))
            || of(one.slot).any(|child| of(other.slot).any(|it| it == child))
    }
}

/// The colony's trades, as far as it has come (D-557).
struct Trades<'a> {
    eyes: &'a Eyes<'a>,
    recipes: Vec<Recipe>,
    /// The kinds of things and the shops there have been.
    kinds: BTreeSet<u32>,
    shops: BTreeSet<u32>,
    /// What each shop is built of, each kind with how many.
    plans: BTreeMap<u32, Vec<(u32, u32)>>,
}

impl<'a> Trades<'a> {
    fn of(eyes: &'a Eyes<'a>, almanac: &Almanac) -> Option<Self> {
        let (plan, number, (only, value), parts) = &eyes.report()?.plan;
        let get = |slot: u32, field: &str| word(eyes.world, plan, slot, field).unwrap_or(0);
        let plans = column(eyes.world, plan, number).into_iter();
        let plans = plans.filter(|&(slot, _)| get(slot, only) == *value);
        let plans = plans.map(|(slot, shop)| {
            let parts = parts
                .iter()
                .map(|(kind, count)| (get(slot, kind), get(slot, count)));
            (shop, parts.filter(|part| part.1 > 0).collect())
        });
        Some(Self {
            eyes,
            recipes: eyes.recipes(),
            kinds: almanac.known(eyes),
            shops: almanac.shops(eyes),
            plans: plans.collect(),
        })
    }

    fn maker(&self, kind: u32) -> Option<&Recipe> {
        self.recipes.iter().find(|recipe| recipe.makes(kind))
    }

    /// All that is made at `shop`, what there has been first.
    fn products(&self, shop: u32) -> Vec<u32> {
        let at = self.recipes.iter().filter(|recipe| recipe.at == shop);
        self.sorted(at.flat_map(|recipe| recipe.makes.iter().copied()))
    }

    /// All that a thing of `kind` goes into, the same.
    fn uses(&self, kind: u32) -> Vec<u32> {
        let takes = |recipe: &&Recipe| recipe.takes.iter().any(|it| it.0 == kind);
        let uses = self.recipes.iter().filter(takes);
        let uses = uses.flat_map(|recipe| recipe.makes.iter().copied());
        self.sorted(uses.filter(|&it| it != kind))
    }

    fn sorted(&self, kinds: impl Iterator<Item = u32>) -> Vec<u32> {
        let all: BTreeSet<u32> = kinds.collect();
        let mut all: Vec<u32> = all.into_iter().collect();
        all.sort_by_key(|kind| !self.kinds.contains(kind));
        all
    }

    /// The first few of `kinds`: some there have been, and some to come.
    fn few(&self, kinds: &[u32]) -> Vec<Step> {
        let (known, not): (Vec<u32>, Vec<u32>) =
            kinds.iter().partition(|kind| self.kinds.contains(kind));
        let old = known.len().min(STEPS - not.len().min(STEPS / 2));
        let few = known.into_iter().take(old).chain(not);
        few.take(STEPS).map(|kind| self.step(kind, 1)).collect()
    }

    fn step(&self, kind: u32, count: u32) -> Step {
        let name = self.eyes.kind(kind);
        Step {
            look: Look::Kind(kind),
            name: if count > 1 {
                many(i64::from(count), &name)
            } else {
                name
            },
            known: self.kinds.contains(&kind),
        }
    }

    fn steps(&self, takes: &[(u32, u32)]) -> Vec<Step> {
        takes
            .iter()
            .map(|&(kind, count)| self.step(kind, count))
            .collect()
    }

    /// The step a thing of `kind` is: of what it is made, and into what it goes.
    fn thing(&self, title: String, kind: u32) -> Card {
        let takes = self.maker(kind).map_or(&[][..], |recipe| &recipe.takes[..]);
        Card::Path {
            title,
            takes: self.steps(takes),
            middle: self.step(kind, 1),
            gives: self.few(&self.uses(kind)),
            done: self.done(),
        }
    }

    /// The step `shop` is: of what it is built, and what is made there.
    fn shop(&self, title: String, shop: u32) -> Card {
        Card::Path {
            title,
            takes: self.steps(self.plans.get(&shop).map_or(&[][..], |parts| &parts[..])),
            middle: Step {
                look: Look::Shop(shop),
                name: self.eyes.shop_name(shop),
                known: self.shops.contains(&shop),
            },
            gives: self.few(&self.products(shop)),
            done: self.done(),
        }
    }

    /// How many of all the things there are to make have been.
    fn done(&self) -> (usize, usize) {
        let all = self.recipes.iter().flat_map(|recipe| &recipe.makes);
        let all: BTreeSet<&u32> = all.collect();
        let known = all.iter().filter(|kind| self.kinds.contains(kind)).count();
        (known, all.len())
    }

    /// The shop to build next: of those there never was one of whose parts all
    /// can be made, or found, the one that lacks the fewest; and which it lacks.
    fn next(&self, lot: usize) -> Option<(u32, Vec<u32>)> {
        let within = |kind: u32| {
            let maker = self
                .maker(kind)
                .is_none_or(|recipe| self.shops.contains(&recipe.at));
            maker || self.kinds.contains(&kind)
        };
        let near = self.plans.iter().filter(|(shop, parts)| {
            !self.shops.contains(shop) && parts.iter().all(|part| within(part.0))
        });
        let near = near.map(|(&shop, parts)| {
            let lacks = parts.iter().map(|part| part.0);
            let lacks = lacks.filter(|kind| !self.kinds.contains(kind));
            (shop, lacks.collect::<Vec<u32>>())
        });
        // Of equals, not always the first.
        let draw = |shop: u32| crate::vary::mixed(shop ^ u32::try_from(lot).unwrap_or(0));
        near.min_by_key(|(shop, lacks)| (lacks.len(), draw(*shop)))
    }
}

/// A step of what there is to learn to make, the one that is `new`, if any is,
/// and else one of a trade they have; and then the next there is to take
/// (D-557).
pub(crate) fn works(
    eyes: &Eyes<'_>,
    almanac: &Almanac,
    new: Option<Novel>,
    lot: usize,
) -> Option<Insight> {
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let trades = Trades::of(eyes, almanac)?;
    // Those that are in the picture, or some of them.
    let list = |kinds: &[u32]| {
        let few = trades.few(kinds).into_iter().rev().take(3);
        joined(&few.map(|step| one(&step.name)).collect::<Vec<_>>())
    };
    let (known, things) = trades.done();
    let built = trades.shops.len();
    let mut with = vec![
        ("built", built.to_string()),
        ("all", trades.plans.len().max(built).to_string()),
        ("known", known.to_string()),
        ("things", things.to_string()),
    ];
    let title = says.title(if new.is_some() {
        "new_title"
    } else {
        "works_title"
    });
    let mut pages = Pages::default();
    match new {
        Some(Novel::Kind(kind)) => {
            let recipe = trades.maker(kind)?;
            let takes = recipe.takes.iter();
            let takes = takes.map(|&(kind, count)| many(i64::from(count), &eyes.kind(kind)));
            let uses = trades.uses(kind);
            with.extend([
                ("new", one(&eyes.kind(kind))),
                ("shop", eyes.shop_name(recipe.at)),
                ("takes", joined(&takes.collect::<Vec<_>>())),
                ("use", list(&uses)),
            ]);
            let purpose = eyes.purpose(kind);
            let good = purpose.is_some();
            with.extend(purpose.map(|purpose| ("purpose", purpose)));
            let goes = (!uses.is_empty()).then(|| says.of("new_kind_use", &with));
            let lines = vec![
                says.of("new_kind", &with),
                says.of("new_kind_of", &with),
                good.then(|| says.of("new_kind_for", &with)).flatten(),
                goes.flatten(),
            ];
            pages.add(trades.thing(title.clone(), kind), lines);
        }
        shop => {
            let known: Vec<u32> = trades.shops.iter().copied().collect();
            let (shop, news) = match shop {
                Some(Novel::Shop(shop)) => (shop, "new_shop"),
                _ => (*known.get(lot.checked_rem(known.len())?)?, "works_shop"),
            };
            let products = trades.products(shop);
            let made = products.iter().filter(|kind| trades.kinds.contains(kind));
            with.extend([
                ("new", one(&eyes.shop_name(shop))),
                ("shop", eyes.shop_name(shop)),
                ("made", made.count().to_string()),
                ("of", products.len().to_string()),
                ("makes", list(&products)),
            ]);
            let makes = (!products.is_empty()).then(|| says.of("new_shop_makes", &with));
            let lines = vec![says.of(news, &with), makes.flatten()];
            pages.add(trades.shop(title.clone(), shop), lines);
        }
    }
    // What else is new, a few of them.
    let also = almanac
        .fresh
        .iter()
        .rev()
        .filter(|(it, _)| Some(*it) != new);
    let also = also.map(|(it, _)| match it {
        Novel::Kind(kind) => one(&eyes.kind(*kind)),
        Novel::Shop(shop) => one(&eyes.shop_name(*shop)),
    });
    let also: Vec<String> = also.take(4).collect();
    if new.is_some() && !also.is_empty() {
        with.push(("also", joined(&also)));
        pages.lines.extend(says.of("new_also", &with));
    }
    pages.lines.extend(says.of("works_things", &with));
    if let Some((shop, lacks)) = trades.next(lot) {
        with.extend([
            ("next", one(&eyes.shop_name(shop))),
            ("lacks", list(&lacks)),
            ("then", list(&trades.products(shop))),
        ]);
        let ready = if lacks.is_empty() {
            "works_ready"
        } else {
            "works_lacks"
        };
        pages.add(
            trades.shop(says.title("next_title"), shop),
            vec![
                says.of("works_next", &with),
                says.of(ready, &with),
                (!trades.products(shop).is_empty())
                    .then(|| says.of("works_then", &with))
                    .flatten(),
            ],
        );
    }
    let who = eyes
        .people()
        .first()
        .map_or(Entity::NONE, |&who| eyes.entity(who));
    let weight = if new.is_some() { 64 } else { 40 };
    let told = pages.told(About::Works, who, &title, weight)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// What is new enough to be news, the latest first.
pub(crate) fn news(almanac: &Almanac, now: u64, clock: u32) -> Option<(Novel, u64)> {
    let since = now.saturating_sub(NEWS * u64::from(clock.max(1)));
    let fresh = almanac.fresh.iter().rev();
    // A place to make things in is more than a thing.
    let news = fresh.filter(|(_, when)| *when > since).copied();
    news.max_by_key(|(new, when)| (matches!(new, Novel::Shop(_)), *when))
}

/// What ails the colony, by how many of it.
pub(crate) fn ails(eyes: &Eyes<'_>, almanac: &Almanac, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let (counts, people) = almanac.ails()?;
    let mut bars: Vec<(String, i64, Option<u32>)> = eyes
        .cast
        .sorrows
        .iter()
        .zip(counts)
        .filter(|(_, count)| **count > 0)
        .map(|(sorrow, &count)| (sorrow.many.clone(), i64::try_from(count).unwrap_or(0), None))
        .collect();
    bars.sort_by_key(|bar| std::cmp::Reverse(bar.1));
    bars.truncate(7);
    let first = bars.first()?;
    let with = [
        ("all", people.to_string()),
        ("count", first.1.to_string()),
        ("what", first.0.clone()),
        ("kinds", bars.len().to_string()),
    ];
    let lines = vec![says.of("ails", &with), says.of("ails_most", &with)];
    let mut pages = Pages::default();
    pages.add(
        Card::Bars {
            title: says.title("ails_title"),
            bars,
        },
        lines,
    );
    let who = eyes
        .people()
        .first()
        .map_or(Entity::NONE, |&who| eyes.entity(who));
    let told = pages.told(About::Ails, who, &says.title("ails_title"), 26)?;
    Some(Insight {
        studio: false,
        ..told
    })
}

/// How the colony is governed (D-556): its laws and who holds its offices; and
/// for each of those, who would be chosen were it voted today, and by whom.
pub(crate) fn govern(eyes: &Eyes<'_>, almanac: &Almanac, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let govern = report.govern.as_ref()?;
    let people = eyes.cast.people.as_ref()?;
    let says = Says { report, lot };
    let one_of = |component: &str, field: &str| {
        let (slot, _) = column(eyes.world, component, field).into_iter().next()?;
        Some((slot, word(eyes.world, component, slot, field)?))
    };
    let offices: Vec<(String, Option<Entity>)> = govern
        .offices
        .iter()
        .filter_map(|(name, component, field)| {
            let (slot, _) = one_of(component, field)?;
            Some((name.clone(), named(eyes.world, component, slot, field)))
        })
        .collect();
    let before = almanac.laws_before();
    let laws: Vec<(String, i64, i64)> = laws(eyes)
        .into_iter()
        .enumerate()
        .map(|(at, value)| {
            let was = before
                .and_then(|laws| laws.get(at))
                .copied()
                .unwrap_or(value);
            (govern.laws[at].0.clone(), value, value - was)
        })
        .collect();
    let shown = |at: usize, value: i64| {
        let (_, _, _, thousandths) = &govern.laws[at];
        if *thousandths {
            format!("{}%", value / 10)
        } else {
            value.to_string()
        }
    };
    // When they vote next: each so many ticks, from the first.
    let (term, now) = (u64::from(govern.term.max(1)), eyes.world.tick());
    let left = (term - now % term) / u64::from(eyes.cast.clock.max(1));
    let minutes = left.div_ceil(60).max(1);
    let holds = |at: usize| offices.get(at).and_then(|office| office.1);
    let called = |who: Option<Entity>| who.map_or_else(|| say("nobody"), |it| eyes.called(it.slot));
    let mut with = vec![
        ("minutes", minutes.to_string()),
        (
            "term",
            (term / u64::from(eyes.cast.clock.max(1)) / 60).to_string(),
        ),
        ("all", eyes.people().len().to_string()),
    ];
    // The heaviest of its laws, and the one that changed the most.
    let heavy = (0..laws.len()).filter(|&at| govern.laws[at].3);
    let heavy = heavy.max_by_key(|&at| laws[at].1)?;
    let turned = (0..laws.len()).filter(|&at| laws[at].2 != 0);
    let turned = turned.max_by_key(|&at| laws[at].2.abs());
    with.extend([
        ("law", laws[heavy].0.clone()),
        ("rate", shown(heavy, laws[heavy].1)),
    ]);
    if let Some(at) = turned {
        with.extend([
            ("turned", laws[at].0.clone()),
            ("from", shown(at, laws[at].1 - laws[at].2)),
            ("to", shown(at, laws[at].1)),
        ]);
    }
    let holders: Vec<String> = (0..offices.len())
        .map(|at| {
            let with = [("who", &*called(holds(at))), ("office", &offices[at].0)];
            fill("{who} is {office}", &with)
        })
        .collect();
    with.push(("offices", joined(&holders)));
    let changed = turned.map(|at| {
        let key = if laws[at].2 > 0 {
            "laws_up"
        } else {
            "laws_down"
        };
        says.of(key, &with)
    });
    let mut pages = Pages::default();
    pages.add(
        Card::Laws {
            title: says.title("laws_title"),
            offices: (0..offices.len())
                .filter_map(|at| {
                    let who = holds(at)?;
                    Some((offices[at].0.clone(), who.slot, eyes.called(who.slot)))
                })
                .collect(),
            laws: laws
                .iter()
                .enumerate()
                .map(|(at, (name, value, change))| (name.clone(), shown(at, *value), *change))
                .collect(),
        },
        vec![
            says.of("laws", &with),
            says.of("laws_heavy", &with),
            changed.flatten(),
        ],
    );
    // A poll for each office: each for whom it likes best, but itself.
    let grown = |slot: &u32| !govern.young.iter().any(|it| eyes.has(it, *slot));
    let voters: Vec<u32> = eyes.people().into_iter().filter(grown).collect();
    let (component, from, to, warmth) = &people.ties;
    let mut warm: BTreeMap<(u32, u32), i32> = BTreeMap::new();
    for (row, warmth) in column(eyes.world, component, warmth) {
        let get = |field: &str| word(eyes.world, component, row, field);
        let pair = get(from).zip(get(to));
        warm.extend(pair.map(|pair| (pair, warmth.cast_signed())));
    }
    let mut taken: Vec<u32> = Vec::new();
    for (at, (office, _)) in offices.iter().enumerate() {
        let may: Vec<u32> = voters
            .iter()
            .copied()
            .filter(|it| !taken.contains(it))
            .collect();
        let mut runs: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &voter in &voters {
            let liked = may.iter().filter(|&&other| other != voter);
            let liked = liked.filter_map(|&other| Some((*warm.get(&(voter, other))?, other)));
            let choice = liked.max_by_key(|&(warm, other)| (warm, std::cmp::Reverse(other)));
            if let Some((_, other)) = choice {
                runs.entry(other).or_default().push(voter);
            }
        }
        let holder = holds(at).map(|it| it.slot);
        let mut runs: Vec<(u32, String, Vec<u32>)> = runs
            .into_iter()
            .map(|(who, voters)| (who, eyes.called(who), voters))
            .collect();
        // The one that holds it wins of equals.
        runs.sort_by_key(|run| (std::cmp::Reverse(run.2.len()), Some(run.0) != holder, run.0));
        let Some(first) = runs.first().cloned() else {
            continue;
        };
        taken.push(first.0);
        let for_it: Vec<String> = first.2.iter().take(3).map(|&it| eyes.called(it)).collect();
        let second = runs.get(1);
        let mut with = with.clone();
        with.extend([
            ("office", office.clone()),
            ("holder", called(holds(at))),
            ("leads", first.1.clone()),
            ("votes", first.2.len().to_string()),
            ("friends", joined(&for_it)),
            ("second", second.map_or(String::new(), |run| run.1.clone())),
            (
                "behind",
                second.map_or(String::new(), |run| run.2.len().to_string()),
            ),
        ]);
        let safe = Some(first.0) == holder;
        let close = second.is_some_and(|run| run.2.len() + 1 >= first.2.len());
        runs.truncate(5);
        pages.add(
            Card::Vote {
                title: format!("{}: {office}", says.title("vote_title")),
                runs,
                holder,
            },
            vec![
                says.of("vote", &with),
                says.of(if safe { "vote_safe" } else { "vote_falls" }, &with),
                says.of("vote_friends", &with),
                close.then(|| says.of("vote_close", &with)).flatten(),
            ],
        );
    }
    let who = holds(0).or_else(|| holds(1));
    let who = who.unwrap_or_else(|| {
        eyes.people()
            .first()
            .map_or(Entity::NONE, |&it| eyes.entity(it))
    });
    let told = pages.told(About::Polity, who, &says.title("laws_title"), 44)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// The colony's laws as they are, one after another.
pub(crate) fn laws(eyes: &Eyes<'_>) -> Vec<i64> {
    let govern = eyes.cast.report.as_ref().and_then(|it| it.govern.as_ref());
    let laws = govern.map_or(&[][..], |govern| &govern.laws[..]);
    let first = |component: &str, field: &str| {
        let all = column(eyes.world, component, field);
        all.first().map_or(0, |it| i64::from(it.1))
    };
    laws.iter()
        .map(|(_, component, field, _)| first(component, field))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_are_told_in_words_the_more_the_more() {
        // D-575.
        let distinct = |of: fn(u32) -> String| {
            let mut all: Vec<String> = (0..=100).map(of).collect();
            assert!(all.iter().all(|it| !it.contains(char::is_numeric)));
            all.dedup();
            let several = all.iter().collect::<BTreeSet<_>>().len();
            assert_eq!(all.len(), several, "none comes back");
            all.len()
        };
        assert_eq!((distinct(much), distinct(along)), (7, 6));
        assert_eq!(
            (much(50), along(90)),
            ("about half".into(), "nearly done".into())
        );
    }
}
