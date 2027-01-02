//! Looking at the colony as it runs, as a player would: a session that
//! holds the colony's world and answers commands read a line at a time,
//! each answer ended by a line `»`.
//!
//! go N            play N ticks (20 a second, D-271), and say what changed, slips
//!                 too (D-217)
//! time            the tick and the time of play
//! dwarves         each dwarf: where, at what, how it fares
//! dwarf NAME      one dwarf up close: body, hands, packs, what it wears and
//!                 owns, its home, its account, its roles and thoughts, its
//!                 feet, wet or dry, its slips and its hurt parts (D-217)
//! map [Z [X Y W H]]  the ground of level Z, or part of it, puddles too
//! tile X Y [Z]    everything at a tile, the water lying there too
//! rooms           the rooms, whose they are, who lives in them
//! colony          the treasury, the votes, the offices, the justice
//! crimes          the thefts seen, yet to be tried
//! score           the colony's scorecard (docs/colony-scorecard.md)
//! find KIND       where things of a kind are
//! marks           the plan's marks, by kind and level
//! heat [Z]        the colony's maps on level Z: its traffic, and each
//!                 level's needs (D-245)
//! fields COMP    a component's fields by name, of each that has it
//! blood           the blood on the floor: how much, pooled, scrubbed (D-433)
//! walks N         play N ticks and count, by task, those on their way held
//!                 up, stepping back and turning elsewhere (D-490); with
//!                 TOLD set, each is told of on stderr
//! stands N        play N ticks and count who stands by the coffers and for
//!                 how long, any two asleep in one bed, and what share of
//!                 its time each task has (D-505); with TOLD set, each one
//!                 stuck is told of on stderr
//! stacked N       play N ticks: how often dwarves stand on one tile, and at what
//! spikes N        play N ticks timing each: how slow the slowest are, and
//!                 what took the time in them
//! save FILE       the world as a snapshot, and the session's own counts
//!                 beside it in FILE.look
//! load FILE       play on from a snapshot saved with `save`, under the code
//!                 as it is now
//! graft FILE      load, and the minds, content and schemas of today put in
//!                 place of the snapshot's own (D-530): to see a change in
//!                 data or a new component on an old colony; `-` for FILE,
//!                 the colony as it is
//! poke WHO COMPONENT FIELD VALUE   a field of a dwarf, or of the entity in
//!                 a slot, set by hand; `-` for the field takes the
//!                 component away
//! kill WHO        a part it cannot live without broken
//! guard on|DIR|off   a run (`go`, `until`) stops at the first sign of trouble
//!                 (D-543): one dead, stuck, dry, starved, hanging in the
//!                 air, most idle, many on a tile, or misery; the world then
//!                 kept in DIR
//! until WHAT [MOST]  play till a note of the number WHAT is written, or
//!                 COMPONENT.FIELD=VALUE is so on anything
//! tape FILE [EVERY]  keep the run from here on FILE, a frame each EVERY
//!                 ticks (900), and the settings made; `tape off` ends it
//! at TICK [FILE]  to any tick of a tape: from the frame before it
//! versus [N]      play on from `at` against the tape: where today's code
//!                 goes another way
//! branch N CHANGE [; CHANGE]   the next N ticks as they are and changed, each
//!                 CHANGE a `set` or a `poke`: where they part, and how each
//!                 fares, beside what luck alone makes; the colony stays
//! listen FILE SECONDS X Y Z [X2 Y2]   play SECONDS on and write what is heard
//!                 over the tile X Y of level Z to FILE, a WAV; with X2 Y2,
//!                 the listener goes there the while (D-705)
//! sounds N [X Y Z]   play N ticks and count how often each slot of
//!                 `data/sounds.ron` sounded, heard from X Y Z or not, and
//!                 those that never did
//! follow NAME [N] play N ticks (600), telling of one dwarf each time what
//!                 it does, holds or is thinking of changes
//! quit

#[path = "look/branch.rs"]
mod branch;
#[path = "look/listen.rs"]
mod listen;
#[path = "look/tape.rs"]
mod tape;
#[path = "look/tools.rs"]
mod tools;
#[path = "look/watch.rs"]
mod watch;

use antwika_composition::compose;
use antwika_domain::snapshot::{decode, encode};
use antwika_domain::world::World;
use antwika_test_kit::MemoryData;
use antwika_use_cases::tick::{Timings, run_ticks, tick_timed};
use antwika_use_cases::wiring::Schedule;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games")
}

/// A file of the colony's, under `games`.
fn read_colony(games: &Path, path: &str) -> String {
    std::fs::read_to_string(games.join("colony").join(path)).expect("the colony's file")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_default()
}

/// The quoted names of a `key: [ ... ]` list in `text`.
fn list(text: &str, key: &str) -> Vec<String> {
    let pattern = format!("{key}: [");
    let from = text.match_indices(&pattern).map(|(at, _)| at).find(|&at| {
        text[..at]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_')
    });
    let Some(from) = from else {
        return Vec::new();
    };
    let body = &text[from + pattern.len()..];
    let body = &body[..body.find(']').unwrap_or(body.len())];
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// Names of a file's `(name: "...", ...)` lines, in order, and the
/// `field` of each, if asked.
fn entries(text: &str, field: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let name = line
                .trim_start()
                .strip_prefix("(name: \"")?
                .split('"')
                .next()?;
            let value = line
                .find(&format!("{field}: \""))
                .map(|at| {
                    line[at + field.len() + 3..]
                        .split('"')
                        .next()
                        .unwrap_or("")
                        .to_string()
                })
                .unwrap_or_default();
            Some((name.to_string(), value))
        })
        .collect()
}

struct Words {
    kinds: Vec<String>,
    doing: Vec<String>,
    roles: Vec<String>,
    names: Vec<String>,
    workshops: Vec<String>,
    /// What each sort of note tells of, by its number (D-543).
    notes: Vec<String>,
}

impl Words {
    fn load() -> Self {
        let vocabulary = read("colony/data/minds/vocabulary.ron");
        Self {
            kinds: entries(&read("colony/data/content/kinds.ron"), "")
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
            doing: entries(&read("colony/data/minds/tasks.ron"), "doing")
                .into_iter()
                .map(|(_, doing)| doing)
                .collect(),
            roles: list(&vocabulary, "roles"),
            names: {
                let text = read("colony/data/appearance.ron");
                // The rule listing them, not one that names the component
                // for another end, as the dwarves' looks do (D-419).
                let at = text
                    .find("(component: \"Name\", field: \"index\", values:")
                    .unwrap_or(0);
                list(&text[at..], "values")
            },
            workshops: entries(&read("colony/data/content/workshops.ron"), "")
                .into_iter()
                .map(|(name, _)| name)
                .collect(),
            notes: {
                let text = read("colony/data/appearance.ron");
                let at = text
                    .find("(field: \"what\", values: [\"\", \"hurt\"")
                    .unwrap_or(0);
                list(&text[at..], "values")
            },
        }
    }

    fn of(list: &[String], at: u32) -> String {
        list.get(at as usize)
            .cloned()
            .unwrap_or_else(|| format!("#{at}"))
    }
}

/// A room as seen: its door, level, box, tiles, worth, owner, tenant and
/// rent.
type RoomSeen = (u32, i32, (i32, i32, i32, i32), u32, u32, u32, u32, u32);

/// The world, read a component at a time.
struct Look<'w> {
    world: &'w World,
    words: &'w Words,
}

const NONE: u32 = u32::MAX;
const LOOSE: u32 = 0;
const HELD: u32 = 2;
const INSIDE: u32 = 3;
const WORN: u32 = 4;

impl<'w> Look<'w> {
    /// `world`, told of in `words`.
    fn of(world: &'w World, words: &'w Words) -> Self {
        Self { world, words }
    }
}

impl Look<'_> {
    fn column(&self, name: &str) -> Vec<(u32, Vec<u32>)> {
        let Some(id) = self.world.component_id(name) else {
            return Vec::new();
        };
        let Some(set) = self.world.set(id) else {
            return Vec::new();
        };
        let words = set.words() as usize;
        if words == 0 {
            return set.slots().iter().map(|&slot| (slot, Vec::new())).collect();
        }
        set.slots()
            .iter()
            .copied()
            .zip(set.values().chunks(words).map(<[u32]>::to_vec))
            .collect()
    }

    fn get(&self, name: &str, slot: u32) -> Option<Vec<u32>> {
        let set = self.world.set(self.world.component_id(name)?)?;
        set.get(slot).map(<[u32]>::to_vec)
    }

    fn dwarves(&self) -> Vec<u32> {
        self.column("Mind")
            .into_iter()
            .map(|(slot, _)| slot)
            .filter(|&slot| self.get("Species", slot).is_none_or(|s| s[0] == 0))
            .collect()
    }

    fn name(&self, slot: u32) -> String {
        if slot == NONE {
            return "nobody".into();
        }
        match self.get("Name", slot) {
            Some(name) => Words::of(&self.words.names, name[0]),
            None => format!("#{slot}"),
        }
    }

    fn kind(&self, slot: u32) -> Option<(String, u32)> {
        let stack = self.get("Stack", slot)?;
        Some((Words::of(&self.words.kinds, stack[0]), stack[1]))
    }

    fn thing(&self, slot: u32) -> String {
        match self.kind(slot) {
            Some((kind, 1)) => kind,
            Some((kind, count)) => format!("{count} {kind}"),
            None => format!("#{slot}"),
        }
    }

    /// What a thing hangs from, and how.
    fn link(&self, slot: u32) -> (u32, u32) {
        self.get("Attached", slot)
            .map_or((NONE, LOOSE), |a| (a[0], a[2]))
    }

    fn inside(&self, container: u32) -> Vec<u32> {
        self.column("Attached")
            .into_iter()
            .filter(|(_, a)| a[0] == container && (a[2] == INSIDE || a[2] == HELD || a[2] == WORN))
            .map(|(slot, _)| slot)
            .collect()
    }

    fn parts(&self, body: u32) -> Vec<u32> {
        let attached = self.column("Attached");
        let mut parts = vec![body];
        let mut at = 0;
        while at < parts.len() {
            let of = parts[at];
            parts.extend(
                attached
                    .iter()
                    .filter(|(_, a)| a[0] == of && a[2] == 1)
                    .map(|&(slot, _)| slot),
            );
            at += 1;
        }
        parts
    }

    fn alive(&self, body: u32) -> bool {
        self.parts(body).iter().all(|&part| {
            self.get("Vital", part).is_none() || self.get("Health", part).is_none_or(|h| h[0] > 0)
        })
    }

    fn walker(&self, slot: u32) -> (i32, i32, i32) {
        self.get("Walker", slot)
            .map_or((0, 0, 0), |w| (w[0] as i32, w[1] as i32, w[6] as i32))
    }

    fn tile(&self, slot: u32) -> Option<(i32, i32, i32)> {
        let tile = self.get("Tile", slot)?;
        Some((tile[0] as i32, tile[1] as i32, tile[2] as i32))
    }

    /// Where a thing is, following what it hangs from to a body or tile.
    fn whereabouts(&self, slot: u32) -> Option<(i32, i32, i32)> {
        let mut at = slot;
        for _ in 0..16 {
            if self.get("Walker", at).is_some() {
                return Some(self.walker(at));
            }
            let (to, how) = self.link(at);
            if how == LOOSE {
                return self.tile(at);
            }
            at = to;
        }
        None
    }

    fn holder(&self, slot: u32) -> String {
        let (to, how) = self.link(slot);
        match how {
            LOOSE => self.tile(slot).map_or("somewhere".into(), |(x, y, z)| {
                format!("lying at {x},{y} level {z}")
            }),
            _ => {
                let what = if self.get("Mind", to).is_some() {
                    self.name(to)
                } else {
                    let owner = self.get("Owner", to).map(|o| self.name(o[0]));
                    match owner {
                        Some(owner) => format!("{owner}'s {}", self.thing(to)),
                        None => self.thing(to),
                    }
                };
                let how = match how {
                    HELD => "held by",
                    INSIDE => "in",
                    WORN => "worn by",
                    _ => "part of",
                };
                format!("{how} {what}")
            }
        }
    }

    fn coins_in(&self, container: u32) -> u32 {
        self.inside(container)
            .into_iter()
            .filter_map(|slot| self.kind(slot))
            .filter(|(kind, _)| kind == "coin")
            .map(|(_, count)| count)
            .sum()
    }

    /// The coins a dwarf carries, in its purse and packs (D-174).
    fn carried_coins(&self, dwarf: u32) -> u32 {
        self.column("Stack")
            .into_iter()
            .filter(|(_, s)| Words::of(&self.words.kinds, s[0]) == "coin")
            .filter(|(slot, _)| self.root(*slot) == dwarf)
            .map(|(_, s)| s[1])
            .sum()
    }

    /// What a thing finally hangs from.
    fn root(&self, slot: u32) -> u32 {
        let mut at = slot;
        for _ in 0..16 {
            let (to, how) = self.link(at);
            if how == LOOSE || to == NONE {
                return at;
            }
            at = to;
        }
        at
    }

    fn roles(&self, dwarf: u32) -> String {
        let held = self.get("Role", dwarf).map_or(0, |r| r[0]);
        let names: Vec<String> = (0..32)
            .filter(|bit| held >> bit & 1 == 1)
            .map(|bit| Words::of(&self.words.roles, bit))
            .collect();
        if names.is_empty() {
            "-".into()
        } else {
            names.join("+")
        }
    }

    fn polity(&self) -> Vec<u32> {
        self.column("Polity")
            .into_iter()
            .next()
            .map(|(_, p)| p)
            .unwrap_or_default()
    }

    /// Each room: door, level, box, tiles, worth, owner, tenant, rent.
    fn rooms(&self) -> Vec<RoomSeen> {
        self.column("Room")
            .into_iter()
            .map(|(_, r)| {
                let door = r[0];
                let owner = self.get("Owner", door).map_or(NONE, |o| o[0]);
                let (tenant, rent) = self.get("Lease", door).map_or((NONE, 0), |l| (l[0], l[2]));
                (
                    door,
                    r[2] as i32,
                    (r[3] as i32, r[4] as i32, r[5] as i32, r[6] as i32),
                    r[7],
                    r[8],
                    owner,
                    tenant,
                    rent,
                )
            })
            .collect()
    }

    fn home(&self, dwarf: u32) -> String {
        for (_, z, (x0, y0, x1, y1), _, _, owner, tenant, rent) in self.rooms() {
            if tenant == dwarf {
                return format!("rents the room {x0},{y0}-{x1},{y1} L{z} for {rent} a payday");
            }
            if owner == dwarf && tenant == NONE {
                return format!("owns and lives in the room {x0},{y0}-{x1},{y1} L{z}");
            }
        }
        "no home".into()
    }

    /// The colony's first coffer, the treasury's own, not one built
    /// since (D-459).
    fn coffer(&self) -> Option<u32> {
        self.column("Coffer")
            .into_iter()
            .find(|(_, coffer)| coffer[0] == 0)
            .map(|(slot, _)| slot)
    }
}

/// What the colony looked like, to say what changed.
#[derive(Default)]
struct Glance {
    living: BTreeSet<u32>,
    owners: BTreeMap<u32, u32>,
    worn: BTreeSet<u32>,
    rooms: BTreeMap<u32, (u32, u32)>,
    polity: Vec<u32>,
    crimes: usize,
    coffer: u32,
    workshops: usize,
    mined: u32,
}

