//! What dwarves feel, know and tell one another (D-82, D-92).

use super::*;

impl Scene {
    /// The scene with the dwarf `id` in the mood `level`.
    pub(super) fn minds_mood(self, id: &str, level: i32) -> Self {
        let line = self.line(id).to_string();
        let mood = format!(r#""Mood": {{"level": Int({level})}}"#);
        Self(
            self.0
                .replacen(&line, &line.replacen(r#""Mood": {}"#, &mood, 1), 1),
        )
    }

    /// The scene with the dwarf `who` thinking `warmth` of the dwarf
    /// `whom`, its regard the world's last entity.
    pub(super) fn minds_regard(self, who: &str, whom: &str, warmth: i32) -> Self {
        let regard = format!(
            r#"        (id: "{who}-regards-{whom}", components: {{"Regard": {{"who": Signal(Entity("{who}")), "whom": Signal(Entity("{whom}")), "warmth": Int({warmth})}}}}),"#
        );
        let end = self.0.find("\n    ],").unwrap() + 1;
        Self(format!("{}{regard}\n{}", &self.0[..end], &self.0[end..]))
    }

    /// The scene with the thing `id` attached to `to` as `how`, or loose
    /// for no `to`.
    fn minds_attach(self, id: &str, to: Option<&str>, how: u32) -> Self {
        let line = self.line(id).to_string();
        let from = line.find(r#""Attached": {"#).unwrap();
        let end = from + line[from..].find('}').unwrap() + 1;
        let to = to.map_or("Signal(None)".to_string(), |to| {
            format!(r#"Signal(Entity("{to}"))"#)
        });
        let attached = format!(r#""Attached": {{"to": {to}, "how": Int({how})}}"#);
        let changed = format!("{}{attached}{}", &line[..from], &line[end..]);
        Self(self.0.replacen(&line, &changed, 1))
    }

    /// The scene played for `ticks`, `each` shown the world every tick.
    fn minds_watch(&self, ticks: u64, mut each: impl FnMut(&World)) -> World {
        let (mut world, schedule) = start("colony", Some(&self.0));
        for _ in 0..ticks {
            world = run(world, &schedule, vec![], 1);
            each(&world);
        }
        world
    }
}

/// The mood of the dwarf `id`.
fn mood(world: &World, scene: &Scene, id: &str) -> i32 {
    value(world, "Mood", scene.slot(id)).unwrap()[0] as i32
}

/// The tile the dwarf `slot` stands on.
fn standing(world: &World, slot: u32) -> (i32, i32) {
    let walker = value(world, "Walker", slot).unwrap();
    (walker[0] as i32, walker[1] as i32)
}

/// How warmly `who` thinks of `whom`, nothing if it never thought of it.
fn warmth(world: &World, who: u32, whom: u32) -> Option<i32> {
    values(world, "Regard")
        .into_iter()
        .find(|(_, regard)| regard[0] == who && regard[2] == whom)
        .map(|(_, regard)| regard[4] as i32)
}

/// Whether `who` has a note of the kind `what` with `other`.
pub(super) fn noted(world: &World, who: u32, what: u32, other: u32) -> bool {
    values(world, "Note")
        .iter()
        .any(|(_, note)| note[0] == who && note[2] == what && note[3] == other)
}

#[test]
fn a_dwarf_rested_in_bed_wakes_once_not_by_turns() {
    // D-424: a slothful dwarf beside a bed goes to sleep; once rested it
    // wakes, and does not fall asleep and wake again tick by tick.
    let scene = Scene::new("minds-bed").with("dwarf-0", "Temper", "sloth", "Int(1400)");
    let dwarf = scene.slot("dwarf-0");
    let was = std::cell::Cell::new(None);
    let turns = std::cell::Cell::new(0);
    scene.play_until(3000, |world| {
        let asleep = value(world, "Rest", dwarf).is_some_and(|rest| rest[2] == 1);
        if was.get().is_some_and(|was| was != asleep) {
            turns.set(turns.get() + 1);
        }
        was.set(Some(asleep));
        false
    });
    let turns = turns.get();
    assert!(
        (1..=4).contains(&turns),
        "{turns} turns between asleep and awake"
    );
}

#[test]
fn a_lazy_dwarf_goes_to_bed_sooner() {
    // A dwarf two fifths tired, a bed beside it.
    let scene = Scene::new("minds-bed");
    let dwarf = scene.slot("dwarf-0");
    // As tired by then as 120 ticks made it when a body tired every tick:
    // it tires every third now (D-401).
    let asleep = |scene: &Scene| value(&scene.play(360), "Rest", dwarf).unwrap()[2] == 1;
    // A: even-tempered, it digs on.
    assert!(!asleep(&scene));
    // B: twice as slothful, it goes to bed.
    assert!(asleep(&scene.clone().with(
        "dwarf-0",
        "Temper",
        "sloth",
        "Int(1400)"
    )));
}

#[test]
fn dwarves_digging_side_by_side_warm_to_each_other() {
    // Two dwarves side by side, a pool two tiles off, a well's, clean
    // (D-322).
    let scene = Scene::new("minds-pool").clean_pools();
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let warmed =
        |scene: &Scene| warmth(&scene.play(60), first, second).is_some_and(|warmth| warmth > 10);
    // A: both dig, and the first warms to the second, more than a
    // moment's worth.
    assert!(warmed(&scene));
    // B: the second is thirsty and goes to drink, and the first does not.
    assert!(!warmed(
        &scene.clone().with("dwarf-1", "Water", "amount", "Int(400)")
    ));
}

#[test]
fn dwarves_whose_tempers_clash_cool_to_each_other_working_side_by_side() {
    // D-425: the two diggers side by side; a toiler (220) and an idler
    // (100), the dwarves' will to work running from 100 to 220, clash.
    let scene = Scene::new("minds-pool").clean_pools();
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let warmth_after = |scene: &Scene| warmth(&scene.play(120), first, second).unwrap_or(0);
    let alike = scene
        .clone()
        .with("dwarf-0", "Temper", "work", "Int(150)")
        .with("dwarf-1", "Temper", "work", "Int(160)");
    let clashing = scene
        .with("dwarf-0", "Temper", "work", "Int(100)")
        .with("dwarf-1", "Temper", "work", "Int(220)");
    assert!(warmth_after(&alike) > 0, "alike");
    assert!(warmth_after(&clashing) < 0, "clashing");
    // In time, friends, and it is noted (D-424).
    let noted_after = |scene: &Scene, what| noted(&scene.play(600), first, what, second);
    assert!(noted_after(&alike, 18), "made friends");
    // That is slower to come since a clash is a small thing (D-522).
    let still = |scene: &Scene| warmth(&scene.play(600), first, second).unwrap_or(0);
    assert!(still(&clashing) < 0, "cooler and cooler");
}

#[test]
fn hardship_sours_a_mood() {
    // A dwarf alone, with no bed.
    let scene = Scene::new("minds-one");
    let soured = |scene: &Scene| mood(&scene.play(300), scene, "dwarf-0");
    // A: rested, its mood stays even.
    assert_eq!(soured(&scene), 0);
    // B: worn out, with nowhere to sleep, it sours.
    assert!(soured(&scene.clone().with("dwarf-0", "Rest", "amount", "Int(300)")) < 0);
}

#[test]
fn a_face_shows_its_dwarfs_mood() {
    // A dwarf alone.
    let scene = Scene::new("minds-one");
    let face = scene.slot("dwarf-0-face");
    let look = |scene: &Scene| value(&scene.play(1), "Face", face).unwrap()[0];
    // A: even, an even face.
    assert_eq!(look(&scene), 2);
    // B: content, a content face.
    assert_eq!(look(&scene.clone().minds_mood("dwarf-0", 900)), 4);
}

#[test]
fn a_heart_shows_over_a_dwarf_beside_one_it_is_fond_of() {
    // Two dwarves side by side, the first thinking well of the second.
    let scene = Scene::new("minds-pair");
    let heart = scene.slot("dwarf-0-fond");
    let hidden = |warmth: i32| {
        let scene = scene.clone().minds_regard("dwarf-0", "dwarf-1", warmth);
        value(&scene.play(1), "Hide", heart).unwrap()[0] == 1
    };
    // A: fond of it, the heart shows.
    assert!(!hidden(200));
    // B: only a little warm to it, it does not.
    assert!(hidden(50));
}

#[test]
fn a_lonely_dwarf_talks_with_another() {
    // Two dwarves side by side, watched long enough for a word between
    // friends, said every third turn (D-408).
    let scene = Scene::new("minds-pair");
    let second = scene.slot("dwarf-1");
    let talked = |scene: &Scene| {
        let mut heard = false;
        scene.minds_watch(150, |world| {
            heard |= values(world, "Heard")
                .iter()
                .any(|(_, heard)| heard[0] == second && heard[4] == CHAT_TOPIC);
        });
        heard
    };
    // A: the first wants for nothing, and they only dig.
    assert!(!talked(&scene));
    // B: the first is lonely, but the second is at its work, and misses
    // nobody: it is let be (D-513).
    let lonely = scene.with("dwarf-0", "Chatter", "company", "Int(0)");
    assert!(!talked(&lonely));
    // C: both are: one calls, the other answers, and they talk.
    assert!(talked(
        &lonely.with("dwarf-1", "Chatter", "company", "Int(0)")
    ));
}

#[test]
fn a_dwarf_tells_another_where_food_lies_that_it_cannot_see() {
    // The first dwarf sees a mushroom up a side passage; the second, in
    // earshot, does not.
    let scene = Scene::new("minds-tell");
    let (first, second, mushroom) = (
        scene.slot("dwarf-0"),
        scene.slot("dwarf-1"),
        scene.slot("mushroom-0"),
    );
    let told = |scene: &Scene| {
        values(&scene.play(40), "Recall")
            .iter()
            .any(|(_, recall)| recall[0] == second && recall[2] == mushroom && recall[13] == first)
    };
    // A: a mushroom, and the first tells the second where it lies.
    assert!(told(&scene));
    // B: a stone instead, which nobody eats, and it tells nothing.
    assert!(!told(&scene.clone().with(
        "mushroom-0",
        "Stack",
        "kind",
        "Int(6)"
    )));
}

#[test]
fn a_dwarf_whose_heart_breaks_says_nothing() {
    // The first dwarf sees a mushroom the second, in earshot, does not.
    let scene = Scene::new("minds-tell");
    let first = scene.slot("dwarf-0");
    let said = |scene: &Scene| {
        let mut said = false;
        scene.minds_watch(40, |world| {
            said |= values(world, "Utterance")
                .iter()
                .any(|(_, words)| words[0] == first);
        });
        said
    };
    // A: alive, it tells of the mushroom.
    assert!(said(&scene));
    // B: its heart broken, it is dead, and silent.
    assert!(!said(&scene.clone().with(
        "dwarf-0-heart",
        "Health",
        "amount",
        "Int(0)"
    )));
}

#[test]
fn a_dwarf_whose_heart_breaks_lies_where_it_fell() {
    // The first dwarf hungry, a mushroom in sight two tiles up.
    let scene = Scene::new("minds-tell").with("dwarf-0", "Energy", "amount", "Int(600)");
    let (first, mushroom) = (scene.slot("dwarf-0"), scene.slot("mushroom-0"));
    let went = |scene: &Scene| {
        let world = scene.play(120);
        (
            standing(&world, first) != standing(&scene.play(0), first),
            value(&world, "Stack", mushroom).is_some(),
        )
    };
    // A: alive, it goes and eats the mushroom.
    assert_eq!(went(&scene), (true, false));
    // B: its heart broken, it stays where it fell, and the mushroom too.
    assert_eq!(
        went(
            &scene
                .clone()
                .with("dwarf-0-heart", "Health", "amount", "Int(0)")
        ),
        (false, true)
    );
}

#[test]
fn a_dwarf_that_sees_another_die_grieves() {
    // Two dwarves side by side.
    let scene = Scene::new("minds-pair");
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let grief = |scene: &Scene| {
        let world = scene.play(60);
        (
            noted(&world, second, 8, first),
            mood(&world, scene, "dwarf-1") < 0,
        )
    };
    // A: the first alive, the second digs on unmoved.
    assert_eq!(grief(&scene), (false, false));
    // B: the first's heart broken, the second grieves, and its mood falls.
    assert_eq!(
        grief(
            &scene
                .clone()
                .with("dwarf-0-heart", "Health", "amount", "Int(0)")
        ),
        (true, true)
    );
}

#[test]
fn a_miserable_dwarf_shoves_another_and_is_thought_the_worse_of() {
    // Two dwarves side by side.
    let scene = Scene::new("minds-pair");
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let shoved = |scene: &Scene| {
        let world = scene.play(90);
        (
            noted(&world, first, 7, second),
            warmth(&world, first, second).is_some_and(|warmth| warmth < 0),
        )
    };
    // A: the second even, nobody is shoved.
    assert_eq!(shoved(&scene), (false, false));
    // B: the second miserable, it shoves the first, which thinks the
    // worse of it.
    assert_eq!(
        shoved(&scene.clone().minds_mood("dwarf-1", -900)),
        (true, true)
    );
}

#[test]
fn a_glum_dwarf_argues_with_one_it_dislikes_and_they_cool_to_each_other() {
    // D-423: two dwarves side by side, the second glum, thinking ill of
    // the first.
    let scene = Scene::new("minds-pair").minds_regard("dwarf-1", "dwarf-0", -50);
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let argued = |scene: &Scene| {
        let world = scene.play(150);
        (
            noted(&world, second, 17, first),
            warmth(&world, first, second).unwrap_or(0),
        )
    };
    // A: even, no argument.
    let (quiet, warm) = argued(&scene);
    assert!(!quiet);
    // B: glum, it argues, and the first thinks the less of it.
    let (argues, cooler) = argued(&scene.clone().minds_mood("dwarf-1", -300));
    assert!(argues && cooler < warm, "{cooler} of {warm}");
}

#[test]
fn a_quarrel_too_many_turns_a_dislike_into_hate_and_that_is_noted_once() {
    // D-424: two side by side, the second glum, all but hating the first; a
    // quarrel cools it past -400.
    let glum = |warmth: i32| {
        Scene::new("minds-pair")
            .minds_regard("dwarf-1", "dwarf-0", warmth)
            .minds_mood("dwarf-1", -300)
    };
    let hated = |warmth: i32| {
        let scene = glum(warmth);
        let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
        let world = scene.play(400);
        let notes = values(&world, "Note").into_iter();
        let hates = notes.filter(|(_, note)| (note[0], note[2], note[3]) == (second, 19, first));
        hates.count()
    };
    assert_eq!(hated(-390), 1);
    // One that hates it already comes to nothing new.
    assert_eq!(hated(-700), 0);
}

#[test]
fn one_that_warms_to_another_makes_a_friend_and_that_is_noted_once() {
    // D-424: two digging side by side, which warms them, the first all but a
    // friend of the second.
    let scene = Scene::new("minds-pool").clean_pools();
    let (first, second) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let befriends = |warmth: i32| {
        let scene = scene.clone().minds_regard("dwarf-0", "dwarf-1", warmth);
        let notes = values(&scene.play(120), "Note").into_iter();
        let made = notes.filter(|(_, note)| (note[0], note[2], note[3]) == (first, 18, second));
        made.count()
    };
    assert_eq!(befriends(95), 1);
    // Friends already, it makes none anew.
    assert_eq!(befriends(300), 0);
}

#[test]
fn a_quarrel_with_one_it_hates_comes_to_blows_that_end_and_leave_marks() {
    // D-562: two side by side, the second glum, hating the first.
    let hating = |warmth: i32| {
        Scene::new("minds-pair")
            .minds_regard("dwarf-1", "dwarf-0", warmth)
            .minds_mood("dwarf-1", -300)
    };
    let (first, second) = {
        let scene = hating(0);
        (scene.slot("dwarf-0"), scene.slot("dwarf-1"))
    };
    let set = |scene: &Scene, ticks: u64, odds: &str| {
        scene.play_composed(ticks, |text| {
            let edited = text.replace("\"odds\": 45", odds);
            assert_ne!(edited, text);
            edited
        })
    };
    let brawl = |world: &World| values(world, "Brawl").into_iter().next().map(|it| it.1);
    // Of the fight: the two, over what, since and till when, the blows of each
    // and the harm in them.
    let words = brawl(&set(&hating(-700), 700, "\"odds\": 100")).unwrap();
    assert_eq!((words[0], words[2], words[4]), (second, first, 17));
    let (began, ended) = (words[5], words[6]);
    assert!((60..=200).contains(&(ended - began)), "{began} to {ended}");
    assert!(words[7] > 0 && words[8] > 0, "{words:?}");
    assert!(words[9] >= words[7] * 3 && words[10] >= words[8] * 3);
    // While it goes on, neither goes anywhere, and it is told of.
    let world = set(&hating(-700), u64::from(began) + 40, "\"odds\": 100");
    assert_eq!(brawl(&world).unwrap()[6], 0);
    assert!(noted(&world, second, 35, first));
    let at = |world: &World, slot| {
        let walker = value(world, "Walker", slot).unwrap();
        (walker[0], walker[1])
    };
    let later = set(&hating(-700), u64::from(began) + 55, "\"odds\": 100");
    assert_eq!(
        (at(&world, first), at(&world, second)),
        (at(&later, first), at(&later, second))
    );
    // Nor does one that is only cool to the other, nor by ill luck.
    assert_eq!(brawl(&set(&hating(-50), 300, "\"odds\": 100")), None);
    assert_eq!(brawl(&set(&hating(-700), 300, "\"odds\": 0")), None);
    // Rested from, it is forgotten.
    let forgotten = hating(-700).play_composed(700, |text| {
        text.replace("\"odds\": 45", "\"odds\": 100")
            .replace("\"rests\": 9000", "\"rests\": 20")
    });
    let last = brawl(&forgotten).map_or(u32::MAX, |words| words[5]);
    assert!(last > began);
}

#[test]
fn a_miserable_dwarf_caring_little_strikes_whom_it_shoves_and_breaks_things() {
    // D-423: the second miserable; caring little (100), its shove is a
    // blow that harms the first; caring (700), only a shove.
    let scene = Scene::new("minds-pair").minds_mood("dwarf-1", -900);
    let health = |scene: &Scene| {
        let world = scene.play(150);
        values(&world, "Health")
            .iter()
            .map(|(_, health)| u64::from(health[0]))
            .sum::<u64>()
    };
    let caring = health(&scene.clone().with("dwarf-1", "Temper", "care", "Int(700)"));
    let callous = health(&scene.clone().with("dwarf-1", "Temper", "care", "Int(100)"));
    assert!(callous < caring, "{callous} < {caring}");
    // Alone, miserable and caring little, it breaks a block lying by it;
    // caring, it leaves it be.
    let block = format!(
        r#"(id: "block", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
        kind_number("stone-block")
    );
    let alone = Scene::new("minds-one")
        .minds_mood("dwarf-0", -900)
        .work_add(&block);
    let broke = |scene: &Scene| {
        let world = scene.play(150);
        values(&world, "Note").iter().any(|(_, note)| note[2] == 16)
    };
    assert!(broke(
        &alone.clone().with("dwarf-0", "Temper", "care", "Int(100)")
    ));
    assert!(!broke(&alone.with("dwarf-0", "Temper", "care", "Int(700)")));
    // D-436: a thing lying by it with water in it, as a cask, it leaves
    // be, as the water would be gone with it; dry, it breaks it.
    let wet = |water: u32| {
        format!(
            r#"(id: "block", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(1)}}, "Attached": {{"to": Signal(None), "how": Int(0)}}, "Water": {{"amount": Int({water}), "most": Int(6000)}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("stone-block")
        )
    };
    let by = |water: u32| {
        Scene::new("minds-one")
            .minds_mood("dwarf-0", -900)
            .work_add(&wet(water))
            .with("dwarf-0", "Temper", "care", "Int(100)")
    };
    assert!(broke(&by(0)), "a dry one");
    assert!(!broke(&by(4000)), "not one with water in it");
}

#[test]
fn a_dwarf_that_cannot_find_its_pick_searches_where_it_last_held_it() {
    // A dwarf, its pick no longer in its hand, the stall out of its sight.
    let scene = Scene::new("minds-pick");
    let (dwarf, pick, hand) = (
        scene.slot("dwarf-0"),
        scene.slot("pick-0"),
        scene.slot("dwarf-0-hand-1"),
    );
    let start = standing(&scene.play(0), dwarf);
    let search = |scene: &Scene| {
        let (mut moved, mut strayed) = (false, false);
        let world = scene.minds_watch(300, |world| {
            let (x, y) = standing(world, dwarf);
            moved |= (x, y) != start;
            strayed |= (x - start.0).abs() > 1 || (y - start.1).abs() > 1;
        });
        let gone = values(&world, "Recall")
            .iter()
            .any(|(_, recall)| recall[0] == dwarf && recall[2] == pick && recall[11] == 1);
        (
            value(&world, "Attached", pick).unwrap()[0] == hand,
            gone,
            moved,
            strayed,
        )
    };
    // A: dropped at its feet, it takes it up again and digs off.
    assert_eq!(
        search(&scene.clone().minds_attach("pick-0", None, 0)),
        (true, false, true, true)
    );
    // B: put away in the larder, where it cannot see it, it knows it gone,
    // never finds it, and keeps looking round where it last held it, from
    // tile to tile but never further.
    assert_eq!(
        search(&scene.clone().minds_attach("pick-0", Some("larder"), 3)),
        (false, true, true, false)
    );
}

#[test]
fn a_dwarf_that_lost_its_pick_takes_up_another_of_its_own_it_sees() {
    // Its pick put away in the larder, out of its sight, known gone; at
    // its feet another pick lies loose, one it owns but has never held,
    // as a pick sharpened anew is a new thing in the old one's place. A
    // thing it owns that it sees is its own (D-232): it takes it up and
    // digs off. Not its own, it looks round for the lost one, as before.
    // Before, a miner whose pick was sharpened remembered only the old
    // one, gone, and in iteration 12's second run three miners searched
    // for an hour beside their picks.
    let scene = Scene::new("minds-pick")
        .minds_attach("pick-0", Some("larder"), 3)
        .with(
            "coin-0",
            "Stack",
            "kind",
            &format!("Int({})", kind_number("pick")),
        )
        .with("coin-0", "Stack", "count", "Int(1)")
        .minds_attach("coin-0", None, 0);
    let dwarf = scene.slot("dwarf-0");
    let start = standing(&scene.play(0), dwarf);
    let strays = |scene: &Scene| {
        let mut strayed = false;
        scene.minds_watch(300, |world| {
            let (x, y) = standing(world, dwarf);
            strayed |= (x - start.0).abs() > 1 || (y - start.1).abs() > 1;
        });
        strayed
    };
    let line = scene.line("coin-0").to_string();
    let owned = line.replacen(
        r#""Stack": {"#,
        r#""Owner": {"by": Signal(Entity("dwarf-0"))}, "Stack": {"#,
        1,
    );
    let owned = Scene(scene.0.replacen(&line, &owned, 1));
    assert!(!strays(&scene), "another's: it looks round for its own");
    assert!(strays(&owned), "its own: taken up, and dug off with");
}

#[test]
fn a_dwarf_that_lost_its_pick_but_carries_another_digs_with_that_one() {
    // As above, its pick put away in the larder, out of its sight, and a
    // second pick in its pack. A pick it knows gone ranks below one it
    // carries (D-210): it takes the second and digs off, beyond the tiles
    // round where it last held the first. Before, the pick it remembered
    // as its own outranked the one it carried: in this iteration's run
    // the opener, hanging its pick on its belt to fetch blocks at the
    // mason's store, took it for lost each time, went looking for it,
    // took it up again, and went back for the blocks, for an hour.
    let scene = Scene::new("minds-pick").minds_attach("pick-0", Some("larder"), 3);
    let strays = |scene: &Scene| {
        let dwarf = scene.slot("dwarf-0");
        let start = standing(&scene.play(0), dwarf);
        let mut strayed = false;
        scene.minds_watch(300, |world| {
            let (x, y) = standing(world, dwarf);
            strayed |= (x - start.0).abs() > 1 || (y - start.1).abs() > 1;
        });
        strayed
    };
    // The coins in its pack made a pick.
    let spare = scene
        .clone()
        .with(
            "coin-0",
            "Stack",
            "kind",
            &format!("Int({})", kind_number("pick")),
        )
        .with("coin-0", "Stack", "count", "Int(1)");
    assert!(!strays(&scene), "only looking round for the lost pick");
    assert!(strays(&spare), "digging off with the one it carries");
    let world = spare.play(300);
    assert_eq!(
        value(&world, "Attached", spare.slot("coin-0")).unwrap()[0],
        spare.slot("dwarf-0-hand-1"),
        "the pick it carried, in hand"
    );
}

#[test]
fn a_dwarf_mourns_its_lost_pick_only_while_it_carries_no_other() {
    // As above: its pick gone, its mood falls a little every tick; with a
    // second pick in its pack it does not (D-262). Before, a dwarf whose
    // first pick wore through mourned it for good, whatever it dug with.
    let scene = Scene::new("minds-pick").minds_attach("pick-0", Some("larder"), 3);
    let mood = |scene: &Scene| {
        let world = scene.play(300);
        value(&world, "Mood", scene.slot("dwarf-0")).unwrap()[0].cast_signed()
    };
    let spare = scene
        .clone()
        .with(
            "coin-0",
            "Stack",
            "kind",
            &format!("Int({})", kind_number("pick")),
        )
        .with("coin-0", "Stack", "count", "Int(1)");
    let (lost, spared) = (mood(&scene), mood(&spare));
    assert!(lost < -100, "{lost}");
    assert!(spared > -100, "{spared}");
}

#[test]
fn a_lonely_dwarf_puts_up_with_one_it_dislikes_but_not_with_one_it_hates() {
    // D-522: two dwarves side by side, both missing company, the first
    // thinking so ill of the second.
    let talks = |warmth: i32| {
        let scene = Scene::new("minds-pair")
            .minds_regard("dwarf-0", "dwarf-1", warmth)
            .with("dwarf-0", "Chatter", "company", "Int(0)")
            .with("dwarf-1", "Chatter", "company", "Int(0)")
            .with("dwarf-1", "Water", "amount", "Int(2000)");
        let first = scene.slot("dwarf-0");
        let seeks =
            |world: &World| value(world, "Mind", first).unwrap()[0] == word("tasks", "chat");
        scene.play_until(20, seeks).1
    };
    assert!(talks(-100));
    assert!(!talks(-700));
}

#[test]
fn one_with_nothing_minds_another_with_plenty() {
    // D-578: the second owns ten goblets; the first cools to it, is sorry for
    // itself, and is told of; a friend of it it does not cool to.
    let plenty = |scene: Scene, rich: bool| {
        if !rich {
            return scene;
        }
        let goblets = format!(
            r#"(id: "goblets", at: (17, 12), components: {{"Stack": {{"kind": Int({}), "count": Int(10)}}, "Owner": {{"by": Signal(Entity("dwarf-1"))}}, "Attached": {{"to": Signal(None), "how": Int({LOOSE})}}, "Tile": {{"x": X(0), "y": Y(0)}}, "Position": {{"x": X(0), "y": Y(0)}}}}),"#,
            kind_number("gold-goblet")
        );
        let room = r#"(id: "its-room", components: {"Room": {"door": Signal(Entity("goblets")), "worth": Int(30)}}),"#;
        scene.work_add(&goblets).work_add(room)
    };
    let fares = |scene: &Scene| {
        let world = scene.play_with(1200, &["feel"]);
        let (poor, rich) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
        let notes = values(&world, "Note").into_iter();
        let told = notes.filter(|(_, note)| (note[0], note[2], note[3]) == (poor, 38, rich));
        let regards = values(&world, "Regard").into_iter();
        let mut felt = regards.filter(|(_, it)| (it[0], it[2]) == (poor, rich));
        (
            value(&world, "Mood", poor).unwrap()[0].cast_signed(),
            told.count(),
            felt.next().map_or(0, |it| it.1[4].cast_signed()),
        )
    };
    let scene = Scene::new("minds-pair");
    let even = fares(&plenty(scene.clone(), false));
    let uneven = fares(&plenty(scene.clone(), true));
    assert_eq!(even.1, 0);
    assert!(
        uneven.1 > 0 && uneven.0 < even.0 && uneven.2 < even.2,
        "{even:?} {uneven:?}"
    );
    let friends = plenty(scene.minds_regard("dwarf-0", "dwarf-1", 900), true);
    let friends = fares(&friends);
    assert!(friends.1 == 0 && friends.2 > 500, "{friends:?}");
}
