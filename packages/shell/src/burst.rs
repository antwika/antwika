//! What flies when something happens (D-562): blood, dust, chips of rock and
//! sparks, and, at each blow that lands in a fight (D-584), the sound of it. It is thrown once, from where a thing happened, and comes to lie on
//! the floor or is flung on a wall (D-573, D-613); the world knows nothing of it.

use crate::broadcast::{Event, Eyes};
use crate::card::{popped, rimmed};
use crate::sheet::column;
use crate::vary::mixed;
use antwika_domain::entity::Entity;
use antwika_gui::{FONT, unit};
use antwika_render_wgpu::appearance::Burst;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use std::collections::{BTreeMap, BTreeSet};

/// How long what flies is seen, in seconds, and of that how long it flies.
const LASTS: f32 = 2.4;
/// And how long blood, teeth and tufts of beard are left lying.
const LIES: f32 = 25.0;
const FLIES: f32 = 0.55;
/// How hard it falls, in tiles a second a second.
const FALLS: f32 = 9.0;
/// How long the sound of a blow is seen, in seconds.
const SOUND: f32 = 0.45;
/// The most tiles off anything is thrown.
const FAR: i32 = 3;

/// The sounds blows make, one after another.
const SOUNDS: [&str; 8] = [
    "POW!", "BAM!", "CRACK!", "OOF!", "THUD!", "SMACK!", "KRAK!", "WHAM!",
];

/// The red of blood, as it lies in the world's own pools, and that of its edge.
const BLOOD: [u8; 3] = [179, 33, 43];
const EDGE: [u8; 3] = [124, 21, 34];

fn colours(burst: Burst) -> [[u8; 3]; 3] {
    match burst {
        Burst::Blood => [BLOOD, BLOOD, [212, 71, 74]],
        Burst::Gibs => [[206, 74, 84], [240, 226, 206], [150, 30, 44]],
        Burst::Dust => [[176, 160, 140], [140, 126, 112], [206, 194, 172]],
        Burst::Chips => [[120, 110, 106], [84, 78, 80], [160, 150, 140]],
        Burst::Sparks => [[255, 226, 120], [255, 170, 60], [255, 250, 210]],
        Burst::Teeth => [[250, 244, 226], [228, 216, 190], [255, 255, 250]],
        Burst::Hair => [[165, 74, 34], [184, 144, 46], [80, 72, 84]],
        Burst::Water => [[120, 184, 236], [76, 143, 208], [214, 238, 255]],
    }
}

fn lasts(burst: Burst) -> f32 {
    match burst {
        Burst::Blood | Burst::Gibs | Burst::Teeth | Burst::Hair => LIES,
        _ => LASTS,
    }
}

/// From none to all, drawn by `seed` and `salt`.
fn drawn(seed: u32, salt: u32) -> f32 {
    (mixed(seed ^ salt.wrapping_mul(0x9e37_79b9)) % 1000) as f32 / 999.0
}

/// How far from where it began a bit comes down, in tiles, if nothing is in its way:
/// any way, or about the way it was struck, `away`, and then farther (D-613). Of that it
/// falls as `own` has it, which all that was thrown at once shares: in a few jets, each
/// its own way and its own length, a clump of it right by the wound, and some astray, so
/// that no two are alike (D-639).
fn reach(seed: u32, own: u32, burst: Burst, away: Option<(f32, f32)>) -> (f32, f32) {
    let away = away.filter(|_| lasts(burst) > LASTS);
    let (turn, far) = match away {
        Some((east, south)) => {
            let way = south.atan2(east);
            let share = drawn(seed, 8);
            // To each side of the way, as often near it as far off it, or nearer.
            let aside = |wide: f32| (drawn(seed, 1) + drawn(seed, 7) - 1.0) * wide;
            // Most of it short, and the least of it far.
            let far = drawn(seed, 2).powf(1.25);
            if share < 0.26 {
                (way + aside(2.2), far * 0.45)
            } else if share < 0.34 {
                (way + aside(3.0), far * 1.1)
            } else {
                let jet = 20 + (share * 1000.0) as u32 % 4;
                let long = 0.7 + drawn(own, jet + 4) * 1.5;
                (way + drawn(own, jet) * 1.7 - 0.85 + aside(0.3), far * long)
            }
        }
        None => (
            drawn(seed, 1) * std::f32::consts::TAU,
            drawn(seed, 2) * 0.95,
        ),
    };
    let far = if away.is_some() { 0.12 } else { 0.25 } + far;
    let (wide, deep) = if burst == Burst::Dust {
        (0.7, 0.4)
    } else {
        (1.0, 0.55)
    };
    (turn.cos() * far * wide, turn.sin() * far * deep)
}

