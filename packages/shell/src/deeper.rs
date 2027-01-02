//! What the channel looks deeper into (D-563): one thing out of a picture, one
//! dwarf out of a graph, a fight once it is over, what one owns and whether that
//! is much, why it does what it does; a walk through the colony; and the game's
//! own works. All of it is read from the world as it is, nothing made up.

use crate::brawl::{Brawl, Member};
use crate::broadcast::Eyes;
use crate::card::{Card, Look};
use crate::insight::{About, Almanac, Insight, joined, said};
use crate::report::{Pages, Says, many, one};
use crate::sheet::{column, heat_tiles, named, word};
use crate::zones::SURFACE;
use antwika_domain::entity::Entity;
use antwika_render_wgpu::appearance::{Deeper, Fights, Figure, Rows, Stop, Tone};
use antwika_render_wgpu::tongue::say;
use std::collections::{BTreeMap, BTreeSet};

/// For how many seconds of play a fight that is over is news.
const FOUGHT: u64 = 240;
/// How many rows a picture of what one owns has, and how many stops a tour has
/// at the least and the most.
const OWNS: usize = 6;
/// How many wounds of a fight are listed, and how well a part is, in hundredths, that
/// stops one.
const WOUNDS: usize = 6;
const BAD: u32 = 50;
/// How far off it looks for a tile that is seen.
const LOOKS: i32 = 24;
const STOPS: (usize, usize) = (3, 5);
/// How near each other what a tour stops at must be, in tiles.
const TOGETHER: f32 = 7.0;

/// Something there is to know: the key of its words, what it counts, what the
/// words name, and how much it is.
type Fact<'a> = (&'a str, &'a str, Vec<(&'a str, String)>, i64);

/// What a map has on each tile.
type Tiles = BTreeMap<(i32, i32), i64>;

/// A stop of a tour: what it is, what is said there, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopover {
    pub title: String,
    pub line: String,
    pub at: (f32, f32),
    pub level: i32,
    /// The map laid over it meanwhile, by its place among them.
    pub heat: Option<usize>,
}

