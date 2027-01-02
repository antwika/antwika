//! What is called out beside those who fight (D-688): as a blow lands, what it was,
//! where it landed and how bad; or that it landed on nothing, or was got out of the way
//! of. The moves are the game's own, by their names, so that one more is called out by
//! itself. Never many at once, however many fight: one for each who is struck, and but
//! a few in all.

use crate::broadcast::Eyes;
use crate::card::{popped, wide};
use crate::sheet::{column, word};
use crate::vary::mixed;
use antwika_domain::entity::Entity;
use antwika_gui::{CELL, FONT, Rect, unit};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use std::collections::BTreeMap;

/// How long one is seen, in seconds; for how many ticks after a blow it may be known
/// where it landed; how soon one on the same one may be in place of another; and how
/// many may come how close upon each other.
const LASTS: f32 = 1.5;
const LANDS: u64 = 4;
const SPARED: u64 = 9;
const CLOSE: (u64, usize) = (6, 2);
/// How many are seen at once, on a wide screen and on a tall one; and how many there may
/// be for one more that hit nothing.
const SEEN: (usize, usize) = (4, 3);
const FEW: usize = 2;
/// How many ticks gone by since it last looked make it look anew.
const LEAPT: u64 = 8;

/// One who fights, as it was last looked at.
#[derive(Clone, Debug, Default, PartialEq)]
struct Was {
    act: u32,
    until: u32,
    struck: u32,
    /// Whether what it does now has landed, and when it last was out of the way.
    met: bool,
    weaved: Option<u64>,
    /// Its hurt parts, each how well it is and what is wrong with it.
    hurts: BTreeMap<String, (u32, String)>,
}

/// What is called out: when, beside whom, who did it, what it was, and what came of it.
#[derive(Clone, Debug, PartialEq)]
struct Call {
    when: u64,
    who: Entity,
    by: Entity,
    told: String,
    said: String,
    landed: bool,
}

/// What has been called out of late.
#[derive(Clone, Debug, Default)]
pub(crate) struct Calls {
    looked: Option<u64>,
    was: BTreeMap<u32, Was>,
    kept: Vec<Call>,
}

/// One of `lines`, by `lot`.
fn one(lines: &[String], lot: u32) -> Option<String> {
    let at = (mixed(lot) as usize).checked_rem(lines.len())?;
    lines.get(at).cloned()
}

/// `text` with its first letter a capital.
fn capital(text: &str) -> String {
    crate::broadcast::sentence(text)
}