/// A drop `wide` pixels of the art wide, flung `off` from where it came from: each of
/// those it breaks into along its way, by how far on in such pixels, both ways, and how
/// large it is of its size (D-613). The way bends, some of them are missing, and none is
/// as large as the next (D-639); most just fall, and are one.
fn streak(seed: u32, off: (f32, f32), wide: f32) -> impl Iterator<Item = ((f32, f32), f32)> {
    let far = off.0.hypot(off.1);
    let way = (off.0 / far.max(1e-3), off.1 / far.max(1e-3));
    let drawn_out = (drawn(seed, 9) * 1.8 - 0.5).max(0.0);
    let long = ((far - 0.25) * 11.0).clamp(0.0, 11.0) * (0.5 + wide / 8.0) * drawn_out;
    let many = (long / (wide * 0.45).max(1.2)).ceil().min(6.0) as u8;
    let bend = (drawn(seed, 10) - 0.5) * 1.1;
    (0..=many).filter_map(move |nth| {
        let own = |salt: u32| drawn(seed, 30 + u32::from(nth) * 3 + salt);
        // The first is where it fell.
        if nth == 0 {
            return Some(((0.0, 0.0), 1.0));
        }
        let along = f32::from(nth) / f32::from(many);
        let on = long * (along + own(0) * 0.2);
        let aside = long * bend * along * along + (own(1) - 0.5) * wide * 0.7;
        let at = (way.0 * on - way.1 * aside, way.1 * on + way.0 * aside);
        (own(2) > 0.25).then_some((at, (1.0 - 0.7 * along) * (0.45 + 0.6 * own(2))))
    })
}

/// How wide a drop of blood is, in pixels of the art: most are specks, and a few large
/// (D-639), and those no thick blots (D-681).
fn width(seed: u32) -> f32 {
    0.9 + drawn(seed, 4).powi(3) * 4.4 + drawn(seed, 6)
}

/// Where a bit thrown `by` so far from `from` comes to lie, and whether that is
/// on the face of a wall (D-573): on open floor where it falls; else on the wall
/// to its north, whose face is seen, or on the floor by whatever stopped it.
fn landed(
    from: (f32, f32),
    by: (f32, f32),
    height: f32,
    solid: &dyn Fn((i32, i32)) -> bool,
) -> ((f32, f32), bool) {
    let tile = |at: (f32, f32)| (at.0.floor() as i32, at.1.floor() as i32);
    let along = |share: f32| (from.0 + by.0 * share, from.1 + by.1 * share);
    let goal = along(1.0);
    // Thrown north it is still in the air by the wall, and strikes it, though it
    // would have come down before it.
    let north = along(1.8);
    let (x, y) = tile(north);
    if y < tile(from).1 && solid((x, y)) && !solid((x, y + 1)) {
        return ((north.0, y as f32 + 0.64 + 0.3 * height), true);
    }
    if !solid(tile(goal)) {
        return (goal, false);
    }
    let steps = (0..10_u8).rev().map(|step| along(f32::from(step) / 10.0));
    let last = steps.into_iter().find(|&at| !solid(tile(at)));
    (last.unwrap_or(from), false)
}

/// A bit thrown: its draw, and where it comes to lie, on a wall or not.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bit {
    seed: u32,
    to: (f32, f32),
    wall: bool,
}

/// What was thrown at once, from where it was then: it stays there, whoever it
/// came from goes on (D-573).
#[derive(Clone, Debug, PartialEq)]
struct Splash {
    burst: Burst,
    from: (f32, f32),
    level: i32,
    /// The tick it was thrown on, and how far into it.
    when: (u64, f32),
    bits: Vec<Bit>,
}

/// All that was thrown and still flies or lies.
#[derive(Clone, Debug, Default)]
pub struct Stains {
    /// How far the view has closed in on a brawl, none to all.
    pub(crate) tunnel: f32,
    /// The tick what has happened was last looked through at.
    looked: Option<u64>,
    kept: BTreeMap<(u32, u8), Splash>,
}

