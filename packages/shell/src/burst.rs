//! What flies when something happens (D-562): blood, dust, chips of rock and
//! sparks, and, while two roll about, a cloud of it and the sound of their
//! blows. Nothing of it is kept: it is worked out anew each frame from when a
//! thing happened, so it is the same whoever looks, and the world knows nothing
//! of it.

use crate::broadcast::Eyes;
use crate::card::{popped, rimmed};
use crate::sheet::{column, named, word};
use crate::vary::mixed;
use antwika_domain::entity::Entity;
use antwika_gui::{FONT, unit};
use antwika_render_wgpu::appearance::Burst;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;

/// How long what flies is seen, in seconds, and of that how long it flies.
const LASTS: f32 = 2.4;
/// And how long blood, teeth and tufts of beard are left lying.
const LIES: f32 = 9.0;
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

/// One bit of what flew `age` seconds ago: where it is from where it began, in
/// tiles, how large, of a tile, and how much of it is left to see.
fn bit(seed: u32, burst: Burst, age: f32) -> ((f32, f32), f32, f32) {
    let turn = drawn(seed, 1) * std::f32::consts::TAU;
    let far = 0.25 + drawn(seed, 2) * 0.95;
    let gone = (age / FLIES).min(1.0);
    let up = 0.9 + drawn(seed, 3) * 1.9;
    let flown = age.min(FLIES);
    if burst == Burst::Dust {
        // It swells and thins, and does not fall.
        let grown = 0.14 + 0.34 * (age / 0.9).min(1.0);
        let slow = 1.0 - (-3.0 * age).exp();
        let at = (
            turn.cos() * far * 0.7 * slow,
            turn.sin() * far * 0.4 * slow - age * 0.12,
        );
        return (at, grown, (1.0 - age / 1.1).clamp(0.0, 1.0) * 0.55);
    }
    let lift = (up * flown - FALLS * flown * flown / 2.0).max(0.0);
    let at = (
        turn.cos() * far * gone,
        turn.sin() * far * 0.55 * gone - lift,
    );
    let size = 0.03 + drawn(seed, 4) * 0.055;
    // Lying, it is flatter and wider: a splash.
    let size = if gone >= 1.0 { size * 1.35 } else { size };
    (at, size, ((lasts(burst) - age) / 0.8).clamp(0.0, 1.0))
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

    /// `many` bits of `burst` that flew from `from` `age` seconds ago.
    fn flown(
        &self,
        overlay: &mut Overlay,
        (burst, many, seed): (Burst, u32, u32),
        from: (f32, f32),
        age: f32,
    ) {
        if !(0.0..lasts(burst)).contains(&age) {
            return;
        }
        let inks = colours(burst);
        // Whole pixels of the art, as all else is.
        let pixel = self.camera.zoom / 32.0;
        for nth in 0..many {
            let seed = mixed(seed.wrapping_add(nth.wrapping_mul(7919)));
            let (by, size, left) = bit(seed, burst, age);
            let side = (size * 32.0).round().max(1.0) * pixel;
            let high = if age > FLIES && burst == Burst::Blood {
                side * 0.6
            } else {
                side
            };
            let (x, y) = self.pixel((from.0 + by.0, from.1 + by.1));
            let [r, g, b] = inks[seed as usize % inks.len()];
            let ink = [r, g, b, (left * 255.0) as u8];
            overlay.fill((x - side / 2.0, y - high / 2.0), (side, high), ink);
        }
    }
}

/// Draws what flies on `level`, `blend` of the way from the tick before to now,
/// each from where it is `place`d.
pub(crate) fn bursts(
    overlay: &mut Overlay,
    eyes: &Eyes<'_>,
    (camera, size, level): (&Camera, (f32, f32), i32),
    blend: f32,
    place: &dyn Fn(Entity) -> Option<(f32, f32)>,
) {
    let clock = eyes.cast.clock.max(1) as f32;
    let now = eyes.world.tick();
    let since = |tick: u64| ((now - tick.min(now)) as f32 + blend) / clock;
    let sight = Sight { camera, size };
    let there = |who: Entity| {
        let (holder, (at, on)) = eyes.find(who)?;
        let at = place(holder).unwrap_or(at);
        (on == level).then_some((at.0 + 0.5, at.1 + 0.55))
    };
    let first = now.saturating_sub((LIES * clock) as u64 + 1);
    for event in eyes.events(first, now.saturating_add(1)) {
        let what = eyes.story(&event).map(|story| story.what);
        let bursts = eyes.cast.bursts.iter();
        for (_, burst, many) in bursts.filter(|it| Some(it.0) == what) {
            let seed = mixed(event.who.slot ^ (event.when as u32).rotate_left(9));
            // From where it was, if it is gone since.
            let from = there(event.who);
            let from = from.into_iter();
            from.for_each(|from| {
                sight.flown(overlay, (*burst, *many, seed), from, since(event.when));
            });
        }
    }
    let fights = fighting(eyes, &since).into_iter();
    let fights = fights.filter_map(|(one, other, seed, age)| {
        let two = there(one).zip(there(other))?;
        Some((two, seed, age))
    });
    for ((a, b), seed, age) in fights {
        let middle = (f32::midpoint(a.0, b.0), f32::midpoint(a.1, b.1));
        brawl(overlay, &sight, (middle, seed, age));
    }
}