fn glance(look: &Look) -> Glance {
    let dwarves = look.dwarves();
    Glance {
        living: dwarves.iter().copied().filter(|&d| look.alive(d)).collect(),
        owners: look
            .column("Owner")
            .into_iter()
            .map(|(slot, o)| (slot, o[0]))
            .collect(),
        worn: look
            .column("Attached")
            .into_iter()
            .filter(|(_, a)| a[2] == WORN && dwarves.contains(&a[0]))
            .filter(|(slot, _)| {
                look.kind(*slot)
                    .is_some_and(|(k, _)| !k.contains("backpack") && !k.contains("belt"))
            })
            .map(|(slot, _)| slot)
            .collect(),
        rooms: look
            .rooms()
            .into_iter()
            .map(|(door, _, _, _, _, owner, tenant, _)| (door, (owner, tenant)))
            .collect(),
        polity: look.polity(),
        crimes: look.column("Crime").len(),
        coffer: look.coffer().map_or(0, |c| look.coins_in(c)),
        workshops: look.column("Workshop").len(),
        mined: look.column("Colony").first().map_or(0, |(_, c)| c[0]),
    }
}

fn changes(before: &Glance, look: &Look, out: &mut String) {
    let now = glance(look);
    let w = |s: &mut String, line: String| {
        s.push_str("  ");
        s.push_str(&line);
        s.push('\n');
    };
    for d in now.living.difference(&before.living) {
        w(out, format!("+ {} is here (new)", look.name(*d)));
    }
    for d in before.living.difference(&now.living) {
        w(out, format!("✝ {} died", look.name(*d)));
    }
    for (&thing, &by) in &now.owners {
        let was = before.owners.get(&thing).copied();
        if was == Some(by) {
            continue;
        }
        let what = look.thing(thing);
        if what.contains("door") {
            continue;
        }
        match was {
            None => w(
                out,
                format!(
                    "{} now owns a {} ({})",
                    look.name(by),
                    what,
                    look.holder(thing)
                ),
            ),
            Some(old) => w(
                out,
                format!(
                    "a {} passed from {} to {}",
                    what,
                    look.name(old),
                    look.name(by)
                ),
            ),
        }
    }
    for thing in now.worn.difference(&before.worn) {
        let (to, _) = look.link(*thing);
        w(
            out,
            format!("{} put on a {}", look.name(to), look.thing(*thing)),
        );
    }
    for (door, &(owner, tenant)) in &now.rooms {
        match before.rooms.get(door) {
            None => w(out, format!("a new room (door #{door})")),
            Some(&(o, t)) => {
                if o != owner {
                    w(
                        out,
                        format!("{} bought the room of door #{door}", look.name(owner)),
                    );
                }
                if t != tenant {
                    if tenant == NONE {
                        w(
                            out,
                            format!("{} moved out of the room of door #{door}", look.name(t)),
                        );
                    } else {
                        w(
                            out,
                            format!("{} now rents the room of door #{door}", look.name(tenant)),
                        );
                    }
                }
            }
        }
    }
    let p = &now.polity;
    let q = &before.polity;
    if p.len() > 9 && q.len() > 9 {
        if p[..4] != q[..4] {
            w(
                out,
                format!(
                    "the colony voted: tax {}‰, reserve {}‰, rent {}‰, fine {}‰",
                    p[0], p[1], p[2], p[3]
                ),
            );
        }
        if p[4] != q[4] {
            w(out, format!("{} is the new treasurer", look.name(p[4])));
        }
        if p[6] != q[6] {
            w(out, format!("{} is the new judge", look.name(p[6])));
        }
        if p[8] != q[8] {
            w(
                out,
                format!("{} more theft(s) ({} in all)", p[8] - q[8], p[8]),
            );
        }
        if p[9] != q[9] {
            w(
                out,
                format!("{} thief(s) convicted ({} in all)", p[9] - q[9], p[9]),
            );
        }
    }
    if now.crimes > before.crimes {
        w(out, format!("{} theft(s) seen, awaiting trial", now.crimes));
    }
    if now.workshops > before.workshops {
        w(
            out,
            format!("{} new workshop(s) built", now.workshops - before.workshops),
        );
    }
    w(
        out,
        format!(
            "coffer {} → {} coins; {} tiles mined (+{})",
            before.coffer,
            now.coffer,
            now.mined,
            now.mined.saturating_sub(before.mined)
        ),
    );
}

fn dwarves(look: &Look) -> String {
    let mut out = String::new();
    for d in look.dwarves() {
        let mind = look.get("Mind", d).unwrap_or_default();
        let (x, y, z) = look.walker(d);
        let pct = |name: &str| look.get(name, d).map_or(0, |v| v[0] * 100 / v[1].max(1));
        let coins = look.carried_coins(d);
        let balance = look.get("Account", d).map_or(0, |a| a[0] as i32);
        let mood = look.get("Mood", d).map_or(0, |m| m[0] as i32);
        // Asleep, a body does nothing and is never `working`, so that
        // every sleeper read "(on the way)" (iteration 12): say instead
        // whether it sleeps in a bed or on the floor.
        let asleep = look
            .get("Rest", d)
            .is_some_and(|rest| rest.get(2) == Some(&1));
        let in_bed = look
            .column("Bed")
            .into_iter()
            .any(|(bed, _)| look.tile(bed) == Some((x, y, z)));
        let state = if look.alive(d) && asleep {
            if in_bed {
                "asleep in a bed".into()
            } else {
                // What it was doing: sleeping rough by choice, or else
                // fallen asleep spent, on its way to a bed or at work.
                format!("asleep, floor ({})", Words::of(&look.words.doing, mind[0]))
            }
        } else if look.alive(d) {
            format!(
                "{}{}",
                Words::of(&look.words.doing, mind[0]),
                if mind.get(1) == Some(&1) {
                    ""
                } else {
                    " (on the way)"
                }
            )
        } else {
            "dead".into()
        };
        out.push_str(&format!(
            "{:<10} {:<14} at {:>2},{:>2} L{} | {:<22} | mood {:>5} rest {:>3}% leisure {:>3}% | coins {:>3} acct {:>4} | {}\n",
            look.name(d),
            look.roles(d),
            x,
            y,
            z,
            state,
            mood,
            pct("Rest"),
            pct("Leisure"),
            coins,
            balance,
            look.home(d)
        ));
    }
    out
}

fn dwarf(look: &Look, who: &str, slips: &Slips) -> String {
    let Some(d) = look
        .dwarves()
        .into_iter()
        .find(|&d| look.name(d).eq_ignore_ascii_case(who) || d.to_string() == who)
    else {
        return format!("no dwarf called {who}\n");
    };
    let mut out = String::new();
    let mind = look.get("Mind", d).unwrap_or_default();
    let (x, y, z) = look.walker(d);
    out.push_str(&format!(
        "{} (#{d}), {}, at {x},{y} level {z}, {}\n",
        look.name(d),
        look.roles(d),
        if look.alive(d) {
            Words::of(&look.words.doing, mind[0])
        } else {
            "dead".into()
        }
    ));
    if let Some(t) = look.get("Temper", d) {
        out.push_str(&format!(
            "  temper: work {} care {} thrift {} sloth {} talk {}\n",
            t[0], t[1], t[2], t[3], t[4]
        ));
    }
    let pct = |name: &str| look.get(name, d).map_or(0, |v| v[0] * 100 / v[1].max(1));
    out.push_str(&format!(
        "  body: fed {}% water {}% rest {}% leisure {}% company {}%  mood {}\n",
        pct("Energy"),
        pct("Water"),
        pct("Rest"),
        pct("Leisure"),
        pct("Chatter"),
        look.get("Mood", d).map_or(0, |m| m[0] as i32)
    ));
    if let Some(a) = look.get("Account", d) {
        out.push_str(&format!(
            "  account: balance {} (worked {} ticks, last wage {}); this term wages {} takings {} rent got {} paid {}\n",
            a[0] as i32, a[1], a[2], a[3], a[4], a[5], a[6]
        ));
    }
    out.push_str(&format!("  home: {}\n", look.home(d)));
    // Its feet, wet or dry, its slips, and its parts hurt (D-217, D-218).
    let (wet, booted) = feet(look, d);
    let hurt: Vec<String> = look
        .parts(d)
        .into_iter()
        .filter_map(|part| {
            let h = look.get("Health", part)?;
            (h[0] < h[1]).then(|| format!("{} {}/{}", look.thing(part), h[0], h[1]))
        })
        .collect();
    out.push_str(&format!(
        "  feet: {} {}; slipped {} times this session; hurt: {}\n",
        if booted { "in boots" } else { "bare" },
        if wet > 0 {
            format!("wet, {wet} water")
        } else {
            "dry".into()
        },
        slips.by.get(&d).copied().unwrap_or(0),
        if hurt.is_empty() {
            "nothing".into()
        } else {
            hurt.join(", ")
        }
    ));
    // Hands, worn things and what is inside them.
    for part in look.parts(d) {
        for held in look
            .column("Attached")
            .into_iter()
            .filter(|(_, a)| a[0] == part && (a[2] == HELD || a[2] == WORN))
            .map(|(slot, a)| (slot, a[2]))
        {
            let (slot, how) = held;
            let contents: Vec<String> = look
                .inside(slot)
                .into_iter()
                .map(|t| look.thing(t))
                .collect();
            out.push_str(&format!(
                "  {} {}{}\n",
                if how == HELD { "holds" } else { "wears" },
                look.thing(slot),
                if contents.is_empty() {
                    String::new()
                } else {
                    format!(": {}", contents.join(", "))
                }
            ));
        }
    }
    let owned: Vec<String> = look
        .column("Owner")
        .into_iter()
        .filter(|(_, o)| o[0] == d)
        .map(|(slot, _)| format!("{} ({})", look.thing(slot), look.holder(slot)))
        .collect();
    out.push_str(&format!("  owns: {}\n", owned.join("; ")));
    // What it remembers as its own (who 0, what 2, mine 10, gone 11),
    // and those it found gone, by what their slot holds now.
    let remembered: Vec<String> = look
        .column("Recall")
        .into_iter()
        .filter(|(_, r)| r[0] == d && r[10] == 1)
        .map(|(_, r)| {
            let now = look.thing(r[2]);
            if r[11] == 1 {
                format!("gone #{} (slot now {now})", r[2])
            } else {
                now
            }
        })
        .collect();
    out.push_str(&format!("  remembers its own: {}\n", remembered.join("; ")));
    // And what it remembers of the things it owns, as it saw them
    // (iteration 12): a pick sharpened is a new thing in the old one's
    // slot.
    let of_owned: Vec<String> = look
        .column("Recall")
        .into_iter()
        .filter(|(_, r)| r[0] == d && look.get("Owner", r[2]).is_some_and(|o| o[0] == d))
        .map(|(_, r)| {
            format!(
                "{} #{}.{} at {},{}{}{}",
                look.thing(r[2]),
                r[2],
                r[3],
                r[6],
                r[7],
                if r[10] == 1 { " mine" } else { "" },
                if r[11] == 1 { " gone" } else { "" }
            )
        })
        .collect();
    out.push_str(&format!(
        "  remembers what it owns: {}\n",
        of_owned.join("; ")
    ));
    if let Some(t) = look.get("Intent", d) {
        out.push_str(&format!(
            "  chose rule {} scoring {}; next rule {} ({})\n",
            t[8], t[9] as i32, t[10], t[11] as i32
        ));
    }
    if let Some(b) = look.get("Barter", d) {
        let offer = if b[0] == NONE {
            "nothing".into()
        } else {
            look.thing(b[0])
        };
        let want = if b[3] == 0 {
            "nothing".into()
        } else {
            Words::of(&look.words.kinds, b[3])
        };
        out.push_str(&format!(
            "  says: offers {offer} for {}, wants {want} for {}\n",
            b[2], b[4]
        ));
    }
    let mut warm: Vec<(i32, u32)> = look
        .column("Regard")
        .into_iter()
        .filter(|(_, r)| r[0] == d)
        .map(|(_, r)| (r[4] as i32, r[2]))
        .collect();
    warm.sort_by(|a, b| b.cmp(a));
    let warm: Vec<String> = warm
        .iter()
        .take(4)
        .map(|(w, who)| format!("{} {w}", look.name(*who)))
        .collect();
    out.push_str(&format!("  thinks of: {}\n", warm.join(", ")));
    out
}

/// `heat [Z]`: the colony's maps on level Z (D-245): each tile's traffic,
/// `.` none, else a digit, the bits of its steps (1 for one, 9 for 256 or
/// more), `#` rock; and the levels' needs, the walk each cost, all told.
fn heat(look: &Look, args: &[&str]) -> String {
    let z: i32 = args.first().and_then(|v| v.parse().ok()).unwrap_or(0);
    let rock: BTreeSet<(i32, i32)> = look
        .column("Chunk")
        .into_iter()
        .filter(|(_, c)| c[2] as i32 == z)
        .flat_map(|(_, c)| {
            let (cx, cy) = (c[0] as i32, c[1] as i32);
            (0..16).flat_map(move |row: i32| {
                let bits = c.get(4 + row as usize).copied().unwrap_or(0);
                (0..16)
                    .filter(move |bit| bits >> bit & 1 == 1)
                    .map(move |bit| (cx * 16 + bit, cy * 16 + row))
            })
        })
        .collect();
    let footfall = look.column("Footfall");
    let steps: BTreeMap<(i32, i32), u32> = footfall
        .iter()
        .filter(|(_, f)| f[2] as i32 == z)
        .map(|(_, f)| ((f[0] as i32, f[1] as i32), f[3]))
        .collect();
    let mut out = String::new();
    for y in 0..30 {
        for x in 0..40 {
            out.push(match steps.get(&(x, y)) {
                Some(&n) if n > 0 => {
                    char::from_digit((32 - n.leading_zeros()).min(9), 10).unwrap_or('9')
                }
                _ if rock.contains(&(x, y)) => '#',
                _ => '.',
            });
        }
        out.push('\n');
    }
    let mut levels: BTreeMap<i32, [u64; 4]> = BTreeMap::new();
    for (_, f) in &footfall {
        let level = levels.entry(f[2] as i32).or_default();
        for (sum, at) in level.iter_mut().zip([3, 5, 7, 9]) {
            *sum += u64::from(f[at]);
        }
    }
    out.push_str(&format!(
        "{} tiles mapped; by level: steps, and the walk of thirst, hunger, tiredness\n",
        footfall.len()
    ));
    for (level, [steps, thirst, hunger, tired]) in levels {
        out.push_str(&format!("  L{level}: {steps} {thirst} {hunger} {tired}\n"));
    }
    out
}