impl Calls {
    /// Looks at those who fight in `eyes`' world, once a tick.
    pub(crate) fn look(&mut self, eyes: &Eyes<'_>) {
        let now = eyes.world.tick();
        if self.looked == Some(now) {
            return;
        }
        let from = self.looked.replace(now);
        // At another moment, what was is no measure of what is.
        let on = from.is_some_and(|from| (from..=from + LEAPT).contains(&now));
        if !on {
            self.was.clear();
        }
        self.kept
            .retain(|call| call.when <= now && call.when + 60 > now);
        let Some(deeper) = eyes.deeper() else { return };
        let (fights, calls) = (&deeper.fights, &deeper.fights.calls);
        let of = fights.component.as_str();
        let get = |slot: u32, field: &str| word(eyes.world, of, slot, field).unwrap_or(0);
        let all = column(eyes.world, of, &fights.ended).into_iter();
        let all = all.filter(|it| it.1 == 0 && !calls.moves.is_empty());
        let named = |act: u32| calls.moves.get((act as usize).checked_sub(1)?);
        let strikes = |act: u32| named(act).is_some_and(|it| it.strikes > 0);
        let mut is: BTreeMap<u32, Was> = BTreeMap::new();
        for (slot, _) in all {
            let was = self.was.get(&slot);
            let (act, until) = (get(slot, &calls.act), get(slot, &calls.until));
            let same = was.filter(|was| (was.act, was.until) == (act, until));
            let weaves = named(act).is_some_and(|it| it.name == calls.dodged.0);
            let hurts = eyes.hurts(slot).into_iter();
            is.insert(
                slot,
                Was {
                    act,
                    until,
                    struck: get(slot, &fights.struck),
                    met: same.is_some_and(|was| was.met),
                    weaved: weaves.then_some(now).or(was.and_then(|was| was.weaved)),
                    hurts: hurts
                        .map(|(part, well, what)| (part, (well, what)))
                        .collect(),
                },
            );
        }
        for (&slot, was) in &self.was {
            let Some(it) = is.get_mut(&slot) else {
                continue;
            };
            let changed = (was.act, was.until) != (it.act, it.until);
            let landed = it.struck > was.struck;
            it.met |= landed && !changed;
            let act = if strikes(was.act) { was.act } else { it.act };
            // One it was kept from doing is no miss.
            let over = changed && !was.met && now >= u64::from(was.until);
            if !strikes(act) || !(landed || over) {
                continue;
            }
            let who = eyes.entity(get(slot, &fights.foe));
            let lot = mixed(slot ^ (now as u32).rotate_left(9));
            let name = named(act).map_or("", |it| it.name.as_str());
            let words = calls.words.get(name).map_or(&[][..], |words| &words[..]);
            let weaved = self.was.get(&who.slot).and_then(|it| it.weaved);
            let dodged = weaved.is_some_and(|at| at + LEAPT > now);
            let told = match (landed, dodged) {
                (true, _) => one(words, lot).or_else(|| Some(format!("{}!", capital(name)))),
                (_, true) => one(&calls.dodged.1, lot),
                _ => one(&calls.missed, lot),
            };
            let call = told.map(|told| Call {
                when: now,
                who,
                by: eyes.entity(slot),
                told,
                said: String::new(),
                landed,
            });
            call.into_iter().for_each(|call| add(&mut self.kept, call));
        }
        // And where it landed, as that is known: what is worse than it was.
        for (slot, it) in &is {
            let Some(was) = self.was.get(slot) else {
                continue;
            };
            let worse = it.hurts.iter().filter_map(|(part, (well, what))| {
                let (before, had) = was
                    .hurts
                    .get(part)
                    .map_or((100, ""), |it| (it.0, &it.1[..]));
                let new = what != had && !what.is_empty();
                (*well < before).then(|| (before - well, part, new.then_some(what)))
            });
            let Some((harm, part, wound)) = worse.max() else {
                continue;
            };
            let mut calls_ = self.kept.iter_mut().rev();
            let call = calls_.find(|call| {
                call.who.slot == *slot
                    && call.landed
                    && call.said.is_empty()
                    && call.when + LANDS >= now
            });
            let bad = calls
                .harms
                .iter()
                .find(|bad| harm >= bad.0)
                .map(|bad| &bad.1);
            call.zip(wound.or(bad)).into_iter().for_each(|(call, bad)| {
                call.said = format!("{}: {bad}", capital(part));
            });
        }
        self.was = is;
    }

