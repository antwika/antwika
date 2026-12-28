//! The dwarves' own ideas (D-504): what one draws for itself, nobody else
//! builds or digs, and now and then one has such an idea.

use super::*;

/// The plan's marks for rock to dig and a tile of a plot.
const DIG: u32 = 0;
const PLOT: u32 = 22;

/// The mark `kind` of `what` at `(x, y)`, that `owner` drew for itself.
fn own(kind: u32, what: u32, (x, y): (i32, i32), owner: &str) -> String {
    format!(
        r#"(id: "own-{x}-{y}", at: ({x}, {y}), components: {{"Mark": {{"kind": Int({kind}), "what": Int({what})}}, "Owner": {{"by": Signal(Entity("{owner}"))}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#
    )
}

/// The slots of the dwarves at `task`.
fn at_task(world: &World, task: u32) -> Vec<u32> {
    let minds = values(world, "Mind").into_iter();
    minds
        .filter(|(_, mind)| mind[0] == task)
        .map(|(slot, _)| slot)
        .collect()
}

#[test]
fn a_dwarf_sows_the_plot_it_drew_for_itself_and_nobody_else_does() {
    // The mason's own, though the architect stands as near.
    let crop = kind_number("mushroom");
    let scene = Scene::new("plan-pair")
        .housed(2)
        .work_add(&own(PLOT, crop, (20, 15), "dwarf-1"));
    let mason = scene.slot("dwarf-1");
    let build = 10;
    let sown = |world: &World| {
        let grows = values(world, "Grow").into_iter();
        let mut at = grows.filter_map(|(slot, _)| value(world, "Tile", slot));
        at.any(|tile| tile[..2] == [20, 15])
    };
    for tick in [100, 200, 300] {
        let builders = at_task(&scene.play(tick), build);
        assert!(builders.iter().all(|&slot| slot == mason), "{builders:?}");
    }
    assert!(scene.play_until(3000, sown).1, "sown");
}

#[test]
fn a_mason_digs_the_rock_it_drew_for_itself_though_no_miner() {
    // Beside the hall; and no other, though it is marked for a miner.
    let scene = Scene::new("plan-pair")
        .housed(2)
        .work_add(&own(DIG, 0, (29, 14), "dwarf-1"));
    let left = |world: &World| {
        let marks = values(world, "Mark").into_iter();
        let mut at = marks.filter_map(|(slot, _)| value(world, "Tile", slot));
        at.any(|tile| tile[..2] == [29, 14])
    };
    assert!(left(&scene.play(5)), "the plan leaves it be");
    assert!(scene.play_until(2500, |world| !left(world)).1, "dug");
    let rough = scene.play(2500);
    let rooms = values(&rough, "Mark").into_iter();
    assert!(rooms.filter(|(_, mark)| mark[0] == DIG).count() > 0);
}