impl Eyes<'_> {
    pub(crate) fn deeper(&self) -> Option<&Deeper> {
        self.cast.deeper.as_ref()
    }

    /// The words a sheet has for the values of `field` of `component`.
    pub(crate) fn labels(&self, component: &str, field: &str) -> &[String] {
        let sheets = self.inspect.sheets.iter().flat_map(|sheet| &sheet.sections);
        let all = self.inspect.sections.iter().chain(sheets);
        let rows = all.flat_map(|section| match &section.rows {
            Rows::Fields(rows) => &rows[..],
            _ => &[],
        });
        let fields = rows.filter(|row| row.component == component);
        let mut fields = fields.flat_map(|row| &row.fields);
        fields
            .find(|it| it.field == field && !it.values.is_empty())
            .map_or(&[], |it| &it.values)
    }

    /// The levels anybody is on or makes things on: no other is known to be
    /// there, whatever the earth has in it.
    fn lived(&self) -> BTreeSet<i32> {
        let people = self.people().into_iter().map(|who| self.entity(who));
        let shops = self.report().into_iter().flat_map(|report| {
            let shops = column(self.world, &report.shop.0, &report.shop.1);
            shops.into_iter().map(|(slot, _)| self.entity(slot))
        });
        let on = people.chain(shops).filter_map(|it| self.find(it));
        on.map(|(_, (_, level))| level).collect()
    }

    /// What one of each kind is worth; one that says not, a coin, is worth itself.
    fn worths(&self) -> BTreeMap<u32, i64> {
        let read = self.deeper().zip(self.inspect.kinds.as_ref());
        let read = read.into_iter().flat_map(|(deeper, kinds)| {
            let (component, coins) = &deeper.worth;
            let of = column(self.world, &kinds.kind, &kinds.number).into_iter();
            of.filter_map(move |(slot, number)| {
                let worth = word(self.world, component, slot, coins)?;
                Some((number, i64::from(worth)))
            })
        });
        read.collect()
    }

    /// What each owns, by kind: what has its name on it, or is kept in what has,
    /// or is on it and nobody else's.
    fn owned(&self) -> BTreeMap<u32, BTreeMap<u32, i64>> {
        let mut owned: BTreeMap<u32, BTreeMap<u32, i64>> = BTreeMap::new();
        let links = &self.inspect.links;
        let read = |component: &str, field: &str| -> BTreeMap<u32, u32> {
            column(self.world, component, field).into_iter().collect()
        };
        let hows = read(&links.component, &links.how);
        let tos = read(&links.component, &links.to);
        let owner = self.deeper().map(|deeper| &deeper.owner);
        let owners = owner.map_or_else(BTreeMap::new, |(owner, by)| read(owner, by));
        let people: BTreeSet<u32> = self.people().into_iter().collect();
        for (slot, kind, count) in self.things() {
            let mut at = slot;
            // A coin in a purse in a hand on an arm on a chest on a dwarf.
            for _ in 0..12 {
                let whose = owners.get(&at).or(Some(&at));
                let whose = whose.filter(|whose| people.contains(whose));
                if let Some(whose) = whose {
                    let had = owned.entry(*whose).or_default();
                    *had.entry(kind).or_default() += count;
                    break;
                }
                match tos.get(&at) {
                    Some(&to) if hows.get(&at) != Some(&0) && to != at => at = to,
                    _ => break,
                }
            }
        }
        owned
    }

    /// The rooms each owns, by what they are worth.
    fn rooms(&self) -> BTreeMap<u32, Vec<i64>> {
        let mut rooms: BTreeMap<u32, Vec<i64>> = BTreeMap::new();
        let read = self.deeper().into_iter().flat_map(|deeper| {
            let (component, door, worth) = &deeper.room;
            let (owner, by) = &deeper.owner;
            let rows = column(self.world, component, worth).into_iter();
            rows.filter_map(move |(row, worth)| {
                let door = named(self.world, component, row, door)?;
                Some((named(self.world, owner, door.slot, by)?, worth))
            })
        });
        read.for_each(|(whose, worth)| {
            rooms.entry(whose.slot).or_default().push(i64::from(worth));
        });
        rooms
    }

    /// What each of the people is worth in all, the richest first.
    pub(crate) fn fortunes(&self) -> Vec<(u32, i64)> {
        let (worths, owned, rooms) = (self.worths(), self.owned(), self.rooms());
        let of = |who: u32| {
            let things = owned.get(&who).into_iter().flatten();
            let things = things.map(|(kind, count)| worths.get(kind).unwrap_or(&1) * count);
            let rooms = rooms.get(&who).into_iter().flatten();
            things.chain(rooms.copied()).sum::<i64>()
        };
        let mut all: Vec<(u32, i64)> = self.people().iter().map(|&who| (who, of(who))).collect();
        all.sort_by_key(|&(who, worth)| (std::cmp::Reverse(worth), who));
        all
    }

    /// The deal `buyer` is making, if it is at one: with whom, what it gets, and
    /// what it gives for it, coins or a thing (D-575).
    pub(crate) fn deal(&self, buyer: u32) -> Option<Bargain> {
        let deal = self.deeper()?.deal.as_ref()?;
        let (of, field, is) = &deal.when;
        (word(self.world, of, buyer, field)? == *is).then_some(())?;
        let ware = named(self.world, of, buyer, &deal.ware)?.slot;
        let seller = self.bearer(ware).filter(|&seller| seller != buyer)?;
        let things = self.things();
        let thing = |slot: u32| {
            let (_, kind, count) = things.iter().find(|it| it.0 == slot)?;
            let name = if *count == 1 {
                one(&self.kind(*kind))
            } else {
                many(*count, &self.kind(*kind))
            };
            Some((Look::Kind(*kind), name))
        };
        let (errand, step, on, item) = &deal.goods;
        let goods = (word(self.world, errand, buyer, step) == Some(*on))
            .then(|| named(self.world, errand, buyer, item))
            .flatten();
        let price = i64::from(word(self.world, of, buyer, &deal.price)?);
        let coins = (price > 0).then(|| (Look::Kind(deal.coin), many(price, "coin")));
        Some(Bargain {
            seller,
            ware: thing(ware)?,
            pays: goods.and_then(|goods| thing(goods.slot)).or(coins)?,
        })
    }

    /// The deal `event` is the note of, if it is of one (D-575).
    pub(crate) fn traded(&self, event: &crate::Event) -> Option<Bargain> {
        let deal = self.deeper()?.deal.as_ref()?;
        (self.story(event)?.what == deal.note).then_some(())?;
        let amount = u32::try_from(event.amount).ok()?;
        let (kind, price) = (amount / 1000, i64::from(amount % 1000));
        let ware = (Look::Kind(kind), one(&self.kind(kind)));
        let pays = if price > 0 {
            (Look::Kind(deal.coin), many(price, "coin"))
        } else {
            (Look::One(event.who.slot), say("goods of its own"))
        };
        Some(Bargain {
            seller: event.other.slot,
            ware,
            pays,
        })
    }

    /// Which of the people has the thing `slot` on it.
    fn bearer(&self, slot: u32) -> Option<u32> {
        let links = &self.inspect.links;
        let people: BTreeSet<u32> = self.people().into_iter().collect();
        let holder = |at: &u32| {
            let how = word(self.world, &links.component, *at, &links.how)?;
            let to = || word(self.world, &links.component, *at, &links.to);
            (how != 0).then(to)?
        };
        let mut held = std::iter::successors(Some(slot), holder).take(12);
        held.find(|at| people.contains(at))
    }

    /// What `builder` is building, while it is at it (D-575).
    pub(crate) fn site(&self, builder: u32) -> Option<Built> {
        let sites = self.deeper()?.sites.as_ref()?;
        let (of, field, is) = &sites.when;
        (word(self.world, of, builder, field)? == *is).then_some(())?;
        let (job, on, progress, needs) = &sites.job;
        let get = |field: &str| word(self.world, job, builder, field);
        let site = named(self.world, job, builder, on)?;
        let needs = get(needs).filter(|&needs| needs > 0)?;
        let (mark, kind, what) = &sites.mark;
        let kind = word(self.world, mark, site.slot, kind)?;
        let shop = (kind == sites.shop).then(|| word(self.world, mark, site.slot, what));
        let shop = shop.flatten();
        let name = match shop {
            Some(shop) => self.shop_name(shop),
            None => sites.names.iter().find(|it| it.0 == kind)?.1.clone(),
        };
        let (at, level) = self.find(site)?.1;
        Some(Built {
            name,
            look: shop.map(Look::Shop),
            done: (get(progress)? as f32 / needs as f32).min(1.0),
            at,
            level,
        })
    }

    /// All that is being built, each once: by the one that is the farthest.
    pub(crate) fn sites(&self) -> Vec<Built> {
        let built = self.people().into_iter().filter_map(|who| self.site(who));
        let mut all: BTreeMap<(i32, i32, i32), Built> = BTreeMap::new();
        for built in built {
            let at = (built.level, built.at.0 as i32, built.at.1 as i32);
            let done = built.done;
            let known = all.entry(at).or_insert(built);
            known.done = known.done.max(done);
        }
        all.into_values().collect()
    }

    /// The tile that is seen the nearest to `at` on `level`, of `tiles`, or of
    /// all there are: under the fog there is nothing to look at (D-575).
    fn seen(&self, at: (f32, f32), level: i32, tiles: Option<&[(i32, i32)]>) -> Option<(f32, f32)> {
        let far = |tile: &(i32, i32)| (tile.0 as f32 - at.0).hypot(tile.1 as f32 - at.1);
        let (x, y) = (at.0.round() as i32, at.1.round() as i32);
        let round = || {
            let across = -LOOKS..=LOOKS;
            across.flat_map(|dx| (-LOOKS..=LOOKS).map(move |dy| (x + dx, y + dy)))
        };
        let of: Vec<(i32, i32)> = tiles.map_or_else(|| round().collect(), <[_]>::to_vec);
        let known = of.into_iter().filter(|&tile| self.known(tile, level));
        let nearest = known.min_by(|a, b| far(a).total_cmp(&far(b)))?;
        Some((nearest.0 as f32, nearest.1 as f32))
    }

    /// What a thing of `kind` is good for, by what its kind has: `{shop}`
    /// standing for where it is a tool.
    pub(crate) fn purpose(&self, kind: u32) -> Option<String> {
        let kinds = self.inspect.kinds.as_ref()?;
        let numbers = column(self.world, &kinds.kind, &kinds.number);
        let (slot, _) = numbers.into_iter().find(|&(_, number)| number == kind)?;
        let purposes = &self.deeper()?.purposes;
        let mut fits = purposes.iter().filter(|(of, _)| self.has(of, slot));
        fits.find_map(|(of, say)| {
            if !say.contains("{shop}") {
                return Some(say.clone());
            }
            let shop = word(self.world, of, slot, "workshop")?;
            Some(say.replace("{shop}", &self.shop_name(shop)))
        })
    }

    /// One thing out of a picture, larger, and all there is to say of its kind.
    pub(crate) fn thing(&self, title: String, kind: u32) -> Card {
        let recipes = self.recipes();
        let stock = self.stock().get(&kind).copied().unwrap_or(0);
        let worth = self.worths().get(&kind).copied().unwrap_or(1);
        let made = recipes.iter().find(|recipe| recipe.makes(kind));
        let mut facts = vec![
            (say("there are"), stock.to_string()),
            (say("worth, each"), many(worth, "coin")),
            (say("worth, in all"), many(worth * stock, "coin")),
        ];
        facts.extend(made.map(|recipe| (say("made at"), self.shop_name(recipe.at))));
        let goes = self.use_of(&recipes, kind);
        facts.extend(goes.map(|it| (say("goes into"), one(&self.kind(it)))));
        facts.extend(self.purpose(kind).map(|it| (say("good for"), it)));
        Card::Focus {
            title,
            look: Look::Kind(kind),
            name: self.kind(kind),
            facts,
        }
    }

    /// One dwarf out of a graph, larger, and who it is.
    pub(crate) fn person(&self, title: String, who: u32) -> Card {
        let entity = self.entity(who);
        let fact = |label: &str, key: &str| Some((say(label), self.fact(key, entity)?));
        let fortunes = self.fortunes();
        let worth = fortunes.iter().find(|it| it.0 == who).map_or(0, |it| it.1);
        let facts = [
            self.does(who).map(|does| (say("works as"), does)),
            fact("years", "years"),
            fact("jobs done", "jobs"),
            self.fares(who)
                .map(|fares| (say("mood"), fares.to_string())),
            Some((say("is worth"), many(worth, "coin"))),
            fact("dear friend", "friend"),
            fact("cannot stand", "foe"),
        ];
        Card::Focus {
            title,
            look: Look::One(who),
            name: self.called(who),
            facts: facts.into_iter().flatten().collect(),
        }
    }
}