    /// Draws them over `level` as `camera` sees it on a screen of `size`, each beside
    /// whom it is of, where `place` has that, on the side away from who did it.
    pub(crate) fn draw(
        &self,
        overlay: &mut Overlay,
        (camera, size, level): (&Camera, (f32, f32), i32),
        since: &dyn Fn(u64) -> f32,
        place: &dyn Fn(Entity) -> Option<((f32, f32), i32)>,
    ) {
        let k = unit(size) * FONT;
        let most = if size.1 > size.0 { SEEN.1 } else { SEEN.0 };
        let there = |who: Entity| place(who).filter(|it| it.1 == level).map(|it| it.0);
        let on = self.kept.iter().rev().filter_map(|call| {
            let age = since(call.when);
            let at = there(call.who).filter(|_| (0.0..LASTS).contains(&age))?;
            let x = (at.0 - camera.center.0) * camera.zoom + size.0 / 2.0;
            let y = (at.1 - camera.center.1) * camera.zoom + size.1 / 2.0;
            let seen = (0.0..size.0).contains(&x) && (0.0..size.1).contains(&y);
            let from = there(call.by).map_or(0.0, |by| at.0 - by.0);
            seen.then_some((call, age, (x, y), from))
        });
        let mut taken: Vec<Rect> = Vec::new();
        for (call, age, (x, y), from) in on.take(most) {
            // One straight over another: to either side.
            let right = from > 0.1 || from.abs() <= 0.1 && call.who.slot.is_multiple_of(2);
            let (large, small, pad) = (1.7 * k, 1.1 * k, 3.0 * k);
            let w = wide(&call.told, large).max(wide(&call.said, small)) + pad * 2.0;
            let under = CELL.1 * large + 2.0 * k;
            let more = if call.said.is_empty() {
                0.0
            } else {
                CELL.1 * small + 1.0 * k
            };
            let h = under + more + 4.0 * k;
            let aside = camera.zoom * 0.55 + 2.0 * k;
            let left = if right { x + aside } else { x - aside - w };
            let (low, high) = (24.0 * k, (size.1 * 0.74 - h).max(24.0 * k));
            let mut rect = Rect {
                x: left.clamp(2.0 * k, (size.0 - w - 2.0 * k).max(2.0 * k)),
                y: (y - h * 0.7 - age * 5.0 * k).clamp(low, high),
                w,
                h,
            };
            // With no room beside it, over its head, not over it.
            let over = rect.x < x + aside * 0.8 && rect.x + w > x - aside * 0.8;
            if over {
                rect.y = (y - aside - h).max(low);
            }
            // Over those that are there, not on them.
            let meets = |one: &Rect, other: &Rect| {
                let across = one.x < other.x + other.w && other.x < one.x + one.w;
                across && one.y < other.y + other.h && other.y < one.y + one.h
            };
            for _ in 0..taken.len() {
                let on = taken.iter().find(|other| meets(&rect, other));
                rect.y = on.map_or(rect.y, |on| on.y - h - k);
            }
            let share = ((LASTS - age) / 0.3).min(1.0);
            let shown = (255.0 * share) as u8;
            let ink = if call.landed {
                [255, 226, 110]
            } else {
                [190, 208, 232]
            };
            let pop = popped(age, 0.0).max(0.05);
            overlay.fill(
                (rect.x, rect.y),
                (w, h),
                [16, 12, 24, (190.0 * share) as u8],
            );
            let edge = if right { rect.x } else { rect.x + w - 1.5 * k };
            overlay.fill(
                (edge, rect.y),
                (1.5 * k, h),
                [ink[0], ink[1], ink[2], shown],
            );
            let from = (rect.x + pad, rect.y + 3.0 * k);
            let told = [ink[0], ink[1], ink[2], shown];
            overlay.text(from, large * pop.min(1.0), told, &call.told);
            let under = (from.0, from.1 + under);
            overlay.text(under, small, [240, 236, 228, shown], &call.said);
            taken.push(rect);
        }
    }
}

