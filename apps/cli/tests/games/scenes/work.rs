//! The dwarves' work: mining, carrying, crafting, levels (D-100).

use super::*;

impl Scene {
    /// The scene with the entity `line` added.
    pub(super) fn work_add(self, line: &str) -> Self {
        let colony = format!("{}\n", self.line("colony"));
        Self(
            self.0
                .replacen(&colony, &format!("{colony}        {line}\n"), 1),
        )
    }

    /// The scene with a stack of `count` of the catalogue's `kind`, `id`,
    /// in `container`.
    pub(super) fn work_stack(self, id: &str, kind: &str, count: u32, container: &str) -> Self {
        let kind = kind_number(kind);
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({kind}), "count": Int({count})}}, "Attached": {{"to": Signal(Entity("{container}")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ))
    }

    /// The scene with `dwarf` wearing a belt, `id`, to hang two tools
    /// from (D-151).
    pub(super) fn work_belt(self, id: &str, dwarf: &str) -> Self {
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Container": {{"capacity": Int(2)}}, "Attached": {{"to": Signal(Entity("{dwarf}")), "how": Int({WORN})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("leather-belt")
        ))
    }

    /// The scene with all of level `z` a cave the earth made, which bears
    /// itself however wide it is (D-518).
    pub(super) fn work_cave(self, z: i32) -> Self {
        let rows: String = (0..16)
            .map(|row| format!(r#", "row{row}": Int(65535)"#))
            .collect();
        (0..6).fold(self, |scene, at| {
            let (cx, cy) = (at % 3, at / 3);
            scene.work_add(&format!(
                r#"(id: "cave-{z}-{at}", components: {{"Hollow": {{"cx": Int({cx}), "cy": Int({cy}), "z": Int({z}){rows}}}}}),"#
            ))
        })
    }

    /// The scene with `dwarf` having seen `thing` lying loose at `at`:
    /// what lies out of its sight it knows of no other way (D-515).
    pub(super) fn work_saw(self, dwarf: &str, thing: &str, at: (i32, i32, i32)) -> Self {
        let (x, y, z) = at;
        self.work_add(&format!(
            r#"(id: "{dwarf}-saw-{thing}", at: ({x}, {y}), components: {{"Recall": {{"who": Signal(Entity("{dwarf}")), "what": Signal(Entity("{thing}")), "by": Signal(None), "x": X(0), "y": Y(0), "z": Int({z}), "how": Int({LOOSE})}}}}),"#
        ))
    }

    /// The scene with a thing of the catalogue's `kind` that is food,
    /// `id`, holding `energy`, in `container`.
    pub(super) fn work_food(self, id: &str, kind: &str, energy: u32, container: &str) -> Self {
        let kind = kind_number(kind);
        self.work_add(&format!(
            r#"(id: "{id}", components: {{"Stack": {{"kind": Int({kind}), "count": Int(1)}}, "Energy": {{"amount": Int({energy}), "most": Int({energy})}}, "Attached": {{"to": Signal(Entity("{container}")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ))
    }

    /// The scene with a stair down from the cave at `(x, y)`.
    pub(super) fn work_stair(self, (x, y): (i32, i32)) -> Self {
        self.work_add(&format!(
            r#"(id: "stair", at: ({x}, {y}), components: {{"Stair": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
        ))
    }

    /// The scene with the dwarf `id` on level `z`.
    pub(super) fn work_on_level(self, id: &str, z: i32) -> Self {
        let line = self.line(id).to_string();
        let walker = r#""period": Int(5)}"#;
        let on = line.replacen(walker, &format!(r#""period": Int(5), "z": Int({z})}}"#), 1);
        Self(self.0.replacen(&line, &on, 1))
    }

    /// The scene with each line of a chunk's rock, ore or air on level
    /// `z` changed by `change`, given the chunk's place and the line.
    fn work_layers(self, z: i32, change: impl Fn((i32, i32), &str) -> Vec<String>) -> Self {
        let number = |line: &str, key: &str| -> Option<i32> {
            let rest = &line[line.find(&format!("\"{key}\": Int("))? + key.len() + 8..];
            rest[..rest.find(')')?].parse().ok()
        };
        let layer = |line: &str| {
            // And what its colony knows of it, which a copy of a level
            // copies, and digging leaves be (D-293).
            ["Chunk", "Lode", "Air", "Known"]
                .iter()
                .any(|name| line.contains(&format!("\"{name}\": {{\"cx\"")))
        };
        let lines: Vec<String> = self
            .0
            .lines()
            .flat_map(
                |line| match (number(line, "cx"), number(line, "cy"), number(line, "z")) {
                    (Some(cx), Some(cy), Some(at)) if at == z && layer(line) => {
                        change((cx, cy), line)
                    }
                    _ => vec![line.to_string()],
                },
            )
            .collect();
        Self(lines.join("\n") + "\n")
    }

    /// The scene with the rock and ore of level `z` dug out where `dug`
    /// says, but for the border.
    pub(super) fn work_dig(self, z: i32, dug: impl Fn((i32, i32)) -> bool) -> Self {
        self.work_layers(z, |(cx, cy), line| {
            if line.contains("\"Air\"") || line.contains("\"Known\"") {
                return vec![line.to_string()];
            }
            let mut line = line.to_string();
            for row in 0..16 {
                let key = format!("\"row{row}\": Int(");
                let at = line.find(&key).unwrap() + key.len();
                let end = at + line[at..].find(')').unwrap();
                let bits: u32 = line[at..end].parse().unwrap();
                let y = cy * 16 + row;
                let kept = (0..16).fold(bits, |bits, bit| {
                    let x = cx * 16 + bit;
                    let border = x == 0 || y == 0 || x == 39 || y == 29;
                    if dug((x, y)) && !border {
                        bits & !(1 << bit)
                    } else {
                        bits
                    }
                });
                line = format!("{}{kept}{}", &line[..at], &line[end..]);
            }
            vec![line]
        })
    }

    /// The scene with level `from` at `to` instead, or at both if `copy`.
    pub(super) fn work_level(self, from: i32, to: i32, copy: bool) -> Self {
        self.work_layers(from, |_, line| {
            let moved = line
                .replacen(
                    &format!("\"z\": Int({from})"),
                    &format!("\"z\": Int({to})"),
                    1,
                )
                .replacen("\", components", &format!("-at{to}\", components"), 1);
            if copy {
                vec![line.to_string(), moved]
            } else {
                vec![moved]
            }
        })
    }
}

/// How many of the catalogue's `kind` there are, and of them how many
/// lie loose.
pub(super) fn work_count(world: &World, kind: &str) -> (u32, u32) {
    let kind = kind_number(kind);
    values(world, "Stack")
        .into_iter()
        .filter(|(_, stack)| stack[0] == kind)
        .fold((0, 0), |(all, loose), (slot, stack)| {
            let lying = value(world, "Attached", slot).is_some_and(|link| link[2] == 0);
            (all + stack[1], loose + if lying { stack[1] } else { 0 })
        })
}

/// The levels the dwarves are on, those of the stairs, and the stools
/// there are.
fn work_levels(world: &World) -> (Vec<i32>, Vec<i32>, usize) {
    let dwarves: Vec<u32> = values(world, "Mind")
        .iter()
        .map(|(slot, _)| *slot)
        .collect();
    let levels = values(world, "Walker")
        .into_iter()
        .filter(|(slot, _)| dwarves.contains(slot))
        .map(|(_, walker)| walker[6].cast_signed())
        .collect();
    let stairs = values(world, "Stair")
        .iter()
        .map(|(slot, _)| value(world, "Tile", *slot).unwrap()[2].cast_signed())
        .collect();
    let stools = values(world, "Stack")
        .iter()
        .filter(|(_, stack)| stack[0] == kind_number("stool"))
        .count();
    (levels, stairs, stools)
}

#[test]
fn mined_ore_leaves_a_lump_and_rock_a_stone_but_never_coins() {
    // A dwarf mines the four tiles at its feet.
    let scene = Scene::new("work-ore");
    let left = |scene: &Scene| {
        let world = scene.play(230);
        (
            values(&world, "Colony")[0].1[0],
            work_count(&world, "ore").0,
            work_count(&world, "coin").0,
            work_count(&world, "stone").0,
        )
    };
    // A: ore: a lump of ore from each, no stone; coins are minted, not
    // dug (D-172): only its own ten.
    assert_eq!(left(&scene), (4, 4, 10, 0));
    // B: the same tiles plain rock: no ore, a stone from each (D-193).
    assert_eq!(
        left(&scene.clone().with("lode-1-0", "Lode", "row11", "Int(0)")),
        (4, 0, 10, 4)
    );
}

#[test]
fn a_steel_pick_digs_half_again_as_fast_as_a_plain_one() {
    // A dwarf nine ticks into digging a tile of ore.
    let scene = Scene::new("work-ore");
    let dug = |scene: &Scene| value(&scene.play(10), "Toil", scene.slot("dwarf-0")).unwrap()[0];
    // A: a plain pick: a hundred hundredths a tick.
    assert_eq!(dug(&scene), 900);
    // B: a steel one: 150.
    assert_eq!(
        dug(&scene.clone().with("pick-0", "Stack", "kind", &steel_pick())),
        1350
    );
}

#[test]
fn a_dwarf_stands_a_moment_with_a_new_task_in_mind_and_how_far_along_its_digging_is_is_known() {
    // D-476: a dwarf that mines, gathers and dresses stone is told now
    // and then to stand till a tick to come, and takes no step onto
    // another tile before it. One parched does not stop to think.
    let told = |scene: &Scene, ticks: u64| {
        let dwarf = scene.slot("dwarf-0");
        let was = std::cell::Cell::new(None);
        let told = std::cell::Cell::new(0);
        scene.play_until(ticks, |world| {
            let now = u32::try_from(world.tick()).unwrap();
            let hold = value(world, "Destination", dwarf).unwrap()[4];
            let walker = value(world, "Walker", dwarf).unwrap();
            let at = (walker[0], walker[1]);
            match was.replace(Some((hold, at))) {
                Some((held, stood)) if held == hold && now <= hold => {
                    assert_eq!(at, stood, "a step at {now}, told to stand till {hold}");
                }
                Some((held, _)) if held != hold => {
                    assert!(hold > now && hold <= now + 14, "{hold} at {now}");
                    told.set(told.get() + 1);
                }
                _ => {}
            }
            false
        });
        told.get()
    };
    assert!(told(&Scene::new("work-mason"), 1200) > 1);
    assert_eq!(told(&Scene::new("needs-thirst"), 20), 0);
    // D-477: a tile of rock takes forty-five ticks of a plain pick; nine
    // are done.
    let scene = Scene::new("work-ore");
    let toil = value(&scene.play(10), "Toil", scene.slot("dwarf-0")).unwrap();
    assert_eq!((toil[0], toil[7]), (900, 4500));
}

#[test]
fn a_dwarf_with_a_plain_pick_makes_steel_bars_into_a_steel_one() {
    // A dwarf by the forge and anvil, two steel bars in its pack; steel
    // is smelted from iron, not forged of gold ore (D-149).
    let scene = Scene::new("work-forge").work_stack("bars-0", "steel-bar", 2, "backpack-0");
    let made = |scene: &Scene| {
        let world = scene.play(1500);
        let tool = value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[7];
        (
            tool == scene.slot("pick-0"),
            value(&world, "Stack", tool).unwrap()[0],
            work_count(&world, "steel-bar").0,
        )
    };
    // A: a plain pick: it makes a steel pick of the bars at the anvil,
    // and digs with that.
    assert_eq!(made(&scene), (false, kind_number("steel-pick"), 0));
    // B: a steel pick: nothing it could make is better, so the bars are
    // kept.
    let steel = scene.clone().with("pick-0", "Stack", "kind", &steel_pick());
    assert_eq!(made(&steel), (true, kind_number("steel-pick"), 2));
}

#[test]
fn a_dwarf_dresses_stone_into_blocks_the_masons_store_holding_any_number() {
    // A dwarf by the workshops mines rock, each tile of which leaves a
    // stone (D-193).
    let scene = Scene::new("work-mason");
    let dressed = |scene: &Scene, ticks: u64| {
        let world = scene.play(ticks);
        let bench = scene.slot("workshop-2");
        let stored = values(&world, "Stack")
            .into_iter()
            .filter(|(slot, stack)| {
                stack[0] == kind_number("stone-block")
                    && value(&world, "Attached", *slot).unwrap()[0] == bench
            })
            .map(|(_, stack)| stack[1])
            .sum::<u32>();
        let (stones, loose) = work_count(&world, "stone");
        (stored, stones - loose)
    };
    // A: an empty store: it gathers stones and dresses them into blocks;
    // its plain pick wears through as it digs, and it digs on with its
    // hands, more slowly (D-142). Eighteen since needs run down at a third
    // of the pace (D-401): 15 before. Seven, and a stone in hand, since
    // the blocks are its outputs, ten of them at most, and the fuller its
    // store the slower it works (D-413). Seventeen, and a stone in hand,
    // since its store holds any number of what it makes, the slower the
    // more (D-418), and nothing a site lacks is set on its bay (D-419): before, ten at most, and six were stored once a
    // hauler carried out the part of the blocks its hands could take
    // (D-417). None in hand since it stands a moment with each thing
    // picked up (D-476). Fifteen and one in hand since it digs the rock it
    // began on out before it dresses the stones it has (D-482). Sixteen since
    // its pick goes in its pack while its hands are busy (D-516). Fifteen
    // and one in hand since it makes itself trousers to work in (D-526).
    // Sixteen since it stands a breath between two (D-544), and one in hand
    // since it digs nothing meanwhile (D-558).
    assert_eq!(dressed(&scene, 2400), (16, 1));
    // B: twenty blocks stored, past the ten that crowd it (D-413). The
    // bench works them too, into stone beds, so they are not carried out
    // but kept for that and for builders, who fetch them from its store;
    // the bench is worked on, the slower (D-418). Before, it was worked
    // at no more and they were carried out (D-413).
    let (stored, _) = dressed(
        &scene
            .clone()
            .work_stack("blocks", "stone-block", 20, "workshop-2"),
        2400,
    );
    assert_eq!(stored, 20, "kept in its store");
}

#[test]
fn a_dwarf_carrying_more_than_leaves_it_room_for_its_pick_unloads_its_pack() {
    // A dwarf with stones in its pack, of two kilograms each.
    let scene = Scene::new("work-ore");
    let packed = |stones: u32| {
        let world = scene
            .clone()
            .work_stack("stones", "stone", stones, "backpack-0")
            .play(60);
        let (stones, loose) = work_count(&world, "stone");
        (stones - loose, loose)
    };
    // A: two: it keeps them.
    assert_eq!(packed(2), (2, 0));
    // B: six, twelve kilograms: with its coins, pick, pack and skin it
    // has less room left than a pick weighs, so it puts some down: four,
    // the most its hand grips, its other hand lending its grip (D-314).
    assert_eq!(packed(6), (2, 4));
    // C: as B, no place left in its pack for its pick (D-496): it puts the
    // pick down first. Before, it stood with it in its hand for good.
    let full = scene
        .clone()
        .work_stack("stones", "stone", 6, "backpack-0")
        .with("backpack-0", "Container", "capacity", "Int(1)");
    let (_, loose) = work_count(&full.play(60), "stone");
    assert_eq!(loose, 4);
}

#[test]
fn with_its_cave_mined_out_the_colony_opens_a_stair_down_to_rock_below_else_up_to_rock_above() {
    // The cave mined out, ten blocks in the mason's store.
    let scene = Scene::new("work-levels").work_dig(0, |_| true).work_stack(
        "blocks",
        "stone-block",
        10,
        "workshop-2",
    );
    let on = |level: i32| move |world: &World| work_levels(world).0 == vec![level];
    // A: rock below: the dwarf channels a floor, builds a stair down on
    // it, and goes down.
    let opens = |world: &World| {
        let (mind, toil) = (values(world, "Mind"), values(world, "Toil"));
        mind[0].1[1] == 1 && mind[0].1[9] == 1 && toil[0].1[0] > 0
    };
    let (opening, opened) = scene.play_until(2400, opens);
    assert!(opened, "it opens the floor");
    let (mind, at) = (values(&opening, "Mind"), values(&opening, "Walker"));
    let (x, y) = (
        mind[0].1[10].abs_diff(at[0].1[0]),
        mind[0].1[11].abs_diff(at[0].1[1]),
    );
    assert_eq!(x + y, 1, "from straight beside it (D-669)");
    let (below, went) = scene.play_until(2400, on(1));
    assert!(went, "it went down");
    assert_eq!(work_levels(&below), (vec![1], vec![0], 0));
    // B: the rock above instead: it has a stool made, channels the roof
    // standing on it, builds a stair up, and goes up.
    let (above, went) = scene
        .clone()
        .work_level(1, -1, false)
        .play_until(3600, on(-1));
    assert!(went, "it went up");
    assert_eq!(work_levels(&above), (vec![-1], vec![-1], 1));
}

#[test]
fn with_its_cave_mined_out_the_colony_opens_a_stair_only_with_blocks_to_build_it() {
    // The cave mined out, rock below.
    let scene = Scene::new("work-levels").work_dig(0, |_| true);
    let stairs = |scene: &Scene| work_levels(&scene.play(1200)).1;
    // A: ten blocks in the mason's store: it fetches two and builds a
    // stair down.
    assert_eq!(
        stairs(
            &scene
                .clone()
                .work_stack("blocks", "stone-block", 10, "workshop-2")
        ),
        vec![0]
    );
    // B: none, and no stone left to dress: it opens no way.
    assert_eq!(stairs(&scene), Vec::<i32>::new());
}

#[test]
fn a_dwarf_with_nothing_to_mine_below_climbs_to_the_cave_to_open_the_way_up() {
    // The cave mined out, rock above it and below, a stair down, the
    // dwarf below, ten blocks in the mason's store.
    let (dwarf, stair) = ((16, 11), (16, 13));
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, -1, true)
        .work_dig(1, |at| at == dwarf || at == stair)
        .work_stair(stair)
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 10, "workshop-2");
    // A: the level below mined out too: it climbs to the cave, builds a
    // stair up from there, and goes up, within the same 1200 ticks; it
    // comes down now and then, to eat (D-151) or, with a stone from
    // each tile dug (D-193), to work, so it is looked for as it goes up,
    // not where it is at the end.
    let (above, went) = scene
        .clone()
        .work_dig(1, |_| true)
        .work_cave(1)
        .play_until(1200, |world| work_levels(world).0 == vec![-1]);
    assert!(went, "it went up");
    assert_eq!(work_levels(&above), (vec![-1], vec![0, -1], 1));
    // B: rock left below: it stays and mines it, coming up to the cave
    // only to dress its stones at the mason's (D-193), and never opens a
    // way up, so it is looked for above as it goes, not where it is at the
    // end.
    let (below, went) = scene.play_until(2400, |world| work_levels(world).0 == vec![-1]);
    assert!(!went, "it stayed below");
    assert_eq!(work_levels(&below).1, vec![0]);
}

#[test]
fn a_stair_takes_two_blocks_from_the_pack_and_the_rest_go_back_to_the_masons_store() {
    // The cave mined out, rock below, the blocks for a stair already in
    // the dwarf's pack.
    let scene = Scene::new("work-levels").work_dig(0, |_| true);
    let built = |blocks| {
        let scene = scene
            .clone()
            .work_stack("blocks", "stone-block", blocks, "backpack-0");
        let world = scene.play(1200);
        let (pack, store) = (scene.slot("backpack-0"), scene.slot("workshop-2"));
        // Not in a workshop's bay, at its top or its foot (D-405).
        for (stair, _) in values(&world, "Stair") {
            let at = value(&world, "Tile", stair).unwrap();
            for (shop, _) in values(&world, "Workshop") {
                let bay = value(&world, "Tile", shop).unwrap();
                let level = |z: u32| z == at[2] || z == at[2] + 1;
                let near = |a: u32, b: u32| a.abs_diff(b) <= 1;
                assert!(
                    !(level(bay[2]) && near(at[0], bay[0]) && near(at[1], bay[1])),
                    "a stair at {at:?} in the bay of {bay:?}"
                );
            }
        }
        let kind = kind_number("stone-block");
        let anywhere: u32 = values(&world, "Stack")
            .into_iter()
            .filter(|(_, stack)| stack[0] == kind)
            .map(|(_, stack)| stack[1])
            .sum();
        (
            work_levels(&world).1,
            work_in(&world, "stone-block", pack),
            work_in(&world, "stone-block", store),
            anywhere,
        )
    };
    // A: two blocks: the stair takes them both; the store holds what it
    // dressed of the stones it dug.
    let (stairs, packed, stored, anywhere) = built(2);
    assert_eq!((stairs, packed, anywhere), (vec![0], 0, stored));
    // B: three: the one left goes back to the mason's store (D-175): none
    // stays in the pack, nor lies anywhere but in the store. Not one more
    // there than in A to the block: every tile of this cave is in a bay
    // of its three workshops, where no stair goes (D-405), and the dwarf
    // opens its way beyond them, dressing what it has time to.
    let (stairs, packed, stored, anywhere) = built(3);
    assert_eq!((stairs, packed), (vec![0], 0));
    assert!(stored >= 1 && anywhere == stored, "{stored} of {anywhere}");
}

/// How many of the catalogue's `kind` are in `container`.
fn work_in(world: &World, kind: &str, container: u32) -> u32 {
    let kind = kind_number(kind);
    values(world, "Stack")
        .into_iter()
        .filter(|(slot, stack)| {
            stack[0] == kind
                && value(world, "Attached", *slot).is_some_and(|link| link[0] == container)
        })
        .map(|(_, stack)| stack[1])
        .sum()
}

#[test]
fn a_dwarf_roasts_a_mushroom_it_carries_at_the_hearth_while_its_store_has_room() {
    // A dwarf by the hearth with a ripe mushroom in its pack.
    let scene = Scene::new("work-hearth").work_food("picked", "mushroom", 800, "backpack-0");
    let roasted = |scene: &Scene| {
        let world = scene.play(540);
        let store = scene.slot("workshop-3");
        (
            work_in(&world, "roast", store),
            work_count(&world, "mushroom").0,
        )
    };
    // A: an empty store: it roasts the mushroom, which keeps: one roast
    // of one mushroom. (Two before workshops were walked through, D-292,
    // which changed where the dwarf stands and digs.)
    assert_eq!(roasted(&scene), (1, 0));
    // B: six roasts stored, the most the hearth keeps: the mushroom stays
    // in its pack.
    let full = (0..6).fold(scene.clone(), |scene, i| {
        scene.work_food(&format!("roast-{i}"), "roast", 1200, "workshop-3")
    });
    // And it may have picked another meanwhile.
    let (roasts, left) = roasted(&full);
    assert!(roasts == 6 && left >= 1, "{roasts} {left}");
}

#[test]
fn a_dwarf_forages_a_ripe_mushroom_for_the_hearth_while_its_store_has_room() {
    // A dwarf by the hearth, a ripe mushroom three tiles off.
    let scene = Scene::new("work-forage");
    let foraged = |scene: &Scene| {
        let world = scene.play(400);
        (
            work_in(&world, "roast", scene.slot("workshop-3")),
            work_count(&world, "mushroom").1,
        )
    };
    // A: an empty store: it picks the mushroom and roasts it.
    assert_eq!(foraged(&scene), (1, 0));
    // B: six roasts stored: the mushroom stays where it grew.
    let full = (0..6).fold(scene.clone(), |scene, i| {
        scene.work_food(&format!("roast-{i}"), "roast", 1200, "workshop-3")
    });
    assert_eq!(foraged(&full), (6, 1));
}

#[test]
fn a_dwarf_with_a_rough_gem_cuts_it_at_the_jewellers_bench() {
    // A dwarf mining rock, which now and then leaves a rough gem, by the
    // jeweller's bench.
    let scene = Scene::new("work-jeweller");
    let cut = |scene: &Scene| {
        let world = scene.play(3000);
        (
            work_count(&world, "rough-gem"),
            work_count(&world, "cut-gem").0,
        )
    };
    // A: it gathers the gems it digs and cuts them, digging the more
    // slowly once its pick wears through (D-142).
    // (One before workshops were walked through, D-292, which changed
    // where the dwarf stands and digs; two before needs ran down at a third
    // of the pace, D-401; three before a store's fullness slowed its work,
    // D-413; one since it eats and drinks its fill, D-482;
    // two again since its pick slips a third as often, D-484; four since
    // what it left half dug it digs on at, D-520; two since it stands a
    // breath between tasks, and digs elsewhere, D-544; three since it does
    // not dig in that breath, D-558; two since a step takes a tick longer.)
    assert_eq!(cut(&scene), ((0, 0), 2));
    // B: the bench a forge: the gems lie where they turned up, two of them
    // since it digs more between its needs (D-401), one since it eats and
    // drinks its fill (D-482), two since there are helmets and hats to make
    // (D-572).
    let forge = scene
        .clone()
        .with("workshop-5", "Workshop", "number", "Int(0)");
    let ((rough, lying), made) = cut(&forge);
    assert!(rough > 0 && rough == lying && made == 0, "{rough} {made}");
}

#[test]
fn a_dwarf_sells_a_cut_gem_to_the_trader_for_coins_from_its_till() {
    // A dwarf by the stall with a cut gem, worth eight coins, in its pack.
    let scene = Scene::new("work-sell").work_stack("gem", "cut-gem", 1, "backpack-0");
    let sold = |scene: &Scene| {
        let world = scene.play(200);
        (
            value(&world, "Stack", scene.slot("coin-0")).unwrap()[1],
            till(&world, scene),
            work_in(&world, "cut-gem", scene.slot("till")),
        )
    };
    // A: twenty coins in the till: it sells the gem, for less than its
    // eight, as a trader short of its purse of sixty pays (D-138): five.
    let paying = scene.clone().work_stack("takings", "coin", 20, "till");
    assert_eq!(sold(&paying), (15, 15, 1));
    // B: an empty till: it keeps its gem.
    assert_eq!(sold(&scene), (10, 0, 0));
}

#[test]
fn with_fewer_beds_than_dwarves_a_dwarf_makes_a_stone_bed_and_sets_it_down() {
    // Two dwarves and a bed by the mason's bench, one with three stones
    // in its pack.
    let scene = Scene::new("work-bed").work_stack("stones", "stone", 3, "backpack-0");
    let beds = |scene: &Scene| {
        let world = scene.play(600);
        (
            work_count(&world, "stone-bed"),
            work_count(&world, "stone-block").0,
        )
    };
    // A: one bed for two: it makes a stone bed and sets it down. The two
    // take turns at the bench (D-406): a block fewer dressed than when
    // both worked it at once. And another fewer since each finishes what
    // it is at first (D-482); one more since it stands a breath between two
    // tasks, and the other has the bench meanwhile (D-544);
    // one fewer as the architect has one thing more to weigh (D-653).
    assert_eq!(beds(&scene), ((1, 1), 5));
    // B: a bed each: it dresses its stones into blocks instead, one fewer
    // since the two step round each other at the bench (D-427).
    let second = format!(
        r#"(id: "bed-1", at: (17, 12), components: {{"Bed": {{}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        offer("beds")
    );
    assert_eq!(beds(&scene.clone().work_add(&second)), ((0, 0), 8));
}

#[test]
fn decor_a_dwarf_sees_lifts_its_mood_whatever_tools_it_carries() {
    // Two dwarves in a hall with the colony's whole catalogue (D-137); a
    // bronze hammer in the first's pack.
    let scene = Scene::new("decor").work_stack("hammer", "bronze-hammer", 1, "backpack-0");
    let mood = |scene: &Scene| {
        let world = scene.play(600);
        value(&world, "Mood", scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    // A marble statue lying by it lifts its mood above what it is with none.
    let statue = format!(
        r#"(id: "statue", at: (16, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("marble-statue")
    );
    assert!(mood(&scene.clone().work_add(&statue)) > mood(&scene));
}

#[test]
fn clutter_a_dwarf_sees_sinks_its_mood_less_on_a_stockpile() {
    // D-422: the decor scene's hall, two dwarves who care (700); six
    // blocks of stone, made, lying by the first, strewn, or on a
    // stockpile.
    let scene = Scene::new("decor").with("dwarf-0", "Temper", "care", "Int(700)");
    let mood = |scene: &Scene| {
        let world = scene.play(600);
        value(&world, "Mood", scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    let stones = |piled: bool| {
        (0..6).fold(scene.clone(), |scene, at| {
            let (x, y) = (15 + at % 3, 13 + at / 3);
            let scene = scene.work_add(&format!(
                r#"(id: "block-{at}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                kind_number("stone-block")
            ));
            if piled {
                scene.work_add(&format!(
                    r#"(id: "pile-{at}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(3), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
                ))
            } else {
                scene
            }
        })
    };
    let (bare, strewn, piled) = (mood(&scene), mood(&stones(false)), mood(&stones(true)));
    assert!(strewn < piled, "strewn {strewn}, piled {piled}");
    // As bare as near as makes no matter: a point or two of a word more.
    assert!(piled <= bare + 10, "piled {piled}, bare {bare}");
    // D-437: every `clutter_every` ticks, as blood: seen every tick, it
    // sinks it the more.
    let strewn_scene = stones(false);
    let paced = |every: &str| {
        let world = strewn_scene.play_composed(600, |text| {
            // Over the tuning's, in `feel`'s own settings.
            let own = format!("\"noted_again\": 3600, \"clutter_every\": {every}");
            text.replace("\"noted_again\": 3600", &own)
        });
        value(&world, "Mood", strewn_scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    let (often, paced_out) = (paced("1"), paced("8"));
    assert!(
        often < paced_out,
        "every tick {often}, every fourth {paced_out}"
    );
}

#[test]
fn below_the_surface_a_hungry_dwarf_eats_what_it_carries() {
    // A dwarf on the level below the cave, a stair up beside it, a
    // mushroom in its pack (D-151).
    let (dwarf, stair) = ((16, 11), (16, 13));
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, -1, true)
        .work_dig(1, |at| at == dwarf || at == stair)
        .work_stair(stair)
        .work_on_level("dwarf-0", 1)
        .work_food("food", "mushroom", 800, "backpack-0");
    let pack = scene.slot("backpack-0");
    // The mushroom in its pack, if the slot still holds one: once it is
    // eaten, a stone it digs may take its slot (D-193).
    let carried = |scene: &Scene| {
        let world = scene.play(240);
        let food = scene.slot("food");
        value(&world, "Attached", food).is_some_and(|link| link[0] == pack)
            && value(&world, "Stack", food).is_some_and(|stack| stack[0] == kind_number("mushroom"))
    };
    // A: hungry: it takes the mushroom out of its pack and eats it there,
    // rather than climb to the stores.
    let hungry = scene
        .clone()
        .with("dwarf-0", "Energy", "amount", "Int(600)");
    assert!(!carried(&hungry), "eaten");
    // B: fed: it keeps it.
    assert!(carried(&scene), "kept");
}

/// Whether a grown tree stands, a sapling the wind sowed being none, and
/// the logs and timber planks there are (D-153).
fn work_timber(world: &World) -> (bool, u32, u32) {
    let catalogue = kind_number;
    let total = |kind: u32| {
        values(world, "Stack")
            .iter()
            .filter(|(_, stack)| stack[0] == kind)
            .map(|(_, stack)| stack[1])
            .sum::<u32>()
    };
    (
        values(world, "Tree").iter().any(|(_, tree)| tree[0] == 2),
        total(catalogue("log")),
        total(catalogue("timber-plank")),
    )
}

#[test]
fn a_woodcutter_fells_a_grown_tree_for_logs_the_sooner_with_an_axe() {
    // The carpenter's work wants planks, of logs: the woodcutter walks to
    // the tree and fells it.
    let scene = Scene::new("work-fell");
    let early = scene.play(250);
    assert!(work_timber(&early).0, "still standing");
    let (standing, logs, planks) = work_timber(&scene.play(400));
    assert!(!standing, "felled");
    assert!(logs + planks > 0, "{logs} logs, {planks} planks");
    // With a stone axe in its pack, it is down sooner.

    let with_axe = scene
        .clone()
        .work_stack("axe", "stone-axe", 1, "backpack-0");
    assert!(!work_timber(&with_axe.play(250)).0, "felled sooner");
    // D-577: with it in its hand; and away again after, not left on the ground.
    let axe = with_axe.slot("axe");
    let how = |world: &World| value(world, "Attached", axe).unwrap()[2];
    let (_, in_hand) = with_axe.play_until(250, |world| how(world) == HELD);
    assert!(in_hand);
    let (_, away) = with_axe.play_until(900, |world| !work_timber(world).0 && how(world) == INSIDE);
    assert!(away);
    // And with none of its own, it takes the one that lies ready first.
    let ready = scene.work_stack("axe", "stone-axe", 1, "workshop-12");
    let (axe, dwarf) = (ready.slot("axe"), ready.slot("dwarf-0"));
    let (world, took) = ready.play_until(900, |world| {
        value(world, "Owner", axe).is_some_and(|owner| owner[0] == dwarf)
    });
    assert!(took);
    assert!(work_timber(&world).0, "before it fells");
}

#[test]
fn a_grown_fruit_tree_drops_plums_that_ripen_with_water_from_the_earth() {
    // A plum tree in a meadow (D-153): plums beside it, filling with
    // water; a tree of a kind that bears none drops none (D-158).
    let scene = Scene::new("grove-fruit");
    let plums = |world: &World| -> Vec<u32> {
        values(world, "Stack")
            .iter()
            .filter(|(_, stack)| stack[0] == kind_number("plum"))
            .map(|(slot, _)| *slot)
            .collect()
    };
    // Only what grows the fruit and fills it (D-156).
    let growing = ["grove", "energy", "water"];
    let world = scene.play_with(3000, &growing);
    let dropped = plums(&world);
    assert!(!dropped.is_empty());
    assert!(
        dropped
            .iter()
            .any(|&plum| value(&world, "Water", plum).is_some_and(|water| water[0] > 0))
    );
    let plain = format!("Int({})", kind_number("tree"));
    let barren = scene.with("tree-0", "Tree", "kind", &plain);
    assert!(plums(&barren.play_with(3000, &growing)).is_empty());
}

/// A steel pick's kind, as the world file writes it.
fn steel_pick() -> String {
    format!("Int({})", kind_number("steel-pick"))
}

#[test]
fn a_stone_dug_below_is_hauled_up_the_stair_to_the_mason_that_takes_it() {
    // An architect and a mason in a hall, the same hall below it and a
    // stair between, housed (D-192) and nothing marked to dig, and a
    // stone lying below, at the end of a corridor: it is fetched up to
    // the mason's store and dressed (D-172).
    let stone = format!(
        r#"(id: "stone-below", at: (29, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#,
        kind_number("stone")
    );
    // A corridor below, out under the rock of the hall's level, so that
    // none can reach the stone from above.
    let apart = Scene::new("plan-pair")
        .housed(2)
        .work_level(0, 1, true)
        .work_dig(1, |(x, y)| y == 13 && (18..=29).contains(&x))
        .work_add(&stone)
        .work_saw("dwarf-1", "stone-below", (29, 13, 1));
    let scene = apart.clone().work_stair((18, 13));
    // In the store, or dressed there into a block already.
    let up = |scene: &Scene| {
        let (store, stone) = (scene.slot("workshop-2"), scene.slot("stone-below"));
        let (_, hauled) = scene.play_until(3000, |world| {
            value(world, "Stack", stone).is_none_or(|stack| stack[0] != kind_number("stone"))
                || value(world, "Attached", stone).is_some_and(|link| link[0] == store)
        });
        hauled
    };
    assert!(up(&scene));
    // With no stair between, it stays where it lies.
    assert!(!up(&apart));
}

#[test]
fn nobody_goes_down_for_a_load_where_no_stair_leads() {
    // The hall of two, the same hall below it and a stair between, and a
    // stone below in a pocket walled off from that hall: no way leads to
    // it, so neither goes to haul it (D-255). Before, a load anywhere on a level
    // reached was gone for: haulers stood at the edge of a hole between
    // them and one, and fell in.
    let scene = |pocket: std::ops::RangeInclusive<i32>| {
        Scene::new("plan-pair")
            .housed(2)
            .work_level(0, 1, true)
            .work_dig(1, move |(x, y)| y == 13 && pocket.contains(&x))
            .work_add(&format!(
                r#"(id: "stone-below", at: (31, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#,
                kind_number("stone")
            ))
            .work_saw("dwarf-1", "stone-below", (31, 13, 1))
            .work_stair((18, 13))
    };
    let goes = |scene: Scene| {
        let stone = scene.slot("stone-below");
        let held = |world: &World| values(world, "Errand").iter().any(|(_, it)| it[1] == stone);
        scene.play_until(1500, held).1
    };
    assert!(!goes(scene(30..=31)), "walled off");
    assert!(goes(scene(18..=31)), "down a corridor");
}

#[test]
fn a_dwarf_never_drops_its_coins_to_lighten_its_pack() {
    // A dwarf with ten coins and six stones in its pack, the coins the
    // first it would reach for: too heavy to bear its pick, it puts
    // stones down, never its coins (D-175): four, its two hands' grip
    // (D-314).
    let scene = Scene::new("work-ore")
        .without("coin-0")
        .work_stack("stones", "stone", 6, "backpack-0")
        .work_stack("coins", "coin", 10, "backpack-0");
    let world = scene.play(60);
    assert_eq!(work_count(&world, "coin"), (10, 0), "its coins in its pack");
    assert_eq!(work_count(&world, "stone").1, 4, "four stones put down");
}

#[test]
fn a_dwarf_puts_blocks_it_builds_nothing_with_back_in_the_masons_store() {
    // A dwarf by the workshops with three stone blocks in its pack and
    // nothing to build (D-175).
    let scene = Scene::new("work-mason").work_stack("carried", "stone-block", 3, "backpack-0");
    let blocks_in = |scene: &Scene| {
        let world = scene.play(300);
        (
            work_in(&world, "stone-block", scene.slot("backpack-0")),
            work_in(&world, "stone-block", scene.slot("workshop-2")),
        )
    };
    // A: it takes them to the mason's store.
    let (packed, stored) = blocks_in(&scene);
    assert_eq!(packed, 0, "none left in its pack");
    assert!(stored >= 3, "{stored} in the store");
    // B: no mason's bench, so no store for them: it keeps them.
    let no_mason = scene.with("workshop-2", "Workshop", "number", "Int(0)");
    assert_eq!(blocks_in(&no_mason).0, 3);
}

#[test]
fn a_dwarf_with_a_full_pack_takes_a_load_out_of_it_to_the_store_that_takes_it() {
    // The second miner's pack has its coins and waterskin and four more
    // things, among them a stone, which the carpenter's bench takes (it
    // makes stone picks): no place is left. It takes a load out, the
    // stone, to the bench's store (D-188). With a place left in its pack,
    // it keeps it.
    let scene = Scene::new("pick-want")
        .work_stack("pegs", "wooden-peg", 5, "backpack-1")
        .work_stack("ore", "zinc-ore", 1, "backpack-1")
        .work_stack("scrap", "iron-scrap", 1, "backpack-1")
        .work_stack("stone", "stone", 1, "backpack-1");
    let stored = |scene: &Scene| {
        let world = scene.play(300);
        value(&world, "Attached", scene.slot("stone")).unwrap()[0] == scene.slot("workshop-12")
    };
    assert!(stored(&scene));
    assert!(!stored(&scene.clone().with(
        "backpack-1",
        "Container",
        "capacity",
        "Int(7)"
    )));
}

#[test]
fn bars_for_a_pick_asked_for_aloud_are_hauled_out_of_another_store() {
    // The cave mined out, the plan in force with nothing marked: the two
    // miners have nothing to dig. The second's pick is worn through.
    // Three copper bars lie in the carpenter's bench's store, where they
    // were left, and a handle in the anvil's: it asks aloud for a copper
    // pick, the bars are hauled to the anvil, and the pick made (D-266).
    // Before, nothing went from one store to another.
    let scene = Scene::new("pick-want")
        .work_dig(0, |_| true)
        .wear_worn("pick-1", 1199)
        .work_belt("belt-0", "dwarf-0")
        .work_belt("belt-1", "dwarf-1")
        .work_stack("bars", "copper-bar", 3, "workshop-12")
        .work_stack("handle", "tool-handle", 1, "workshop-1");
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let (anvil, bars) = (scene.slot("workshop-1"), scene.slot("bars"));
    let (world, made) = scene.play_until(3000, |world| work_count(world, "copper-pick").0 > 0);
    assert!(
        made,
        "bars in {:?}, anvil {anvil}",
        value(&world, "Attached", bars)
    );
}

#[test]
fn stone_for_a_pick_asked_for_aloud_is_hauled_to_the_bench_that_makes_it() {
    // The second miner's pick is worn through and its pack full. A haft
    // is in the carpenter's bench, and two stones lie in the cave, which
    // the mason's bench takes too. It asks aloud for a stone pick, so the
    // stones go to the carpenter's bench, and it makes one (D-254).
    // Before, every stone went to the mason's, the first that takes it.
    let scene = Scene::new("pick-want")
        .with("workshop-1", "Workshop", "number", "Int(2)")
        .wear_worn("pick-1", 1199)
        .with("backpack-1", "Container", "capacity", "Int(2)")
        .work_stack("haft", "wooden-haft", 1, "workshop-12")
        .work_add(&format!(
            r#"(id: "stones", at: (15, 11), components: {{"Stack": {{"kind": Int({}), "count": Int(2)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        ));
    // Made, whenever it is: once made, the dwarf takes it up.
    let (_, made) = scene.play_until(1500, |world| work_count(world, "stone-pick").0 == 1);
    assert!(made);
}

#[test]
fn a_lonely_dwarf_below_climbs_to_company_above() {
    // One dwarf on the level below, in a tile dug beside a stair up, the
    // other in the cave above. Lonely, it climbs to the other to talk
    // (D-196); with company enough, it stays below. Before, a dwarf
    // sought company only on its own level, and one alone below grew
    // lonely until its mood sank to -500.
    let (dwarf, stair) = ((15, 11), (16, 11));
    let scene = Scene::new("lonely-levels")
        .work_dig(1, |at| at == dwarf || at == stair)
        .work_stair(stair)
        .work_on_level("dwarf-0", 1);
    let below = scene.slot("dwarf-0");
    let went_up = |scene: &Scene| {
        scene
            .play_until(1300, |world| {
                value(world, "Walker", below).unwrap()[6].cast_signed() == 0
            })
            .1
    };
    assert!(went_up(
        &scene
            .clone()
            .with("dwarf-0", "Chatter", "company", "Int(0)")
    ));
    assert!(!went_up(&scene));
}

#[test]
fn a_tired_dwarf_sleeps_in_a_bed_a_level_below_nearer_than_the_one_above() {
    // A tired dwarf by a stair down, a bed at the far end of the cave,
    // 23 tiles away, and a bed a level below, beside the stair's foot.
    // A bed on another level is a climb away, by how many levels, as a
    // load there is (D-224): it goes down to the near one. Without the
    // bed below it walks to the far one. Before, a dwarf weighed beds
    // only on the surface and its own level: in the spills' run the
    // miners on level 13 walked up to the surface to sleep, and a
    // quarter of the colony's time went on the way to bed.
    // The vocabulary's `beds`, the set a bed offers to be of.
    const BEDS: u32 = 4;
    let (stair, below) = ((16, 11), (17, 11));
    let scene = Scene::new("bed-levels")
        .work_dig(1, |at| at == stair || at == below)
        .work_stair(stair);
    let near = scene.clone().work_add(&format!(
        r#"(id: "bed-below", at: ({}, {}), components: {{"Bed": {{}}, "Offer": {{"set": Int({BEDS})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        below.0,
        below.1,
    ));
    let went_down = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-0");
        scene
            .play_until(600, |world| {
                value(world, "Walker", dwarf).unwrap()[6].cast_signed() == 1
            })
            .1
    };
    assert!(went_down(&near), "to the bed below");
    assert!(!went_down(&scene), "to the bed above");
}

#[test]
fn a_smith_makes_no_brass_keys_while_another_smith_holds_them() {
    // Two smiths by the anvil, the trader's till full enough that an
    // iron lock is worth making, so the two brass keys it takes are too.
    // The other has an iron bar and a brass spring for the lock. The first has two coils of brass wire, which make two keys. With
    // the other holding two keys already, the first leaves its wire be:
    // what the colony's work takes is counted of all who would work it
    // (D-200). Without them, it makes the keys. Before, each smith made
    // its own pair, and twelve brass keys lay in packs opening nothing.
    let scene = Scene::new("keys")
        .work_stack("wire", "brass-wire", 2, "backpack-0")
        .work_stack("bar", "iron-bar", 1, "backpack-1")
        .work_stack("spring", "brass-spring", 1, "backpack-1");
    let wire_left =
        |scene: &Scene| work_in(&scene.play(1200), "brass-wire", scene.slot("backpack-0"));
    let held = scene
        .clone()
        .work_stack("keys", "brass-key", 2, "backpack-1");
    assert_eq!(wire_left(&held), 2, "the other's keys will do");
    assert_eq!(wire_left(&scene), 0, "made into keys");
}

#[test]
fn a_smith_makes_no_brass_keys_while_the_anvils_store_holds_them() {
    // As above, but the two keys lie in the anvil's store, where a dwarf
    // with a full pack puts what it keeps for the work there (D-188).
    // What the workshops' stores hold counts with what dwarves keep
    // (D-205): the smith leaves its wire be. Before, a thing put in a
    // store was counted no more and made again: in iteration 8's run 21
    // limestone blocks lay in the mason's store, squared of limestone
    // that would have made the stone blocks the rooms waited for.
    let scene = Scene::new("keys")
        .work_stack("wire", "brass-wire", 2, "backpack-0")
        .work_stack("bar", "iron-bar", 1, "backpack-1")
        .work_stack("spring", "brass-spring", 1, "backpack-1")
        .work_stack("keys", "brass-key", 2, "workshop-1");
    let wire_left = work_in(&scene.play(1200), "brass-wire", scene.slot("backpack-0"));
    assert_eq!(wire_left, 2, "the stored keys will do");
}

#[test]
fn a_miner_deep_below_climbs_to_a_mushroom_on_the_surface_only_hungry() {
    // A miner four levels below the cave, at the foot of the stairs down,
    // remembering a mushroom lying in the cave. A mushroom on the surface is a climb away, as a
    // store is (D-198): seven tenths fed, it digs on below; a fifth fed,
    // it heads up to eat. Before, the climb was left out of a mushroom's
    // score, so the reserve that makes a dwarf below turn back in time
    // (D-151) drew it up from deep levels well fed: at the end of
    // iteration 6's run, miners on levels 4 to 6 climbed to eat at seven
    // tenths fed, and mining crawled.
    let (dwarf, food) = ((16, 11), (14, 11));
    let mushroom = kind_number("mushroom");
    // A stair at its tile on each level up to the cave, the way it would
    // climb: walled in, the surface would be no climb away (D-397).
    let mut scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_level(1, 3, true)
        .work_level(1, 4, true);
    for z in 1..=4 {
        scene = scene.work_dig(z, |at| at == dwarf);
    }
    for z in 0..4 {
        scene = scene.work_add(&format!(
            r#"(id: "stair-{z}", at: ({}, {}), components: {{"Stair": {{}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#,
            dwarf.0, dwarf.1
        ));
    }
    let scene = scene
        .work_on_level("dwarf-0", 4)
        .work_add(&format!(
            r#"(id: "far-food", at: ({}, {}), components: {{"Stack": {{"kind": Int({mushroom}), "count": Int(1)}}, "Energy": {{"amount": Int(800), "most": Int(800)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            food.0, food.1
        ))
        .work_add(&format!(
            r#"(id: "knows-far-food", at: ({}, {}), components: {{"Recall": {{"who": Signal(Entity("dwarf-0")), "what": Signal(Entity("far-food")), "by": Signal(None), "told": Signal(None), "x": X(0), "y": Y(0), "how": Int({LOOSE})}}}}),"#,
            food.0, food.1
        ));
    let below = scene.slot("dwarf-0");
    // Whether, its mind made up, it heads for the mushroom above.
    let heads_up = |amount: u32| {
        let world = scene
            .clone()
            .with("dwarf-0", "Energy", "amount", &format!("Int({amount})"))
            .play(30);
        let to = value(&world, "Destination", below).unwrap();
        (
            to[0].cast_signed(),
            to[1].cast_signed(),
            to[3].cast_signed(),
        ) == (food.0, food.1, 0)
    };
    // Of its 3,000.
    assert!(!heads_up(2100), "digs on below");
    assert!(heads_up(600), "climbs to eat");
}

#[test]
fn a_miner_deep_below_by_a_pool_on_its_level_drinks_there_only_thirsty() {
    // A miner on level 13, in a passage it dug, a pool on its own level
    // three tiles off. Nine tenths watered, it leaves the pool be; under
    // half, it drinks (D-211). Before, the reserve that makes a dwarf
    // below turn back in time (D-151) was added to a pool on its own
    // level, which no climb sets against: on level 13 it was worth 520
    // however full the dwarf, more than mining, and in iteration 9's run
    // four miners went back and forth between a pool and the rock marked
    // to dig 20 tiles off, mining some five tiles in five minutes.
    let pool = (13, 11);
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 13, false)
        .work_dig(13, |(x, y)| y == 11 && (12..=20).contains(&x))
        .work_on_level("dwarf-0", 13)
        .work_add(&format!(
            r#"(id: "deep-pool", at: ({}, {}), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(13)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            pool.0,
            pool.1,
            offer("pools")
        ))
        // A well's, clean (D-322).
        .clean_pools();
    let below = scene.slot("dwarf-0");
    // What it does once its mind is made up, at (16, 11).
    let drinks = |amount: u32| {
        let world = scene
            .clone()
            .with("dwarf-0", "Water", "amount", &format!("Int({amount})"))
            .play(2);
        value(&world, "Mind", below).unwrap()[0] == word("tasks", "drink")
    };
    // Of the 2,400 its body holds; its waterskin holds 1,200 more, full.
    assert!(!drinks(2160), "nine tenths watered, it leaves the pool be");
    assert!(drinks(400), "under half, it drinks");
}

#[test]
fn a_builder_goes_down_a_stair_to_build_a_door_the_plan_marks_below() {
    // A dwarf by the workshops with the two blocks a door takes, a stair
    // down beside it, and a door of the plan marked on the level below,
    // by the stair's foot, in a doorway dug out. It goes down and builds
    // it there (D-199). Before, a builder went to a site's place on the
    // first level whatever its level, and a door marked below was never
    // built.
    let (foot, door) = ((16, 13), (17, 13));
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_dig(1, |at| at == foot || at == door)
        .work_stair(foot)
        .work_add(&format!(
            r#"(id: "door-mark", at: ({}, {}), components: {{"Mark": {{"kind": Int(5), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#,
            door.0, door.1
        ));
    // The plan in force, as with an architect at its table.
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let doors_below = |scene: &Scene| {
        let world = scene.play_with(1200, &["tasks", "think", "craft", "walk", "place", "grasp"]);
        values(&world, "Door")
            .into_iter()
            .filter(|&(slot, _)| value(&world, "Tile", slot).is_some_and(|tile| tile[2] == 1))
            .count()
    };
    let blocks = scene
        .clone()
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    assert_eq!(doors_below(&blocks), 1, "built below");
    assert_eq!(doors_below(&scene), 0, "no blocks, no door");
}

/// The `work-levels` scene with the surface all dug, a stair down at
/// `foot` and the level below dug there and at `dug`, the plan in force,
/// as with an architect at its table, and a door of the plan marked at
/// each of `doors`, `(x, y, z)`, in that order, each facing up: each
/// added goes before those added already, so they are added last first.
fn doors_marked(foot: (i32, i32), dug: &[(i32, i32)], doors: &[(i32, i32, i32)]) -> Scene {
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_dig(1, |at| at == foot || dug.contains(&at))
        .work_stair(foot);
    let scene = doors.iter().enumerate().rev().fold(scene, |scene, (at, &(x, y, z))| {
        scene.work_add(&format!(
            r#"(id: "door-mark-{at}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(5), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#
        ))
    });
    Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    )
}

/// The levels of the doors built in `scene` after `ticks`, with only the
/// systems a builder needs.
fn doors_built_on(scene: &Scene, ticks: u64) -> Vec<u32> {
    let world = scene.play_with(
        ticks,
        &["tasks", "think", "craft", "walk", "place", "grasp"],
    );
    values(&world, "Door")
        .into_iter()
        .filter_map(|(slot, _)| value(&world, "Tile", slot).map(|tile| tile[2]))
        .collect()
}

#[test]
fn a_builder_below_with_its_blocks_builds_the_door_beside_it_before_one_on_the_surface() {
    // A builder at the foot of a stair, a level down, with the two blocks
    // a door takes; a door of the plan marked on the surface first, and
    // one beside it below. Each site is its own choice, weighed by its
    // turn and by the walk and the climb to it (D-228): it builds the one
    // beside it. Before, every builder was given the first site in the
    // plan's turn that no other held, the one on the surface, a climb
    // away, and in iteration 11's run six doors marked below stood unbuilt
    // while every dwarf carried two blocks.
    let (foot, below) = ((16, 11), (17, 11));
    let scene = doors_marked(foot, &[below], &[(20, 13, 0), (below.0, below.1, 1)])
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    assert_eq!(doors_built_on(&scene, 1200), vec![1], "the door beside it");
}

#[test]
fn a_builder_fetches_no_blocks_for_a_site_it_would_not_climb_down_to() {
    // A builder on the surface by the mason's store, which holds the two
    // blocks a door takes, a little tired, a bed four tiles off; the only
    // site a door of the plan six levels down, at the foot of a stair
    // from each level to the next. The fetch is weighed as the whole
    // errand, to the store and on down to the site with its climb
    // (D-228): a climb of six levels outweighs the build, and it goes to
    // bed, the blocks left in the store. Weighed by the walk to the store
    // alone, it fetched them, and then, the climb before it, went to bed
    // with them: in iteration 11's run every dwarf carried two blocks
    // while six doors marked below stood unbuilt.
    let (foot, door) = ((16, 13), (17, 13));
    let deep = 6;
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_dig(1, |at| at == foot || at == door);
    let scene = (2..=deep).fold(scene, |scene, z| scene.work_level(1, z, true));
    let scene = (0..deep).fold(scene, |scene, z| {
        scene.work_add(&format!(
            r#"(id: "stair-{z}", at: ({}, {}), components: {{"Stair": {{}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            foot.0, foot.1
        ))
    });
    let scene = scene
        .work_add(&format!(
            r#"(id: "door-mark", at: ({}, {}), components: {{"Mark": {{"kind": Int(5), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({deep})}}}}),"#,
            door.0, door.1
        ))
        .work_add(&format!(
            r#"(id: "bed", at: (20, 11), components: {{"Bed": {{}}, {}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            offer("beds")
        ))
        .work_stack("blocks", "stone-block", 2, "workshop-2")
        .with("dwarf-0", "Rest", "amount", "Int(1500)");
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let world = scene.play_with(250, &["tasks", "think", "rest", "walk", "place", "grasp"]);
    assert_eq!(
        work_in(&world, "stone-block", scene.slot("workshop-2")),
        2,
        "the blocks left in the store"
    );
}

#[test]
fn a_builder_leaves_a_stairs_blocks_in_the_store_while_rock_lies_below() {
    // A builder on the surface, a door of the plan marked beside it, and
    // a level of rock below that no stair reaches yet. With the two
    // blocks the door takes in the mason's store, they are kept there for
    // the stair the way down takes, as the plan keeps them from the
    // workshops it sites (D-150, D-228); with four, it builds the door
    // with the two beyond them. Before, with each builder choosing its
    // own site, the workshops took every block as it was squared, and
    // the plan, waiting for a stair's blocks, opened no way down after
    // level 7.
    let scene = doors_marked((16, 13), &[], &[(17, 11, 0)]).without("stair");
    let with_blocks = |count: u32| {
        scene
            .clone()
            .work_stack("blocks", "stone-block", count, "workshop-2")
    };
    assert_eq!(
        doors_built_on(&with_blocks(2), 1200),
        vec![],
        "kept for the stair"
    );
    assert_eq!(
        doors_built_on(&with_blocks(4), 1200),
        vec![0],
        "built of the two beyond"
    );
}

#[test]
fn a_tired_dwarf_far_from_a_bed_sleeps_rough_by_its_temper_and_a_near_bed_wins() {
    // A tired dwarf a level down, at a stair's foot, with no will to
    // work, and a bed on the surface 23 tiles off, a walk and a climb of
    // 132. A bed is worth to it, over the floor, its comfort, 300, by
    // its sloth (D-230): lazy, 1000, it goes up to the bed; easy, 200, a
    // bed is worth 60 to it and it lies down where it is, on the floor.
    // With a bed beside it, near enough, it sleeps there. Before, a
    // dwarf walked to the nearest bed however far, or fell where it stood
    // with no rest left.
    let (stair, here) = ((16, 11), (15, 11));
    let scene = Scene::new("bed-levels")
        .work_dig(1, |at| at == stair || at == here)
        .work_stair(stair)
        .work_on_level("dwarf-0", 1)
        .with("dwarf-0", "Temper", "work", "Int(0)");
    // Where it is once asleep, and what it was doing.
    let slept = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-0");
        let (world, asleep) = scene.play_until(1300, |world| {
            value(world, "Rest", dwarf).is_some_and(|rest| rest[2] == 1)
        });
        assert!(asleep);
        let walker = value(&world, "Walker", dwarf).unwrap();
        (walker[6], value(&world, "Mind", dwarf).unwrap()[0])
    };
    let rough = word("tasks", "rough");
    let sleep = word("tasks", "sleep");
    let easy = scene.clone().with("dwarf-0", "Temper", "sloth", "Int(200)");
    assert_eq!(slept(&easy), (1, rough), "on the floor where it is");
    let lazy = scene.with("dwarf-0", "Temper", "sloth", "Int(1000)");
    assert_eq!(slept(&lazy), (0, sleep), "in the bed above");
    // D-463: a bed below at the far end of a passage, 23 tiles off, and
    // another above by the stair's head, nearer for all its climb: in a
    // cavern it goes up to the nearer; the beds above under the open
    // sky, which weigh `sky_shy` less with it, it walks to the one in
    // the rock. With none below, it sleeps above under the sky all the
    // same.
    let bed = |id: &str, at: (i32, i32), z: i32| {
        format!(
            r#"(id: "{id}", at: ({}, {}), components: {{"Bed": {{}}, {}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            at.0,
            at.1,
            offer("beds")
        )
    };
    let below = lazy
        .clone()
        .work_dig(1, |(x, y)| y == 11 && (14..=38).contains(&x))
        .work_add(&bed("bed-below", (38, 11), 1))
        .work_add(&bed("bed-head", (18, 11), 0));
    assert_eq!(slept(&below), (0, sleep), "the nearer, above");
    assert_eq!(slept(&below.under_the_sky()), (1, sleep), "in the rock");
    assert_eq!(
        slept(&lazy.clone().under_the_sky()),
        (0, sleep),
        "none below"
    );
    let near = easy.work_add(&format!(
        r#"(id: "bed-here", at: (14, 11), components: {{"Bed": {{}}, {}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        offer("beds")
    ));
    let near = near.work_dig(1, |at| at == (14, 11));
    assert_eq!(slept(&near), (1, sleep), "in the bed beside it");
}

#[test]
fn a_dwarf_on_the_surface_sinks_under_the_open_sky_and_faster_asleep() {
    // D-463: forty seconds of feeling and nothing else, a dwarf on the
    // top level. A cavern, it is as glad as it was; the surface, under
    // the open sky, it sinks; and asleep there, faster.
    let scene = Scene::new("bed-levels");
    let asleep = scene.clone().with(
        "dwarf-0",
        "Rest",
        "amount",
        "Int(10), \"asleep\": Bool(true)",
    );
    let mood = |scene: &Scene| {
        let world = scene.play_with(600, &["feel"]);
        value(&world, "Mood", scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    let (cavern, surface) = (mood(&scene), mood(&scene.clone().under_the_sky()));
    assert!(cavern - surface >= 5, "awake: {cavern} {surface}");
    let (under_rock, under_sky) = (mood(&asleep), mood(&asleep.clone().under_the_sky()));
    assert!(
        under_rock - under_sky > cavern - surface,
        "asleep: {under_rock} {under_sky}"
    );
}

#[test]
fn a_dwarf_waking_on_the_floor_where_it_chose_to_sleep_rough_is_the_gloomier() {
    // A dwarf asleep and all but rested: woken in the task of sleep it is
    // glad (`woke_rested`); woken where it chose to sleep rough, on the
    // floor, it is stiff and sore (`slept_rough`, D-230).
    let scene = Scene::new("bed-levels").with(
        "dwarf-0",
        "Rest",
        "amount",
        "Int(2999), \"asleep\": Bool(true)",
    );
    let dwarf = scene.slot("dwarf-0");
    let mood = |task: &str| {
        let line = scene.line("dwarf-0").to_string();
        let at = line.replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", task)),
            1,
        );
        let scene = Scene(scene.0.replacen(&line, &at, 1));
        let world = scene.play_with(3, &["rest", "feel"]);
        value(&world, "Mood", dwarf).unwrap()[0].cast_signed()
    };
    assert!(mood("sleep") > 0, "woken rested in the task of sleep");
    assert!(mood("rough") < 0, "woken on the floor");
}

#[test]
fn the_opener_in_the_pocket_at_a_stairs_foot_digs_room_beside_it_to_open_the_way_on() {
    // The cave mined out; the level below solid but for the foot of a
    // stair down from the cave, where the opener stands with a stair's
    // two blocks, the plan wanting a way opened to the level below that.
    let foot = (16, 13);
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |at| at == foot)
        .work_stair(foot)
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    let scene = Scene(scene.0.replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(2)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    // Every tile of the pocket is the foot of the stair from above, where
    // a way down would cut that stair off (D-151), so it digs a tile of
    // rock beside it, and opens the way down from there. Before, it stood
    // in the pocket with no destination for good.
    let mut stairs = work_levels(&world).1;
    stairs.sort_unstable();
    assert_eq!(stairs, vec![0, 1], "a stair down from the level below");
}

#[test]
fn the_opener_takes_the_blocks_lying_about_for_its_stair() {
    // The opener below the cave, the plan wanting a way on down, nothing
    // in the mason's store, and two stone blocks lying along its
    // corridor, where an opener before it put them down. It takes them up
    // and builds its stair of them (D-256). Before, it stood with no
    // destination until the store had some.
    // Or in the cave above, up the stair.
    let stairs = |(x, y): (i32, i32), z: i32| {
        let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |(x, y)| x == 16 && (11..=14).contains(&y))
        .work_stair((16, 11))
        .work_on_level("dwarf-0", 1)
        .work_belt("belt", "dwarf-0")
        .work_add(&format!(
            r#"(id: "blocks", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(2)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#,
            kind_number("stone-block")
        ));
        let scene = Scene(scene.0.replacen(
            r#""Plan": {}"#,
            r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(2)}"#,
            1,
        ));
        let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
        let mut stairs = work_levels(&world).1;
        stairs.sort_unstable();
        stairs
    };
    assert_eq!(stairs((16, 13), 1), vec![0, 1]);
    assert_eq!(stairs((17, 13), 0), vec![0, 1]);
}

#[test]
fn a_miner_with_no_room_in_its_pack_for_blocks_leaves_the_way_to_one_with_room() {
    // Two miners in a cave mined out, over solid rock, the plan wanting a
    // way down, and a stair's blocks in the mason's store. The first
    // miner's pack is full with its coins and waterskin: the second opens
    // the way (D-257). Before, the first stood with the blocks in its
    // hand for good.
    let scene = Scene::new("work-pocket")
        .work_dig(0, |_| true)
        .with("backpack-0", "Container", "capacity", "Int(2)")
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_stack("blocks", "stone-block", 2, "workshop-2");
    let scene = Scene(scene.0.replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(1)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    assert_eq!(work_levels(&world).1, vec![0]);
}

#[test]
fn the_opener_opens_no_way_down_that_parts_the_floor() {
    // The cave mined out; below it, the foot of its stair and a corridor
    // of two tiles on from it, and the opener at the foot with a stair's
    // blocks. A way down at the corridor's first tile would shut in
    // whoever was at its end: it opens one at the end (D-255). Before, it
    // took the first, the nearest.
    let foot = (16, 11);
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |(x, y)| x == 16 && (11..=13).contains(&y))
        .work_stair(foot)
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    let scene = Scene(scene.0.replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(2)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    let below: Vec<(u32, u32)> = values(&world, "Stair")
        .iter()
        .map(|&(stair, _)| value(&world, "Tile", stair).unwrap())
        .filter(|tile| tile[2] == 1)
        .map(|tile| (tile[0], tile[1]))
        .collect();
    assert_eq!(below, vec![(16, 13)]);
}

#[test]
fn the_opener_builds_another_stair_where_the_plan_marks_one() {
    // The cave mined out, and below it a corridor under it, a stair at its
    // one end; the plan marks a stair's place at the other, and the opener
    // carries a stair's blocks. It opens the floor there and builds the
    // stair (D-276); from the level below too, climbing to it first.
    let stairs = |level: i32| {
        let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |(x, y)| y == 12 && (16..=22).contains(&x))
        .work_stair((16, 12))
        .work_on_level("dwarf-0", level)
        .work_belt("belt", "dwarf-0")
        .work_stack("blocks", "stone-block", 2, "backpack-0")
        .work_add(
            r#"(id: "stair-mark", at: (22, 12), components: {"Mark": {"kind": Int(8), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}}),"#,
        );
        let scene = Scene(scene.0.replacen(
            r#""Plan": {}"#,
            r#""Plan": {"active": Bool(true)}"#,
            1,
        ));
        let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
        let mut stairs: Vec<(u32, u32, u32)> = values(&world, "Stair")
            .iter()
            .map(|&(stair, _)| {
                let tile = value(&world, "Tile", stair).unwrap();
                (tile[0], tile[1], tile[2])
            })
            .collect();
        stairs.sort_unstable();
        stairs
    };
    assert_eq!(stairs(0), vec![(16, 12, 0), (22, 12, 0)]);
    assert_eq!(stairs(1), vec![(16, 12, 0), (22, 12, 0)]);
}

#[test]
fn the_opener_opens_no_way_down_beside_rock_marked_to_dig() {
    // As above, the corridor a tile longer, and rock marked to dig beside
    // its end: a way down there would leave a hole as the only way in to
    // the rock (D-269). It opens it elsewhere. Before, in iteration 33's
    // run, a corridor marked on level 24 began beside a hole so dug, and
    // nobody could dig it.
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |(x, y)| x == 16 && (11..=14).contains(&y))
        .work_stair((16, 11))
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 2, "backpack-0")
        .work_add(
            r#"(id: "dig-rock", at: (17, 14), components: {"Mark": {"kind": Int(0), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0), "z": Int(1)}}),"#,
        );
    let scene = Scene(scene.0.replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(2)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    let below: Vec<(u32, u32)> = values(&world, "Stair")
        .iter()
        .map(|&(stair, _)| value(&world, "Tile", stair).unwrap())
        .filter(|tile| tile[2] == 1)
        .map(|tile| (tile[0], tile[1]))
        .collect();
    assert_eq!(below.len(), 1, "a way down: {below:?}");
    assert_ne!(below, vec![(16, 14)], "not beside the marked rock");
}

#[test]
fn a_miner_in_a_pocket_with_no_rock_it_may_dig_on_any_level_reached_does_not_mine() {
    // The second miner, not the opener, in the pocket at the foot of a
    // stair down from the cave, the plan in force and the rock marked to
    // dig only on the level below, which no stair reaches yet. A stair
    // leads to rock elsewhere only if a level reached has rock it may dig
    // (D-206): it has no mining to choose. With one tile left in the cave
    // marked to dig, it climbs to it and mines. Before, a stair on its
    // level was enough: in iteration 8's run two miners stood "mining (on
    // the way)" with no destination in such a pocket on level 11 for the
    // last twenty minutes, one at 2% rest and −403 mood.
    let (foot, cave_rock) = ((16, 12), (20, 11));
    let mark = |(x, y): (i32, i32), z: i32| {
        format!(
            r#"(id: "dig-{x}-{y}-{z}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#
        )
    };
    // And a tile beside it for the opener, who would go to the one tile
    // first, the other then finding none free (D-427).
    let spare_rock = (21, 11);
    let scene = |rock_in_cave: bool| {
        let scene = Scene::new("work-pocket")
            .work_dig(0, |at| {
                !rock_in_cave || (at != cave_rock && at != spare_rock)
            })
            .work_level(1, 2, true)
            .work_dig(1, |at| at == foot)
            .work_stair(foot)
            .work_on_level("dwarf-1", 1)
            .work_add(&mark((16, 13), 2));
        let scene = if rock_in_cave {
            scene
                .work_add(&mark(cave_rock, 0))
                .work_add(&mark(spare_rock, 0))
        } else {
            scene
        };
        Scene(
            scene
                .0
                .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
        )
    };
    let mining = |scene: &Scene| {
        let world = scene.play_with(300, &["tasks", "think", "walk", "place", "grasp"]);
        at_mining(&world, scene.slot("dwarf-1"))
    };
    assert!(!mining(&scene(false)), "nothing to mine");
    assert!(mining(&scene(true)), "the cave's rock");
}

#[test]
fn a_miner_between_rock_shut_in_and_rock_to_dig_goes_to_the_one_it_can_dig() {
    // The second miner on the second level below, the plan in force. Rock
    // is marked one level up, in solid rock with no floor beside it, and
    // two levels down, beside the passage the stairs lead to. It goes
    // down (D-261). Before, the nearer marks drew it up, and from there
    // the others down, without end.
    let shaft = [(16, 12), (17, 12), (18, 12), (19, 12)];
    let mark = |(x, y): (i32, i32), z: i32| {
        format!(
            r#"(id: "dig-{x}-{y}-{z}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#
        )
    };
    let stair = |(x, y): (i32, i32), z: i32| {
        format!(
            r#"(id: "stair-{z}", at: ({x}, {y}), components: {{"Stair": {{}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int({z})}}, "Position": {{"x": X(0), "y": Y(0), "z": Int({z})}}}}),"#
        )
    };
    let mut scene = Scene::new("work-pocket").work_dig(0, |_| true);
    for z in 2..=4 {
        scene = scene.work_level(1, z, true);
    }
    for z in 1..=4 {
        scene = scene.work_dig(z, move |at| shaft.contains(&at));
    }
    for (z, at) in (0..).zip(shaft) {
        scene = scene.work_add(&stair(at, z));
    }
    let scene = scene
        .work_on_level("dwarf-1", 2)
        .work_add(&mark((30, 20), 1))
        .work_add(&mark((20, 12), 4));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let world = scene.play_with(400, &["tasks", "think", "walk", "place", "grasp"]);
    assert_eq!(
        value(&world, "Walker", scene.slot("dwarf-1")).unwrap()[6],
        4
    );
}

#[test]
fn a_miner_goes_below_only_to_rock_the_stairs_lead_to() {
    // The cave mined out, the plan in force. Below it, a corridor at the
    // foot of a stair, and apart from it, walled off, a pocket of floor
    // beside rock marked to dig. With no stair into the pocket, the miner
    // stays above, and does not take up mining (D-268); with one, it goes
    // down there, beside the rock.
    // Before, rock marked anywhere on the level drew it down the first
    // stair, and back up from the corridor, without end.
    let (corridor, pocket, rock) = ([(16, 12), (17, 12)], [(24, 12), (25, 12)], (26, 12));
    // And another tile of rock over the pocket, so that the opener and
    // the miner each have one: a tile another is headed for is not to be
    // had (D-427).
    let marks = [rock, (25, 11)].map(|(x, y)| {
        format!(
            r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#
        )
    });
    let scene = |pocket_stair: bool| {
        let scene = Scene::new("work-pocket")
            .work_dig(0, |_| true)
            .work_level(1, 2, true)
            .work_dig(1, move |at| corridor.contains(&at) || pocket.contains(&at))
            .work_stair(corridor[0])
            .work_add(&marks[0])
            .work_add(&marks[1]);
        let scene = if pocket_stair {
            scene.work_add(&format!(
                r#"(id: "stair-pocket", at: ({}, {}), components: {{"Stair": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                pocket[0].0, pocket[0].1
            ))
        } else {
            scene
        };
        Scene(
            scene
                .0
                .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
        )
    };
    // Its level, whether it is in the pocket, and whether it is mining.
    let below = |scene: &Scene| {
        let miner = scene.slot("dwarf-1");
        let world = scene.play_with(600, &["tasks", "think", "walk", "place", "grasp"]);
        let walker = value(&world, "Walker", miner).unwrap();
        let mining = at_mining(&world, miner);
        (walker[6], walker[0] as i32 >= pocket[0].0, mining)
    };
    assert_eq!(
        below(&scene(false)),
        (0, false, false),
        "no way to the rock: above, at other work"
    );
    assert_eq!(
        below(&scene(true)),
        (1, true, true),
        "down by the pocket's stair"
    );
}

#[test]
fn a_miner_whose_pack_is_full_of_its_own_things_still_mines_first() {
    // The second miner, on the surface by the workshops, the plan in force
    // and a tile of the cave marked to dig. Its pack of six holds its
    // coins, its waterskin and things it owns, none of which a store takes.
    // Full of them, mining comes first for it as with a place to spare
    // (D-213); full with a stone the mason's store takes, it does not, and
    // empties its pack first (D-188). Before, any full pack held mining
    // back: in this iteration's first run Helvi, a miner, hauled on the
    // surface for half an hour, her pack full with her pick, coins, skin,
    // flute, mallet and key, while rock lay marked below.
    // And a tile beside it for the other, the first to it (D-427).
    let (cave_rock, spare_rock) = ((20, 11), (21, 11));
    let scene = |owned: u32, stone: bool| {
        let mut scene = Scene::new("work-pocket")
            .work_dig(0, |at| at != cave_rock && at != spare_rock)
            .work_add(&format!(
                r#"(id: "dig-spare", at: ({}, {}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#,
                spare_rock.0, spare_rock.1
            ))
            .work_add(
            &format!(
                r#"(id: "dig-rock", at: ({}, {}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#,
                cave_rock.0, cave_rock.1
            ),
        );
        for n in 0..owned {
            scene = scene.work_add(&format!(
                r#"(id: "flute-{n}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(Entity("backpack-1")), "how": Int({INSIDE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                kind_number("stalk-flute")
            ));
        }
        if stone {
            scene = scene.work_stack("a-stone", "stone", 1, "backpack-1");
        }
        Scene(
            scene
                .0
                .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
        )
    };
    // What mining scores for it, once its mind is made up.
    let mining = |scene: &Scene| {
        let world = scene.play_with(2, &["tasks", "think"]);
        let intent = value(&world, "Intent", scene.slot("dwarf-1")).unwrap();
        (intent[8] == 0).then(|| intent[9].cast_signed())
    };
    let room = mining(&scene(3, false)).expect("it mines with a place to spare");
    assert_eq!(
        mining(&scene(4, false)),
        Some(room),
        "full of its own things"
    );
    assert!(
        mining(&scene(3, true)).is_none_or(|score| score < room),
        "full with a stone to take to the store"
    );
}

/// A mushroom, `id`, held in `part`, so rich that its eater's stomach and
/// fat have no room for all of it.
fn mushroom_held(id: &str, part: &str) -> String {
    format!(
        r#"(id: "{id}", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(20000), "most": Int(20000)}}, "Attached": {{"to": Signal(Entity("{part}")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("mushroom")
    )
}

#[test]
fn a_full_miner_with_food_in_its_hand_and_mouth_puts_it_down_and_takes_its_pick() {
    // A miner, its body and stomach full, rock round it marked to dig, its
    // pick on its belt, a mushroom in its mouth and another in its hand.
    // It frees its hand and takes its pick (D-250). Before, the one in its
    // hand waited for its mouth, and the one in its mouth for its stomach,
    // and it stood beside its rock: a run mined nothing for 63,000 ticks.
    let scene = (15..=20)
        .flat_map(|x| [(x, 10), (x, 14)])
        .fold(
            Scene::new("sharpen").work_belt("belt", "dwarf-0"),
            |scene, (x, y)| {
                scene.work_add(&format!(
                    r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
                ))
            },
        )
        .with("dwarf-0-stomach", "Energy", "amount", "Int(3000)")
        .work_add(&mushroom_held("chewed", "dwarf-0-mouth"))
        .work_add(&mushroom_held("next", "dwarf-0-hand-1"));
    let line = scene.line("pick-0").to_string();
    let hung = line.replacen(
        r#""Attached": {"to": Signal(Entity("dwarf-0-hand-1")), "how": Int(2)}"#,
        &format!(r#""Attached": {{"to": Signal(Entity("belt")), "how": Int({INSIDE})}}"#),
        1,
    );
    assert_ne!(line, hung);
    let scene = Scene(scene.0.replacen(&line, &hung, 1).replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true)}"#,
        1,
    ));
    let (_, digging) = scene.play_until(120, |world| {
        value(world, "Attached", scene.slot("pick-0"))
            .is_some_and(|link| link[0] == scene.slot("dwarf-0-hand-1"))
    });
    assert!(digging, "its pick in hand");
}

#[test]
fn a_miner_gathers_a_mushroom_only_with_a_place_free_in_its_pack() {
    // A miner by the hearth, its rock marked to dig, a mushroom lying
    // under it and one in its pack. With a place free in its pack it takes
    // the one lying up; with none it leaves it lying, as mushrooms do not
    // stack (D-250). Before, one in its pack passed for room for any more.
    let scene = [(16, 10), (17, 11), (16, 12)]
        .into_iter()
        .fold(
            Scene::new("work-hearth").work_belt("belt", "dwarf-0"),
            |scene, (x, y)| {
                scene.work_add(&format!(
                    r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
                ))
            },
        )
        .with("dwarf-0", "Role", "held", "Int(1)")
        .work_food("carried", "mushroom", 800, "backpack-0")
        .work_add(&format!(
            r#"(id: "lying", at: (16, 11), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Energy": {{"amount": Int(800), "most": Int(800)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("mushroom")
        ));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let taken = |scene: &Scene| {
        let systems = ["tasks", "think", "perceive", "walk", "place", "grasp"];
        let world = scene.play_with(30, &systems);
        value(&world, "Attached", scene.slot("lying")).is_some_and(|link| link[2] != LOOSE)
    };
    // As laden either way, or more with the place free.
    let laden = |sorts: &[(&str, u32)]| {
        sorts.iter().fold(scene.clone(), |scene, &(kind, count)| {
            scene.work_stack(kind, kind, count, "backpack-0")
        })
    };
    assert!(taken(&laden(&[("stone", 1), ("clay", 2)])), "taken up");
    assert!(
        !taken(&laden(&[("stone", 1), ("clay", 1), ("sand", 1)])),
        "left lying"
    );
}

/// The miner by a carpenter's bench, the whole catalogue, belted, the plan
/// in force, the tiles `dig` marked to dig, and one of `kind`, `load`,
/// lying beside it.
fn by_the_bench(kind: &str, dig: &[(i32, i32)]) -> Scene {
    let scene = dig
        .iter()
        .fold(
            Scene::new("sharpen").work_belt("belt", "dwarf-0"),
            |scene, (x, y)| {
                scene.work_add(&format!(
                    r#"(id: "dig-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int(0), "what": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}}}),"#
                ))
            },
        )
        .with("workshop-0", "Workshop", "number", "Int(12)")
        .work_add(&format!(
            r#"(id: "load", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        ));
    Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    )
}

#[test]
fn a_dwarf_alone_goes_to_haul_no_load_too_heavy_for_its_hand() {
    // The bench takes logs and stalks. A stalk weighs six kilograms and a
    // hand grips four (D-107): the miner, its other hand free to lend its
    // grip, sets out for it (D-314); with a stone in that hand, alone, it
    // does not (D-252, D-265). Before, a hauler stood over it with empty
    // hands till a need drew it off.
    let hauls = |kind: &str, busy: bool| {
        let scene = by_the_bench(kind, &[]);
        let scene = if busy {
            scene.work_add(&format!(
                r#"(id: "busy", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-0")), "how": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                kind_number("stone")
            ))
        } else {
            scene
        };
        let load = scene.slot("load");
        let (_, sets_out) = scene.play_until(120, |world| {
            values(world, "Errand")
                .iter()
                .any(|(_, errand)| errand[0] != 0 && errand[1] == load)
        });
        sets_out
    };
    assert!(hauls("log", false), "a log");
    assert!(hauls("fungus-stalk", false), "a stalk, with both hands");
    assert!(!hauls("fungus-stalk", true), "a stalk, a hand full");
}

#[test]
fn two_dwarves_carry_together_a_load_too_heavy_for_one() {
    // A stalk, six kilograms, lies by the carpenter's bench, and the
    // mason is sent to carry it into the bench's store; each hand grips
    // four, and the mason's other hand holds a stone, so lends nothing
    // (D-314). The smith helps carry it, bearing it beside it (D-265).
    // Without the help, it lies where it is.
    let scene = Scene::new("carry-pair")
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_add(&format!(
            r#"(id: "load", at: (18, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("fungus-stalk")
        ))
        .work_add(&format!(
            r#"(id: "busy", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-0")), "how": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        ));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let line = scene.line("dwarf-0").to_string();
    let sent = line
        .replacen(
            r#""Errand": {}"#,
            r#""Errand": {"step": Int(1), "item": Signal(Entity("load")), "into": Signal(Entity("workshop-12"))}"#,
            1,
        )
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "haul")),
            1,
        );
    let scene = Scene(scene.0.replacen(&line, &sent, 1));
    let (load, bench) = (scene.slot("load"), scene.slot("workshop-12"));
    // Stored, and the smith, its hauler hauling no more, helps no more.
    let smith = scene.slot("dwarf-1");
    let (_, stored) = scene.play_until(1800, |world| {
        value(world, "Attached", load).is_some_and(|link| link[0] == bench)
            && value(world, "Mind", smith).is_some_and(|mind| mind[0] != word("tasks", "help"))
    });
    assert!(stored);
}

#[test]
fn two_haulers_of_loads_too_heavy_for_one_carry_both_in() {
    // Two stalks lie by the carpenter's bench, and the two dwarves, caring
    // for each other, set out for them: one helps, then the other, and
    // both are stored (D-265). A hauler kept from helping while it hauls
    // a load too heavy for its own hand waits for ever, as does the other.
    let stalk = |id: &str, at: (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({}, {}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            at.0,
            at.1,
            kind_number("fungus-stalk")
        )
    };
    let scene = Scene::new("carry-pair")
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_add(&stalk("load", (18, 13)))
        .work_add(&stalk("load-2", (14, 13)))
        // Caring enough that helping the other outweighs keeping on.
        .with("dwarf-0", "Temper", "care", "Int(700)")
        .with("dwarf-1", "Temper", "care", "Int(700)");
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let bench = scene.slot("workshop-12");
    let loads = [scene.slot("load"), scene.slot("load-2")];
    let (_, stored) = scene.play_until(3600, |world| {
        loads
            .iter()
            .all(|&load| value(world, "Attached", load).is_some_and(|link| link[0] == bench))
    });
    assert!(stored);
}

#[test]
fn of_two_come_to_help_one_hauler_the_nearer_stays_and_the_load_is_carried() {
    // The mason is sent for a stalk too heavy for its hand; the smith and
    // the carpenter, caring, would each help. The smith, nearer, helps;
    // the carpenter, one more than is needed, goes back to its own work
    // (D-305). Before, both came, each saw the other there and left, and
    // both came again, every few ticks: the stalk never moved.
    let scene = Scene::new("carry-three")
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_belt("belt-c", "dwarf-2")
        .with("dwarf-1", "Temper", "care", "Int(700)")
        .with("dwarf-2", "Temper", "care", "Int(700)")
        // A stone in the mason's other hand, which so lends no grip
        // (D-314): the stalk needs one more hand.
        .work_add(&format!(
            r#"(id: "busy", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-0")), "how": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        ))
        .work_add(&format!(
            r#"(id: "load", at: (18, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("fungus-stalk")
        ));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let line = scene.line("dwarf-0").to_string();
    let sent = line
        .replacen(
            r#""Errand": {}"#,
            r#""Errand": {"step": Int(1), "item": Signal(Entity("load")), "into": Signal(Entity("workshop-12"))}"#,
            1,
        )
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "haul")),
            1,
        );
    let scene = Scene(scene.0.replacen(&line, &sent, 1));
    // Carried in: off the floor, and out of the mason's hands, into the
    // bench's store, where the carpenter may take it up to work.
    let (load, mason) = (scene.slot("load"), scene.slot("dwarf-0"));
    let (_, carried) = scene.play_until(150, |world| {
        value(world, "Attached", load).is_some_and(|link| {
            link[2] != LOOSE
                && ![scene.slot("dwarf-0-hand-0"), scene.slot("dwarf-0-hand-1")].contains(&link[0])
        }) && value(world, "Errand", mason).is_some_and(|errand| errand[0] == 0)
    });
    assert!(carried);
}

#[test]
fn a_helper_whose_hauler_hauls_no_more_stops_helping() {
    // The smith helps carry for the mason, who hauls nothing: it is done
    // helping, the tick it looks (D-265).
    let scene = Scene::new("carry-pair");
    let line = scene.line("dwarf-1").to_string();
    let helping = line.replacen(
        r#""Mind": {"aid": Signal(None)"#,
        &format!(
            r#""Mind": {{"task": Int({}), "aid": Signal(Entity("dwarf-0"))"#,
            word("tasks", "help")
        ),
        1,
    );
    assert_ne!(helping, line, "the smith set to help");
    let scene = Scene(scene.0.replacen(&line, &helping, 1));
    let world = scene.play_with(1, &["tasks"]);
    let mind = value(&world, "Mind", scene.slot("dwarf-1")).unwrap();
    assert_ne!(mind[0], word("tasks", "help"));
}

#[test]
fn a_dwarf_a_level_away_comes_up_the_stair_to_help_carry() {
    // As above, the mason already sent for the stalk, a stone in its other
    // hand, but the smith on the level below, a stair between: it comes up
    // to help carry it (D-265), the way by the stair.
    let scene = Scene::new("carry-pair")
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_level(0, 1, true)
        .work_stair((17, 12))
        .work_on_level("dwarf-1", 1)
        .work_add(&format!(
            r#"(id: "busy", components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-0")), "how": Int(2)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone")
        ))
        .work_add(&format!(
            r#"(id: "load", at: (18, 13), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("fungus-stalk")
        ));
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    // The mason already sent for the stalk, waiting for a hand.
    let line = scene.line("dwarf-0").to_string();
    let sent = line
        .replacen(
            r#""Errand": {}"#,
            r#""Errand": {"step": Int(1), "item": Signal(Entity("load")), "into": Signal(Entity("workshop-12"))}"#,
            1,
        )
        .replacen(
            r#""Mind": {"#,
            &format!(r#""Mind": {{"task": Int({}), "#, word("tasks", "haul")),
            1,
        );
    let scene = Scene(scene.0.replacen(&line, &sent, 1));
    let smith = scene.slot("dwarf-1");
    let (_, helps) = scene.play_until(600, |world| {
        value(world, "Mind", smith).is_some_and(|mind| mind[0] == word("tasks", "help"))
    });
    assert!(helps);
}

#[test]
fn a_miner_beside_a_thing_too_heavy_for_its_hand_digs_on() {
    // Rock marked beside the miner, and a stalk its work wants, too heavy
    // for its hand, lying there too: it digs (D-252). Before, it reached
    // for the stalk every tick, its pick on its belt, and dug nothing.
    let rock = [(16, 10), (17, 10), (16, 14), (17, 14)];
    let scene = by_the_bench("fungus-stalk", &rock);
    let (_, dug) = scene.play_until(600, |world| values(world, "Colony")[0].1[0] > 0);
    assert!(dug, "it dug");
}

#[test]
fn a_tool_in_a_full_pack_is_hung_from_the_belt() {
    // The first miner, its pick lying out of reach, its pack full with
    // its coins, its waterskin and a joiner's mallet, its belt empty: the
    // mallet is hung from the belt, and the pack has room (D-277). Before, a mason's pack full of its
    // trades' tools had no room for the blocks of the doors it was to
    // build, for good.
    let scene = Scene::new("barter")
        .with("pick-0", "Attached", "to", "Signal(None)")
        .with("pick-0", "Attached", "how", &format!("Int({LOOSE})"))
        .with("backpack-0", "Container", "capacity", "Int(3)")
        .work_belt("belt-a", "dwarf-0")
        .work_stack("mallet", "joiners-mallet", 1, "backpack-0");
    let world = scene.play_with(60, &["tasks", "think", "walk", "grasp"]);
    assert_eq!(
        value(&world, "Attached", scene.slot("mallet")).unwrap()[0],
        scene.slot("belt-a")
    );
}

#[test]
fn a_dwarf_crafts_at_no_workshop_shut_in_where_it_cannot_stand() {
    // A miner with no pick, a haft and two stones in its pack to make one
    // of, a stair in its hall down to a level below, and the carpenter's
    // bench shut in by rock on its four sides: it cannot stand beside the
    // bench, so it does not set out to make its pick there (D-278). Before, a workshop on the surface was taken to be in
    // reach: in iteration 38's run Helvi, the opener, stood for most of
    // 30,000 ticks on its way to a jeweller's bench between a potter's
    // wheel, a hearth and rock, and no way down was dug.
    let scene = Scene::new("craft-shut")
        .work_stair((17, 14))
        .with(
            "pick-0",
            "Stack",
            "kind",
            &format!("Int({})", kind_number("tool-handle")),
        )
        .work_stack("haft", "wooden-haft", 1, "backpack-0")
        .work_stack("stones", "stone", 2, "backpack-0");
    let world = scene.play_with(2, &["tasks", "think"]);
    let task = value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[0];
    assert_ne!(task, word("tasks", "craft"));
}

#[test]
fn the_opener_keeps_to_a_way_down_across_a_corner() {
    // As above, but below the cave only the foot of its stair and a tile
    // across its corner are dug: the opener, at the foot, opens the way
    // down at the corner tile and builds its stair there (D-281).
    // Before, it chose the tile one tick and dropped it the next, as
    // not beside where it stood, and dug a landing instead; each turn
    // began its digging anew, and no way was opened.
    let foot = (16, 11);
    let scene = Scene::new("work-levels")
        .work_dig(0, |_| true)
        .work_level(1, 2, true)
        .work_dig(1, |at| at == foot || at == (17, 12))
        .work_stair(foot)
        .work_on_level("dwarf-0", 1)
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    let scene = Scene(scene.0.replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(2)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    let below: Vec<(u32, u32)> = values(&world, "Stair")
        .iter()
        .map(|&(stair, _)| value(&world, "Tile", stair).unwrap())
        .filter(|tile| tile[2] == 1)
        .map(|tile| (tile[0], tile[1]))
        .collect();
    assert_eq!(below, vec![(17, 12)]);
}

#[test]
fn stone_for_the_blocks_a_mark_waits_on_is_hauled_first() {
    // The plan in force, a bed marked, which takes two stone blocks, and
    // none in the mason's store. Two stones lie in the far corner, and a
    // timber plank, which the carpenter's bench takes, by the miners. The
    // plan asks for stone blocks as a dwarf would, so the stones go to the
    // mason's bench first, before the nearer plank (D-286). Before, the
    // plank went first, and in iteration 48's run the stone mined deep
    // below stayed there while doors waited on its blocks.
    let loose = |id: &str, kind: &str, (x, y): (i32, i32)| {
        format!(
            r#"(id: "{id}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(2)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    // Neither dwarf talks, so nothing is asked for aloud that a plank
    // goes into (D-409): talking, each asks at once for what its worn pick
    // wants, and that plank is hauled to its bench (D-254).
    let scene = Scene::new("pick-want")
        .with("dwarf-0", "Temper", "talk", "Int(0)")
        .with("dwarf-1", "Temper", "talk", "Int(0)")
        .with("workshop-1", "Workshop", "number", "Int(2)")
        .work_add(&loose("stones", "stone", (20, 13)))
        .work_add(&loose("plank", "timber-plank", (18, 11)))
        .work_add(r#"(id: "bed-mark", at: (15, 13), components: {"Mark": {"kind": Int(1), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#);
    let scene = Scene(
        scene
            .0
            .replacen(r#""Plan": {}"#, r#""Plan": {"active": Bool(true)}"#, 1),
    );
    let (mason, stones, plank) = (
        scene.slot("workshop-1"),
        scene.slot("stones"),
        scene.slot("plank"),
    );
    // The first load either sets out for. The other then takes the plank
    // (D-496): before, it stood idle while the first hauled.
    let sent = |world: &World| {
        let errands = values(world, "Errand");
        let loads = errands.iter().map(|(_, errand)| errand[1]);
        loads
            .filter(|&load| [stones, plank].contains(&load))
            .collect::<Vec<_>>()
    };
    let (world, _) = scene.play_until(1500, |world| !sent(world).is_empty());
    assert_eq!(sent(&world), [stones], "the stones first");
    let (world, stored) = scene.play_until(1500, |world| {
        value(world, "Attached", stones).is_some_and(|link| link[0] == mason)
    });
    assert!(stored, "stones in {:?}", value(&world, "Attached", stones));
}

#[test]
fn a_child_first_of_the_miners_leaves_the_way_to_a_grown_one() {
    // As above, but the first miner is a child, who may not mine: the
    // second opens the way (D-287). Before, the child was the opener, as
    // the first miner with room for blocks, and nobody opened it.
    let scene = Scene::new("work-pocket")
        .work_dig(0, |_| true)
        .work_belt("belt-a", "dwarf-0")
        .work_belt("belt-b", "dwarf-1")
        .work_stack("blocks", "stone-block", 2, "workshop-2");
    let line = scene.line("dwarf-0").to_string();
    let young = line.replacen(
        "\"Walker\":",
        "\"Youth\": {\"until\": Int(36000)}, \"Walker\":",
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &young, 1).replacen(
        r#""Plan": {}"#,
        r#""Plan": {"active": Bool(true), "open": Bool(true), "toward": Int(1)}"#,
        1,
    ));
    let world = scene.play_with(2400, &["tasks", "think", "dig", "walk", "place", "grasp"]);
    assert_eq!(work_levels(&world).1, vec![0]);
}

#[test]
fn a_builder_away_from_its_site_keeps_the_work_done_on_it() {
    // The miner has worked 19,000 of a bed's 20,000 at its mark, and is
    // away from it, at something else, for a tick: the work done on the
    // site is kept, a bed half built (D-288). Before, any tick not at the
    // site started it over, and in iteration 51's run Dorna, called away
    // to drink or sleep every 80 ticks or so, never finished a bed it
    // needed 133 for.
    let scene = Scene::new("work-pocket").work_add(r#"(id: "bed-mark", at: (17, 11), components: {"Mark": {"kind": Int(1), "what": Int(0)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#);
    let line = scene.line("dwarf-0").to_string();
    let away = line.replacen(
        r#""Crafting": {}"#,
        r#""Crafting": {"progress": Int(19000), "on": Signal(Entity("bed-mark"))}"#,
        1,
    );
    let scene = Scene(scene.0.replacen(&line, &away, 1));
    // Whoever takes it up next goes on with it (D-520): it stays with the
    // site, not with the builder.
    let mark = scene.slot("bed-mark");
    let kept = |scene: &Scene| {
        let world = scene.play_with(1, &["craft"]);
        let left = values(&world, "Begun").into_iter();
        left.filter(|(_, begun)| begun[0] == mark)
            .map(|(_, begun)| begun[3])
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&scene), [19000]);
    // At other work, a recipe, the site's work is kept all the same.
    let line = scene.line("dwarf-0").to_string();
    let crafting = line.replacen(
        r#""Mind": {"#,
        &format!(
            r#""Mind": {{"task": Int({}), "working": Bool(true), "make": Int(0), "#,
            word("tasks", "craft")
        ),
        1,
    );
    let turned = Scene(scene.0.replacen(&line, &crafting, 1));
    assert_eq!(kept(&turned), [19000]);
}

#[test]
fn a_dwarf_roasts_at_a_hearth_below_the_surface() {
    // The hearth and the dwarf by it, a mushroom in its pack, a level
    // down, nothing above: it roasts there, as on the first level
    // (D-296). Before, a workshop's place was taken to be on the first.
    let scene = Scene::new("work-hearth")
        .work_food("picked", "mushroom", 800, "backpack-0")
        .work_level(0, 1, false)
        .work_on_level("dwarf-0", 1);
    let line = scene.line("workshop-3").to_string();
    let below = line
        .replacen(
            r#""Tile": {"x": X(0), "y": Y(0)}"#,
            r#""Tile": {"x": X(0), "y": Y(0), "z": Int(1)}"#,
            1,
        )
        .replacen(
            r#""Position": {"x": X(0), "y": Y(0)}"#,
            r#""Position": {"x": X(0), "y": Y(0), "z": Int(1)}"#,
            1,
        );
    let scene = Scene(scene.0.replacen(&line, &below, 1));
    let world = scene.play(600);
    assert_eq!(work_in(&world, "roast", scene.slot("workshop-3")), 1);
}

#[test]
fn of_two_hearths_a_dwarf_roasts_at_the_nearer() {
    // The hearth beside the dwarf and another of its number five tiles
    // off: it roasts its mushroom at the one beside it, into its store
    // (D-296).
    let scene = Scene::new("work-hearth")
        .work_food("picked", "mushroom", 800, "backpack-0")
        .work_add(r#"(id: "far-hearth", at: (21, 13), components: {"Workshop": {"number": Int(3)}, "Container": {"capacity": Int(100)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#);
    let world = scene.play(600);
    assert_eq!(work_in(&world, "roast", scene.slot("workshop-3")), 1);
    assert_eq!(work_in(&world, "roast", scene.slot("far-hearth")), 0);
}

#[test]
fn a_miner_gathers_its_own_or_no_ones_but_never_anothers_in_passing() {
    // A stone lies by a miner at work: its own, or no one's, it gathers;
    // another's it leaves lying, to be taken only by choosing to steal it
    // (D-170, D-299). Before, miners gathered the hafts and mallets a
    // carpenter had set down, a theft and often a crime each.
    let rock: Vec<(i32, i32)> = (15..=20).flat_map(|x| [(x, 10), (x, 14)]).collect();
    let gathered = |owner: Option<&str>| {
        let scene = by_the_bench("stone", &rock);
        let scene = match owner {
            Some(owner) => {
                let line = scene.line("load").to_string();
                let owned = line.replacen(
                    r#""Attached":"#,
                    &format!(r#""Owner": {{"by": Signal(Entity("{owner}"))}}, "Attached":"#),
                    1,
                );
                Scene(scene.0.replacen(&line, &owned, 1))
            }
            None => scene,
        };
        let load = scene.slot("load");
        let (world, _) = scene.play_until(600, |world| {
            value(world, "Attached", load).is_some_and(|link| link[2] != LOOSE)
        });
        (
            value(&world, "Attached", load).is_some_and(|link| link[2] != LOOSE),
            values(&world, "Polity")[0].1[8],
        )
    };
    assert_eq!(gathered(None), (true, 0), "no one's");
    assert_eq!(gathered(Some("dwarf-0")), (true, 0), "its own");
    assert_eq!(gathered(Some("colony")), (false, 0), "another's");
}

#[test]
fn a_pick_is_held_in_both_hands() {
    // The pick and the stone pick, as the catalogue has them: held in
    // both hands (D-343), so that a miner digs with no other thing in hand.
    let world = Scene::new("supply").play(1);
    let hands = |id: &str| {
        values(&world, "Kind")
            .into_iter()
            .find(|(_, kind)| kind[0] == kind_number(id))
            .map(|(_, kind)| kind[3])
    };
    assert_eq!((hands("pick"), hands("stone-pick")), (Some(2), Some(2)));
}

#[test]
fn nothing_sprouts_under_a_tree_nor_in_a_bed() {
    // D-348: the meadow, its tree at (19, 14) and a bed made on every
    // other tile of it, mushrooms sprouting for a long while: none, as
    // nothing sprouts under a tree or in a bed.
    let scene = (12..=16)
        .flat_map(|y| (16..=22).map(move |x| (x, y)))
        .filter(|&at| at != (19, 14))
        .fold(Scene::new("grove-fruit"), |scene, (x, y)| {
            scene.work_add(&format!(
                r#"(id: "bed-{x}-{y}", at: ({x}, {y}), components: {{"Bed": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
            ))
        });
    let world = scene.play_with(20000, &["sprout"]);
    assert!(values(&world, "Bed").len() >= 34);
    assert!(
        values(&world, "Stack").is_empty(),
        "{:?}",
        values(&world, "Stack")
    );
}

#[test]
fn a_dwarf_walled_in_below_sets_out_for_no_water_above() {
    // D-397: a miner in a pocket of rock below, no stair to it, thirsty
    // past hardship, its waterskin empty, a pool on the surface: the pool
    // is no climb away from where it stands, and it does not set out to
    // drink there. Before, any place on the surface was a climb away:
    // three dwarves walled in a room set out for the water and food above
    // till they died, never digging out (`u3`).
    let scene = Scene::new("walled-below")
        .work_on_level("dwarf-0", 1)
        .work_dig(1, |at| at == (16, 11));
    let drinking = |scene: &Scene| {
        let world = scene.play_with(20, &["tasks", "think"]);
        value(&world, "Mind", scene.slot("dwarf-0")).unwrap()[0] == word("tasks", "drink")
    };
    assert!(!drinking(&scene), "set out for the pool above");
    // On the surface beside it, it drinks: the scene is as it should be.
    assert!(
        drinking(&Scene::new("walled-below")),
        "the pool is not drunk from"
    );
}

#[test]
fn a_stair_is_not_built_where_a_workshops_bay_lies() {
    // D-405: a dwarf with the blocks for a stair in its pack, its stair's
    // work all but done: at a tile of the workshops' bays, which cover
    // this whole cave, `dig` builds none; at one beyond them, it does.
    let stair_of = |scene: Scene, (x, y): (i32, i32)| {
        let line = scene.line("dwarf-0").to_string();
        let building = line
            .replacen(
                r#""Mind": {"#,
                &format!(r#""Mind": {{"working": Bool(true), "act": Int(3), "wx": Int({x}), "wy": Int({y}), "#),
                1,
            )
            .replacen(
                r#""Toil": {}"#,
                &format!(r#""Toil": {{"act": Int(3), "progress": Int(100000000), "x": Int({x}), "y": Int({y})}}"#),
                1,
            )
            .replacen(r#""Destination": {}"#, r#""Destination": {"set": Bool(true)}"#, 1);
        let scene = Scene(scene.0.replacen(&line, &building, 1));
        let world = scene.play_with(1, &["dig"]);
        let stairs = values(&world, "Stair").len();
        (stairs, work_count(&world, "stone-block").1)
    };
    let levels = Scene::new("work-levels");
    let packed = levels
        .clone()
        .work_stack("blocks", "stone-block", 2, "backpack-0");
    let stair_at = |at| stair_of(packed.clone(), at).0;
    assert_eq!(stair_at((16, 12)), 0, "in a bay");
    assert_eq!(stair_at((17, 10)), 1, "beyond the bays");
    // Of three held in its hand, with no room in its pack for them, one is
    // over, and is laid down (D-525).
    let held = levels.work_add(&format!(
        r#"(id: "blocks", components: {{"Stack": {{"kind": Int({}), "count": Int(3)}}, "Attached": {{"to": Signal(Entity("dwarf-0-hand-0")), "how": Int({HELD})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone-block")
    ));
    assert_eq!(stair_of(held, (17, 10)), (1, 1));
}

#[test]
fn a_pack_is_as_full_as_the_places_in_it_taken() {
    // D-427: a pack of six places holding coins and a waterskin, two of
    // them, is a third full, not its weight in grams against its places.
    let scene = Scene::new("carry-pair");
    let world = scene.play_with(1, &["craft"]);
    let pack = scene.slot("backpack-0");
    assert_eq!(value(&world, "Load", pack).unwrap()[0], 33);
}

#[test]
fn each_tile_a_miner_digs_counts_toward_its_skill_at_mining() {
    // D-428: the miner by the jeweller's bench, given a Skill: each tile
    // of rock it digs out is a job of mining practised.
    let scene = Scene::new("work-jeweller");
    let line = scene.line("dwarf-0").to_string();
    let practised = line.replacen(r#""Mood": {}"#, r#""Mood": {}, "Skill": {}"#, 1);
    let scene = Scene(scene.0.replacen(&line, &practised, 1));
    let world = scene.play(3000);
    let skill = value(&world, "Skill", scene.slot("dwarf-0")).unwrap();
    assert!(skill[0] > 0, "{skill:?}");
}

#[test]
fn a_stack_too_heavy_to_lift_whole_is_hauled_a_part_at_a_time() {
    // Thirty stones in one stack in the hall, for the mason's bench: what a
    // dwarf's hands take of them is its load, and gets there (D-417).
    let stack = format!(
        r#"(id: "stones", at: (22, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(30)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone")
    );
    let scene = Scene::new("plan-pair").housed(2).work_add(&stack);
    let bench = scene.slot("workshop-2");
    let brought = |world: &World| {
        let stacks = values(world, "Stack").into_iter();
        let mut stones = stacks.filter(|(_, stack)| stack[0] == kind_number("stone"));
        stones.any(|(slot, stack)| {
            stack[1] < 30 && value(world, "Attached", slot).unwrap()[0] == bench
        })
    };
    assert!(scene.play_until(2500, brought).1, "a part of them");
}

#[test]
fn a_hauler_takes_a_second_load_in_its_other_hand() {
    // D-514: two stones lying close by in the hall, each a thing by itself.
    // One dwarf comes to have one in each hand, and both get to the bench.
    let lying = |id: &str, kind: &str, x: i32| {
        format!(
            r#"(id: "{id}", at: ({x}, 15), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number(kind)
        )
    };
    let scene = Scene::new("plan-below")
        .housed(1)
        .work_add(&lying("a", "stone", 22))
        .work_add(&lying("b", "stone", 23));
    let slots = ["a", "b"].map(|id| scene.slot(id));
    let holder = |world: &World, slot: u32| {
        let link = value(world, "Attached", slot)?;
        (link[2] == 2).then_some(link[0])
    };
    let hands = |world: &World| -> Option<(u32, u32)> {
        Some((holder(world, slots[0])?, holder(world, slots[1])?))
    };
    let body = |world: &World, mut part: u32| loop {
        match value(world, "Attached", part) {
            Some(link) if link[2] == 1 => part = link[0],
            _ => return part,
        }
    };
    let both = |world: &World| {
        hands(world).is_some_and(|(a, b)| a != b && body(world, a) == body(world, b))
    };
    let (world, done) = scene.play_until(2500, both);
    assert!(done, "one in each hand");
    let bench = scene.slot("workshop-2");
    let (_, down) = scene.play_until(world.tick() + 600, |world| {
        let inside = |slot| value(world, "Attached", slot).is_none_or(|link| link[0] == bench);
        slots.into_iter().all(inside)
    });
    assert!(down);
}

/// Whether `dwarf` is mining, not only standing a breath between two tasks, at
/// none (D-544).
fn at_mining(world: &World, dwarf: u32) -> bool {
    let hold = value(world, "Destination", dwarf).unwrap()[4];
    value(world, "Mind", dwarf).unwrap()[0] == 0 && world.tick() > u64::from(hold)
}