impl Stains {
    /// Throws `many` bits of `burst` from `from` on `level`, thrown at `when`, as
    /// `own` draws them; once.
    fn throw(
        &mut self,
        (burst, many, own): (Burst, u32, u32),
        (from, level, away): ((f32, f32), i32, Option<(f32, f32)>),
        when: (u64, f32),
        solids: &dyn Fn((i32, i32), i32) -> BTreeSet<(i32, i32)>,
    ) {
        self.kept.entry((own, burst as u8)).or_insert_with(|| {
            // Looked for once for all of it: a dozen times for each bit, it held
            // up every frame of a brawl on a phone (D-584).
            let around = solids((from.0.floor() as i32, from.1.floor() as i32), level);
            let bits = (0..many).map(|nth| {
                let seed = mixed(own.wrapping_add(nth.wrapping_mul(7919)));
                let stops = |at: (i32, i32)| around.contains(&at);
                let height = drawn(seed, 5);
                let by = reach(seed, own, burst, away);
                let (to, wall) = landed(from, by, height, &stops);
                Bit { seed, to, wall }
            });
            Splash {
                burst,
                from,
                level,
                when,
                bits: bits.collect(),
            }
        });
    }
}

/// Where things are seen on the screen.
struct Sight<'a> {
    camera: &'a Camera,
    size: (f32, f32),
}

