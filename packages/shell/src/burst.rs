//! What flies when something happens (D-562): blood, dust, chips of rock and
//! sparks, and, while two roll about, a cloud of it and the sound of their
//! blows. It is thrown once, from where a thing happened, and comes to lie on
//! the floor or runs down a wall (D-573); the world knows nothing of it.

use crate::broadcast::Eyes;
use crate::card::{popped, rimmed};
use crate::sheet::{column, named, word};
use crate::vary::mixed;
use antwika_domain::entity::Entity;
use antwika_gui::{FONT, unit};
use antwika_render_wgpu::appearance::Burst;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use std::collections::BTreeMap;

/// How long what flies is seen, in seconds, and of that how long it flies.
const LASTS: f32 = 2.4;
/// And how long blood, teeth and tufts of beard are left lying.
const LIES: f32 = 25.0;
const FLIES: f32 = 0.55;
/// How hard it falls, in tiles a second a second.
const FALLS: f32 = 9.0;
/// How often a blow is heard while two fight, in seconds.
const BLOWS: f32 = 0.42;

/// The sounds blows make, one after another.
const SOUNDS: [&str; 8] = [
    "POW!", "BAM!", "CRACK!", "OOF!", "THUD!", "BITE!", "KRAK!", "WHAM!",
];

fn colours(burst: Burst) -> [[u8; 3]; 3] {
    match burst {
        Burst::Blood => [[196, 24, 32], [150, 12, 24], [226, 58, 52]],
        Burst::Dust => [[176, 160, 140], [140, 126, 112], [206, 194, 172]],
        Burst::Chips => [[120, 110, 106], [84, 78, 80], [160, 150, 140]],
        Burst::Sparks => [[255, 226, 120], [255, 170, 60], [255, 250, 210]],
        Burst::Teeth => [[250, 244, 226], [228, 216, 190], [255, 255, 250]],
        Burst::Hair => [[165, 74, 34], [184, 144, 46], [80, 72, 84]],
    }
}

fn lasts(burst: Burst) -> f32 {
    match burst {
        Burst::Blood | Burst::Teeth | Burst::Hair => LIES,
        _ => LASTS,
    }
}

/// From none to all, drawn by `seed` and `salt`.
fn drawn(seed: u32, salt: u32) -> f32 {
    (mixed(seed ^ salt.wrapping_mul(0x9e37_79b9)) % 1000) as f32 / 999.0
}

/// How far from where it began a bit comes down, in tiles, if nothing is in
/// its way.
fn reach(seed: u32, burst: Burst) -> (f32, f32) {
    let turn = drawn(seed, 1) * std::f32::consts::TAU;
    let far = 0.25 + drawn(seed, 2) * 0.95;
    let (wide, deep) = if burst == Burst::Dust {
        (0.7, 0.4)
    } else {
        (1.0, 0.55)
    };
    (turn.cos() * far * wide, turn.sin() * far * deep)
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
    kept: BTreeMap<(u32, u8), Splash>,
}