fn map(look: &Look, args: &[&str]) -> String {
    let n = |at: usize, default: i32| args.get(at).and_then(|v| v.parse().ok()).unwrap_or(default);
    let z = n(0, 0);
    let (x0, y0, w, h) = (n(1, 0), n(2, 0), n(3, 40), n(4, 30));
    let mut grid: BTreeMap<(i32, i32), char> = BTreeMap::new();
    for (_, c) in look.column("Chunk") {
        if c[2] as i32 != z {
            continue;
        }
        let (cx, cy) = (c[0] as i32, c[1] as i32);
        for row in 0..16 {
            let bits = c.get(4 + row).copied().unwrap_or(0);
            for bit in 0..16 {
                if bits >> bit & 1 == 1 {
                    grid.insert((cx * 16 + bit, cy * 16 + row as i32), '#');
                }
            }
        }
    }
    for (_, c) in look.column("Lode") {
        if c[2] as i32 != z {
            continue;
        }
        let (cx, cy) = (c[0] as i32, c[1] as i32);
        for row in 0..16 {
            let bits = c.get(3 + row).copied().unwrap_or(0);
            for bit in 0..16 {
                if bits >> bit & 1 == 1 {
                    grid.insert((cx * 16 + bit, cy * 16 + row as i32), '$');
                }
            }
        }
    }
    // A workshop's bay, three by three about it, under what lies there
    // (D-292).
    let bays: Vec<(i32, i32)> = look
        .column("Workshop")
        .into_iter()
        .filter_map(|(slot, _)| look.tile(slot).filter(|&(_, _, tz)| tz == z))
        .flat_map(|(x, y, _)| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy))))
        .collect();
    for at in bays {
        if grid.get(&at) == Some(&'.') {
            grid.insert(at, 'w');
        }
    }
    let mut put = |slot: u32, ch: char| {
        if let Some((x, y, _)) = look.tile(slot).filter(|&(_, _, tz)| tz == z) {
            grid.insert((x, y), ch);
        }
    };
    for (slot, _) in look.column("Stack") {
        if look.link(slot).1 == LOOSE {
            put(slot, '*');
        }
    }
    for (slot, mark) in look.column("Mark") {
        put(slot, if mark[0] == SUPPLY_MARK { 'S' } else { '+' });
    }
    for (slot, _) in look.column("Tree") {
        put(slot, 'T');
    }
    for (slot, _) in look.column("Bed") {
        put(slot, 'b');
    }
    for (slot, _) in look.column("Pool") {
        put(slot, '~');
    }
    for (slot, _) in look.column("Puddle") {
        put(slot, ',');
    }
    for (slot, _) in look.column("Stair") {
        put(slot, '=');
    }
    for (slot, _) in look.column("Workshop") {
        put(slot, 'W');
    }
    for (slot, _) in look.column("Wall") {
        put(slot, '%');
    }
    for (slot, _) in look.column("Door") {
        put(slot, 'D');
    }
    for (slot, _) in look.column("Coffer") {
        put(slot, 'C');
    }
    let mut legend = Vec::new();
    for d in look.dwarves() {
        let (x, y, dz) = look.walker(d);
        if dz == z {
            let name = look.name(d);
            let ch = if look.alive(d) {
                name.chars().next().unwrap_or('d').to_ascii_lowercase()
            } else {
                'x'
            };
            grid.insert((x, y), ch);
            legend.push(format!("{ch}={name}"));
        }
    }
    let mut out = format!("level {z}, x {x0}..{} y {y0}..{}\n", x0 + w - 1, y0 + h - 1);
    out.push_str("    ");
    for x in x0..x0 + w {
        out.push(char::from_digit((x.rem_euclid(10)) as u32, 10).unwrap_or(' '));
    }
    out.push('\n');
    for y in y0..y0 + h {
        out.push_str(&format!("{y:>3} "));
        for x in x0..x0 + w {
            out.push(*grid.get(&(x, y)).unwrap_or(&'.'));
        }
        out.push('\n');
    }
    out.push_str("# rock $ ore . floor * thing + plan mark S supply T tree b bed ~ pool , puddle = stair W workshop w its bay % wall D door C coffer\n");
    out.push_str(&legend.join(" "));
    out.push('\n');
    out
}

fn tile(look: &Look, args: &[&str]) -> String {
    let n = |at: usize| {
        args.get(at)
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0)
    };
    let at = (n(0), n(1), n(2));
    let mut out = String::new();
    for d in look.dwarves() {
        if look.walker(d) == at {
            out.push_str(&format!("  dwarf {}\n", look.name(d)));
        }
    }
    for (slot, _) in look.column("Tile") {
        if look.tile(slot) == Some(at) && look.link(slot).1 == LOOSE {
            let mut what = if look.get("Workshop", slot).is_some() {
                let number = look.get("Workshop", slot).unwrap()[0];
                format!("workshop {}", Words::of(&look.words.workshops, number))
            } else if look.get("Stack", slot).is_some() {
                look.thing(slot)
            } else if look.get("Bed", slot).is_some() {
                "bed".into()
            } else if look.get("Mark", slot).is_some_and(|m| m[0] == SUPPLY_MARK) {
                "a supply of the plan (D-235)".into()
            } else if look.get("Mark", slot).is_some() {
                format!("plan mark {:?}", look.get("Mark", slot).unwrap())
            } else {
                continue;
            };
            if let Some(water) = look.get("Water", slot) {
                what.push_str(&format!(", {} of {} water", water[0], water[1]));
            }
            if let Some(o) = look.get("Owner", slot) {
                what.push_str(&format!(", {}'s", look.name(o[0])));
            }
            let contents: Vec<String> = look
                .inside(slot)
                .into_iter()
                .map(|t| look.thing(t))
                .collect();
            if !contents.is_empty() {
                what.push_str(&format!(" holding {}", contents.join(", ")));
            }
            out.push_str(&format!("  {what}\n"));
        }
    }
    for (_, water) in puddles(look).into_iter().filter(|&(tile, _)| tile == at) {
        out.push_str(&format!("  a puddle, {water} water\n"));
    }
    if out.is_empty() {
        out.push_str("  nothing\n");
    }
    out
}

/// The ideas the dwarves have of their own (D-504): how many of each are
/// under way and by whom, and how many have been seen done.
fn ideas(look: &Look) -> String {
    const IDEAS: [&str; 6] = [
        "none",
        "a nook",
        "a thing",
        "a workshop",
        "a plot",
        "a way to ore",
    ];
    let mut out = String::new();
    let mut done = 0;
    for (slot, venture) in look.column("Venture") {
        done += venture[5];
        if venture[0] > 0 {
            let (x, y, z) = (venture[1] as i32, venture[2] as i32, venture[3] as i32);
            let idea = IDEAS.get(venture[0] as usize).unwrap_or(&"?");
            let since = venture[4];
            let who = look.name(slot);
            out += &format!("  {who}: {idea} at {x},{y} L{z}, since tick {since}\n");
        }
    }
    out + &format!("  {done} seen done\n")
}

/// The furniture put where the plan wanted it (D-498), each where it is and
/// as what; what is marked and waits for its thing; and the cisterns, the
/// drains and the water running over the floor (D-497).
fn furniture(look: &Look) -> String {
    const USES: [&str; 6] = ["table", "seat", "chest", "hanging", "mat", "ornament"];
    let mut lines: Vec<String> = Vec::new();
    let mut uses = [0; USES.len()];
    for (slot, put) in look.column("Fitted") {
        let there = look.tile(slot);
        let at = (put[2] as i32, put[3] as i32, put[4] as i32);
        if there == Some(at) {
            uses[put[0] as usize] += 1;
            let (x, y, z) = at;
            lines.push(format!(
                "  {} as a {} at {x},{y} L{z}\n",
                look.thing(slot),
                USES[put[0] as usize]
            ));
        }
    }
    lines.sort();
    let place = |slot| {
        look.tile(slot)
            .map_or("nowhere".into(), |(x, y, z)| format!("{x},{y} L{z}"))
    };
    for (slot, mark) in look.column("Mark") {
        if mark[0] == 16 {
            let kind = Words::of(&look.words.kinds, mark[1]);
            lines.push(format!("  waiting for a {kind} at {}\n", place(slot)));
        } else if mark[0] > 16 {
            let what = ["cistern", "drain", "pipe", "valve", "pump"]
                .get(mark[0] as usize - 17)
                .unwrap_or(&"thing");
            lines.push(format!("  a {what} marked at {}\n", place(slot)));
        }
    }
    for (slot, _) in look.column("Drain") {
        lines.push(format!("  a drain at {}\n", place(slot)));
    }
    // What leads water to the wells (D-503), and how full each is.
    let water: BTreeMap<u32, String> = look
        .column("Water")
        .into_iter()
        .map(|(slot, words)| (slot, format!("{}/{}", words[0], words[1])))
        .collect();
    let held = |slot| water.get(&slot).map_or("?", String::as_str);
    let pools: Vec<u32> = look.column("Pool").iter().map(|&(slot, _)| slot).collect();
    for (what, of) in [("pump", "Pump"), ("well", "Lift"), ("basin", "Basin")] {
        for (slot, _) in look.column(of) {
            let what = if what == "basin" && !pools.contains(&slot) {
                "shaft"
            } else {
                what
            };
            // Springs nobody has drawn on are as they were.
            if what == "basin"
                && held(slot)
                    .split('/')
                    .all(|part| held(slot).starts_with(part))
            {
                continue;
            }
            lines.push(format!("  a {what}, {}, at {}\n", held(slot), place(slot)));
        }
    }
    for (slot, valve) in look.column("Valve") {
        let state = if valve[2] == 1 { "open" } else { "shut" };
        lines.push(format!("  a valve, {state}, at {}\n", place(slot)));
    }
    lines.push(format!("  {} pipes laid\n", look.column("Pipe").len()));
    let deep = look
        .column("Puddle")
        .into_iter()
        .filter(|(_, puddle)| puddle[0] > 0)
        .count();
    let counts: Vec<String> = USES
        .iter()
        .zip(uses)
        .map(|(what, count)| format!("{count} {what}"))
        .collect();
    format!(
        "{}furniture: {}; {deep} tiles under shallow or deep water\n",
        lines.concat(),
        counts.join(", ")
    )
}