/// A deal between two: the one who sells, what it gives, and what it gets.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bargain {
    pub(crate) seller: u32,
    pub(crate) ware: (Look, String),
    pub(crate) pays: (Look, String),
}

impl Bargain {
    /// The picture of it, `buyer` the one who pays.
    pub(crate) fn card(self, eyes: &Eyes<'_>, buyer: u32) -> Card {
        let says = eyes.report().map(|report| Says { report, lot: 0 });
        Card::Deal {
            title: says.map_or(String::new(), |says| says.title("deal_title")),
            pair: [buyer, self.seller].map(|who| (who, eyes.called(who))),
            gives: [self.pays, self.ware],
        }
    }
}

/// Something being built: what, how it will look, how far it is, and where.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Built {
    pub(crate) name: String,
    pub(crate) look: Option<Look>,
    pub(crate) done: f32,
    pub(crate) at: (f32, f32),
    pub(crate) level: i32,
}

/// A page more of `pages`: a closer look at `kind`.
pub(crate) fn closer(eyes: &Eyes<'_>, says: &Says<'_>, pages: &mut Pages, kind: u32) {
    let purpose = eyes.purpose(kind);
    let with = [
        ("thing", eyes.kind(kind)),
        ("one", one(&eyes.kind(kind))),
        ("purpose", purpose.clone().unwrap_or_default()),
    ];
    let good = purpose.and_then(|_| says.of("closer_for", &with));
    let lines = vec![says.of("closer", &with), good];
    pages.add(eyes.thing(says.title("closer_title"), kind), lines);
}

/// `insight` with a closer look at `who`, whom its picture is of among others.
pub(crate) fn whose(eyes: &Eyes<'_>, mut insight: Insight, who: u32, lot: usize) -> Insight {
    let Some(report) = eyes.report().filter(|_| eyes.deeper().is_some()) else {
        return insight;
    };
    let says = Says { report, lot };
    let card = eyes.person(says.title("closer_title"), who);
    insight.more.push((insight.lines.len(), card));
    let line = says.of("closer_one", &[("who", eyes.called(who))]);
    insight.lines.push(line.unwrap_or_default());
    insight.lines.extend(eyes.why(eyes.entity(who), lot));
    insight
}

/// What `who` owns, what it is worth, and whether that is much.
pub(crate) fn estate(eyes: &Eyes<'_>, who: Entity, lot: usize) -> Option<Insight> {
    eyes.deeper()?;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let (worths, fortunes) = (eyes.worths(), eyes.fortunes());
    let rank = fortunes.iter().position(|it| it.0 == who.slot)?;
    let total = fortunes[rank].1;
    let owned = eyes.owned().remove(&who.slot).unwrap_or_default();
    let rooms = eyes.rooms().remove(&who.slot).unwrap_or_default();
    let mut things: Vec<(u32, i64, i64)> = owned
        .iter()
        .map(|(&kind, &count)| (kind, count, worths.get(&kind).unwrap_or(&1) * count))
        .collect();
    things.sort_by_key(|it| (std::cmp::Reverse(it.2), it.0));
    let roomy = rooms.iter().sum::<i64>();
    let mut rows = Vec::new();
    if !rooms.is_empty() {
        let many = many(i64::try_from(rooms.len()).unwrap_or(0), "room");
        rows.push((None, many, roomy));
    }
    let shown = OWNS - rows.len();
    rows.extend(things.iter().take(shown).map(|&(kind, count, worth)| {
        let name = many(count, &eyes.kind(kind));
        (Some(Look::Kind(kind)), name, worth)
    }));
    let all = fortunes.len();
    // The upper quarter and the lower.
    let standing = match (rank * 4 / all.max(1), total) {
        (_, 0) | (3.., _) => "poor",
        (0, _) => "rich",
        _ => "middling",
    };
    let called = |at: usize| {
        fortunes
            .get(at)
            .map_or(String::new(), |it| eyes.called(it.0))
    };
    let best = things.first().filter(|it| it.2 > 0);
    let with = [
        ("who", eyes.called(who.slot)),
        ("total", many(total, "coin")),
        ("things", owned.values().sum::<i64>().to_string()),
        (
            "rooms",
            many(i64::try_from(rooms.len()).unwrap_or(0), "room"),
        ),
        ("roomy", many(roomy, "coin")),
        (
            "best",
            best.map_or(String::new(), |it| one(&eyes.kind(it.0))),
        ),
        ("dear", many(best.map_or(0, |it| it.2), "coin")),
        ("rank", (rank + 1).to_string()),
        ("all", all.to_string()),
        ("richest", called(0)),
        ("poorest", called(all.saturating_sub(1))),
    ];
    let title = says.of("estate_title", &with)?;
    let mut pages = Pages::default();
    let when = |holds: bool, key: &str| holds.then(|| says.of(key, &with)).flatten();
    pages.add(
        Card::Estate {
            who: who.slot,
            title: title.clone(),
            standing: says.of(&format!("standing_{standing}"), &with)?,
            rank: (rank, all),
            total,
            rows,
        },
        vec![
            says.of("estate", &with),
            when(!rooms.is_empty(), "estate_rooms"),
            when(rooms.is_empty(), "estate_roomless"),
            says.of(&format!("estate_{standing}"), &with),
        ],
    );
    if let Some(&(kind, ..)) = best {
        let good = eyes.purpose(kind);
        let mut with = with.to_vec();
        with.push(("purpose", good.clone().unwrap_or_default()));
        let lines = vec![
            says.of("estate_best", &with),
            good.and_then(|_| says.of("closer_for", &with)),
        ];
        pages.add(eyes.thing(says.title("closer_title"), kind), lines);
    }
    let told = pages.told(About::Estate, who, &title, 27)?;
    Some(Insight {
        studio: false,
        ..told
    })
}

