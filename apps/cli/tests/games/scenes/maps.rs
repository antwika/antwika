//! The colony's maps (D-245): where the dwarves step, and where their
//! needs strike.

use super::*;

/// The scene of a thirsty dwarf in a hall, too full to eat, and a well
/// at (21, 13) it walks to.
fn thirsty_by_a_well() -> Scene {
    Scene::new("needs-thirst")
        .with("dwarf-0", "Energy", "amount", "Int(3000)")
        .work_add(&format!(r#"(id: "well", at: (21, 13), components: {{"Pool": {{}}, {}, "Water": {{"amount": Int(2000), "most": Int(2000)}}, "Seep": {{"rate": Int(3)}}, "Solid": {{}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#, offer("pools")))
}

/// The maps' counts all told: steps, thirst, hunger and tiredness; and
/// the tiles with any.
fn mapped(world: &World) -> ([u32; 4], usize) {
    // Each need is followed by its walk.
    let tiles = values(world, "Footfall");
    let mut sums = [0; 4];
    for (_, tile) in &tiles {
        for (sum, count) in sums.iter_mut().zip([tile[3], tile[4], tile[6], tile[8]]) {
            *sum += count;
        }
    }
    (sums, tiles.len())
}

#[test]
fn a_dwarf_walking_to_the_well_marks_its_steps_and_its_thirst_where_it_struck() {
    let scene = thirsty_by_a_well();
    let world = scene.play(240);
    let ([steps, thirst, hunger, tired], tiles) = mapped(&world);
    // Its steps to the well, each on a tile of its own; and its thirst,
    // the walk to the well, where it stood when it turned to drink.
    assert!(steps >= 2 && tiles >= 2, "{steps} steps on {tiles} tiles");
    assert_eq!(thirst, 1000, "one thirst");
    assert_eq!((hunger, tired), (0, 0));
    // The counts fading by half every tick: by the end nothing is left,
    // and every tile is let go of.
    let faded = scene.play_composed(240, |text| {
        text.replace(
            r#"(name: "maps", config: {})"#,
            r#"(name: "maps", config: {"fade_every": 1})"#,
        )
    });
    assert_eq!(mapped(&faded), ([0; 4], 0));
}
