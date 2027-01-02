//! Room for each to stand in (D-651).

use super::*;

#[test]
fn two_who_talk_on_one_tile_step_apart_and_talk_on_side_by_side() {
    // Two who miss company in an open cave, the second put on the first's
    // tile: one steps off it, and they talk a tile apart till they are done.
    let scene = Scene::new("lonely-levels");
    let line = scene.line("dwarf-1").to_string();
    let onto = line.replacen("at: (18, 13)", "at: (15, 11)", 1);
    let both = Scene(scene.0.replacen(&line, &onto, 1))
        .with("dwarf-0", "Chatter", "company", "Int(0)")
        .with("dwarf-1", "Chatter", "company", "Int(0)");
    let chat = word("tasks", "chat");
    let slots = [both.slot("dwarf-0"), both.slot("dwarf-1")];
    let mut apart = Vec::new();
    both.minds_watch(60, |world| {
        let talk = slots.map(|slot| value(world, "Mind", slot).unwrap()[..2] == [chat, 1]);
        if talk == [true; 2] {
            let [a, b] = slots.map(|slot| value(world, "Walker", slot).unwrap());
            apart.push(a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])));
        }
    });
    assert_eq!(apart[0], 0, "on one tile");
    assert!(apart.len() > 2, "they talked on: {apart:?}");
    assert!(apart[1..].iter().all(|&far| far == 1), "{apart:?}");
}