impl Stains {
    /// Throws `many` bits of `burst` from `from` on `level`, thrown at `when`, as
    /// `seed` draws them; once.
    fn throw(
        &mut self,
        (burst, many, seed): (Burst, u32, u32),
        (from, level): ((f32, f32), i32),
        when: (u64, f32),
        solid: &dyn Fn((i32, i32), i32) -> bool,
    ) {
        self.kept.entry((seed, burst as u8)).or_insert_with(|| {
            let bits = (0..many).map(|nth| {
                let seed = mixed(seed.wrapping_add(nth.wrapping_mul(7919)));
                let stops = |at: (i32, i32)| solid(at, level);
                let height = drawn(seed, 5);
                let (to, wall) = landed(from, reach(seed, burst), height, &stops);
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
        for bit in &splash.bits {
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
            let size = 0.03 + drawn(bit.seed, 4) * 0.055;
            let at = on(gone);
            let blood = burst == Burst::Blood;
            match (gone >= 1.0, bit.wall) {
                // On a wall it runs down, thinner and thinner.
                (true, true) if blood => {
                    let ran = ((age - FLIES) / 4.0).min(1.0).sqrt();
                    let long = ran * (0.05 + drawn(bit.seed, 6) * 0.22);
                    fill(at, (size * 1.3, size * 1.3), left);
                    let run = (at.0, at.1 + long / 2.0);
                    fill(run, (size * 0.55, long), left * 0.85);
                }
                // On the floor it is flatter and wider: a splash.
                (true, _) if blood => fill(at, (size * 1.6, size * 0.9), left),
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
    let solid = |at: (i32, i32), level: i32| eyes.solid(at, level);
    // What is over, or of a time that is not to be.
    stains.kept.retain(|_, splash| {
        let age = since(splash.when);
        splash.when.0 <= now && age < lasts(splash.burst)
    });
    let first = now.saturating_sub((LIES * clock) as u64 + 1);
    for event in eyes.events(first, now.saturating_add(1)) {
        let what = eyes.story(&event).map(|story| story.what);
        // A bruise, or a sick stomach, draws no blood (D-576).
        let mut draws = eyes.cast.draws.iter();
        let hardly = draws.any(|&(of, least)| {
            Some(of) == what && u32::try_from(event.amount).unwrap_or(0) < least
        });
        let bursts = eyes.cast.bursts.iter();
        let bursts = bursts.filter(|it| Some(it.0) == what);
        for (_, burst, many) in bursts.filter(|it| !(hardly && it.1 == Burst::Blood)) {
            let when = (event.when, 0.0);
            let seed = mixed(event.who.slot ^ (event.when as u32).rotate_left(9));
            let from = there(event.who).filter(|_| since(when) < lasts(*burst));
            from.into_iter()
                .for_each(|from| stains.throw((*burst, *many, seed), from, when, &solid));
        }
    }
    let fights = fighting(eyes).into_iter();
    let fights = fights.filter_map(|(one, other, seed, began)| {
        let ((a, on), (b, _)) = there(one).zip(there(other))?;
        let middle = (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
        Some(((middle, on), seed, began))
    });
    let fights: Vec<_> = fights.collect();
    for &(from, seed, began) in &fights {
        blows(
            stains,
            (from, seed, began),
            since((began, 0.0)),
            clock,
            &solid,
        );
    }
    let on = stains.kept.values().filter(|splash| splash.level == level);
    on.for_each(|splash| sight.draw(layers, splash, since(splash.when).max(0.0)));
    for ((middle, _), seed, began) in fights.into_iter().filter(|fight| fight.0.1 == level) {
        sounds(&mut layers.1, &sight, (middle, seed, since((began, 0.0))));
    }
}

/// Those who fight now: a brawl that is not over; each with a draw of its own
/// and the tick it began.
fn fighting(eyes: &Eyes<'_>) -> Vec<(Entity, Entity, u32, u64)> {
    let Some(deeper) = eyes.deeper() else {
        return Vec::new();
    };
    let fights = &deeper.fights;
    let of = fights.component.as_str();
    let on = column(eyes.world, of, &fights.ended).into_iter();
    on.filter(|&(_, ended)| ended == 0)
        .filter_map(|(row, _)| {
            let one = named(eyes.world, of, row, &fights.one)?;
            let other = named(eyes.world, of, row, &fights.other)?;
            let began = word(eyes.world, of, row, &fights.began)?;
            Some((one, other, mixed(row ^ began), u64::from(began)))
        })
        .collect()
}

/// Where, about the middle of a fight, the blow drawn by `own` lands.
fn struck(middle: (f32, f32), own: u32) -> (f32, f32) {
    let by = (drawn(own, 6) * 0.7 - 0.35, drawn(own, 7) * 0.5 - 0.35);
    (middle.0 + by.0, middle.1 + by.1)
}

/// What two rolling about for `age` seconds have thrown: dust that never
/// settles, and blood, teeth and beard at each blow.
fn blows(
    stains: &mut Stains,
    (from, seed, began): (((f32, f32), i32), u32, u64),
    age: f32,
    clock: f32,
    solid: &dyn Fn((i32, i32), i32) -> bool,
) {
    let (middle, level) = from;
    let at = |seconds: f32| {
        let ticks = seconds * clock;
        (began + ticks as u64, ticks.fract())
    };
    let puffs = (age / 0.16) as u32;
    for puff in puffs.saturating_sub(7)..=puffs {
        let own = mixed(seed ^ puff.wrapping_mul(131));
        let from = ((middle.0, middle.1 + 0.15), level);
        stains.throw((Burst::Dust, 2, own), from, at(puff as f32 * 0.16), solid);
    }
    for blow in 0..=(age / BLOWS) as u32 {
        let own = mixed(seed ^ blow.wrapping_mul(977));
        let (from, when) = ((struck(middle, own), level), at(blow as f32 * BLOWS));
        // Not every blow draws blood.
        let many = [2, 8, 14, 24][own as usize % 4];
        stains.throw((Burst::Blood, many, own), from, when, solid);
        stains.throw((Burst::Sparks, 4, own), from, when, solid);
        // A tooth now and then, and a tuft of beard.
        let torn = [(Burst::Teeth, 1), (Burst::Hair, 3), (Burst::Teeth, 2)];
        let torn = torn.get(own as usize / 7 % 5);
        torn.into_iter()
            .for_each(|&(burst, many)| stains.throw((burst, many, own), from, when, solid));
    }
}

/// The sound of the blow just struck in a fight that has gone on for `age`
/// seconds.
fn sounds(overlay: &mut Overlay, sight: &Sight<'_>, (middle, seed, age): ((f32, f32), u32, f32)) {
    let k = unit(sight.size) * FONT;
    let blow = (age / BLOWS) as u32;
    let own = mixed(seed ^ blow.wrapping_mul(977));
    let old = age - blow as f32 * BLOWS;
    if own.is_multiple_of(3) {
        return;
    }
    let large = (sight.camera.zoom / 32.0).clamp(0.8, 3.0) * popped(old, 0.0).max(0.05);
    let from = struck(middle, own);
    let up = (
        from.0 + (from.0 - middle.0) * 1.6,
        from.1 - 0.75 - old * 0.5,
    );
    let sound = SOUNDS[own as usize % SOUNDS.len()];
    let ink = [255, 236, 150, 255];
    rimmed(overlay, sight.pixel(up), large.min(2.0 * k), ink, sound);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thrown(burst: Burst, solid: &dyn Fn((i32, i32), i32) -> bool) -> Splash {
        let mut stains = Stains::default();
        stains.throw((burst, 40, 3), ((5.5, 5.5), 2), (0, 0.0), solid);
        // Thrown once.
        stains.throw((burst, 9, 3), ((9.5, 9.5), 2), (7, 0.0), solid);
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
            Burst::Dust,
            Burst::Chips,
            Burst::Sparks,
            Burst::Teeth,
            Burst::Hair,
        ];
        for burst in all {
            let splash = thrown(burst, &|_, _| false);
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
        // is seen, running down; never within rock.
        let rock = |at: (i32, i32), level: i32| at.1 != 5 && level == 2;
        let splash = thrown(Burst::Blood, &rock);
        let on_wall: Vec<&Bit> = splash.bits.iter().filter(|bit| bit.wall).collect();
        assert!(on_wall.len() > 3);
        assert!(on_wall.iter().all(|bit| (4.6..5.0).contains(&bit.to.1)));
        let floor = splash.bits.iter().filter(|bit| !bit.wall);
        assert!(floor.clone().all(|bit| bit.to.1.floor() == 5.0));
        assert!(floor.count() > 3);
        let long = |age: f32| {
            let mut layers = <(Overlay, Overlay)>::default();
            sight.draw(&mut layers, &splash, age);
            let sizes = layers.0.quads().iter().map(|quad| quad.size.1);
            sizes.fold(0.0, f32::max)
        };
        assert!(long(3.0) > long(0.7) + 1.0);
        // Walled in, it stays by where it began.
        let shut = landed((5.5, 5.5), (0.9, 0.0), 0.5, &|_| true);
        assert_eq!(shut, ((5.5, 5.5), false));
    }
}