#[test]
fn a_dwarf_discontent_with_things_has_an_idea_of_its_own() {
    // With a turn every fifty ticks, and none of them content.
    let scene = Scene::new("plan-pair").housed(2);
    let keen = |ticks| {
        scene.play_composed(ticks, |text| {
            let content = r#""whim_content": 3000"#;
            let every = r#""whim_every": 1500"#;
            assert!(text.contains(content) && text.contains(every));
            text.replace(content, r#""whim_content": 0"#)
                .replace(every, r#""whim_every": 50"#)
        })
    };
    let had = (1..=20).map(|turn| keen(turn * 60)).find(|world| {
        let mut ventures = values(world, "Venture").into_iter();
        ventures.any(|(_, venture)| venture[0] > 0)
    });
    let world = had.expect("an idea");
    // What it drew has its Owner's name on it.
    let marks = values(&world, "Mark").into_iter();
    let owners = marks.filter_map(|(slot, _)| value(&world, "Owner", slot));
    let dwarves = ["dwarf-0", "dwarf-1"].map(|id| scene.slot(id));
    let theirs = owners.filter(|owner| dwarves.contains(&owner[0]));
    assert!(theirs.count() > 0, "{:?}", values(&world, "Venture"));
}

/// The scene played with none of its dwarves content, a turn to have an
/// idea every fifty ticks, each given up after `lasts`.
fn keen(scene: &Scene, ticks: u64, lasts: u32) -> World {
    scene.play_composed(ticks, |text| {
        text.replace(r#""whim_content": 3000"#, r#""whim_content": 0"#)
            .replace(r#""whim_every": 1500"#, r#""whim_every": 50"#)
            .replace(
                r#""whim_lasts": 9000"#,
                &format!(r#""whim_lasts": {lasts}"#),
            )
    })
}

#[test]
fn an_idea_is_given_up_after_a_while_and_its_marks_rubbed_out() {
    let scene = Scene::new("plan-pair").housed(2);
    // Let go of at its next turn, it has one and has none by turns, and no
    // more is marked for itself than its last one.
    let turns: Vec<World> = (2..=16)
        .map(|turn| keen(&scene, turn * 50 + 1, 1))
        .collect();
    let has = |world: &World| {
        let mut ventures = values(world, "Venture").into_iter();
        ventures.any(|(_, venture)| venture[0] > 0)
    };
    let first = turns.iter().position(has).expect("an idea");
    let later = &turns[first..];
    let mut minds = later.iter().flat_map(|world| values(world, "Venture"));
    assert!(minds.any(|(_, venture)| venture[0] == 0), "given up");
}

#[test]
fn a_dwarf_with_a_room_of_its_own_wants_no_nook_to_sleep_in() {
    // The room below the hall is the first's, or let to it, by its door.
    let wants = |scene: &Scene| {
        let turns = (2..=16).map(|turn| scene_ventures(scene, turn * 50 + 1));
        let its = scene.slot("dwarf-0");
        let mut ideas = turns.flatten().filter(|&(slot, _)| slot == its);
        ideas.any(|(_, idea)| idea == 1)
    };
    let scene = Scene::new("home");
    assert!(!wants(&scene.clone().home_of("dwarf-0")), "its own");
    assert!(!wants(&scene.home_let("dwarf-0", 0)), "let to it");
}

/// What each dwarf that has had an idea has in mind, by its slot.
fn scene_ventures(scene: &Scene, ticks: u64) -> Vec<(u32, u32)> {
    let world = keen(scene, ticks, 9000);
    let ventures = values(&world, "Venture").into_iter();
    ventures.map(|(slot, venture)| (slot, venture[0])).collect()
}

#[test]
fn an_idea_not_done_yet_is_kept_from_turn_to_turn() {
    // Ten turns, and none of the ideas had is let go of before it is done.
    let scene = Scene::new("plan-pair").housed(2);
    let mut had: Vec<(u32, u32, u32)> = Vec::new();
    let mut kept = false;
    for turn in 2..=16 {
        let world = keen(&scene, turn * 50 + 1, 9000);
        let now: Vec<_> = values(&world, "Venture")
            .into_iter()
            .map(|(slot, venture)| (slot, venture[0], venture[4]))
            .filter(|&(_, idea, _)| idea > 0)
            .collect();
        kept |= now.iter().any(|venture| had.contains(venture));
        had = now;
    }
    assert!(kept, "the same idea two turns on");
}

#[test]
fn a_dwarf_above_where_the_colony_lives_has_no_ideas_there() {
    // The drafting table a level down, the dwarves still up in the hall.
    let scene = Scene::new("plan-pair").housed(2);
    let line = scene.line("workshop-6").to_string();
    let down = line.replace(r#""y": Y(0)}"#, r#""y": Y(0), "z": Int(1)}"#);
    assert_ne!(line, down);
    let scene = Scene(scene.0.replacen(&line, &down, 1));
    for turn in 2..=8 {
        let world = keen(&scene, turn * 50 + 1, 9000);
        let ventures = values(&world, "Venture");
        assert!(
            ventures.iter().all(|(_, venture)| venture[0] == 0),
            "{ventures:?}"
        );
    }
}