/// One side of a fight that is over (D-584): all of them, the one that struck home the
/// most first; by name; their blows, and the harm in them.
struct Band {
    all: Vec<u32>,
    names: String,
    struck: i64,
    harm: i64,
}

fn band(eyes: &Eyes<'_>, fights: &Fights, mut all: Vec<u32>) -> Option<Band> {
    let get = |slot: u32, field: &str| {
        i64::from(word(eyes.world, &fights.component, slot, field).unwrap_or(0))
    };
    let sum = |field: &str| all.iter().map(|&slot| get(slot, field)).sum();
    let (struck, harm) = (sum(&fights.struck), sum(&fights.harm));
    all.sort_by_key(|&slot| (-get(slot, &fights.struck), slot));
    (!all.is_empty()).then(|| Band {
        names: few(eyes, &all),
        struck,
        harm,
        all,
    })
}

/// Those in `slots` by name, or, of many, the first and how many more.
pub(crate) fn few(eyes: &Eyes<'_>, slots: &[u32]) -> String {
    let named =
        |slots: &[u32]| -> Vec<String> { slots.iter().map(|&it| eyes.called(it)).collect() };
    if slots.len() <= 3 {
        return joined(&named(slots));
    }
    let mut names = named(&slots[..2]);
    let says = eyes.report().map(|report| Says { report, lot: 0 });
    let many = [("many", (slots.len() - 2).to_string())];
    names.extend(says.and_then(|says| says.of("few_more", &many)));
    joined(&names)
}

/// What a fight that is over came to (D-687), a page for each thing there is to it: who
/// was in it, by sides, who began it, over what, and who came into it after; their
/// blows; the worst wounds; and how it ended, who was lost or maimed, and who stood by.
/// `kept` are the fights as they were seen while they went on.
#[allow(clippy::too_many_lines)]
pub(crate) fn fight(eyes: &Eyes<'_>, kept: &[Brawl], lot: usize) -> Option<Insight> {
    let fights = &eyes.deeper()?.fights;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let of = fights.component.as_str();
    let clock = u64::from(eyes.cast.clock.max(1));
    let since = eyes.world.tick().saturating_sub(FOUGHT * clock);
    let cause = |slot: u32| {
        let over = word(eyes.world, of, slot, &fights.over)?;
        fights.causes.iter().find(|it| it.0 == over)
    };
    let ended = column(eyes.world, of, &fights.ended).into_iter();
    let ended = ended.filter(|&(_, when)| when > 0 && u64::from(when) >= since);
    let ended = ended.filter(|&(slot, _)| cause(slot).is_some());
    let (row, end) = ended.max_by_key(|&(row, when)| (when, row))?;
    let number = word(eyes.world, of, row, &fights.fight)?;
    // As it is now, with what was seen of it before.
    let mut all = kept.to_vec();
    eyes.brawls(&mut all);
    let it = all.into_iter().find(|it| it.fight == number)?;
    // All who were in it, by their sides.
    let mut sides: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for member in &it.members {
        sides.entry(member.side).or_default().push(member.who.slot);
    }
    let bands = sides.into_values();
    let mut bands = bands.filter_map(|side| band(eyes, fights, side));
    let bands = [bands.next()?, bands.next()?];
    let struck = [bands[0].struck, bands[1].struck];
    let harm = [bands[0].harm, bands[1].harm];
    let many = bands[0].all.len() + bands[1].all.len();
    // Who began it, as it was noted down; else the first of the first side.
    let notes = eyes.events(it.began, it.began + 1).into_iter();
    let mut notes = notes.filter(|event| it.members.iter().any(|member| member.who == event.who));
    let began = notes.find(|event| eyes.story(event).is_some_and(|it| it.report == "fight"));
    let first = |side: &Band| eyes.entity(side.all[0]);
    let (starter, target) = began.map_or((first(&bands[0]), first(&bands[1])), |event| {
        (event.who, event.other)
    });
    let late: Vec<&Member> = it.late(clock * 2).collect();
    let after = late.iter().map(|it| it.since).min().unwrap_or(it.began);
    let joined_: Vec<u32> = late.iter().map(|it| it.who.slot).collect();
    // The worst wounds it left, the worst first.
    let wounds = it.members.iter().flat_map(|member| {
        let all = member.wounds(eyes).into_iter();
        all.map(|(part, well, what)| (well, member.who.slot, part, what))
    });
    let mut wounds: Vec<(u32, u32, String, String)> = wounds.collect();
    wounds.sort();
    let gone = it.members.iter().filter(|it| !eyes.is_one(it.who.slot));
    let dead: Vec<u32> = gone.map(|it| it.who.slot).collect();
    let lost = it.members.iter().filter_map(|member| {
        let lost = member.lost(eyes);
        let with = [
            ("who", eyes.called(member.who.slot)),
            ("what", joined(&lost)),
        ];
        says.of("fight_lost_one", &with)
            .filter(|_| !lost.is_empty())
    });
    let lost: Vec<String> = lost.collect();
    let worst = wounds.first();
    let won = usize::from(harm[1] > harm[0]);
    let best = bands.iter().flat_map(|band| &band.all);
    let blows = |slot: u32| word(eyes.world, of, slot, &fights.struck).unwrap_or(0);
    let best = best.map(|&slot| (blows(slot), std::cmp::Reverse(slot)));
    let best = best.max()?;
    // By what they did there: those who watched, and those who did more.
    let does = fights.by.as_ref().map_or(&[][..], |by| &by.3[..]);
    let stood = (1..does.len()).map(|nth| {
        let did = it.by.iter().filter(|by| *by.1 as usize == nth);
        // Not one that then went into it.
        let did = did.filter(|by| !it.members.iter().any(|member| member.who == *by.0));
        let did = did.filter(|by| eyes.is_one(by.0.slot));
        (nth, did.map(|by| by.0.slot).collect::<Vec<u32>>())
    });
    let stood: Vec<(usize, Vec<u32>)> = stood.filter(|it| !it.1.is_empty()).collect();
    let by: Vec<u32> = stood.iter().flat_map(|it| it.1.clone()).collect();
    // What who began it meant by it, and who got out of it how (D-655).
    let meant = fights.meant.as_ref().and_then(|(field, words)| {
        let meant = word(eyes.world, of, starter.slot, field)?;
        words.get(usize::try_from(meant).ok()?).cloned()
    });
    let ways = fights.ways.iter().flat_map(|(field, ways)| {
        ways.iter().map(|(number, how)| {
            let all = it.members.iter().map(|member| member.who.slot);
            let all = all.filter(|&slot| word(eyes.world, of, slot, field) == Some(*number));
            (how.clone(), all.collect::<Vec<u32>>())
        })
    });
    let out: Vec<(String, Vec<u32>)> = ways.filter(|it| !it.1.is_empty()).collect();
    let (how, whom) = out.last().cloned().unwrap_or_default();
    let in_seconds = |ticks: u64| (ticks / clock).max(1).to_string();
    let with = [
        ("who", bands[0].names.clone()),
        ("other", bands[1].names.clone()),
        ("starter", eyes.called(starter.slot)),
        ("target", eyes.called(target.slot)),
        ("cause", cause(row).map_or(String::new(), |it| it.1.clone())),
        (
            "seconds",
            in_seconds(u64::from(end).saturating_sub(it.began)),
        ),
        ("after", in_seconds(after.saturating_sub(it.began))),
        ("joined", few(eyes, &joined_)),
        ("best", eyes.called(best.1.0)),
        ("most", best.0.to_string()),
        ("winner", bands[won].names.clone()),
        ("loser", bands[1 - won].names.clone()),
        ("dead", few(eyes, &dead)),
        ("lost", joined(&lost)),
        ("hurt", worst.map_or(String::new(), |it| eyes.called(it.1))),
        ("wound", worst.map_or(String::new(), |it| one(&it.3))),
        ("part", worst.map_or(String::new(), |it| it.2.clone())),
        ("watched", few(eyes, &by)),
        ("many", many.to_string()),
        ("meant", meant.unwrap_or_default()),
        ("how", how),
        ("whom", few(eyes, &whom)),
    ];
    let when = |holds: bool, key: &str| holds.then(|| says.of(key, &with)).flatten();
    let crowd = many > 2;
    let who = |band: &Band| -> Vec<(u32, String, bool)> {
        let all = band.all.iter();
        all.map(|&it| (it, eyes.called(it), joined_.contains(&it)))
            .collect()
    };
    let mut pages = Pages::default();
    if crowd {
        pages.add(
            Card::Sides {
                title: says.title("fight_sides_title"),
                sides: [who(&bands[0]), who(&bands[1])],
            },
            vec![
                says.of("fight", &with),
                when(!late.is_empty(), "fight_joins"),
                when(late.is_empty(), "fight_sides"),
            ],
        );
    }
    let even = harm[0] == harm[1];
    let lines = vec![
        when(!crowd, "fight"),
        eyes.motive(starter, lot),
        when(crowd && best.0 > 1, "fight_best"),
        says.of(if even { "fight_even" } else { "fight_won" }, &with),
    ];
    pages.add(
        Card::Fight {
            title: says.title("fight_title"),
            pair: [0, 1].map(|side: usize| {
                let band = &bands[side];
                let more = band.all.len() - 1;
                let name = eyes.called(band.all[0]);
                let name = if more > 0 {
                    format!("{name} +{more}")
                } else {
                    name
                };
                (band.all[0], name)
            }),
            struck,
            harm,
            labels: [says.title("fight_blows"), says.title("fight_harm")],
        },
        lines,
    );
    let rows = wounds.iter().take(WOUNDS);
    let rows = rows.map(|(_, who, part, what)| (eyes.called(*who), format!("{what}: {part}")));
    pages.add(
        Card::List {
            title: says.title("fight_hurt_title"),
            rows: rows.collect(),
        },
        vec![when(worst.is_some(), "fight_hurt")],
    );
    // A bad wound stops it, as one that will not heal by itself is.
    let hurt = worst.is_some_and(|it| it.0 < BAD);
    let end = match (dead.is_empty(), hurt) {
        (false, _) => "fight_row_end_dead",
        _ if !whom.is_empty() => "fight_row_end_ways",
        (_, true) => "fight_row_end_hurt",
        _ => "fight_row_end_spent",
    };
    let row = |key: &str, told: Option<String>| Some((says.title(key), told?));
    let rows = [
        row("fight_row_end", says.of(end, &with)),
        row("fight_row_long", says.of("fight_row_seconds", &with)),
        row(
            "fight_row_dead",
            (!dead.is_empty()).then(|| few(eyes, &dead)),
        ),
        row("fight_row_lost", (!lost.is_empty()).then(|| joined(&lost))),
    ];
    let out = out.iter().map(|(how, who)| (how.clone(), few(eyes, who)));
    let did = stood
        .iter()
        .map(|(nth, who)| (does[*nth].clone(), few(eyes, who)));
    pages.add(
        Card::List {
            title: says.title("fight_end_title"),
            rows: rows.into_iter().flatten().chain(out).chain(did).collect(),
        },
        vec![
            when(!dead.is_empty(), "fight_dead"),
            when(dead.is_empty() && !whom.is_empty(), "fight_ways"),
            when(
                dead.is_empty() && whom.is_empty(),
                if hurt { "fight_stopped" } else { "fight_spent" },
            ),
            when(!lost.is_empty(), "fight_lost"),
            when(!by.is_empty(), "fight_by"),
            when(by.is_empty(), "fight_alone"),
        ],
    );
    let told = pages.told(About::Fight, starter, &says.title("fight_title"), 62)?;
    Some(Insight {
        tone: Tone::Tense,
        ..told
    })
}