impl Sight<'_> {
    /// The pixel of `at`, a place in tiles.
    fn pixel(&self, at: (f32, f32)) -> (f32, f32) {
        let camera = self.camera;
        (
            (at.0 - camera.center.0) * camera.zoom + self.size.0 / 2.0,
            (at.1 - camera.center.1) * camera.zoom + self.size.1 / 2.0,
        )
    }

    /// A drop of `ink`, `size` pixels of the art large, its middle `off` such pixels
    /// from `at`.
    fn drop(
        &self,
        overlay: &mut Overlay,
        (at, off): ((f32, f32), (f32, f32)),
        size: (f32, f32),
        ink: [u8; 4],
        seed: u32,
    ) {
        let pixel = self.camera.zoom / 32.0;
        let corner = (off.0 - size.0 / 2.0, off.1 - size.1 / 2.0);
        let at = self.pixel((at.0 + corner.0 / 32.0, at.1 + corner.1 / 32.0));
        overlay.drop(at, (size.0 * pixel, size.1 * pixel), ink, seed as u8);
    }

    /// The blood of `splash` that has come to lie on the floor: flat drops, larger where
    /// more fell, drawn out the way they were flung, those that touch one pool with one
    /// edge about it (D-599, D-613).
    fn pool(&self, overlay: &mut Overlay, splash: &Splash, share: f32) {
        let drops = splash.bits.iter().filter(|bit| !bit.wall).flat_map(|bit| {
            let way = (bit.to.0 - splash.from.0, bit.to.1 - splash.from.1);
            let off = way.0.hypot(way.1 * 1.8);
            let more = 2.4 * drawn(bit.seed, 11) * (0.8 - off).max(0.0);
            let full = width(bit.seed) * (1.15 - off * 0.3).max(0.5) + more;
            streak(bit.seed, way, full).map(move |(off, share)| {
                let wide = (full * share).max(1.0);
                (bit, off, (wide, (wide * 0.6).max(1.0)))
            })
        });
        let drops: Vec<_> = drops.collect();
        let mut lay = |edge: f32, [r, g, b]: [u8; 3]| {
            let ink = [r, g, b, (share * 255.0) as u8];
            // The least are all one colour.
            for &(bit, off, size) in drops.iter().filter(|it| edge == 0.0 || it.2.0 > 2.2) {
                let size = (size.0 + 2.0 * edge, size.1 + 2.0 * edge);
                self.drop(overlay, (bit.to, off), size, ink, bit.seed);
            }
        };
        lay(0.6, EDGE);
        lay(0.0, BLOOD);
    }

    /// `splash` as it is `age` seconds after it was thrown.
    ///
    /// What still flies goes over all, on `layers.1`; what has come to lie is
    /// under whoever walks there, on `layers.0`.
    fn draw(&self, layers: &mut (Overlay, Overlay), splash: &Splash, age: f32) {
        let burst = splash.burst;
        let inks = colours(burst);
        // Whole pixels of the art, as all else is.
        let pixel = self.camera.zoom / 32.0;
        let left = ((lasts(burst) - age) / 0.8).clamp(0.0, 1.0);
        let lies = age >= FLIES && lasts(burst) > LASTS;
        let overlay = if lies { &mut layers.0 } else { &mut layers.1 };
        // Blood on the floor is drawn all at once.
        let pools = lies && burst == Burst::Blood;
        if pools {
            self.pool(overlay, splash, left);
        }
        for bit in splash.bits.iter().filter(|bit| bit.wall || !pools) {
            let [r, g, b] = inks[bit.seed as usize % inks.len()];
            let mut fill = |at: (f32, f32), size: (f32, f32), share: f32| {
                let (x, y) = self.pixel(at);
                let whole = |size: f32| (size * 32.0).round().max(1.0) * pixel;
                let (w, h) = (whole(size.0), whole(size.1));
                let ink = [r, g, b, (share * 255.0) as u8];
                overlay.fill((x - w / 2.0, y - h / 2.0), (w, h), ink);
            };
            let gone = (age / FLIES).min(1.0);
            let on = |share: f32| {
                let (from, to) = (splash.from, bit.to);
                (
                    from.0 + (to.0 - from.0) * share,
                    from.1 + (to.1 - from.1) * share,
                )
            };
            if burst == Burst::Dust {
                // It swells and thins, and does not fall.
                let at = on(1.0 - (-3.0 * age).exp());
                let grown = 0.14 + 0.34 * (age / 0.9).min(1.0);
                let thin = (1.0 - age / 1.1).clamp(0.0, 1.0) * 0.55;
                fill((at.0, at.1 - age * 0.12), (grown, grown), thin);
                continue;
            }
            let up = 0.9 + drawn(bit.seed, 3) * 1.9;
            let flown = age.min(FLIES);
            let lift = (up * flown - FALLS * flown * flown / 2.0).max(0.0);
            let lift = if gone < 1.0 { lift } else { 0.0 };
            let least = if burst == Burst::Gibs { 0.07 } else { 0.03 };
            let size = least + drawn(bit.seed, 4) * 0.055;
            let at = on(gone);
            let blood = burst == Burst::Blood;
            match (gone >= 1.0, bit.wall) {
                // Across a wall, and up it, the way it flew.
                (true, true) if blood => {
                    let up = -0.15 - drawn(bit.seed, 6) * 0.45;
                    let way = ((bit.to.0 - splash.from.0) * 1.3, up);
                    let wide = width(bit.seed);
                    let [r, g, b] = BLOOD;
                    let ink = [r, g, b, (left * 255.0) as u8];
                    for (off, share) in streak(bit.seed, way, wide) {
                        let size = (wide * share).max(1.0);
                        self.drop(overlay, (at, off), (size, size), ink, bit.seed);
                    }
                }
                _ if blood => {
                    let size = (size * 22.0).max(1.0);
                    let ink = [r, g, b, (left * 255.0) as u8];
                    let at = ((at.0, at.1 - lift), (0.0, 0.0));
                    self.drop(overlay, at, (size, size), ink, bit.seed);
                }
                _ => fill((at.0, at.1 - lift), (size, size), left),
            }
        }
    }
}