/// Each workshop: what it is and where it stands, by level, deepest
/// first.
fn workshops(look: &Look) -> String {
    let mut found: Vec<(i32, String)> = look
        .column("Workshop")
        .iter()
        .map(|&(slot, ref w)| {
            let name = Words::of(&look.words.workshops, w[0]);
            let at = look
                .tile(slot)
                .map_or("nowhere".to_string(), |(x, y, z)| format!("{x},{y} L{z}"));
            // How busy, as the maps remember (D-407): ticks worked at its
            // middle.
            let worked = look.tile(slot).and_then(|(x, y, z)| {
                look.column("Footfall").into_iter().find_map(|(_, f)| {
                    (f[0] as i32 == x && f[1] as i32 == y && f[2] as i32 == z).then(|| f[10])
                })
            });
            // What its store holds, each as many as its stack: of what it
            // makes, its outputs, and the rest, its inputs (D-413).
            let made: Vec<u32> = look
                .column("Recipe")
                .iter()
                // Not what taking apart or mending gives.
                .filter(|(_, recipe)| recipe[1] == w[0] && recipe[14] == 0 && recipe[19] == 0)
                .map(|(_, recipe)| recipe[8])
                .collect();
            let (inputs, outputs) = look
                .column("Stack")
                .iter()
                .filter(|(thing, _)| look.root(*thing) == slot && *thing != slot)
                .fold((0, 0), |(i, o), (_, stack)| {
                    if made.contains(&stack[0]) {
                        (i, o + stack[1])
                    } else {
                        (i + stack[1], o)
                    }
                });
            (
                look.tile(slot).map_or(-1, |(_, _, z)| z),
                format!(
                    "  {name} at {at}, worked {}, inputs {inputs}, outputs {outputs}\n",
                    worked.unwrap_or(0)
                ),
            )
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let lines: String = found.into_iter().map(|(_, line)| line).collect();
    if lines.is_empty() {
        "  none\n".to_string()
    } else {
        lines
    }
}

fn rooms(look: &Look) -> String {
    let mut out = String::new();
    for (door, z, (x0, y0, x1, y1), tiles, worth, owner, tenant, rent) in look.rooms() {
        let beds = look
            .column("Bed")
            .into_iter()
            .filter(|(slot, _)| {
                look.tile(*slot).is_some_and(|(x, y, tz)| {
                    tz == z && (x0..=x1).contains(&x) && (y0..=y1).contains(&y)
                })
            })
            .count();
        out.push_str(&format!(
            "  door #{door}: {x0},{y0}-{x1},{y1} L{z}, {tiles} tiles, worth {worth}, {beds} bed(s); owner {}; {}\n",
            if owner == NONE { "the colony".into() } else { look.name(owner) },
            if tenant == NONE { "nobody rents it".into() } else { format!("{} rents it at {rent}", look.name(tenant)) }
        ));
    }
    if out.is_empty() {
        out.push_str("  no rooms yet\n");
    }
    out
}

fn colony(look: &Look) -> String {
    let p = look.polity();
    let mut out = String::new();
    if p.len() > 9 {
        out.push_str(&format!(
            "  votes: tax {}‰ reserve {}‰ rent {}‰ fine {}‰\n  treasurer {}, judge {}\n  thefts known {}, convictions {}\n",
            p[0], p[1], p[2], p[3], look.name(p[4]), look.name(p[6]), p[8], p[9]
        ));
    }
    // The debt it lets a dwarf run up, and the interest beyond (D-329).
    if p.len() > 13 {
        out.push_str(&format!(
            "  debt: limit {} coins, interest {}‰ a payday beyond it\n",
            p[12], p[13]
        ));
    }
    if let Some(c) = look.coffer() {
        out.push_str(&format!("  coffer: {} coins\n", look.coins_in(c)));
        // Each other coffer the colony built (D-459): where, and its
        // coins.
        let tiles = look.column("Tile");
        for (branch, _) in look.column("Coffer").iter().filter(|(_, c)| c[0] == 1) {
            let at = tiles.iter().find(|(slot, _)| slot == branch);
            let (x, y, z) = at.map_or((0, 0, 0), |(_, t)| (t[0] as i32, t[1] as i32, t[2] as i32));
            out.push_str(&format!(
                "  another coffer at {x},{y} L{z}: {} coins\n",
                look.coins_in(*branch)
            ));
        }
    }
    let owed: i32 = look
        .column("Account")
        .iter()
        .map(|(_, a)| (a[0] as i32).max(0))
        .sum();
    let due: i32 = look
        .column("Account")
        .iter()
        .map(|(_, a)| (a[0] as i32).min(0))
        .sum();
    out.push_str(&format!(
        "  the colony owes its dwarves {owed}; they owe it {}\n",
        -due
    ));
    // Whose pay is in arrears, a payday and more owed (D-458), and the
    // longest any has waited.
    let waited: Vec<u32> = look
        .column("Account")
        .iter()
        .filter_map(|(_, a)| a.get(10).copied().filter(|&paydays| paydays > 0))
        .collect();
    out.push_str(&format!(
        "  pay in arrears: {} dwarves, at most {} paydays\n",
        waited.len(),
        waited.iter().max().copied().unwrap_or(0)
    ));
    let purses: u32 = look.dwarves().iter().map(|&d| look.carried_coins(d)).sum();
    out.push_str(&format!("  coins carried: {purses}\n"));
    out.push_str(&format!(
        "  workshops: {}\n",
        look.column("Workshop")
            .iter()
            .map(|(_, w)| Words::of(&look.words.workshops, w[0]))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    out.push_str(&format!(
        "  rooms: {}, doors: {}\n",
        look.column("Room").len(),
        look.column("Door").len()
    ));
    out
}

/// The colony's scorecard (`docs/colony-scorecard.md`): each metric as
/// the scorecard defines it.
/// How many ticks the viewer runs between looks at the jobs done, fewer
/// than the shortest mending takes, so that none is missed.
const MEND_LOOK: u64 = 10;

/// Picks sharpened on a stone (D-203) and things mended with a bar
/// (D-142), each counted as a dwarf finishes a job at a recipe that
/// mends (D-201): its `Crafting`'s `done` moves on while its `Mind`
/// makes that recipe.
#[derive(Default)]
struct Mends {
    /// Each dwarf's `done` when last looked at.
    done: BTreeMap<u32, u32>,
    sharpened: u32,
    mended: u32,
}

impl Mends {
    fn note(&mut self, look: &Look) {
        let recipes = look.column("Recipe");
        for d in look.dwarves() {
            let Some(done) = look.get("Crafting", d).map(|c| c[2]) else {
                continue;
            };
            let last = self.done.insert(d, done).unwrap_or(0);
            if done == last {
                continue;
            }
            let make = look.get("Mind", d).map_or(u32::MAX, |m| m[6]);
            let mending = recipes
                .iter()
                .find(|(_, r)| r[0] == make && r[14] == 1)
                .map(|(_, r)| r[4]);
            match mending {
                // Ground on a stone (D-203): sharpened; with anything
                // else, a bar, a spring or leather, mended (D-209).
                Some(with) if Words::of(&look.words.kinds, with) == "stone" => self.sharpened += 1,
                Some(_) => self.mended += 1,
                None => {}
            }
        }
    }
}

/// The slips on wet floor seen this session (D-217), counted from the
/// notes of them as they come: in all, the harm they did, by dwarf, and
/// the last tick counted.
#[derive(Default)]
struct Slips {
    count: u32,
    harm: u32,
    last: u32,
    by: BTreeMap<u32, u32>,
}

/// A slip's note, of the chronicle's kinds (D-217).
const SLIPPED: u32 = 15;

impl Slips {
    fn note(&mut self, look: &Look) {
        let mut last = self.last;
        for (_, n) in look.column("Note") {
            // Who 0, what 2, when 5, amount 6.
            if n[2] == SLIPPED && n[5] > self.last {
                self.count += 1;
                self.harm += n[6];
                *self.by.entry(n[0]).or_default() += 1;
                last = last.max(n[5]);
            }
        }
        self.last = last;
    }
}

/// A supply's mark (D-235).
const SUPPLY_MARK: u32 = 7;

/// How often each rule to eat or drink was chosen this session (D-319):
/// a dwarf's `Intent`'s rule as it turns to one of them, by the rule's
/// name in `data/minds/dwarf.ron` (the dwarf's rules come first, from
/// 0), and how often the hungry had too few coins for any store.
#[derive(Default)]
struct Meals {
    /// Each dwarf's rule when last looked at.
    rule: BTreeMap<u32, u32>,
    chosen: BTreeMap<String, u32>,
    rules: Vec<(String, String)>,
}

impl Meals {
    fn note(&mut self, look: &Look) {
        if self.rules.is_empty() {
            self.rules = rule_names();
        }
        let rules = &self.rules;
        for d in look.dwarves() {
            let Some(rule) = look.get("Intent", d).map(|t| t[8]) else {
                continue;
            };
            if self.rule.insert(d, rule) == Some(rule) {
                continue;
            }
            let Some((name, task)) = rules.get(rule as usize) else {
                continue;
            };
            if task == "eat" || task == "drink" {
                *self.chosen.entry(name.clone()).or_default() += 1;
            }
        }
    }

    fn show(&self) -> String {
        self.chosen
            .iter()
            .map(|(name, n)| format!("  {n:5} {name}\n"))
            .collect()
    }
}

/// The dwarf's rules by number: each one's name and task.
fn rule_names() -> Vec<(String, String)> {
    entries(&read("colony/data/minds/dwarf.ron"), "task")
        .into_iter()
        .filter(|(_, task)| !task.is_empty())
        .collect()
}

/// What the supplies by the miners at work below were stocked with and
/// gave this session (D-235), as seen every few ticks of a `go`: the
/// casks and dishes set down at one, the water those casks brought, the
/// water drunk from casks lying at one, and the dishes taken from one;
/// and what lay at each when last seen, each thing's slot, whether it is
/// a cask, and its water.
#[derive(Default)]
struct Stocks {
    casks: u32,
    dishes: u32,
    brought: u32,
    drunk: u32,
    taken: u32,
    seen: BTreeMap<u32, (bool, u32)>,
    /// The supplies marked this session, and those seen marked, each its
    /// mark's slot and place (D-245).
    marked: u32,
    marks: BTreeSet<(u32, (i32, i32, i32))>,
}

impl Look<'_> {
    /// The supplies' marks, each its slot and where it is (D-245).
    fn supply_marks(&self) -> BTreeSet<(u32, (i32, i32, i32))> {
        self.column("Mark")
            .into_iter()
            .filter(|(_, mark)| mark[0] == SUPPLY_MARK)
            .filter_map(|(slot, _)| Some((slot, self.tile(slot)?)))
            .collect()
    }

    /// The supplies marked, each where it is (D-235).
    fn supplies(&self) -> Vec<(i32, i32, i32)> {
        self.column("Mark")
            .into_iter()
            .filter(|(_, mark)| mark[0] == SUPPLY_MARK)
            .filter_map(|(slot, _)| self.tile(slot))
            .collect()
    }

    /// Whether things of the catalogue's `kind` are food.
    fn edible(&self, kind: u32) -> bool {
        self.column("Kind")
            .iter()
            .find(|(_, k)| k[0] == kind)
            .is_some_and(|(slot, _)| self.get("Edible", *slot).is_some())
    }

    /// What lies loose at the supplies: each thing, whether it is a cask
    /// (a thing holding water that is no food), and its water.
    fn stocked(&self) -> BTreeMap<u32, (bool, u32)> {
        let supplies = self.supplies();
        self.column("Stack")
            .into_iter()
            .filter(|&(slot, _)| self.link(slot).1 == LOOSE)
            .filter(|&(slot, _)| self.tile(slot).is_some_and(|at| supplies.contains(&at)))
            .filter_map(|(slot, stack)| {
                let water = self.get("Water", slot).map(|w| w[0]);
                let food = self.edible(stack[0]);
                (food || water.is_some()).then_some((slot, (!food, water.unwrap_or(0))))
            })
            .collect()
    }
}

impl Stocks {
    fn note(&mut self, look: &Look) {
        let marks = look.supply_marks();
        self.marked += u32::try_from(marks.difference(&self.marks).count()).unwrap_or(u32::MAX);
        self.marks = marks;
        let now = look.stocked();
        for (slot, &(cask, water)) in &now {
            match self.seen.get(slot) {
                None if cask => {
                    self.casks += 1;
                    self.brought += water;
                }
                None => self.dishes += 1,
                Some(&(_, was)) if cask => self.drunk += was.saturating_sub(water),
                Some(_) => {}
            }
        }
        self.taken += u32::try_from(
            self.seen
                .iter()
                .filter(|&(slot, &(cask, _))| !cask && !now.contains_key(slot))
                .count(),
        )
        .unwrap_or(u32::MAX);
        self.seen = now;
    }
}

/// The water lying on the floor (D-216): each puddle's tile and water.
fn puddles(look: &Look) -> Vec<((i32, i32, i32), u32)> {
    look.column("Puddle")
        .into_iter()
        .filter_map(|(slot, _)| Some((look.tile(slot)?, look.get("Water", slot)?[0])))
        .collect()
}

/// The water on a dwarf's feet (D-218): in the boots it wears, or on its
/// bare feet; and whether in boots.
fn feet(look: &Look, d: u32) -> (u32, bool) {
    let worn: Vec<u32> = look
        .column("Attached")
        .into_iter()
        .filter(|(_, a)| a[0] == d && a[2] == WORN)
        .map(|(slot, _)| slot)
        .collect();
    let water = |slot: u32| look.get("Water", slot).map_or(0, |w| w[0]);
    let boots = worn.iter().find(|&&slot| look.get("Sole", slot).is_some());
    let film = look
        .column("Film")
        .into_iter()
        .find(|(_, f)| f[0] == d)
        .map(|(slot, _)| slot);
    (
        boots.map_or(0, |&b| water(b)) + film.map_or(0, water),
        boots.is_some(),
    )
}

fn score(
    look: &Look,
    deepest: i32,
    founders: usize,
    mends: &Mends,
    slips: &Slips,
    stocks: &Stocks,
) -> String {
    let dwarves = look.dwarves();
    let alive: Vec<u32> = dwarves.iter().copied().filter(|&d| look.alive(d)).collect();
    let moods: Vec<i32> = alive
        .iter()
        .filter_map(|&d| look.get("Mood", d).map(|m| m[0] as i32))
        .collect();
    // The living whose company has run down below a tenth: lonely past
    // hardship (D-196).
    let lonely = alive
        .iter()
        .filter(|&&d| look.get("Chatter", d).is_some_and(|c| c[0] * 10 < c[1]))
        .count();
    let mean = |values: &[i32]| {
        if values.is_empty() {
            0
        } else {
            values.iter().sum::<i32>() / values.len() as i32
        }
    };
    let coins: u32 = look
        .column("Stack")
        .iter()
        .filter(|(_, s)| Words::of(&look.words.kinds, s[0]) == "coin")
        .map(|(_, s)| s[1])
        .sum();
    let mined = look.column("Colony").first().map_or(0, |(_, c)| c[0]);
    let homes = look
        .rooms()
        .iter()
        .filter(|room| room.6 != NONE || room.5 != NONE)
        .count();
    // The kinds made by some recipe that there are now.
    let recipes = look.column("Recipe");
    let made: BTreeSet<u32> = recipes.iter().map(|(_, r)| r[8]).collect();
    let present: BTreeSet<u32> = look.column("Stack").iter().map(|(_, s)| s[0]).collect();
    let kinds_made = made.intersection(&present).count();
    let decor = look
        .column("Stack")
        .iter()
        .filter(|(slot, s)| {
            look.link(*slot).1 == LOOSE
                && look
                    .column("Kind")
                    .iter()
                    .find(|(_, k)| k[0] == s[0])
                    .is_some_and(|(kind, _)| look.get("Decor", *kind).is_some())
        })
        .count();
    let worn = look
        .column("Attached")
        .iter()
        .filter(|(slot, a)| {
            a[2] == WORN
                && alive.contains(&a[0])
                && look
                    .kind(*slot)
                    .is_some_and(|(k, _)| !k.contains("backpack") && !k.contains("belt"))
        })
        .count();
    // Stone blocks in workshops' stores, and in dwarves' packs (D-175).
    let (mut stored, mut carried) = (0, 0);
    // Plain stone lying loose, that a stone pick or a block is made of
    // (D-193).
    let mut loose_stone = 0;
    // The most of one kind a dwarf carries, and what (D-175).
    let mut piles: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for (slot, stack) in look.column("Stack") {
        let root = look.root(slot);
        let by_dwarf = alive.contains(&root);
        if Words::of(&look.words.kinds, stack[0]) == "stone-block" {
            if by_dwarf {
                carried += stack[1];
            } else if look.get("Workshop", root).is_some() {
                stored += stack[1];
            }
        }
        if Words::of(&look.words.kinds, stack[0]) == "stone" && look.link(slot).1 == LOOSE {
            loose_stone += stack[1];
        }
        if by_dwarf && Words::of(&look.words.kinds, stack[0]) != "coin" {
            *piles.entry((root, stack[0])).or_insert(0) += stack[1];
        }
    }
    // The most of one kind a dwarf keeps in its own chests (D-189), and
    // the keys there are, and those that open nothing.
    let mut kept: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let (mut keys, mut idle_keys, mut blanks) = (0, 0, 0);
    for (slot, stack) in look.column("Stack") {
        let (container, how) = look.link(slot);
        let chest = how == INSIDE
            && container != NONE
            && look.link(container).1 == LOOSE
            && look.get("Container", container).is_some();
        if let Some(owner) = look.get("Owner", container).filter(|_| chest) {
            *kept.entry((owner[0], stack[0])).or_insert(0) += stack[1];
        }
        if Words::of(&look.words.kinds, stack[0]).ends_with("key") {
            keys += stack[1];
            if look.get("Opens", slot).is_none() {
                idle_keys += stack[1];
                // Brass keys made at the anvil, never cut for a lock.
                if Words::of(&look.words.kinds, stack[0]) == "brass-key" {
                    blanks += stack[1];
                }
            }
        }
    }
    let kept_pile = kept
        .iter()
        .max_by_key(|&(_, count)| *count)
        .map_or("none".to_string(), |(&(_, kind), count)| {
            format!("{count} {}", Words::of(&look.words.kinds, kind))
        });
    let pile = piles
        .iter()
        .max_by_key(|&(_, count)| *count)
        .map_or("none".to_string(), |(&(_, kind), count)| {
            format!("{count} {}", Words::of(&look.words.kinds, kind))
        });
    // The living that carry a pick, of any kind that digs, worn or not.
    let digs = |kind: u32| {
        look.column("Kind")
            .iter()
            .find(|(_, k)| k[0] == kind)
            .is_some_and(|(slot, _)| look.get("Digs", *slot).is_some())
    };
    let with_pick: BTreeSet<u32> = look
        .column("Stack")
        .iter()
        .filter(|(_, s)| digs(s[0]))
        .map(|(slot, _)| look.root(*slot))
        .filter(|root| alive.contains(root))
        .collect();
    // The living that carry a waterskin, which is how a dwarf below
    // drinks away from a pool (D-214).
    let with_skin: BTreeSet<u32> = look
        .column("Stack")
        .iter()
        .filter(|(_, s)| {
            ["waterskin", "wooden-flask"].contains(&Words::of(&look.words.kinds, s[0]).as_str())
        })
        .map(|(slot, _)| look.root(*slot))
        .filter(|root| alive.contains(root))
        .collect();
    // Who came or was born after the founders, and the children among
    // the living.
    let newcomers = dwarves.len().saturating_sub(founders);
    let children = alive
        .iter()
        .filter(|&&d| look.get("Youth", d).is_some())
        .count();
    let p = look.polity();
    let (thefts, convictions) = (
        p.get(8).copied().unwrap_or(0),
        p.get(9).copied().unwrap_or(0),
    );
    // Coins paid out in wages, and paid by one dwarf to another (D-186).
    let (wages, traded) = (
        p.get(10).copied().unwrap_or(0),
        p.get(11).copied().unwrap_or(0),
    );
    // Water on the floor and on feet (D-216 to D-218).
    let lying = puddles(look);
    let wet_feet = alive.iter().filter(|&&d| feet(look, d).0 > 0).count();
    let spills = format!(
        "  spills: {} puddles lying, {} water in them; {} of the living with wet feet; {} slips, {} harm\n",
        lying.len(),
        lying.iter().map(|&(_, w)| w).sum::<u32>(),
        wet_feet,
        slips.count,
        slips.harm
    );
    spills
        + &supplies(look, &alive, stocks)
        + &format!(
            "  population: {} alive, {} dead; {} newcomers, {} children\n  tools: {} of the living carry a pick, {} a waterskin or flask; {} picks sharpened, {} things mended\n  wellbeing: mean mood {}, lowest {}; {} lonely\n  economy: {} coins in the world, {} in the coffer; {} paid in wages, {} traded\n  growth: {} tiles mined, deepest level {}, {} workshops, {} rooms ({} below the surface), {} homes; {} doors, {} walls built\n  flow: {} blocks stored, {} carried; {} plain stone lying; largest carried pile {}; largest kept in a chest {}; {} keys, {} opening nothing, {} of them brass blanks\n  technology: {} kinds made by recipes present\n  beauty: {} decor lying, {} things worn\n  order: {} thefts, {} convictions\n",
            alive.len(),
            dwarves.len() - alive.len(),
            newcomers,
            children,
            with_pick.len(),
            with_skin.len(),
            mends.sharpened,
            mends.mended,
            mean(&moods),
            moods.iter().min().copied().unwrap_or(0),
            lonely,
            coins,
            look.coffer().map_or(0, |c| look.coins_in(c)),
            wages,
            traded,
            mined,
            deepest,
            look.column("Workshop").len(),
            look.column("Room").len(),
            // Rooms on a level below the first, by where the miners work
            // (D-222); a Room's third word is its level, after its door.
            look.column("Room")
                .iter()
                .filter(|(_, room)| room[2] != 0)
                .count(),
            homes,
            look.column("Door").len(),
            look.column("Wall").len(),
            stored,
            carried,
            loose_stone,
            pile,
            kept_pile,
            keys,
            idle_keys,
            blanks,
            kinds_made,
            decor,
            worn,
            thefts,
            convictions
        )
}

/// The supplies' line of `score` (D-235): the supplies marked and their
/// levels; the water in the casks lying at them, and the dishes; what was
/// set down at them and taken from them this session; and of the living
/// below the first level, how many levels on average each is from water
/// to drink, a pool or a cask, and from food, the surface's stores or a
/// supply's dishes.
fn supplies(look: &Look, alive: &[u32], stocks: &Stocks) -> String {
    let supplies = look.supplies();
    let stocked = look.stocked();
    let water: u32 = stocked
        .values()
        .filter(|(cask, _)| *cask)
        .map(|&(_, water)| water)
        .sum();
    let casks = stocked.values().filter(|(cask, _)| *cask).count();
    let dishes = stocked.len() - casks;
    // Where there is water worth drinking, and food.
    let wet: Vec<i32> = look
        .column("Pool")
        .into_iter()
        .chain(look.column("Offer").into_iter().filter(|(_, o)| o[0] == 1))
        .map(|(slot, _)| slot)
        .chain(stocked.iter().filter(|(_, c)| c.0).map(|(&slot, _)| slot))
        .filter(|&slot| look.get("Water", slot).is_some_and(|w| w[0] >= 200))
        .filter_map(|slot| look.tile(slot).map(|(_, _, z)| z))
        .collect();
    let fed: Vec<i32> = std::iter::once(0)
        .chain(
            stocked
                .iter()
                .filter(|(_, c)| !c.0)
                .filter_map(|(&slot, _)| look.tile(slot).map(|(_, _, z)| z)),
        )
        .collect();
    let below: Vec<i32> = alive
        .iter()
        .map(|&d| look.walker(d).2)
        .filter(|&z| z != 0)
        .collect();
    let mean_from = |to: &[i32]| {
        if below.is_empty() {
            return "-".to_string();
        }
        let sum: u32 = below
            .iter()
            .map(|&z| to.iter().map(|&at| at.abs_diff(z)).min().unwrap_or(0))
            .sum();
        format!("{:.1}", f64::from(sum) / below.len() as f64)
    };
    let levels: Vec<String> = supplies.iter().map(|&(_, _, z)| z.to_string()).collect();
    format!(
        "  supplies: {} marked (levels {}), {} marked this session; {} water in {} casks there, {} dishes; set down {} casks ({} water) and {} dishes, drunk {} water, taken {} dishes; the living below, {} of them, are on average {} levels from water, {} from food\n",
        supplies.len(),
        if levels.is_empty() {
            "-".to_string()
        } else {
            levels.join(", ")
        },
        stocks.marked,
        water,
        casks,
        dishes,
        stocks.casks,
        stocks.brought,
        stocks.dishes,
        stocks.drunk,
        stocks.taken,
        below.len(),
        mean_from(&wet),
        mean_from(&fed),
    )
}

/// `raw COMPONENT SLOT`: a component's words on a slot, by its schema's
/// field order, to look closer than the other commands show.
fn raw(look: &Look, args: &[&str]) -> String {
    let Some(component) = args.first() else {
        return "raw COMPONENT [SLOT]\n".to_string();
    };
    // With no slot, every entity that has it.
    let Some(slot) = args.get(1).and_then(|s| s.parse().ok()) else {
        return look
            .column(component)
            .into_iter()
            .map(|(slot, words)| format!("  {component} #{slot}: {words:?}\n"))
            .collect();
    };
    match look.get(component, slot) {
        Some(words) => format!("  {component} #{slot}: {words:?}\n"),
        None => format!("  #{slot} has no {component}\n"),
    }
}

/// A component's words by its schema's field names, of every entity that
/// has it (`fields Plan`, iteration 170: what the plan wants).
fn fields(look: &Look, args: &[&str]) -> String {
    let Some(component) = args.first() else {
        return "fields COMPONENT\n".to_string();
    };
    let Some(schema) = look
        .world
        .component_id(component)
        .and_then(|id| look.world.schemas().get(id as usize))
    else {
        return format!("  no component {component}\n");
    };
    look.column(component)
        .into_iter()
        .map(|(slot, words)| {
            let named: Vec<String> = schema
                .fields
                .iter()
                .filter_map(|field| {
                    let (at, _) = schema.field(&field.name)?;
                    Some(format!("{}={}", field.name, words.get(at as usize)?))
                })
                .collect();
            format!("  {component} #{slot}: {}\n", named.join(" "))
        })
        .collect()
}

fn crimes(look: &Look) -> String {
    let mut out = String::new();
    for (_, c) in look.column("Crime") {
        out.push_str(&format!(
            "  {} took {}'s {} (worth {}), seen by {}\n",
            look.name(c[0]),
            look.name(c[2]),
            look.thing(c[4]),
            c[6],
            c[7]
        ));
    }
    if out.is_empty() {
        out.push_str("  none\n");
    }
    out
}

/// What lies where it should not: a workshop's bay (D-292) with a stair,
/// a bed, a wall or another bay on it; two such things on one tile; what
/// stands or lies in rock; two crafters at one workshop. Counted by kind,
/// with the first few places of each.
fn overlaps(look: &Look) -> String {
    const CRAFT: u32 = 6;
    let mut rock: BTreeSet<(i32, i32, i32)> = BTreeSet::new();
    for (_, c) in look.column("Chunk") {
        let (cx, cy, z) = (c[0] as i32, c[1] as i32, c[2] as i32);
        for row in 0..16 {
            let bits = c.get(4 + row).copied().unwrap_or(0);
            for bit in 0..16 {
                if bits >> bit & 1 == 1 {
                    rock.insert((cx * 16 + bit, cy * 16 + row as i32, z));
                }
            }
        }
    }
    let shops: Vec<(u32, (i32, i32, i32))> = look
        .column("Workshop")
        .into_iter()
        .filter_map(|(slot, _)| Some((slot, look.tile(slot)?)))
        .collect();
    let bay_of = |at: (i32, i32, i32)| {
        shops
            .iter()
            .find(|(_, (x, y, z))| *z == at.2 && x.abs_diff(at.0) <= 1 && y.abs_diff(at.1) <= 1)
    };
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut note = |what: String, at: (i32, i32, i32)| {
        found
            .entry(what)
            .or_default()
            .push(format!("{},{} L{}", at.0, at.1, at.2));
    };
    // What stands on a tile, by kind.
    let mut on: BTreeMap<(i32, i32, i32), Vec<&str>> = BTreeMap::new();
    for kind in [
        "Stair", "Bed", "Wall", "Door", "Coffer", "Workshop", "Tree", "Pool",
    ] {
        for (slot, _) in look.column(kind) {
            if let Some(at) = look.tile(slot) {
                on.entry(at).or_default().push(kind);
            }
        }
    }
    for (&at, kinds) in &on {
        if kinds.len() > 1 {
            note(format!("{} on one tile", kinds.join(" and ")), at);
        }
        for &kind in kinds {
            if rock.contains(&at) && kind != "Tree" {
                note(format!("{kind} in rock"), at);
            }
            let other_bay = bay_of(at).filter(|&&(_, shop)| kind != "Workshop" || shop != at);
            if other_bay.is_some() && !matches!(kind, "Pool") {
                note(format!("{kind} in a workshop's bay"), at);
            }
        }
        // A stair's foot, on the level below, in a bay or rock.
        if kinds.contains(&"Stair") {
            let foot = (at.0, at.1, at.2 + 1);
            if bay_of(foot).is_some() {
                note("Stair's foot in a workshop's bay".into(), foot);
            }
        }
    }
    for &(_, at) in &shops {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let tile = (at.0 + dx, at.1 + dy, at.2);
                if rock.contains(&tile) {
                    note("workshop's bay on rock".into(), tile);
                }
            }
        }
    }
    for (slot, mark) in look.column("Mark") {
        // Marks but to dig (0) and to take apart, in a bay.
        if let Some(at) = look.tile(slot).filter(|_| mark[0] != 0 && mark[0] != 2)
            && bay_of(at).is_some()
        {
            note(format!("mark {} in a workshop's bay", mark[0]), at);
        }
    }
    for (slot, _) in look.column("Stack") {
        if look.link(slot).1 == LOOSE
            && let Some(at) = look.tile(slot).filter(|at| rock.contains(at))
        {
            note("thing lying in rock".into(), at);
        }
    }
    let mut crafting: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for d in look.dwarves() {
        let at = look.walker(d);
        if rock.contains(&at) && look.alive(d) {
            note("dwarf in rock".into(), at);
        }
        let mind = look.get("Mind", d).unwrap_or_default();
        if mind.first() == Some(&CRAFT)
            && mind.get(1) == Some(&1)
            && let Some(&(shop, _)) = bay_of(at)
        {
            crafting.entry(shop).or_default().push(look.name(d));
        }
    }
    for (shop, names) in crafting.into_iter().filter(|(_, names)| names.len() > 1) {
        let at = look.tile(shop).unwrap_or_default();
        note(format!("{} crafting at one workshop", names.len()), at);
    }
    if found.is_empty() {
        return "  none\n".into();
    }
    found
        .into_iter()
        .map(|(what, places)| {
            let shown: Vec<&String> = places.iter().take(4).collect();
            format!(
                "  {} x{}: {}\n",
                what,
                places.len(),
                shown
                    .iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        })
        .collect()
}

/// What is being said now, each a bubble on the screen: how many, by
/// topic.
fn talk(look: &Look) -> String {
    const TOPICS: [&str; 7] = ["?", "tell", "help", "chat", "gossip", "offer", "want"];
    let mut by: BTreeMap<u32, u32> = BTreeMap::new();
    for (_, u) in look.column("Utterance") {
        *by.entry(u[2]).or_default() += 1;
    }
    let total: u32 = by.values().sum();
    let parts: Vec<String> = by
        .into_iter()
        .map(|(topic, n)| format!("{n} {}", TOPICS.get(topic as usize).unwrap_or(&"?")))
        .collect();
    format!("  {total} said now: {}\n", parts.join(", "))
}

/// The blood on the floor (D-433): how much, how much of it pooled past a
/// drop's while, the longest left, and the dwarves scrubbing now.
fn blood(look: &Look) -> String {
    let left: Vec<u32> = look
        .column("Blood")
        .into_iter()
        .map(|(_, b)| b[0])
        .collect();
    let pooled = left.iter().filter(|&&l| l > 1200).count();
    let scrubbing = look
        .column("Mind")
        .into_iter()
        .filter(|(_, m)| Words::of(&look.words.doing, m[0]) == "scrubbing up blood")
        .count();
    format!(
        "  {} blood, {pooled} pooled, longest left {}; {scrubbing} scrubbing\n",
        left.len(),
        left.iter().max().copied().unwrap_or(0)
    )
}

/// The plan's marks (D-125, D-168, D-172), counted by kind and level.
fn marks(look: &Look, args: &[&str]) -> String {
    const KINDS: [&str; 9] = [
        "dig", "bed", "site", "pile", "well", "door", "wall", "supply", "stair",
    ];
    let name = |kind: u32| KINDS.get(kind as usize).copied().unwrap_or("?");
    // With a level, each mark on it and where (iteration 11: which dig
    // marks were left, and whether a miner could reach them).
    if let Some(level) = args.first().and_then(|z| z.parse::<i32>().ok()) {
        let mut out = String::new();
        for (slot, m) in look.column("Mark") {
            if let Some((x, y, z)) = look.tile(slot).filter(|&(_, _, z)| z == level) {
                out.push_str(&format!(
                    "  {} at {x},{y} L{z} (what {})\n",
                    name(m[0]),
                    m[1]
                ));
                // A workshop's site: which, its parts, and what lies
                // beside it (D-414).
                if m[0] == 2 {
                    let print = look
                        .column("Blueprint")
                        .into_iter()
                        .find(|(_, b)| b[0] == 2 && b[1] == m[1]);
                    if let Some((_, b)) = print {
                        let parts: Vec<String> = [(b[5], b[6]), (b[7], b[8]), (b[9], b[10])]
                            .iter()
                            .filter(|&&(_, n)| n > 0)
                            .map(|&(k, n)| format!("{n} {}", Words::of(&look.words.kinds, k)))
                            .collect();
                        out.push_str(&format!(
                            "    {}: {} blocks, parts {}\n",
                            Words::of(&look.words.workshops, m[1]),
                            b[2],
                            parts.join(", ")
                        ));
                    }
                    let beside: Vec<String> = look
                        .column("Stack")
                        .iter()
                        .filter(|(thing, _)| look.link(*thing).1 == LOOSE)
                        .filter(|(thing, _)| {
                            look.tile(*thing).is_some_and(|(tx, ty, tz)| {
                                tz == z && tx.abs_diff(x).max(ty.abs_diff(y)) <= 2
                            })
                        })
                        .map(|(_, s)| format!("{} {}", s[1], Words::of(&look.words.kinds, s[0])))
                        .collect();
                    out.push_str(&format!("    beside: {}\n", beside.join(", ")));
                }
            }
        }
        return if out.is_empty() {
            "  none\n".into()
        } else {
            out
        };
    }
    let mut counts: BTreeMap<(u32, i32), u32> = BTreeMap::new();
    for (slot, m) in look.column("Mark") {
        let z = look.tile(slot).map_or(0, |(_, _, z)| z);
        *counts.entry((m[0], z)).or_default() += 1;
    }
    let mut out = String::new();
    for ((kind, z), n) in counts {
        out.push_str(&format!("  {n} {} on level {z}\n", name(kind)));
    }
    if out.is_empty() {
        out.push_str("  none\n");
    }
    out
}

/// The kinds some recipe makes: those there are now, with how many, and
/// how many recipes' kinds there are none of; what `score`'s kinds made
/// counts, by name.
fn made(look: &Look) -> String {
    let made: BTreeSet<u32> = look.column("Recipe").iter().map(|(_, r)| r[8]).collect();
    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    for (_, s) in look.column("Stack") {
        if made.contains(&s[0]) {
            *counts.entry(s[0]).or_default() += s[1];
        }
    }
    let mut out = format!(
        "  {} of {} kinds that recipes make are there now\n",
        counts.len(),
        made.len()
    );
    for (kind, n) in counts {
        out.push_str(&format!("  {n} {}\n", Words::of(&look.words.kinds, kind)));
    }
    out
}

fn find(look: &Look, kind: &str) -> String {
    let mut out = String::new();
    for (slot, s) in look.column("Stack") {
        if Words::of(&look.words.kinds, s[0]).contains(kind) {
            let owner = look
                .get("Owner", slot)
                .map_or(String::new(), |o| format!(" [{}'s]", look.name(o[0])));
            let at = look
                .whereabouts(slot)
                .map_or(String::new(), |(x, y, z)| format!(" @{x},{y} L{z}"));
            // Its slot, for `raw`, and the water it holds, if any.
            let water = look
                .get("Water", slot)
                .map_or(String::new(), |w| format!(" water {}/{}", w[0], w[1]));
            out.push_str(&format!(
                "  #{slot} {}{owner}: {}{at}{water}\n",
                look.thing(slot),
                look.holder(slot)
            ));
        }
    }
    if out.is_empty() {
        out.push_str("  none\n");
    }
    out
}

/// The session's counts saved beside a snapshot: the deepest level seen,
/// the founders, the mends, the slips and the supplies' stocks.
type Counts = (i32, usize, Mends, Slips, Stocks);

/// The session's counts, as [`load`] reads them.
fn counts_told(
    (deepest, founders): (i32, usize),
    mends: &Mends,
    slips: &Slips,
    stocks: &Stocks,
) -> String {
    format!(
        "{deepest} {founders} {} {} {} {} {} {} {} {} {} {} {}\n{}\n",
        mends.sharpened,
        mends.mended,
        slips.count,
        slips.harm,
        slips.last,
        stocks.casks,
        stocks.dishes,
        stocks.brought,
        stocks.drunk,
        stocks.taken,
        stocks.marked,
        mends
            .done
            .iter()
            .map(|(d, done)| format!("{d}:{done}"))
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// The composition and the tuning as played, their text, changed by `set`.
struct Settings {
    data: MemoryData,
    composition: String,
    tuning: String,
}

impl Settings {
    const COMPOSITION: &str = "games/colony/compositions/colony.ron";
    const TUNING: &str = "games/colony/data/tuning.ron";

    /// `key` set to `value`: the systems and the world composed anew with it,
    /// the settings then, and in how many places it was.
    fn with(&self, key: &str, value: &str) -> Result<(Schedule, World, Self, usize), String> {
        let (composition, tuning, count) = set_both(&self.composition, &self.tuning, key, value)?;
        let data = self
            .data
            .clone()
            .with(Self::COMPOSITION, composition.as_bytes())
            .with(Self::TUNING, tuning.as_bytes());
        let again = compose(Self::COMPOSITION, &data, &mut antwika_cli::host())
            .map_err(|error| format!("{key}: {error:?}"))?;
        let settings = Self {
            data: self.data.clone(),
            composition,
            tuning,
        };
        Ok((again.schedule, again.world, settings, count))
    }
}

/// Whether `world` has what `until` waits for: a note of the number `what`
/// says, or `COMPONENT.FIELD=VALUE`, on anything.
fn come(look: &Look, what: &str) -> Result<bool, String> {
    if let Ok(number) = what.parse::<u32>() {
        let mut notes = look.column("Note").into_iter();
        return Ok(notes.any(|(_, note)| note[2] == number));
    }
    let parts = what
        .split_once('=')
        .and_then(|(of, value)| Some((of.split_once('.')?, value.parse::<u32>().ok()?)));
    let ((component, field), value) =
        parts.ok_or("until NOTE|COMPONENT.FIELD=VALUE [MOST]".to_string())?;
    let id = look.world.component_id(component);
    let schema = id.and_then(|id| look.world.schemas().get(id as usize));
    let (at, _) = schema
        .and_then(|schema| schema.field(field))
        .ok_or(format!("no {component}.{field}"))?;
    let mut all = look.column(component).into_iter();
    Ok(all.any(|(_, words)| words[at as usize] == value))
}

/// A snapshot saved with `save`, and the session's counts beside it.
fn load(file: &str) -> Result<(World, Counts), String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    let counts = std::fs::read_to_string(format!("{file}.look"))
        .map_err(|error| format!("{file}.look: {error}"))?;
    restored(file, &bytes, &counts)
}

/// The world of `bytes` and the session's counts as `counts` has them, from
/// `file`: a snapshot, or a frame of a tape.
fn restored(file: &str, bytes: &[u8], counts: &str) -> Result<(World, Counts), String> {
    let world = decode(bytes).map_err(|error| format!("{file}: {error:?}"))?;
    let mut lines = counts.lines();
    let head: Vec<u64> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|word| word.parse().ok())
        .collect();
    // The slips came later (D-217), and the supplies' stocks (D-235): a
    // snapshot saved before has none.
    let (deepest, founders, sharpened, mended, slipped, harm, last) = match *head.as_slice() {
        [deepest, founders, sharpened, mended] => (deepest, founders, sharpened, mended, 0, 0, 0),
        [
            deepest,
            founders,
            sharpened,
            mended,
            slipped,
            harm,
            last,
            ..,
        ] => (deepest, founders, sharpened, mended, slipped, harm, last),
        _ => return Err(format!("{file}.look: not the session's counts")),
    };
    let stocked = |at: usize| {
        head.get(at)
            .map_or(0, |&count| u32::try_from(count).unwrap_or(u32::MAX))
    };
    let mut stocks = Stocks {
        casks: stocked(7),
        dishes: stocked(8),
        brought: stocked(9),
        drunk: stocked(10),
        taken: stocked(11),
        seen: BTreeMap::new(),
        marked: stocked(12),
        marks: BTreeSet::new(),
    };
    // What lies at the supplies now, as if seen last.
    stocks.seen = Look {
        world: &world,
        words: &Words::load(),
    }
    .stocked();
    stocks.marks = Look {
        world: &world,
        words: &Words::load(),
    }
    .supply_marks();
    let done = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|pair| {
            let (d, done) = pair.split_once(':')?;
            Some((d.parse().ok()?, done.parse().ok()?))
        })
        .collect();
    let mends = Mends {
        done,
        sharpened: u32::try_from(sharpened).unwrap_or(u32::MAX),
        mended: u32::try_from(mended).unwrap_or(u32::MAX),
    };
    let slips = Slips {
        count: u32::try_from(slipped).unwrap_or(u32::MAX),
        harm: u32::try_from(harm).unwrap_or(u32::MAX),
        last: u32::try_from(last).unwrap_or(u32::MAX),
        by: BTreeMap::new(),
    };
    Ok((
        world,
        (
            i32::try_from(deepest).unwrap_or(i32::MAX),
            usize::try_from(founders).unwrap_or(usize::MAX),
            mends,
            slips,
            stocks,
        ),
    ))
}

/// `composition` with every setting `key` given `value`: each `"key":`,
/// or a field `key:` of its own on a line (`seed`), followed by a number.
/// An error if there is none, or `value` is not a number.
fn set_setting(composition: &str, key: &str, value: &str) -> Result<(String, usize), String> {
    value
        .parse::<i64>()
        .map_err(|_| format!("{value}: not a whole number"))?;
    let quoted = format!("\"{key}\":");
    let field = format!("\n    {key}:");
    let needle = if composition.contains(&quoted) {
        quoted
    } else {
        field
    };
    let mut out = String::with_capacity(composition.len());
    let mut rest = composition;
    let mut count = 0;
    while let Some(at) = rest.find(&needle) {
        let after = at + needle.len();
        out.push_str(&rest[..after]);
        let tail = &rest[after..];
        let spaces = tail.len() - tail.trim_start().len();
        let number = tail[spaces..]
            .char_indices()
            .take_while(|&(i, c)| c.is_ascii_digit() || (i == 0 && c == '-'))
            .count();
        if number == 0 {
            rest = tail;
            continue;
        }
        out.push(' ');
        out.push_str(value);
        rest = &tail[spaces + number..];
        count += 1;
    }
    out.push_str(rest);
    if count == 0 {
        return Err(format!("no setting {key} in the composition"));
    }
    Ok((out, count))
}

/// `set_setting` over the composition and the tuning both: the key
/// changed wherever either names it, an error only if neither does.
fn set_both(
    composition: &str,
    tuning: &str,
    key: &str,
    value: &str,
) -> Result<(String, String, usize), String> {
    let one = set_setting(composition, key, value);
    let two = set_setting(tuning, key, value);
    match (one, two) {
        (Err(error), Err(_)) => Err(error),
        (one, two) => {
            let (composition, a) = one.unwrap_or((composition.to_string(), 0));
            let (tuning, b) = two.unwrap_or((tuning.to_string(), 0));
            Ok((composition, tuning, a + b))
        }
    }
}

fn main() {
    let games = root();
    let data = MemoryData::new().with_dir(&games, "games");
    // `WORLD=FILE` plays that world file in place of the colony's own
    // (D-455): `packages/games/colony/data/scenes/camp.ron`, the colony
    // on its camp's ground alone, to compare with runs before the map
    // was widened, and to play faster.
    let data = match std::env::var("WORLD") {
        Ok(file) => {
            let world = std::fs::read(&file).expect("the world file reads");
            data.with("games/colony/data/world.ron", world.as_slice())
        }
        Err(_) => data,
    };
    let instance = compose(
        "games/colony/compositions/colony.ron",
        &data,
        &mut antwika_cli::host(),
    )
    .expect("the colony composes");
    // Ticks a second, as the colony plays to be watched (D-271): the
    // time of play the viewer tells is at that rate.
    let per_second = u64::from(instance.composition.ticks_per_second.max(1));
    let mut schedule = instance.schedule;
    // The composition as played, its settings changed by `set` without a
    // rebuild: recomposed, the schedule's systems read the new values,
    // the world played on as it is.
    // And the tuning every system is given (D-390).
    let mut settings = Settings {
        data: data.clone(),
        composition: read_colony(&games, "compositions/colony.ron"),
        tuning: read_colony(&games, "data/tuning.ron"),
    };
    // Those changed, as they were typed, for a tape to have them (D-543).
    let mut set_to: Vec<String> = Vec::new();
    let mut recorder: Option<tape::Recorder> = None;
    let mut tape: Option<tape::Tape> = None;
    // Whether a run stops at the first sign that something is wrong, and the
    // folder the world is saved in then.
    let mut guard: Option<(watch::Watch, Option<String>)> = None;
    let mut world = instance.world;
    let words = Words::load();
    let mut tick: u64 = 0;
    // The deepest level any dwarf has stood on, looked at every
    // `MEND_LOOK` ticks.
    let mut deepest: i32 = 0;
    let mut mends = Mends::default();
    let mut slips = Slips::default();
    let mut stocks = Stocks::default();
    let mut meals = Meals::default();
    // The dwarves the colony began with; the rest came or were born.
    let mut founders = Look {
        world: &world,
        words: &words,
    }
    .dwarves()
    .len();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    println!("the colony is ready; tick 0\n»");
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let parts: Vec<&str> = line.split_whitespace().collect();
        let Some(&command) = parts.first() else {
            continue;
        };
        let args = &parts[1..];
        let out = match command {
            "go" | "until" => {
                let number = |at: usize| args.get(at).and_then(|v| v.parse::<u64>().ok());
                // `until WHAT [MOST]`: till that has come to pass (D-543).
                let until = (command == "until").then(|| args.first().copied().unwrap_or(""));
                let most = if until.is_some() {
                    number(1)
                } else {
                    number(0)
                };
                let ticks = most.unwrap_or(if until.is_some() { 108_000 } else { 300 });
                let before = glance(&Look {
                    world: &world,
                    words: &words,
                });
                let slipped_before = slips.count;
                // In short runs, so that each job done at a mending
                // recipe is seen (D-201).
                let mut left = ticks;
                let mut signs: Vec<String> = Vec::new();
                while left > 0 && signs.is_empty() {
                    let run = left.min(MEND_LOOK);
                    // No farther than the tape's next frame (D-543).
                    let due = recorder.as_ref().map(|tape| tape.due(world.tick()));
                    let run = run.min(due.unwrap_or(run));
                    let began = world.tick();
                    world = run_ticks(world, &schedule, None, run).expect("the colony runs");
                    left -= run;
                    let look = Look {
                        world: &world,
                        words: &words,
                    };
                    mends.note(&look);
                    slips.note(&look);
                    stocks.note(&look);
                    meals.note(&look);
                    // Looked at in the same short runs, so that how deep
                    // the colony went does not hang on the steps it is
                    // played in.
                    deepest = look
                        .dwarves()
                        .into_iter()
                        .map(|d| look.walker(d).2)
                        .fold(deepest, i32::max);
                    let now = world.tick();
                    if let Some(tape) = recorder.as_mut().filter(|_| due == Some(run)) {
                        let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
                        tape.frame(now, encode(&world), &counts);
                    }
                    if let Some((watch, _)) = guard.as_mut()
                        && now / watch::LOOK != began / watch::LOOK
                    {
                        let seen = watch.look(&look, now).into_iter();
                        signs.extend(seen.map(|sign| format!("STOP {sign}")));
                    }
                    if let Some(what) = until {
                        match come(&look, what) {
                            Ok(true) => signs.push(format!("{what} has come")),
                            Ok(false) => {}
                            Err(error) => signs.push(error),
                        }
                    }
                }
                tick = world.tick();
                let mut out = format!(
                    "tick {tick} ({}m{:02}s of play)\n",
                    tick / per_second / 60,
                    tick / per_second % 60
                );
                let stopped = signs.iter().any(|sign| sign.starts_with("STOP"));
                for sign in signs {
                    out.push_str(&format!("  {sign}\n"));
                }
                if let Some((_, Some(dir))) = guard.as_ref().filter(|_| stopped) {
                    let file = format!("{dir}/stop{tick}.snap");
                    let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
                    let kept = std::fs::write(&file, encode(&world))
                        .and_then(|()| std::fs::write(format!("{file}.look"), counts));
                    out.push_str(&match kept {
                        Ok(()) => format!("  kept in {file}\n"),
                        Err(error) => format!("  {file}: {error}\n"),
                    });
                }
                if slips.count > slipped_before {
                    out.push_str(&format!(
                        "  {} slip(s) on wet floor ({} in all, {} harm)\n",
                        slips.count - slipped_before,
                        slips.count,
                        slips.harm
                    ));
                }
                changes(
                    &before,
                    &Look {
                        world: &world,
                        words: &words,
                    },
                    &mut out,
                );
                out
            }
            // The colony's sound, played on and written to a WAV file.
            "listen" => {
                let out = listen::listen(&games, &mut world, &schedule, per_second, args);
                tick = world.tick();
                out
            }
            // How often each of the colony's sounds is heard.
            "sounds" => {
                let out = listen::sounds(&games, &mut world, &schedule, args);
                tick = world.tick();
                out
            }
            "time" => format!(
                "tick {tick} ({}m{:02}s of play)\n",
                tick / per_second / 60,
                tick / per_second % 60
            ),
            // Plays N ticks timing each system, and lists where the time
            // went, most first: what to speed up (the skill's pace).
            "profile" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let mut timings = Timings::default();
                let began = std::time::Instant::now();
                for _ in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut timings).expect("the colony runs");
                }
                let wall = began.elapsed();
                tick += ticks;
                let total: std::time::Duration = timings.ranked().iter().map(|r| r.1).sum();
                let mut out = format!(
                    "{ticks} ticks in {:.2}s, {:.0} ticks a second; systems' time {:.2}s\n",
                    wall.as_secs_f64(),
                    ticks as f64 / wall.as_secs_f64().max(1e-9),
                    total.as_secs_f64()
                );
                for (name, took, runs) in timings.ranked().into_iter().take(25) {
                    out.push_str(&format!(
                        "  {name:<28} {:>8.3}s {:>5.1}% {runs:>8} runs\n",
                        took.as_secs_f64(),
                        100.0 * took.as_secs_f64() / total.as_secs_f64().max(1e-9)
                    ));
                }
                out
            }
            // Plays N ticks and tells how much of the dwarves' time went in
            // the dark, below out of every burning torch's light (D-483): of
            // all their time, awake or not, and what they were at in it.
            "dark" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let get = |world: &World, name: &str, slot: u32| -> Option<Vec<u32>> {
                    let set = world.set(world.component_id(name)?)?;
                    set.get(slot).map(<[u32]>::to_vec)
                };
                let names = Words::load().doing;
                let (mut all, mut below) = (0_u64, 0_u64);
                let mut dark: BTreeMap<String, u64> = BTreeMap::new();
                let mut torches = (0, 0);
                for _ in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    let slots = |name: &str| -> Vec<u32> {
                        let id = world.component_id(name).expect("the colony's");
                        world.set(id).expect("a column").slots().to_vec()
                    };
                    let set = slots("Torch");
                    let lit: Vec<(Vec<u32>, u32)> = set
                        .iter()
                        .filter_map(|&torch| {
                            let light = get(&world, "Light", torch)?;
                            let at = get(&world, "Tile", torch)?;
                            (light[1] > 0).then_some((at, light[0]))
                        })
                        .collect();
                    torches = (set.len(), lit.len());
                    for slot in slots("Mind") {
                        let (Some(at), Some(rest), Some(mind)) = (
                            get(&world, "Walker", slot),
                            get(&world, "Rest", slot),
                            get(&world, "Mind", slot),
                        ) else {
                            continue;
                        };
                        all += 1;
                        // Its level comes after its step.
                        let level = at[6];
                        if level == 0 {
                            continue;
                        }
                        below += 1;
                        let seen = lit.iter().any(|(tile, radius)| {
                            tile[2] == level
                                && tile[0].abs_diff(at[0]).max(tile[1].abs_diff(at[1])) <= *radius
                        });
                        if !seen {
                            let at_it = match (rest[2], mind[1]) {
                                (1, _) => "asleep".to_string(),
                                (_, 0) => "on its way".to_string(),
                                _ => names[mind[0] as usize].clone(),
                            };
                            *dark.entry(at_it).or_default() += 1;
                        }
                    }
                }
                tick += ticks;
                let share = |of: u64| of * 1000 / all.max(1);
                let mut most: Vec<_> = dark.iter().collect();
                most.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
                let of: Vec<String> = most
                    .into_iter()
                    .take(9)
                    .map(|(name, &count)| format!("{name} {}", share(count)))
                    .collect();
                format!(
                    "{ticks} ticks, {} torches, {} lit; of the dwarves' time, in thousandths: below {}, in the dark {}: {}\n",
                    torches.0,
                    torches.1,
                    share(below),
                    share(dark.values().sum()),
                    of.join(", ")
                )
            }
            // Plays N ticks and counts, of the ticks dwarves were on their
            // way, by task, those held up by another, the steps straight
            // back, and the times one turned elsewhere for the same task
            // before it got there (D-490).
            // N ticks played: who stands by a coffer, at what task and for
            // how long at a time; the beds two sleep in at once; and by
            // task, how much of the time is spent (D-505).
            // How long the dwarves go about stained (D-697): each second the
            // worst stain of each that lives, as the picture has it from 90, 300 and
            // 650, the time spent washing, how long those covered stay so, and what
            // has happened, by the numbers of the notes.
            "stained" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let (mut seen, mut wash, mut bands) = (0_u64, 0_u64, [0_u64; 3]);
                let mut covered: BTreeMap<u32, u64> = BTreeMap::new();
                let mut spells: Vec<u64> = Vec::new();
                let mut told: BTreeMap<u32, u64> = BTreeMap::new();
                for tick in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    let look = Look::of(&world, &words);
                    let now = world.tick();
                    for (_, note) in look.column("Note") {
                        // Who, what, whom, when: an entity is two words.
                        if u64::from(note[5]) + 1 == now {
                            *told.entry(note[2]).or_default() += 1;
                        }
                    }
                    if tick % 15 != 0 {
                        continue;
                    }
                    for (slot, grime) in look.column("Grime") {
                        if look.get("Dead", slot).is_some() {
                            continue;
                        }
                        let worst = grime.iter().copied().max().unwrap_or(0);
                        seen += 1;
                        for (band, from) in bands.iter_mut().zip([90, 300, 650]) {
                            *band += u64::from(worst >= from);
                        }
                        let mind = look.get("Mind", slot).unwrap_or_default();
                        wash += u64::from(mind.first() == Some(&50));
                        if worst >= 650 {
                            *covered.entry(slot).or_default() += 1;
                        } else {
                            spells.extend(covered.remove(&slot));
                        }
                    }
                }
                spells.extend(covered.into_values());
                spells.sort_unstable();
                let share = |of: u64| of * 1000 / seen.max(1);
                format!(
                    "stained {}‰ from 90, {}‰ from 300, {}‰ from 650; washing {}‰; covered {} times, {} s at the median, {} s at the most\nnotes: {told:?}\n",
                    share(bands[0]),
                    share(bands[1]),
                    share(bands[2]),
                    share(wash),
                    spells.len(),
                    spells.get(spells.len() / 2).copied().unwrap_or(0),
                    spells.last().copied().unwrap_or(0),
                )
            }
            "stands" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let set = |world: &World, name: &str| -> BTreeMap<u32, Vec<u32>> {
                    let id = world.component_id(name).expect("the colony's");
                    let view = world.set(id).expect("a column").view();
                    let wide = view.words as usize;
                    let rows = view.values.chunks(wide.max(1)).map(<[u32]>::to_vec);
                    view.slots.iter().copied().zip(rows).collect()
                };
                let mut stood: BTreeMap<u32, (u32, u64)> = BTreeMap::new();
                let mut waits: BTreeMap<u32, Vec<u64>> = BTreeMap::new();
                let mut spent: BTreeMap<u32, u64> = BTreeMap::new();
                let mut shared: BTreeMap<(u32, u32, u32), u64> = BTreeMap::new();
                for _ in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    let tiles = set(&world, "Tile");
                    let coffers: Vec<Vec<u32>> = set(&world, "Coffer")
                        .keys()
                        .filter_map(|slot| tiles.get(slot).cloned())
                        .collect();
                    let (minds, rests) = (set(&world, "Mind"), set(&world, "Rest"));
                    let mut asleep: BTreeMap<(u32, u32, u32), u64> = BTreeMap::new();
                    for (slot, at) in set(&world, "Walker") {
                        let Some(mind) = minds.get(&slot) else {
                            continue;
                        };
                        let here = (at[0], at[1], at[6]);
                        *spent.entry(mind[0]).or_default() += 1;
                        if rests.get(&slot).is_some_and(|rest| rest[2] == 1) {
                            *asleep.entry(here).or_default() += 1;
                        }
                        let by = coffers.iter().any(|coffer| {
                            coffer[2] == here.2
                                && coffer[0].cast_signed().abs_diff(here.0.cast_signed()) <= 1
                                && coffer[1].cast_signed().abs_diff(here.1.cast_signed()) <= 1
                        });
                        let had = stood.get(&slot).copied();
                        if by && at[7] == 0 {
                            let more = had.filter(|had| had.0 == mind[0]).map_or(0, |had| had.1);
                            if more == 100 && std::env::var("TOLD").is_ok() {
                                let look = Look {
                                    words: &words,
                                    world: &world,
                                };
                                eprintln!(
                                    "STUCK {} task {} mind {mind:?} at {here:?}\n{}",
                                    look.name(slot),
                                    mind[0],
                                    dwarf(&look, &look.name(slot), &slips)
                                );
                            }
                            if let Some((task, long)) = had.filter(|had| had.0 != mind[0]) {
                                waits.entry(task).or_default().push(long);
                            }
                            stood.insert(slot, (mind[0], more + 1));
                        } else if let Some((task, long)) = stood.remove(&slot) {
                            waits.entry(task).or_default().push(long);
                        }
                    }
                    for (at, _) in asleep.into_iter().filter(|&(_, many)| many > 1) {
                        *shared.entry(at).or_default() += 1;
                    }
                }
                for (task, long) in stood.into_values() {
                    waits.entry(task).or_default().push(long);
                }
                let mut told = String::from("by a coffer:\n");
                for (task, mut long) in waits {
                    long.sort_unstable();
                    told += &format!(
                        "  {}: {} stood, {} ticks at the median, {} at the most\n",
                        Words::of(&words.doing, task),
                        long.len(),
                        long[long.len() / 2],
                        long[long.len() - 1]
                    );
                }
                told += &format!("two asleep on one tile: {shared:?}\n");
                let all: u64 = spent.values().sum();
                let mut most: Vec<(u64, u32)> = spent.into_iter().map(|(t, n)| (n, t)).collect();
                most.sort_unstable_by(|a, b| b.cmp(a));
                for (many, task) in most {
                    let share = many * 1000 / all.max(1);
                    told += &format!("  {share}‰ {}\n", Words::of(&words.doing, task));
                }
                told
            }
            "walks" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let set = |world: &World, name: &str| -> BTreeMap<u32, Vec<u32>> {
                    let id = world.component_id(name).expect("the colony's");
                    let view = world.set(id).expect("a column").view();
                    let wide = view.words as usize;
                    let rows = view.values.chunks(wide.max(1)).map(<[u32]>::to_vec);
                    view.slots.iter().copied().zip(rows).collect()
                };
                let mut told: BTreeMap<u32, [u64; 7]> = BTreeMap::new();
                let mut minds = set(&world, "Mind");
                let mut heads = set(&world, "Destination");
                let mut walkers = set(&world, "Walker");
                type Step = ((u32, u32), (u32, u32, u32), u32);
                let mut last: BTreeMap<u32, Step> = BTreeMap::new();
                for _ in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    let now = world.tick();
                    let (after, to, at) = (
                        set(&world, "Mind"),
                        set(&world, "Destination"),
                        set(&world, "Walker"),
                    );
                    for (slot, mind) in &after {
                        let (Some(goal), Some(walker)) = (to.get(slot), at.get(slot)) else {
                            continue;
                        };
                        let (Some(before), Some(was), Some(stood)) =
                            (minds.get(slot), heads.get(slot), walkers.get(slot))
                        else {
                            continue;
                        };
                        if goal[2] == 0 || mind[1] != 0 || before[0] != mind[0] {
                            continue;
                        }
                        let counts = told.entry(mind[0]).or_default();
                        counts[0] += 1;
                        let moved = walker[7] != 0;
                        // Due a step, not told to stand, and it took none.
                        let due = stood[3] <= 1 && u64::from(goal[4]) < now;
                        // Beside where it goes it may only wait for its turn.
                        let near = goal[3] == walker[6]
                            && goal[0].cast_signed().abs_diff(walker[0].cast_signed()) <= 1
                            && goal[1].cast_signed().abs_diff(walker[1].cast_signed()) <= 1;
                        counts[1] += u64::from(due && !moved && !near);
                        if due && !moved && !near && std::env::var("TOLD").is_ok() {
                            eprintln!(
                                "HELD {now} #{slot} task {} at {},{},{} goal {:?} route {:?}",
                                mind[0],
                                walker[0],
                                walker[1],
                                walker[6],
                                &goal[..4],
                                set(&world, "Route").get(slot)
                            );
                        }
                        if moved {
                            counts[2] += 1;
                            let step = (walker[4], walker[5]);
                            let back = |(x, y): (u32, u32)| (x.wrapping_neg(), y.wrapping_neg());
                            // Straight back on the same way, for another
                            // goal of the same task, or for another task.
                            let goes = (goal[0], goal[1], goal[3]);
                            if let Some((_, there, task)) =
                                last.get(slot).filter(|before| before.0 == back(step))
                            {
                                let why = if *task != mind[0] {
                                    5
                                } else if *there != goes {
                                    4
                                } else {
                                    3
                                };
                                counts[why] += 1;
                                if std::env::var("TOLD").is_ok() {
                                    eprintln!(
                                        "BACK {now} #{slot} task {} why {why} at {},{},{} goal {goes:?} was {there:?} {task}",
                                        mind[0], walker[0], walker[1], walker[6]
                                    );
                                }
                            }
                            last.insert(*slot, (step, goes, mind[0]));
                        }
                        let elsewhere = (goal[0], goal[1], goal[3]) != (was[0], was[1], was[3]);
                        let turned = was[2] != 0 && before[1] == 0 && elsewhere;
                        counts[6] += u64::from(turned);
                        if turned && std::env::var("TOLD").is_ok() {
                            eprintln!(
                                "TURN {now} #{slot} task {} at {},{},{} from {:?} to {:?}",
                                mind[0],
                                walker[0],
                                walker[1],
                                walker[6],
                                &was[..4],
                                &goal[..4]
                            );
                        }
                    }
                    (minds, heads, walkers) = (after, to, at);
                }
                tick += ticks;
                let mut most: Vec<_> = told.into_iter().collect();
                most.sort_by_key(|&(task, counts)| (std::cmp::Reverse(counts[0]), task));
                let mut out = format!("{ticks} ticks, {} dwarves\n", minds.len());
                for (task, [on, held, steps, back, goal, other, turned]) in
                    most.into_iter().take(12)
                {
                    out.push_str(&format!(
                        "  {:<22} {on:>7} ticks on the way, {held:>6} held up, {steps:>6} steps, back: {back:>4} same way {goal:>4} new goal {other:>4} new task, {turned:>5} turned elsewhere\n",
                        Words::load().doing[task as usize]
                    ));
                }
                out
            }
            // Plays N ticks and counts the tasks taken up, and those of
            // them dropped on the way there or half worked at (D-482).
            "dropped" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(900);
                let set = |world: &World, name: &str| -> BTreeMap<u32, Vec<u32>> {
                    let id = world.component_id(name).expect("the colony's");
                    let set = world.set(id).expect("a column");
                    let view = set.view();
                    let wide = view.words as usize;
                    let rows = view.values.chunks(wide.max(1)).map(<[u32]>::to_vec);
                    view.slots.iter().copied().zip(rows).collect()
                };
                let (mut taken, mut dropped) = (0_u64, BTreeMap::<(u32, u32), u64>::new());
                let mut minds = set(&world, "Mind");
                let mut shares = BTreeMap::new();
                for _ in 0..ticks {
                    let (heads, jobs) = (set(&world, "Destination"), set(&world, "Crafting"));
                    let now = u32::try_from(world.tick()).unwrap_or(0);
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    let after = set(&world, "Mind");
                    for mind in after.values() {
                        let spent = shares.entry(mind[0]).or_insert((0_u64, 0_u64));
                        spent.0 += 1;
                        spent.1 += u64::from(mind[1] != 0);
                    }
                    for (slot, mind) in &after {
                        let Some(was) = minds.get(slot).filter(|was| was[0] != mind[0]) else {
                            continue;
                        };
                        taken += 1;
                        let heading = heads.get(slot).is_some_and(|words| words[2] != 0);
                        let half = jobs
                            .get(slot)
                            .is_some_and(|words| words[0] > 0 && words[2] != now);
                        if heading || half {
                            *dropped.entry((was[0], mind[0])).or_default() += 1;
                        }
                    }
                    minds = after;
                }
                tick += ticks;
                let all: u64 = dropped.values().sum();
                let mut most: Vec<_> = dropped.into_iter().collect();
                most.sort_by_key(|&(pair, count)| (std::cmp::Reverse(count), pair));
                let mut out = format!(
                    "{ticks} ticks, {} dwarves: {taken} tasks taken up, {all} dropped\n",
                    minds.len()
                );
                for ((from, to), count) in most.into_iter().take(14) {
                    let name = |task: u32| Words::load().doing[task as usize].clone();
                    out.push_str(&format!("  {count:>5} {} for {}\n", name(from), name(to)));
                }
                // And what they spent their time at, the first of it in all
                // and the second at work there, in thousandths.
                let whole = ticks * minds.len() as u64;
                let mut spent: Vec<_> = shares.into_iter().collect();
                spent.sort_by_key(|&(_, (all, _))| std::cmp::Reverse(all));
                for (task, (all, there)) in spent.into_iter().take(14) {
                    let share = |of: u64| of * 1000 / whole.max(1);
                    let doing = &Words::load().doing[task as usize];
                    out.push_str(&format!(
                        "  {:>4} {:>4} {doing}\n",
                        share(all),
                        share(there)
                    ));
                }
                out
            }
            // Plays N ticks and says how often dwarves are on one tile.
            "stacked" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(1800);
                let mut stacks = tools::Stacks::default();
                for _ in 0..ticks {
                    tick_timed(&mut world, &schedule, None, &mut Timings::default())
                        .expect("the colony runs");
                    stacks.look(&Look {
                        world: &world,
                        words: &words,
                    });
                }
                tick += ticks;
                stacks.told()
            }
            // Plays N ticks timing each, and says how far the slowest
            // stand above the rest, and what took the time in them: the
            // spikes a player feels as stutter.
            "spikes" => {
                type Spent = Vec<(String, std::time::Duration)>;
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(1800);
                let mut each: Vec<(std::time::Duration, u64, Spent)> = Vec::new();
                for _ in 0..ticks {
                    let mut timings = Timings::default();
                    let began = std::time::Instant::now();
                    tick_timed(&mut world, &schedule, None, &mut timings).expect("the colony runs");
                    let took = began.elapsed();
                    tick += 1;
                    let top = timings
                        .ranked()
                        .into_iter()
                        .take(4)
                        .map(|(name, spent, _)| (name.to_string(), spent))
                        .collect();
                    each.push((took, tick, top));
                }
                let mut sorted: Vec<std::time::Duration> = each.iter().map(|e| e.0).collect();
                sorted.sort();
                let at =
                    |q: f64| sorted[((sorted.len() as f64 - 1.0) * q) as usize].as_secs_f64() * 1e3;
                let mut out = format!(
                    "{ticks} ticks: median {:.2}ms, p90 {:.2}ms, p99 {:.2}ms, max {:.2}ms\n",
                    at(0.5),
                    at(0.9),
                    at(0.99),
                    at(1.0)
                );
                // Which systems are in the slow ticks, and how often.
                let mut by: BTreeMap<String, (u32, std::time::Duration)> = BTreeMap::new();
                each.sort_by_key(|a| std::cmp::Reverse(a.0));
                let slow = each.len().div_ceil(100).max(5);
                for (_, _, top) in each.iter().take(slow) {
                    if let Some((name, spent)) = top.first() {
                        let entry = by.entry(name.clone()).or_default();
                        entry.0 += 1;
                        entry.1 += *spent;
                    }
                }
                out.push_str(&format!("the slowest {slow}, by what took most in each:\n"));
                for (name, (count, spent)) in &by {
                    out.push_str(&format!(
                        "  {name:<28} {count:>4} ticks, {:.2}ms each\n",
                        spent.as_secs_f64() * 1e3 / f64::from(*count)
                    ));
                }
                for (took, at, top) in each.iter().take(8) {
                    let parts: Vec<String> = top
                        .iter()
                        .map(|(name, spent)| format!("{name} {:.1}", spent.as_secs_f64() * 1e3))
                        .collect();
                    out.push_str(&format!(
                        "  tick {at}: {:.2}ms ({})\n",
                        took.as_secs_f64() * 1e3,
                        parts.join(", ")
                    ));
                }
                out
            }
            "save" => match args.first() {
                Some(file) => {
                    let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
                    match std::fs::write(file, encode(&world))
                        .and_then(|()| std::fs::write(format!("{file}.look"), counts))
                    {
                        Ok(()) => format!("saved tick {tick} to {file}\n"),
                        Err(error) => format!("{file}: {error}\n"),
                    }
                }
                None => "save FILE\n".to_string(),
            },
            "load" => match args.first() {
                Some(file) => match load(file) {
                    Ok((loaded, (seen, born, counts, slipped, stock))) => {
                        world = loaded;
                        stocks = stock;
                        tick = world.tick();
                        deepest = seen;
                        founders = born;
                        mends = counts;
                        slips = slipped;
                        format!("loaded tick {tick} from {file}\n")
                    }
                    Err(error) => format!("{error}\n"),
                },
                None => "load FILE\n".to_string(),
            },
            "graft" => match args
                .first()
                .ok_or("graft FILE".to_string())
                .and_then(|file| {
                    // With `-`, the colony as it is (D-543).
                    let (loaded, counts) = if *file == "-" {
                        let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
                        restored("-", &encode(&world), &counts)?
                    } else {
                        load(file)?
                    };
                    // The minds and content as the files have them now.
                    let today = std::fs::read(games.join("colony/data/world.ron"))
                        .map_err(|error| error.to_string())?;
                    let now = data
                        .clone()
                        .with_dir(&games, "games")
                        .with("games/colony/data/world.ron", today.as_slice());
                    let fresh = compose(Settings::COMPOSITION, &now, &mut antwika_cli::host())
                        .map_err(|error| format!("{error:?}"))?;
                    schedule = fresh.schedule;
                    Ok((tools::graft(&loaded, &fresh.world)?, counts))
                }) {
                Ok(((grafted, told), (seen, born, counts, slipped, stock))) => {
                    world = grafted;
                    tick = world.tick();
                    (deepest, founders) = (seen, born);
                    (mends, slips, stocks) = (counts, slipped, stock);
                    format!("grafted at tick {tick}: {told}\n")
                }
                Err(error) => format!("{error}\n"),
            },
            "poke" => tools::poke(&mut world, &words, args),
            "kill" => tools::kill(&mut world, &words, args.first().copied().unwrap_or("")),
            "follow" => {
                let ticks: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(600);
                let who = args.first().copied().unwrap_or_default();
                let (mut out, mut last) = (String::new(), String::new());
                for _ in 0..ticks {
                    let look = Look {
                        world: &world,
                        words: &words,
                    };
                    let Some((doing, at)) = tools::at_what(&look, who) else {
                        out.push_str("nobody of that name\n");
                        break;
                    };
                    if doing != last {
                        out.push_str(&format!("  {} at {at}: {doing}\n", world.tick()));
                        last = doing;
                    }
                    world = run_ticks(world, &schedule, None, 1).expect("the colony runs");
                }
                tick = world.tick();
                out
            }
            // A setting changed on the colony as it plays, everywhere the
            // composition names it, without a rebuild; `set` alone lists
            // what was changed so far.
            "set" => match (args.first(), args.get(1)) {
                (Some(key), Some(value)) => match settings.with(key, value) {
                    Ok((again, fresh, changed, count)) => {
                        (schedule, settings) = (again, changed);
                        // Before the first tick, the world composed anew too:
                        // a seed makes another colony.
                        if tick == 0 {
                            world = fresh;
                        }
                        let change = format!("{key} {value}");
                        if let Some(tape) = &mut recorder {
                            tape.setting(tick, &change);
                        }
                        set_to.push(change);
                        format!("{key} = {value} ({count} places)\n")
                    }
                    Err(error) => format!("{error}\n"),
                },
                _ => "set KEY VALUE\n".to_string(),
            },
            // Stops a run at the first sign of what whole runs were lost to
            // (D-543): `guard on|DIR|off`.
            "guard" => match args.first() {
                Some(&"off") => {
                    guard = None;
                    "unwatched\n".to_string()
                }
                dir => {
                    let dir = dir.filter(|dir| **dir != "on").map(ToString::to_string);
                    let mut watch = watch::Watch::default();
                    let look = Look {
                        world: &world,
                        words: &words,
                    };
                    watch.look(&look, tick);
                    guard = Some((watch, dir));
                    "a run stops at the first sign of trouble\n".to_string()
                }
            },
            // Keeps the run from here on a tape (D-543): `tape FILE [EVERY]`,
            // `tape off`.
            "tape" => match args.first() {
                None => match &recorder {
                    Some(tape) => format!("on {}, every {} ticks\n", tape.name, tape.every),
                    None => "tape FILE [EVERY] | tape off\n".to_string(),
                },
                Some(&"off") => {
                    recorder = None;
                    "no tape\n".to_string()
                }
                Some(file) => {
                    let every = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(900);
                    match tape::Recorder::new(file, every) {
                        Ok(mut new) => {
                            set_to.iter().for_each(|change| new.setting(tick, change));
                            let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
                            new.frame(tick, encode(&world), &counts);
                            recorder = Some(new);
                            format!("on {file} from tick {tick}, every {every} ticks\n")
                        }
                        Err(error) => format!("{error}\n"),
                    }
                }
            },
            // To any tick of a tape (D-543): `at TICK [FILE]`, the file named
            // once; its settings made anew, the colony played on to it.
            "at" => {
                let wanted: Option<u64> = args.first().and_then(|v| v.parse().ok());
                let opened = args.get(1).map(|file| tape::Tape::open(file));
                let failed = match opened {
                    Some(Ok(new)) => {
                        tape = Some(new);
                        None
                    }
                    Some(Err(error)) => Some(error),
                    None => None,
                };
                let found = wanted.zip(tape.as_mut()).and_then(|(wanted, tape)| {
                    let (bytes, counts) = tape.at(wanted)?;
                    Some((wanted, bytes, counts, tape.settings(wanted)))
                });
                match (failed, found) {
                    (Some(error), _) => format!("{error}\n"),
                    (None, None) => "at TICK FILE: no tape, or nothing so early on it\n".into(),
                    (None, Some((wanted, bytes, counts, changes))) => {
                        match restored("the tape", &bytes, &counts) {
                            Ok((loaded, (seen, born, counts, slipped, stock))) => {
                                (deepest, founders) = (seen, born);
                                (mends, slips, stocks) = (counts, slipped, stock);
                                // The settings of that run, and no others.
                                if changes != set_to {
                                    settings = Settings {
                                        data: data.clone(),
                                        composition: read_colony(&games, "compositions/colony.ron"),
                                        tuning: read_colony(&games, "data/tuning.ron"),
                                    };
                                    for change in &changes {
                                        let (key, value) =
                                            change.split_once(' ').unwrap_or(("", ""));
                                        if let Ok((again, _, changed, _)) =
                                            settings.with(key, value)
                                        {
                                            (schedule, settings) = (again, changed);
                                        }
                                    }
                                    set_to = changes;
                                }
                                let from = loaded.tick();
                                let left = wanted.saturating_sub(from);
                                world = run_ticks(loaded, &schedule, None, left)
                                    .expect("the colony runs");
                                tick = world.tick();
                                guard = guard.take().map(|(_, dir)| (watch::Watch::default(), dir));
                                format!("at tick {tick}, from the frame at {from}\n")
                            }
                            Err(error) => format!("{error}\n"),
                        }
                    }
                }
            }
            // The colony played on against the tape it came from (D-543):
            // whether today's code goes another way, and where: `versus TICKS`.
            "versus" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(9000);
                let end = tick + ticks;
                let frames: Vec<u64> = tape.as_ref().map_or(Vec::new(), |tape| {
                    let later = tape.ticks().filter(|&at| at > tick && at <= end);
                    later.collect()
                });
                let mut out = String::new();
                for at in &frames {
                    world = run_ticks(world, &schedule, None, at - tick).expect("the colony runs");
                    tick = *at;
                    let kept = tape.as_mut().and_then(|tape| tape.at(*at));
                    let kept = kept.and_then(|(bytes, _)| decode(&bytes).ok());
                    let Some(kept) = kept else { continue };
                    let (then, now) = (Look::of(&kept, &words), Look::of(&world, &words));
                    let apart = branch::apart(&then, &now);
                    if !apart.is_empty() {
                        out = format!("by tick {at} they have parted, on the tape | now:\n");
                        for (_, told) in apart.iter().take(8) {
                            out.push_str(&format!("  {told}\n"));
                        }
                        break;
                    }
                }
                if frames.is_empty() {
                    out = "no tape, or none of it later: `at TICK FILE` first\n".to_string();
                } else if out.is_empty() {
                    out = format!("as on the tape, every dwarf, till tick {tick}\n");
                }
                out
            }
            // Played on twice from here, as it is and changed (D-543), the
            // colony left where it was: `branch TICKS CHANGE [; CHANGE ...]`,
            // each a `set` or a `poke`.
            "branch" => {
                let ticks: u64 = args.first().and_then(|v| v.parse().ok()).unwrap_or(0);
                let rest = args.get(1..).unwrap_or(&[]).join(" ");
                let mut changed = world.clone();
                let mut played: Option<Schedule> = None;
                let mut now = Settings {
                    data: data.clone(),
                    composition: settings.composition.clone(),
                    tuning: settings.tuning.clone(),
                };
                let mut failed = (ticks == 0 || rest.is_empty()).then(|| {
                    "branch TICKS CHANGE [; CHANGE ...], each a set or a poke".to_string()
                });
                let mut told = String::new();
                for change in rest.split(';').filter(|change| !change.trim().is_empty()) {
                    let parts: Vec<&str> = change.split_whitespace().collect();
                    match parts.as_slice() {
                        ["set", key, value] => match now.with(key, value) {
                            Ok((again, _, settings, count)) => {
                                (played, now) = (Some(again), settings);
                                told.push_str(&format!("{key} = {value} ({count} places)\n"));
                            }
                            Err(error) => failed = Some(error),
                        },
                        ["poke", args @ ..] => {
                            told.push_str(&tools::poke(&mut changed, &words, args));
                        }
                        _ => failed = Some(format!("{change}: no set, nor poke")),
                    }
                }
                match failed {
                    Some(error) => format!("{error}\n"),
                    None => {
                        let after = played.as_ref().unwrap_or(&schedule);
                        let (a, b) = ((&world, &schedule), (&changed, after));
                        told + &branch::compare(a, b, ticks, &words, &words.notes)
                    }
                }
            }
            "quit" => break,
            _ => {
                let look = Look {
                    world: &world,
                    words: &words,
                };
                match command {
                    "dwarves" => dwarves(&look),
                    "dwarf" => dwarf(&look, &args.join(" "), &slips),
                    "map" => map(&look, args),
                    "heat" => heat(&look, args),
                    "tile" => tile(&look, args),
                    "rooms" => rooms(&look),
                    "workshops" => workshops(&look),
                    "furniture" => furniture(&look),
                    "ideas" => ideas(&look),
                    "colony" => colony(&look),
                    "crimes" => crimes(&look),
                    "overlaps" => overlaps(&look),
                    "talk" => talk(&look),
                    "blood" => blood(&look),
                    "fields" => fields(&look, args),
                    "score" => score(&look, deepest, founders, &mends, &slips, &stocks),
                    "raw" => raw(&look, args),
                    "find" => find(&look, &args.join(" ")),
                    "marks" => marks(&look, args),
                    "made" => made(&look),
                    "meals" => {
                        // And the pools: as nature has them, and wells', clean
                        // (D-322).
                        let pools = look.column("Pool");
                        let clean = pools.iter().filter(|(_, p)| p.first() == Some(&1)).count();
                        format!(
                            "{}  pools: {} as nature has them, {} clean\n",
                            meals.show(),
                            pools.len() - clean,
                            clean
                        )
                    }
                    other => format!("unknown command {other}\n"),
                }
            }
        };
        // What is changed by hand is a frame of the tape's own (D-543).
        if let Some(tape) = &mut recorder
            && matches!(command, "poke" | "kill" | "graft" | "load")
        {
            let counts = counts_told((deepest, founders), &mends, &slips, &stocks);
            tape.frame(tick, encode(&world), &counts);
        }
        let _ = write!(stdout, "> {line}\n{out}»\n");
        let _ = stdout.flush();
    }
}