/// `call` to those `kept`, if there is room for one more.
fn add(kept: &mut Vec<Call>, call: Call) {
    let now = call.when;
    let young = |it: &&Call, ticks: u64| it.when + ticks > now;
    let close = kept.iter().filter(|it| young(it, CLOSE.0)).count();
    let same = kept
        .iter()
        .rposition(|it| it.who == call.who && it.when + 15 > now);
    let old = same.map(|at| &kept[at]);
    let yields = old.is_none_or(|old| !young(&old, SPARED) || (call.landed && !old.landed));
    let about = kept.iter().filter(|it| young(it, 20)).count();
    if close >= CLOSE.1 || !yields || (!call.landed && about >= FEW) {
        return;
    }
    same.into_iter().for_each(|at| {
        kept.remove(at);
    });
    kept.push(call);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::tests::{colony, looking, set};
    use antwika_domain::world::World;

    /// A fight of all but the last of the camp, all at the first but that one.
    struct Ring {
        world: World,
        assets: crate::Assets,
        who: Vec<Entity>,
        calls: Calls,
    }

    impl Ring {
        fn new() -> Self {
            let (world, assets) = colony();
            let eyes = looking(&world, &assets);
            let who = eyes.people().into_iter().map(|it| eyes.entity(it));
            let mut who: Vec<Entity> = who.collect();
            who.truncate(5);
            let mut ring = Self {
                world,
                assets,
                who,
                calls: Calls::default(),
            };
            for at in 0..5 {
                let foe = ring.who[usize::from(at == 0)].slot as i32;
                ring.does(
                    at,
                    &[("foe", foe), ("fight", 7), ("side", i32::from(at == 0))],
                );
            }
            ring.at(1000);
            assert!(ring.told().is_empty());
            ring
        }

        fn does(&mut self, who: usize, fields: &[(&str, i32)]) {
            set(&mut self.world, self.who[who], "Fighter", fields);
        }

        /// Looked at on the tick `tick`.
        fn at(&mut self, tick: u64) {
            self.world.set_tick(tick);
            let eyes = looking(&self.world, &self.assets);
            self.calls.look(&eyes);
            self.calls.look(&eyes);
        }

        fn told(&self) -> Vec<(usize, String, bool)> {
            let kept = self.calls.kept.iter();
            let of = |who: Entity| self.who.iter().position(|it| *it == who).unwrap();
            kept.map(|it| (of(it.who), format!("{} {}", it.told, it.said), it.landed))
                .collect()
        }
    }

    #[test]
    fn a_blow_is_called_by_what_it_was_and_where_it_landed() {
        let mut ring = Ring::new();
        // Four of the first move there is, a punch, and a bite; the punch lands.
        ring.does(0, &[("act", 1), ("since", 1000), ("until", 1006)]);
        ring.at(1001);
        ring.does(0, &[("struck", 1)]);
        ring.at(1003);
        let told = ring.told();
        assert_eq!(told.len(), 1);
        assert!(
            told[0].0 == 1 && ["Punch! ", "Pow! "].contains(&&told[0].1[..]),
            "{told:?}"
        );
        // Where, a tick after: sore is told by how much, a wound by what it is.
        let hand = {
            let eyes = looking(&ring.world, &ring.assets);
            let parts = crate::sheet::parts(eyes.world, eyes.inspect, ring.who[1].slot);
            let id = eyes.world.component_id("Hand").unwrap();
            let hands = eyes.world.set(id).unwrap();
            eyes.entity(
                parts
                    .into_iter()
                    .find(|&it| hands.get(it).is_some())
                    .unwrap(),
            )
        };
        let well = crate::sheet::word(&ring.world, "Health", hand.slot, "most").unwrap() as i32;
        set(&mut ring.world, hand, "Health", &[("amount", well / 2)]);
        ring.at(1004);
        assert!(
            ring.told()[0].1.ends_with("Hand: ouch!"),
            "{:?}",
            ring.told()
        );
        // Over, having landed, it is no miss.
        ring.does(0, &[("act", 0), ("until", 0)]);
        ring.at(1007);
        assert_eq!(ring.told().len(), 1);
        // The next, a kick, later, with a cut for it, in place of the first.
        ring.does(0, &[("act", 2), ("until", 1020)]);
        ring.at(1013);
        ring.does(0, &[("struck", 2)]);
        set(&mut ring.world, hand, "Health", &[("amount", well / 2 - 1)]);
        set(&mut ring.world, hand, "Wound", &[("kind", 2)]);
        ring.at(1014);
        let told = ring.told();
        assert!(
            told.len() == 1 && told[0].1.ends_with("Hand: cut"),
            "{told:?}"
        );
    }

    #[test]
    fn what_lands_on_nothing_is_called_too_and_never_many_at_once() {
        let mut ring = Ring::new();
        // At one that stands there, a miss; at one that weaves, dodged.
        ring.does(0, &[("act", 1), ("until", 1006)]);
        ring.at(1002);
        ring.does(0, &[("act", 0), ("until", 0)]);
        ring.at(1006);
        assert!(
            ["Miss! ", "Whiff! "].contains(&&ring.told()[0].1[..]),
            "{:?}",
            ring.told()
        );
        ring.does(0, &[("act", 1), ("until", 1036)]);
        ring.does(1, &[("act", 8), ("until", 1036)]);
        ring.at(1032);
        ring.at(1034);
        ring.does(0, &[("act", 0), ("until", 0)]);
        ring.at(1036);
        let last = ring.told().pop().unwrap();
        assert!(
            ["Dodged! ", "Too slow! "].contains(&&last.1[..]) && !last.2,
            "{last:?}"
        );
        // Struck while it was about to, it did not miss.
        ring.does(0, &[("act", 1), ("until", 1090)]);
        ring.at(1082);
        ring.at(1084);
        ring.does(0, &[("act", 9), ("until", 1089)]);
        ring.at(1085);
        assert!(
            ring.told().iter().all(|it| it.0 != 1 || it.1 != "Miss! "),
            "{:?}",
            ring.told()
        );
        // All four strike the first at once: one is called, and none on top of it.
        for who in 1..5 {
            ring.does(who, &[("act", 2), ("until", 1210)]);
        }
        ring.at(1202);
        ring.at(1203);
        (1..5).for_each(|who| ring.does(who, &[("struck", 1)]));
        ring.at(1205);
        assert_eq!(ring.told().iter().filter(|it| it.2).count(), 1);
        // At another moment of the world nothing is made of what was.
        ring.does(1, &[("struck", 9)]);
        ring.at(300);
        assert!(ring.told().is_empty());
        // Nor is anything, where no moves are known of.
        let cast = ring.assets.appearance.inspect.as_mut().unwrap();
        let deeper = cast.broadcast.as_mut().unwrap().deeper.as_mut().unwrap();
        deeper.fights.calls.moves.clear();
        ring.does(1, &[("struck", 10)]);
        ring.at(301);
        assert!(ring.told().is_empty());
    }

    #[test]
    fn they_stand_beside_those_they_are_of_apart_and_in_view_on_any_screen() {
        let who = |slot: u32| Entity::new(slot, 0);
        let call = |of: u32, by: u32, said: &str| Call {
            when: 100,
            who: who(of),
            by: who(by),
            told: "Headlong!".into(),
            said: said.into(),
            landed: of != 3,
        };
        let calls = Calls {
            kept: vec![
                call(1, 2, "Left hand: deep cut"),
                call(2, 1, ""),
                call(3, 3, ""),
                call(4, 1, ""),
                call(5, 1, "Nose: ow"),
                call(9, 1, ""),
            ],
            ..Calls::default()
        };
        // All but on one another, and the last far off.
        let place = |it: Entity| {
            let x = if it.slot == 9 {
                900.0
            } else {
                10.0 + it.slot as f32 * 0.4
            };
            Some(((x, 10.0), 0))
        };
        for (size, most) in [((960.0, 540.0), 4), ((390.0, 844.0), 3)] {
            let camera = Camera {
                center: (11.0, 10.0),
                zoom: 60.0,
            };
            let drawn = |age: f32, level: i32| {
                let mut overlay = Overlay::default();
                calls.draw(&mut overlay, (&camera, size, level), &|_| age, &place);
                let quads = overlay.quads().iter().filter(|it| it.glyph.is_none());
                quads.map(|it| (it.at, it.size)).collect::<Vec<_>>()
            };
            // A back and an edge each.
            let shown = drawn(0.5, 0);
            assert_eq!(shown.len(), most * 2, "{size:?}");
            let backs: Vec<_> = shown.iter().step_by(2).collect();
            for (nth, (at, its)) in backs.iter().enumerate() {
                assert!(at.0 >= 0.0 && at.0 + its.0 <= size.0);
                for (other, of) in &backs[nth + 1..] {
                    let beside = at.0 + its.0 <= other.0 || other.0 + of.0 <= at.0;
                    let over = at.1 + its.1 <= other.1 || other.1 + of.1 <= at.1;
                    assert!(beside || over, "{backs:?}");
                }
            }
            assert!(drawn(2.0, 0).is_empty() && drawn(0.5, 3).is_empty());
        }
    }
}