/// Those who fight now: a brawl that is not over, or one at another in earnest;
/// each with a draw of its own and for how long.
fn fighting(eyes: &Eyes<'_>, since: &dyn Fn(u64) -> f32) -> Vec<(Entity, Entity, u32, f32)> {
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
            Some((one, other, mixed(row ^ began), since(u64::from(began))))
        })
        .collect()
}

/// Two rolling about at `middle`: dust that never settles, a splash and a sound
/// at each blow.
fn brawl(overlay: &mut Overlay, sight: &Sight<'_>, (middle, seed, age): ((f32, f32), u32, f32)) {
    let puffs = (age / 0.16) as u32;
    for puff in puffs.saturating_sub(7)..=puffs {
        let own = mixed(seed ^ puff.wrapping_mul(131));
        let old = age - puff as f32 * 0.16;
        sight.flown(
            overlay,
            (Burst::Dust, 2, own),
            (middle.0, middle.1 + 0.15),
            old,
        );
    }
    let k = unit(sight.size) * FONT;
    let blows = (age / BLOWS) as u32;
    for blow in blows.saturating_sub((LIES / BLOWS) as u32)..=blows {
        let own = mixed(seed ^ blow.wrapping_mul(977));
        let old = age - blow as f32 * BLOWS;
        let by = (drawn(own, 6) * 0.7 - 0.35, drawn(own, 7) * 0.5 - 0.35);
        let from = (middle.0 + by.0, middle.1 + by.1);
        // Not every blow draws blood.
        let many = [2, 8, 14, 24][own as usize % 4];
        sight.flown(overlay, (Burst::Blood, many, own), from, old);
        sight.flown(overlay, (Burst::Sparks, 4, own ^ 5), from, old * 3.0);
        // A tooth now and then, and a tuft of beard.
        let torn = [(Burst::Teeth, 1), (Burst::Hair, 3), (Burst::Teeth, 2)];
        if let Some(&(burst, many)) = torn.get(own as usize / 7 % 5) {
            sight.flown(overlay, (burst, many, own ^ 9), from, old);
        }
        if old < 0.5 && !own.is_multiple_of(3) {
            let large = (sight.camera.zoom / 32.0).clamp(0.8, 3.0) * popped(old, 0.0).max(0.05);
            let up = (from.0 + by.0 * 1.6, from.1 - 0.75 - old * 0.5);
            let sound = SOUNDS[own as usize % SOUNDS.len()];
            let ink = [255, 236, 150, 255];
            rimmed(overlay, sight.pixel(up), large.min(2.0 * k), ink, sound);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_flies_falls_lies_and_is_gone_and_dust_swells_and_thins() {
        // D-562.
        let all = [
            Burst::Blood,
            Burst::Dust,
            Burst::Chips,
            Burst::Sparks,
            Burst::Teeth,
            Burst::Hair,
        ];
        let camera = Camera {
            center: (0.0, 0.0),
            zoom: 32.0,
        };
        let sight = Sight {
            camera: &camera,
            size: (640.0, 360.0),
        };
        for burst in all {
            let count = |age: f32| {
                let mut overlay = Overlay::default();
                sight.flown(&mut overlay, (burst, 6, 3), (0.0, 0.0), age);
                overlay.quads().len()
            };
            assert_eq!(
                [count(-0.1), count(0.1), count(LIES)],
                [0, 6, 0],
                "{burst:?}"
            );
            let own = colours(burst);
            assert!(own[0] != own[1]);
        }
        // Up, and down again to where it lies.
        let up = |age: f32| bit(7, Burst::Blood, age).0.1;
        assert!(up(0.15) < up(FLIES));
        assert_eq!(up(FLIES + 1.0), up(FLIES + 2.0));
        assert!(bit(7, Burst::Dust, 0.8).1 > bit(7, Burst::Dust, 0.1).1);
        assert!(bit(7, Burst::Dust, 0.8).2 < bit(7, Burst::Dust, 0.1).2);
    }
}