/// Draws what flies and lies on `level`, `blend` of the way from the tick before
/// to now: what has happened since it was last drawn is thrown from where each
/// is `place`d, and kept in `stains`. What lies is on the first of `layers`, what
/// flies on the second.
pub(crate) fn bursts(
    layers: &mut (Overlay, Overlay),
    stains: &mut Stains,
    eyes: &Eyes<'_>,
    (camera, size, level): (&Camera, (f32, f32), i32),
    blend: f32,
    place: &dyn Fn(Entity) -> Option<(f32, f32)>,
) {
    let clock = eyes.cast.clock.max(1) as f32;
    let now = eyes.world.tick();
    let since = |(tick, part): (u64, f32)| {
        let ticks = now as f32 - tick as f32;
        (ticks + blend - part) / clock
    };
    let sight = Sight { camera, size };
    let there = |who: Entity| {
        let (holder, (at, on)) = eyes.find(who)?;
        let at = if on == level { place(holder) } else { None }.unwrap_or(at);
        Some(((at.0 + 0.5, at.1 + 0.55), on))
    };
    // The way from whoever did it to, onto the one it was done to.
    let struck = |who: Entity, by: Option<Entity>| {
        let (at, on) = there(who)?;
        let by = by.filter(|&by| by != who).and_then(there);
        let away = by
            .filter(|by| by.1 == on)
            .map(|(by, _)| (at.0 - by.0, at.1 - by.1));
        // From far off, or the same tile, it says nothing.
        let away = away.filter(|away| (0.3..6.0).contains(&away.0.hypot(away.1)));
        Some((at, on, away))
    };
    let solid = |at: (i32, i32), level: i32| eyes.solids(at, FAR, level);
    // What is over, or of a time that is not to be.
    stains.kept.retain(|_, splash| {
        let age = since(splash.when);
        splash.when.0 <= now && age < lasts(splash.burst)
    });
    // What has happened since it was last looked through, once a tick: all of
    // it every frame was much of what held up a phone (D-584).
    let first = now.saturating_sub((LIES * clock) as u64 + 1);
    let from = stains.looked.filter(|&looked| looked <= now);
    let from = from.map_or(first, |looked| looked.max(first));
    let news = if stains.looked == Some(now) {
        Vec::new()
    } else {
        eyes.events(from, now.saturating_add(1))
    };
    stains.looked = Some(now);
    for event in news {
        let what = eyes.story(&event).map(|story| story.what);
        let bursts = eyes.cast.bursts.iter();
        for (_, burst, many) in bursts.filter(|it| Some(it.0) == what) {
            let many = match burst {
                Burst::Blood => bled(eyes, &event, *many),
                _ => *many,
            };
            if many == 0 {
                continue;
            }
            let when = (event.when, 0.0);
            let seed = mixed(event.who.slot ^ (event.when as u32).rotate_left(9));
            let by = Some(event.other).filter(|&by| eyes.find(by).is_some());
            let by = by.or_else(|| foe(eyes, event.who));
            let from = struck(event.who, by).filter(|_| since(when) < lasts(*burst));
            from.into_iter()
                .for_each(|from| stains.throw((*burst, many, seed), from, when, &solid));
        }
    }
    // What one throws about that is at something, again and again.
    for ((component, field, number, at_it), burst, (many, every)) in &eyes.cast.throws {
        let at = column(eyes.world, component, field).into_iter();
        for (slot, _) in at.filter(|it| it.1 == *number) {
            let word = crate::sheet::word(eyes.world, component, slot, at_it);
            let past = (now + u64::from(slot)) % u64::from(*every).max(1);
            let when = (now.saturating_sub(past), 0.0);
            let from = there(eyes.entity(slot)).filter(|_| word == Some(1));
            let seed = mixed(slot ^ (when.0 as u32).rotate_left(13));
            from.into_iter().for_each(|(at, on)| {
                stains.throw((*burst, *many, seed), (at, on, None), when, &solid);
            });
        }
    }
    // Each blow that landed in a fight, on whom it did.
    let mut sounds = Vec::new();
    let landed = hits(eyes).into_iter().filter_map(|(who, foe, when)| {
        let old = since((when, 0.0));
        let seen = struck(who, foe).filter(|_| (0.0..LIES).contains(&old));
        Some((who, when, old, seen?))
    });
    for (who, when, old, from) in landed {
        let own = mixed(who.slot ^ (when as u32).rotate_left(11));
        for (burst, many) in thrown_by(own) {
            stains.throw((burst, many, own), from, (when, 0.0), &solid);
        }
        let (from, on, _) = from;
        if on == level && old < SOUND && !own.is_multiple_of(3) {
            sounds.push((from, own, old));
        }
    }
    let on = stains.kept.values().filter(|splash| splash.level == level);
    on.for_each(|splash| sight.draw(layers, splash, since(splash.when).max(0.0)));
    for sounds in sounds {
        sound(&mut layers.1, &sight, sounds);
    }
}

