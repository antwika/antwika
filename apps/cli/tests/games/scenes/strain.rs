//! What a roof bears, how it comes down, and slipping over what lies on a
//! stockpile (D-517, D-518).

use super::room::marked;
use super::*;
use game_colony::strain;

/// A hall dug `far` tiles out from (23, 14), a level down.
fn dug(far: i32) -> Scene {
    Scene::new("plan-below").work_dig(1, move |(x, y)| {
        x.abs_diff(23).max(y.abs_diff(14)) <= far.unsigned_abs()
    })
}

/// How hard the roof presses on `at`.
fn presses(world: &World, at: (i32, i32, i32)) -> Option<u32> {
    let chunk = [at.0.div_euclid(16), at.1.div_euclid(16), at.2].map(i32::cast_unsigned);
    let kept = values(world, "Strain");
    let (_, words) = kept.iter().find(|(_, words)| words[..3] == chunk)?;
    strain::on(words, at)
}

/// Whether `at` is rock.
fn rock(world: &World, (x, y, z): (i32, i32, i32)) -> bool {
    let chunk = [x.div_euclid(16), y.div_euclid(16), z].map(i32::cast_unsigned);
    values(world, "Chunk").iter().any(|(_, rows)| {
        rows[..3] == chunk && rows[4 + y.rem_euclid(16) as usize] >> x.rem_euclid(16) & 1 == 1
    })
}

/// A pillar standing at `(x, y)` on level 1.
fn pillar((x, y): (i32, i32)) -> String {
    format!(
        r#"(id: "pillar", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0), "z": Int(1)}}, "Position": {{"x": X(0), "y": Y(0), "z": Int(1)}}}}),"#,
        kind_number("marble-pillar")
    )
}

/// The scene played with the roof coming down as soon as it may.
fn falling(scene: &Scene, ticks: u64) -> World {
    falling_by(scene, ticks, 1_000_000)
}

/// The scene played with the roof coming down by `odds`.
fn falling_by(scene: &Scene, ticks: u64, odds: u32) -> World {
    let keep = ["strain", "dig", "chronicle"];
    let text = scene
        .composition(Some(&keep))
        .replace("\"cave_odds\": 4", &format!("\"cave_odds\": {odds}"));
    let path = "games/colony/compositions/colony.ron";
    let data = data()
        .with("games/colony/data/world.ron", scene.0.as_str())
        .with(path, text.as_str());
    let instance = compose(path, &data, &mut antwika_cli::host()).unwrap();
    run(instance.world, &instance.schedule, vec![], ticks)
}

#[test]
fn a_roof_presses_the_harder_the_wider_the_hall_and_a_pillar_holds_it() {
    let middle = (23, 14, 1);
    let wide = dug(5).play_with(60, &["strain"]);
    let small = dug(1).play_with(60, &["strain"]);
    assert!(
        presses(&wide, middle) > Some(strain::BORNE),
        "{:?}",
        presses(&wide, middle)
    );
    assert_eq!(presses(&small, middle), Some(592));
    assert_eq!(presses(&wide, (18, 14, 1)), Some(0), "beside the rock");
    assert_eq!(presses(&wide, (17, 14, 1)), None, "rock itself");
    let held = dug(5)
        .work_add(&pillar((23, 13)))
        .play_with(60, &["strain"]);
    assert_eq!(presses(&held, middle), Some(0));
}

#[test]
fn a_roof_past_what_it_bears_comes_down_as_rock_or_on_whoever_is_there() {
    let middle = (23, 14, 1);
    let small = falling(&dug(1), 200);
    assert!(!rock(&small, middle), "borne");
    // Past it, not at once: here, not for a while.
    let waits = falling_by(&dug(5), 200, 1);
    assert!(!rock(&waits, middle), "it holds yet");
    let wide = falling(&dug(5), 200);
    assert!(rock(&wide, middle), "fallen in");
    assert!(!rock(&wide, (18, 14, 1)));
    // Held up by what fell, the rest stands.
    assert!(presses(&wide, (22, 14, 1)) < Some(strain::BORNE));
    // On a dwarf there, stones: its head is struck, and the tile open.
    let under = dug(5)
        .with("dwarf-0", "Walker", "x", "Int(23)")
        .with("dwarf-0", "Walker", "y", "Int(14)")
        .work_on_level("dwarf-0", 1);
    let world = falling(&under, 200);
    assert!(!rock(&world, middle));
    let notes = values(&world, "Note").into_iter();
    let struck = notes.filter(|(_, note)| note[2] == game_colony::chronicle::CAVED_IN);
    assert!(struck.count() > 0, "struck");
}

#[test]
fn what_lies_on_a_stockpile_trips_who_walks_over_it() {
    // One tile of stockpile in the way, stones on it, and none.
    let slips = |piled: bool| {
        let mut scene = Scene::new("carry-pair").work_add(&marked("pile", 3, (19, 13)));
        if piled {
            for x in 16..=24 {
                for y in 11..=16 {
                    scene = scene.work_add(&marked(&format!("pile-{x}-{y}"), 3, (x, y)));
                    scene = scene.work_add(&format!(
                        r#"(id: "stone-{x}-{y}", at: ({x}, {y}), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
                        kind_number("stone")
                    ));
                }
            }
        }
        let world = scene.play_composed(600, |text| {
            text.replace("\"pile_odds\": 1500", "\"pile_odds\": 200000")
        });
        let notes = values(&world, "Note").into_iter();
        notes
            .filter(|(_, note)| note[2] == game_colony::chronicle::SLIPPED)
            .count()
    };
    assert_eq!(slips(false), 0);
    assert!(slips(true) > 0);
}