/// The colony in a few figures (D-685): how many they are and since when, what it has
/// come to, and what has come to it.
pub(crate) fn colony(eyes: &Eyes<'_>, almanac: &Almanac, lot: usize) -> Option<Insight> {
    let report = eyes.report()?;
    let says = Says { report, lot };
    let people = eyes.people();
    let clock = u64::from(eyes.cast.clock.max(1));
    let count = |many: usize| i64::try_from(many).unwrap_or(0);
    let minutes = i64::try_from(eyes.world.tick() / clock / 60).unwrap_or(0);
    let tally = almanac.tally(eyes);
    let of = |name: &str| tally.iter().find(|it| it.0 == name).map_or(0, |it| it.1);
    let learned = count(crate::report::learned(eyes, almanac));
    let deep = eyes.lived().into_iter().max().unwrap_or(0).max(0);
    let mut rows = vec![
        (says.title("colony_people"), count(people.len())),
        (says.title("colony_minutes"), minutes),
    ];
    // In its first minute it is new, and not none old.
    let new = minutes < 1;
    rows.truncate(if new { 1 } else { 2 });
    // Nothing of what there is none of yet, but that nobody died.
    let counted = report.tally.iter().map(|it| (it, of(&it.0)));
    let counted = counted.filter(|(it, many)| *many > 0 || it.0 == "deaths");
    rows.extend(counted.map(|(it, many)| (it.1.clone(), many)));
    let more = [("colony_made", learned), ("colony_levels", i64::from(deep))];
    let more = more.into_iter().filter(|it| it.1 > 0);
    rows.extend(more.map(|(key, many)| (says.title(key), many)));
    let with = [
        ("people", people.len().to_string()),
        ("minutes", minutes.to_string()),
        ("fights", of("fights").to_string()),
        ("deaths", of("deaths").to_string()),
    ];
    let title = says.title("colony_title");
    let mut pages = Pages::default();
    let sum = if of("deaths") > 0 {
        "colony_dead"
    } else {
        "colony_calm"
    };
    pages.add(
        Card::Figures {
            title: title.clone(),
            rows,
        },
        vec![
            says.of(if new { "colony_new" } else { "colony" }, &with),
            says.of(sum, &with),
        ],
    );
    let who = eyes.entity(*people.first()?);
    let told = pages.told(About::Colony, who, &title, 50)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// Why `who` does what it does: what it has weighed, and how much it wanted each.
pub(crate) fn choice(eyes: &Eyes<'_>, who: Entity, lot: usize) -> Option<Insight> {
    let (component, fields) = &eyes.deeper()?.wants;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let rules = eyes.labels(component, &fields.first()?.0);
    let wants = fields.iter().filter_map(|(rule, score)| {
        let rule = word(eyes.world, component, who.slot, rule)?;
        let rule = rules.get(usize::try_from(rule).ok()?)?;
        let score = word(eyes.world, component, who.slot, score)?;
        Some((rule.clone(), i64::from(score.cast_signed())))
    });
    let wants: Vec<(String, i64)> = wants.collect();
    let (first, second) = (wants.first()?, wants.get(1)?);
    let with = [
        ("who", eyes.called(who.slot)),
        ("first", first.0.clone()),
        ("score", eyes.scale("wish", first.1)),
        ("second", second.0.clone()),
        ("rules", rules.len().to_string()),
    ];
    let mut pages = Pages::default();
    pages.add(
        Card::Choice {
            who: who.slot,
            title: says.title("choice_title"),
            wants: wants.clone(),
        },
        vec![
            says.of("choice", &with),
            says.of("choice_over", &with),
            says.of("choice_how", &with),
        ],
    );
    let told = pages.told(About::Choice, who, &says.title("choice_title"), 28)?;
    Some(Insight {
        studio: false,
        ..told
    })
}

/// What there is behind it all: the game's own works, counted.
pub(crate) fn inside(eyes: &Eyes<'_>, lot: usize) -> Option<Insight> {
    let deeper = eyes.deeper()?;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let count = |figure: &Figure| match figure {
        Figure::Things => eyes.world.entities().alive_count(),
        Figure::Components => eyes.world.schemas().len(),
        Figure::Systems => eyes.world.systems().len(),
        Figure::Having(of) => {
            let id = eyes.world.component_id(of);
            let set = id.and_then(|id| eyes.world.set(id));
            set.map_or(0, |set| set.slots().len())
        }
        Figure::Named(component, field) => eyes.labels(component, field).len(),
        Figure::Ticks => usize::try_from(eyes.world.tick()).unwrap_or(0),
    };
    let rows: Vec<(&str, i64)> = deeper
        .figures
        .iter()
        .map(|(figure, name)| (&**name, i64::try_from(count(figure)).unwrap_or(0)))
        .collect();
    let with: Vec<(&str, String)> = rows
        .iter()
        .map(|(name, count)| {
            let key = name.rsplit(' ').next().unwrap_or(name);
            (key, count.to_string())
        })
        .collect();
    let mut pages = Pages::default();
    pages.add(
        Card::Figures {
            title: says.title("inside_title"),
            rows: rows.iter().map(|it| (say(it.0), it.1)).collect(),
        },
        vec![
            says.of("inside", &with),
            says.of("inside_count", &with),
            says.of("inside_how", &with),
        ],
    );
    let who = eyes.people().first().map(|&who| eyes.entity(who))?;
    let told = pages.told(About::Inside, who, &says.title("inside_title"), 36)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// What there is to know of the colony that nobody has asked: a few of the most
/// and the least there are in it.
pub(crate) fn trivia(eyes: &Eyes<'_>, lot: usize) -> Option<Insight> {
    let deeper = eyes.deeper()?;
    let report = eyes.report()?;
    let says = Says { report, lot };
    let clock = u64::from(eyes.cast.clock.max(1));
    let people: Vec<Entity> = eyes.people().iter().map(|&who| eyes.entity(who)).collect();
    // Who has the most of what is said of each.
    let most = |key: &str| {
        let has = people.iter().filter_map(|&who| {
            let much: i64 = eyes.fact(key, who)?.parse().ok()?;
            Some((much, eyes.called(who.slot)))
        });
        has.max()
    };
    let deepest = eyes.lived().into_iter().max();
    let stock = eyes.stock();
    let commonest = stock.iter().max_by_key(|(_, count)| **count);
    let worths = eyes.worths();
    let dearest = stock
        .keys()
        .max_by_key(|kind| worths.get(kind).copied().unwrap_or(1));
    let named = |of: &str| {
        let id = eyes.world.component_id(of);
        let set = id.and_then(|id| eyes.world.set(id));
        set.map_or(0, |set| set.slots().len())
    };
    let (old, done) = (most("years"), most("jobs"));
    let fortune: i64 = eyes.fortunes().iter().map(|it| it.1).sum();
    let minutes = eyes.world.tick() / clock / 60;
    let fights = named(&deeper.fights.component);
    let mut facts: Vec<Fact<'_>> = Vec::new();
    let count = |value: i64| vec![("count", value.to_string())];
    facts.extend(old.map(|(years, who)| {
        let with = vec![("who", who), ("count", years.to_string())];
        ("fact_old", "years, the oldest", with, years)
    }));
    facts.extend(done.map(|(jobs, who)| {
        let with = vec![("who", who), ("count", jobs.to_string())];
        ("fact_jobs", "jobs, by one dwarf", with, jobs)
    }));
    let deep = deepest.filter(|&level| level > 0).map(i64::from);
    facts.extend(deep.map(|level| ("fact_deep", "levels down", count(level), level)));
    facts.extend(commonest.map(|(&kind, &many)| {
        let with = vec![("thing", eyes.kind(kind)), ("count", many.to_string())];
        ("fact_common", "of one thing alone", with, many)
    }));
    facts.extend(dearest.map(|&kind| {
        let worth = worths.get(&kind).copied().unwrap_or(1);
        let coins = many(worth, "coin");
        let with = vec![("one", one(&eyes.kind(kind))), ("count", coins)];
        ("fact_dear", "coins, for one thing", with, worth)
    }));
    let minutes = i64::try_from(minutes).unwrap_or(0);
    facts.push((
        "fact_since",
        "minutes since it began",
        count(minutes),
        minutes,
    ));
    let coins = vec![("count", many(fortune, "coin"))];
    facts.push(("fact_worth", "coins, all they own", coins, fortune));
    let fights = i64::try_from(fights).unwrap_or(0);
    let fought = (fights > 0).then(|| ("fact_fights", "fights of late", count(fights), fights));
    facts.extend(fought);
    // Three of them, others each time.
    let from = lot % facts.len();
    facts.rotate_left(from);
    facts.truncate(3);
    let rows = facts.iter().map(|it| (say(it.1), it.3)).collect();
    let told = facts.iter().map(|(key, _, with, _)| says.of(key, with));
    let lines = [says.of("facts", &[])].into_iter().chain(told).collect();
    let mut pages = Pages::default();
    let title = says.title("facts_title");
    pages.add(
        Card::Figures {
            title: title.clone(),
            rows,
        },
        lines,
    );
    let told = pages.told(About::Trivia, *people.first()?, &title, 38)?;
    Some(Insight {
        tone: Tone::Funny,
        ..told
    })
}

/// One of the maps the game keeps of a level, laid over it, and what it means.
pub(crate) fn map(eyes: &Eyes<'_>, lot: usize) -> Option<Insight> {
    let deeper = eyes.deeper()?;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let (key, lines) = deeper.maps.get(lot.checked_rem(deeper.maps.len())?)?;
    let at = eyes.inspect.heats.iter().position(|it| it.key == *key)?;
    let heat = &eyes.inspect.heats[at];
    // On the level the most of them are on.
    let mut levels: BTreeMap<i32, Vec<Entity>> = BTreeMap::new();
    let people = eyes.people().into_iter().map(|who| eyes.entity(who));
    for (who, (_, (_, level))) in people.filter_map(|who| Some((who, eyes.find(who)?))) {
        levels.entry(level).or_default().push(who);
    }
    // The surface is laid out for nothing (D-623).
    let plan = deeper.districts.as_ref().is_some_and(|it| it.0 == *key);
    levels.retain(|&level, _| !plan || level != SURFACE);
    let (&level, there) = levels.iter().max_by_key(|(_, there)| there.len())?;
    let tiles = heat_tiles(eyes.world, eyes.inspect, heat, level);
    let most = tiles.values().copied().max()?;
    let least = tiles.values().copied().min()?;
    let with = [
        ("level", level.to_string()),
        ("tiles", tiles.len().to_string()),
        ("most", most.to_string()),
    ];
    let mut rows = vec![
        (say("tiles counted"), tiles.len() as i64),
        (say("the most"), most),
    ];
    rows.extend((least < 0).then(|| (say("the least"), least)));
    let mut pages = Pages::default();
    pages.add(
        Card::Figures {
            title: heat.title.clone(),
            rows,
        },
        vec![said(lines, lot, &with), says.of("map_how", &with)],
    );
    let told = pages.told(About::Map, there[0], &says.title("map_title"), 34)?;
    Some(Insight {
        studio: false,
        heat: Some(at),
        ..told
    })
}

/// A word for the game, between two parts.
pub(crate) fn advert(eyes: &Eyes<'_>, lot: usize) -> Option<Insight> {
    let adverts = &eyes.deeper()?.adverts;
    let advert = adverts.get(lot.checked_rem(adverts.len())?)?;
    let people = eyes.people();
    let mut looks: Vec<Look> = people.iter().take(5).map(|&who| Look::One(who)).collect();
    let middle = looks.len() / 2;
    looks.rotate_left(lot.checked_rem(middle.max(1)).unwrap_or(0));
    let mut pages = Pages::default();
    pages.add(
        Card::Advert {
            title: advert.title.clone(),
            big: advert.big.clone(),
            small: advert.small.clone(),
            looks,
        },
        vec![said(&advert.say, lot, &[])],
    );
    let who = people.first().map(|&who| eyes.entity(who))?;
    let told = pages.told(About::Advert, who, &advert.title, 1)?;
    Some(Insight {
        tone: Tone::Grand,
        ..told
    })
}

/// What `who` has just made, `kind`: what it is and what it is good for.
pub(crate) fn made(
    eyes: &Eyes<'_>,
    who: Entity,
    kind: u32,
    takes: &[(u32, u32)],
    lot: usize,
) -> Option<Insight> {
    eyes.deeper()?;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let stock = eyes.stock().get(&kind).copied().unwrap_or(0);
    let took = takes
        .iter()
        .map(|&(kind, count)| many(i64::from(count), &eyes.kind(kind)));
    let took = joined(&took.collect::<Vec<_>>());
    let purpose = eyes.purpose(kind);
    let with = [
        ("who", eyes.called(who.slot)),
        ("one", one(&eyes.kind(kind))),
        ("thing", eyes.kind(kind)),
        ("takes", took.clone()),
        ("stock", stock.to_string()),
        ("purpose", purpose.clone().unwrap_or_default()),
    ];
    let when = |holds: bool, key: &str| holds.then(|| says.of(key, &with)).flatten();
    let mut pages = Pages::default();
    pages.add(
        eyes.thing(says.title("made_title"), kind),
        vec![
            says.of("made", &with),
            when(!took.is_empty(), "made_of"),
            when(purpose.is_some(), "closer_for"),
            when(stock > 1, "made_stock"),
        ],
    );
    let told = pages.told(About::Made, who, &says.title("made_title"), 52)?;
    Some(Insight {
        tone: Tone::Grand,
        studio: false,
        gift: Some(kind),
        ..told
    })
}

/// A walk through the place: where the most of each thing there is a stop for
/// is, from the top down; none, if there is hardly anything to see.
pub(crate) fn tour(eyes: &Eyes<'_>, view: (f32, f32), lot: usize) -> Option<Vec<Stopover>> {
    let lived = eyes.lived();
    let mut stops = stops(
        eyes,
        &eyes.deeper()?.tour,
        &|at| lived.contains(&at.2),
        (view, lot),
    )?;
    // As many as one walks, not always the same.
    while stops.len() > STOPS.1 {
        stops.remove(lot % stops.len());
    }
    (stops.len() >= STOPS.0).then_some(stops)
}

/// A walk from district to district, as the architect has laid them out: each
/// where the most of it is, on whichever level under the surface (D-564, D-623).
pub(crate) fn districts(eyes: &Eyes<'_>, view: (f32, f32), lot: usize) -> Option<Vec<Stopover>> {
    let (key, says) = eyes.deeper()?.districts.as_ref()?;
    let at = eyes.inspect.heats.iter().position(|it| it.key == *key)?;
    let heat = &eyes.inspect.heats[at];
    let maps: Vec<(i32, Tiles)> = eyes
        .lived()
        .into_iter()
        .filter(|&level| level != SURFACE)
        .map(|level| (level, heat_tiles(eyes.world, eyes.inspect, heat, level)))
        .collect();
    let mut walk = Vec::new();
    for ((title, say), kind) in says.iter().zip(1_i64..) {
        // Only what of it is seen (D-575).
        let of = maps.iter().map(|(level, tiles)| {
            let its = tiles.iter().filter(|it| *it.1 == kind);
            let its = its.filter(|it| eyes.known(*it.0, *level));
            (*level, its.map(|it| *it.0).collect::<Vec<_>>())
        });
        let most = of.max_by_key(|(_, tiles)| tiles.len());
        let (level, tiles) = most.unwrap_or_default();
        if tiles.is_empty() {
            continue;
        }
        let many = tiles.len() as f32;
        let sum = tiles.iter().fold((0.0, 0.0), |sum, at| {
            (sum.0 + at.0 as f32, sum.1 + at.1 as f32)
        });
        let middle = (sum.0 / many, sum.1 / many);
        let middle = eyes.seen(middle, level, Some(&tiles)).unwrap_or(middle);
        let with = [
            (
                "count",
                seen_from(middle, view, tiles.iter().copied()).to_string(),
            ),
            ("level", level.to_string()),
        ];
        walk.extend(said(say, lot, &with).map(single).map(|line| Stopover {
            title: title.clone(),
            line,
            at: middle,
            level,
            heat: Some(at),
        }));
    }
    walk.sort_by_key(|stop| stop.level);
    (walk.len() >= STOPS.0).then_some(walk)
}

/// A walk through `place`, just found (D-564): what it is, what is in it, from
/// the top down, and how deep it goes.
pub(crate) fn found(
    eyes: &Eyes<'_>,
    place: Entity,
    view: (f32, f32),
    lot: usize,
) -> Option<Vec<Stopover>> {
    let deeper = eyes.deeper()?;
    let says = Says {
        report: eyes.report()?,
        lot,
    };
    let of = eyes.cast.places.as_str();
    let get = |field: &str| Some(word(eyes.world, of, place.slot, field)?.cast_signed());
    let (x, y, top) = (get("x")?, get("y")?, get("z")?);
    let (rx, ry, high) = (get("rx")?, get("ry")?, get("high")?);
    let within = |at: &(f32, f32, i32)| {
        let share =
            |at: f32, middle: i32, reach: i32| ((at - middle as f32) / reach.max(1) as f32).powi(2);
        (top..top + high).contains(&at.2) && share(at.0, x, rx) + share(at.1, y, ry) <= 1.0
    };
    let with = [
        ("name", eyes.called(place.slot)),
        ("levels", high.to_string()),
        ("wide", (rx * 2).to_string()),
        ("deep", (ry * 2).to_string()),
        ("top", top.to_string()),
        ("bottom", (top + high - 1).to_string()),
    ];
    let middle = (x as f32, y as f32);
    let stop = |key: &str, level: i32| {
        let line = says.of(key, &with)?;
        Some(Stopover {
            title: says.title("found_title"),
            line,
            at: eyes.seen(middle, level, None)?,
            level,
            heat: None,
        })
    };
    let mut walk: Vec<Stopover> = stop("found_in", top).into_iter().collect();
    walk.extend(stops(eyes, &deeper.found, &within, (view, lot))?);
    walk.extend(stop("found_down", top + high - 1).filter(|_| high > 1));
    Some(walk)
}

/// How many of the tiles `all` there are in a view that reaches so far from its
/// `middle`, across and down: what is counted is what is seen, one a tile (D-616).
fn seen_from(middle: (f32, f32), view: (f32, f32), all: impl Iterator<Item = (i32, i32)>) -> usize {
    let off = |at: i32, middle: f32| (at as f32 - middle).abs();
    let all = all.filter(|at| off(at.0, middle.0) <= view.0 && off(at.1, middle.1) <= view.1);
    all.collect::<BTreeSet<_>>().len()
}

/// `line`, with one of a thing not said as of many: `1 beds`.
fn single(line: String) -> String {
    let mut words: Vec<String> = line.split(' ').map(String::from).collect();
    let one = words.iter().position(|word| word == "1");
    let named = one.and_then(|at| {
        let next = words.iter_mut().skip(at + 1).take(2);
        next.into_iter()
            .find(|word| word.trim_end_matches(['!', '.', ',']).ends_with('s'))
    });
    named.into_iter().for_each(|word| {
        let at = word.trim_end_matches(['!', '.', ',']).len() - 1;
        word.remove(at);
    });
    words.join(" ")
}

/// Where the most of what each of `stops` is of are near each other, of those
/// `within`, from the top down.
fn stops(
    eyes: &Eyes<'_>,
    stops: &[Stop],
    within: &dyn Fn(&(f32, f32, i32)) -> bool,
    (view, lot): ((f32, f32), usize),
) -> Option<Vec<Stopover>> {
    let (place, x, y, z) = &eyes.report()?.place;
    let mut walk: Vec<Stopover> = Vec::new();
    for stop in stops {
        let id = eyes.world.component_id(&stop.of);
        let set = id.and_then(|id| eyes.world.set(id));
        let slots = set.map_or(&[][..], |set| set.slots()).iter().copied();
        let fits = slots.filter(|&slot| {
            stop.only
                .as_ref()
                .is_none_or(|(field, is)| word(eyes.world, &stop.of, slot, field) == Some(*is))
        });
        // What moves has no tile of its own, but it is somewhere; what is carried
        // or put away is none of the place (D-616).
        let at = |slot: u32| {
            let get = |field: &str| Some(word(eyes.world, place, slot, field)?.cast_signed());
            let tile = || Some((get(x)? as f32, get(y)? as f32, get(z)?));
            tile().or_else(|| {
                let (holder, (at, level)) = eyes.find(eyes.entity(slot))?;
                (holder.slot == slot).then_some((at.0, at.1, level))
            })
        };
        let there = fits.filter_map(at).filter(within);
        // Of what lies under the fog nobody knows (D-607).
        let there = there.filter(|it| eyes.lit(((it.0, it.1), it.2)));
        let there: Vec<(f32, f32, i32)> = there.collect();
        // Those near each, and the one with the most.
        let near = |of: &(f32, f32, i32)| -> Vec<(f32, f32)> {
            let close = there
                .iter()
                .filter(|it| it.2 == of.2 && (it.0 - of.0).hypot(it.1 - of.1) <= TOGETHER);
            close.map(|it| (it.0, it.1)).collect()
        };
        let Some(most) = there.iter().max_by_key(|of| near(of).len()) else {
            continue;
        };
        let close = near(most);
        let many = close.len() as f32;
        let sum = close.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let middle = (sum.0 / many, sum.1 / many);
        // So many as are seen from there, not all there are on any level (D-616).
        let level = there.iter().filter(|it| it.2 == most.2);
        let tiles = level.map(|it| (it.0.round() as i32, it.1.round() as i32));
        let with = [
            ("count", seen_from(middle, view, tiles).to_string()),
            ("level", most.2.to_string()),
        ];
        walk.extend(
            said(&stop.say, lot, &with)
                .map(single)
                .map(|line| Stopover {
                    title: stop.title.clone(),
                    line,
                    at: middle,
                    level: most.2,
                    heat: None,
                }),
        );
    }
    walk.sort_by_key(|stop| stop.level);
    Some(walk)
}