/// Whether anybody brawls where `camera` sees it on a screen of `size`, on `level`
/// (D-611).
pub(crate) fn brawls(eyes: &Eyes<'_>, (camera, size, level): (&Camera, (f32, f32), i32)) -> bool {
    let Some(deeper) = eyes.deeper() else {
        return false;
    };
    let fights = &deeper.fights;
    let ended = column(eyes.world, &fights.component, &fights.ended).into_iter();
    let (wide, high) = (size.0 / camera.zoom / 2.0, size.1 / camera.zoom / 2.0);
    ended.filter(|it| it.1 == 0).any(|(slot, _)| {
        eyes.find(eyes.entity(slot)).is_some_and(|(_, (at, on))| {
            let off = (at.0 + 0.5 - camera.center.0, at.1 + 0.5 - camera.center.1);
            on == level && off.0.abs() < wide && off.1.abs() < high
        })
    })
}

/// Whom a blow landed on last in a fight, the one it is at, and when.
fn hits(eyes: &Eyes<'_>) -> Vec<(Entity, Option<Entity>, u64)> {
    let Some(deeper) = eyes.deeper() else {
        return Vec::new();
    };
    let fights = &deeper.fights;
    let hit = column(eyes.world, &fights.component, &fights.hit).into_iter();
    hit.filter(|&(_, when)| when > 0)
        .map(|(slot, when)| {
            let who = eyes.entity(slot);
            (who, foe(eyes, who), u64::from(when))
        })
        .collect()
}

/// Whom the one in the slot of `who` is at in a fight, or was last.
fn foe(eyes: &Eyes<'_>, who: Entity) -> Option<Entity> {
    let fights = &eyes.deeper()?.fights;
    let foe = crate::sheet::word(eyes.world, &fights.component, who.slot, &fights.foe)?;
    Some(eyes.entity(foe))
}

/// How much blood there is in `event`, of the `many` there is in one of its kind: of a
/// wound by how bad it is, none of a bruise or a sick stomach (D-576), little of a
/// scratch, and much of what kills (D-619).
pub(crate) fn bled(eyes: &Eyes<'_>, event: &Event, many: u32) -> u32 {
    let what = eyes.story(event).map(|story| story.what);
    let draws = eyes.cast.draws.iter().find(|it| Some(it.0) == what);
    let Some(&(_, least)) = draws else {
        return many;
    };
    let harm = u32::try_from(event.amount).unwrap_or(0);
    if harm < least {
        return 0;
    }
    let share = harm.min(40).pow(2);
    (many.saturating_mul(share) / 256).max(2)
}

/// What the blow drawn by `own` throws up: sparks and dust, and a tuft of beard now
/// and then. Blood there is only of a wound (D-619).
fn thrown_by(own: u32) -> Vec<(Burst, u32)> {
    let mut all = vec![(Burst::Sparks, 4), (Burst::Dust, 3)];
    all.extend((own / 7).is_multiple_of(7).then_some((Burst::Hair, 3)));
    all
}

/// The sound of the blow drawn by `own`, `old` seconds after it landed at `at`.
fn sound(overlay: &mut Overlay, sight: &Sight<'_>, (at, own, old): ((f32, f32), u32, f32)) {
    let k = unit(sight.size) * FONT;
    let large = (sight.camera.zoom / 32.0).clamp(0.8, 3.0) * popped(old, 0.0).max(0.05);
    let aside = drawn(own, 6) * 1.2 - 0.6;
    let up = (at.0 + aside, at.1 - 1.1 - old * 0.5);
    let sound = SOUNDS[own as usize % SOUNDS.len()];
    let ink = [255, 236, 150, 255];
    rimmed(overlay, sight.pixel(up), large.min(2.0 * k), ink, sound);
}

#[cfg(test)]
mod tests {
    use super::*;

    type Solid<'a> = &'a dyn Fn((i32, i32), i32) -> BTreeSet<(i32, i32)>;

    fn thrown(burst: Burst, solid: Solid<'_>) -> Splash {
        let mut stains = Stains::default();
        stains.throw((burst, 40, 3), ((5.5, 5.5), 2, None), (0, 0.0), solid);
        // Thrown once.
        stains.throw((burst, 9, 3), ((9.5, 9.5), 2, None), (7, 0.0), solid);
        assert_eq!(stains.kept.len(), 1);
        stains.kept.pop_first().unwrap().1
    }

    #[test]
    fn what_flies_comes_to_lie_where_it_fell_or_on_the_wall_and_dust_thins() {
        // D-562, D-573.
        let camera = Camera {
            center: (5.0, 5.0),
            zoom: 32.0,
        };
        let sight = Sight {
            camera: &camera,
            size: (640.0, 360.0),
        };
        let all = [
            Burst::Blood,
            Burst::Gibs,
            Burst::Dust,
            Burst::Chips,
            Burst::Sparks,
            Burst::Teeth,
            Burst::Hair,
            Burst::Water,
        ];
        for burst in all {
            let splash = thrown(burst, &|_, _| BTreeSet::new());
            assert!(splash.bits.iter().all(|bit| !bit.wall));
            let quads = |age: f32| {
                let mut layers = <(Overlay, Overlay)>::default();
                sight.draw(&mut layers, &splash, age);
                // In the air over all, and then under whoever walks there.
                let lies = age > FLIES && lasts(burst) > LASTS;
                assert_eq!(layers.0.quads().is_empty(), !lies);
                assert_eq!(layers.1.quads().is_empty(), lies);
                layers.0.append(layers.1);
                layers.0.quads().to_vec()
            };
            assert_eq!(quads(0.1).len(), 40, "{burst:?}");
            // Down, it lies still.
            if burst != Burst::Dust {
                assert_eq!(quads(1.0), quads(1.2), "{burst:?}");
            } else {
                assert!(quads(0.8)[0].size.0 > quads(0.1)[0].size.0);
                assert!(quads(0.8)[0].color[3] < quads(0.1)[0].color[3]);
            }
        }
        // In a corridor from west to east: on the wall to the north, whose face
        // is seen, across it the way it flew; never within rock.
        let rock = |at: (i32, i32), level: i32| -> BTreeSet<(i32, i32)> {
            assert_eq!((at, level), ((5, 5), 2));
            let all = (0..11).flat_map(|x| (0..11).map(move |y| (x, y)));
            all.filter(|at| at.1 != 5).collect()
        };
        let splash = thrown(Burst::Blood, &rock);
        let on_wall: Vec<&Bit> = splash.bits.iter().filter(|bit| bit.wall).collect();
        assert!(on_wall.len() > 3);
        assert!(on_wall.iter().all(|bit| (4.6..5.0).contains(&bit.to.1)));
        let floor = splash.bits.iter().filter(|bit| !bit.wall);
        assert!(floor.clone().all(|bit| bit.to.1.floor() == 5.0));
        assert!(floor.count() > 3);
        let walls = Splash {
            bits: on_wall.iter().map(|bit| **bit).collect(),
            ..splash.clone()
        };
        let drops = |age: f32| {
            let mut layers = <(Overlay, Overlay)>::default();
            sight.draw(&mut layers, &walls, age);
            layers.0.quads().len()
        };
        // It does not run down.
        assert!(drops(0.7) > walls.bits.len() && drops(3.0) == drops(0.7));
        // Struck from the west it flies east, most of it, some of it far, and a few
        // drops astray; by another blow otherwise (D-639).
        let flung = |own: u32| -> Vec<(f32, f32)> {
            let all = (0..200).map(|seed| reach(mixed(seed), own, Burst::Blood, Some((1.0, 0.0))));
            all.collect()
        };
        let east = flung(5);
        let back = east.iter().filter(|by| by.0 < 0.0).count();
        assert!((1..30).contains(&back), "{back}");
        assert!(east.iter().map(|by| by.0).fold(0.0, f32::max) > 1.0);
        assert_ne!(east, flung(6));
        // Some drops break up along their way, smaller and smaller, and bend off it;
        // what fell right down does not.
        let broken = |seed: u32| streak(mixed(seed), (1.5, 0.0), 4.0).collect::<Vec<_>>();
        let long = (0..40).map(broken).max_by_key(Vec::len).unwrap();
        let (first, last) = (long[0], long[long.len() - 1]);
        assert!(last.0.0 > first.0.0 + 4.0 && last.1 < first.1 && last.0.1 != 0.0);
        assert!((0..40).any(|seed| broken(seed).len() == 1));
        assert!((0..40).all(|seed| streak(mixed(seed), (0.1, 0.0), 4.0).count() == 1));
        // Walled in, it stays by where it began.
        let shut = landed((5.5, 5.5), (0.9, 0.0), 0.5, &|_| true);
        assert_eq!(shut, ((5.5, 5.5), false));
    }
}
