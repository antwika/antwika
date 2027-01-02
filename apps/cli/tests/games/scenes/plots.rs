//! One that plots to kill another (D-693), falls from level to level (D-694), and the
//! dead drawn up a stair to the graveyard (D-696).

use super::minds::noted;
use super::*;
use std::collections::BTreeSet;

/// The notes told of here, by their numbers.
const FELL: u32 = 2;
const PLOTTED: u32 = 44;
const CALLED_OFF: u32 = 45;
const AMBUSHED: u32 = 46;
const MURDERED: u32 = 47;
const ACCUSED: u32 = 48;
const SUSPECTED: u32 = 49;
const CONDEMNED: u32 = 50;
const LANDED_ON: u32 = 51;

impl Scene {
    /// The scene with `component` of `fields` on the entity `id` besides.
    fn bears(self, id: &str, component: &str, fields: &str) -> Self {
        let line = self.line(id).to_string();
        let more = format!(r#"components: {{"{component}": {{{fields}}}, "#);
        Self(
            self.0
                .replacen(&line, &line.replacen("components: {", &more, 1), 1),
        )
    }

    /// The scene with `who` plotting to kill `whom`, with `more` of it besides.
    fn plotting(self, who: &str, whom: &str, more: &str) -> Self {
        let of = format!(r#""of": Signal(Entity("{whom}")), "until": Int(90000){more}"#);
        self.bears(who, "Plot", &of)
    }

    /// The scene with `who` on level one, at `(x, y)`, of a scene laid out as it lies.
    fn lowered(self, who: &str, (x, y): (i32, i32), z: u32) -> Self {
        let line = self.line(who).to_string();
        let (from, to) = (
            line.find("at: (").unwrap(),
            line.find("), components").unwrap(),
        );
        let moved = format!("{}at: ({x}, {y}{}", &line[..from], &line[to..])
            .replacen(
                r#""Walker": {"#,
                &format!(r#""Walker": {{"z": Int({z}), "#),
                1,
            )
            .replacen(
                r#""Position": {"#,
                &format!(r#""Position": {{"z": Int({z}), "#),
                1,
            );
        Self(self.0.replacen(&line, &moved, 1))
    }
}

/// How much was told of `what` by `who`, if it was, the first time.
fn told(world: &World, who: u32, what: u32) -> Option<u32> {
    let all = values(world, "Note").into_iter();
    let mut its = all.filter(|(_, note)| note[0] == who && note[2] == what);
    its.next().map(|(_, note)| note[6])
}

/// The harm done to what is left of each part of `who`, by how much it lacks.
fn lacks(world: &World, who: u32) -> u32 {
    let links = values(world, "Attached");
    let root = |mut at: u32| {
        while let Some((_, link)) = links.iter().find(|(slot, _)| *slot == at) {
            at = link[0];
        }
        at
    };
    let all = values(world, "Health").into_iter();
    let its = all.filter(|(part, _)| root(*part) == who);
    its.map(|(_, health)| health[1] - health[0].min(health[1]))
        .sum()
}

#[test]
fn one_with_an_old_hatred_makes_up_its_mind_to_kill_and_falls_upon_the_other() {
    // Two alone in a cave, the first cold, and ill done by many a time.
    let scene = Scene::new("minds-pair")
        .with("dwarf-0", "Temper", "care", "Int(200)")
        .work_add(r#"(id: "hates", components: {"Regard": {"who": Signal(Entity("dwarf-0")), "whom": Signal(Entity("dwarf-1")), "warmth": Int(-900), "bad": Int(6)}}),"#);
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let soon = |composition: &str| {
        composition
            .replace(r#""plots_every": 1800"#, r#""plots_every": 30"#)
            .replace(r#""plots": 10"#, r#""plots": 100"#)
            .replace(r#""plot_lasted": 9000"#, r#""plot_lasted": 0"#)
    };
    let world = scene.play_composed(32, soon);
    assert!(noted(&world, one, PLOTTED, other));
    assert!(value(&world, "Plot", one).is_some() && value(&world, "Plot", other).is_none());
    // It waits a while, and then it is at it, and both of them fight.
    let world = scene.play_composed(140, soon);
    assert!(told(&world, one, AMBUSHED).is_some());
    let fighter = value(&world, "Fighter", one).unwrap();
    assert_eq!((fighter[2], fighter[18]), (AMBUSHED, 3), "to kill");
    assert!(value(&world, "Fighter", other).is_some());
    assert!(lacks(&world, other) > 0);
}

#[test]
fn one_asleep_never_sees_it_come_and_wakes_to_fight_for_its_life() {
    let scene = Scene::new("minds-pair")
        .with("dwarf-1", "Rest", "amount", "Int(600)")
        .bears("dwarf-1", "Nothing", "")
        .minds_regard("dwarf-0", "dwarf-1", -900)
        .plotting("dwarf-0", "dwarf-1", "");
    let scene = Scene(scene.0.replacen(r#""Nothing": {}, "#, "", 1));
    let line = scene.line("dwarf-1").to_string();
    let asleep = line.replacen(r#""Rest": {"#, r#""Rest": {"asleep": Bool(true), "#, 1);
    let scene = Scene(scene.0.replacen(&line, &asleep, 1));
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let (world, struck) = scene.play_until(60, |world| told(world, one, AMBUSHED).is_some());
    assert!(struck);
    assert_eq!(told(&world, one, AMBUSHED), Some(1), "unawares");
    let (world, wakes) = scene.play_until(90, |world| {
        value(world, "Fighter", other).is_some() && value(world, "Rest", other).unwrap()[2] == 0
    });
    assert!(wakes);
    let fighter = value(&world, "Fighter", other).unwrap();
    assert_eq!(fighter[4], 0, "it is not over");
    assert!(lacks(&world, other) >= 15, "hard");
}

#[test]
fn with_others_about_it_is_called_off() {
    // In the camp, five together: it was creeping up, and has to let it be.
    let calm = Scene::new("camp").plotting("dwarf-0", "dwarf-1", r#", "creeps": Bool(true)"#);
    let scene = calm
        .clone()
        .with("regard-0-1", "Regard", "warmth", "Int(-900)");
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let world = scene.play(3);
    assert!(noted(&world, one, CALLED_OFF, other));
    let plot = value(&world, "Plot", one).unwrap();
    assert!(plot[3] > 1000 && plot[5] == 0, "another time: {plot:?}");
    assert!(told(&world, one, AMBUSHED).is_none());
    // And none is left once it hates that one no more.
    assert!(value(&calm.play(3), "Plot", one).is_none());
}

#[test]
fn a_murder_unseen_is_laid_at_the_door_of_whoever_hated_the_dead_and_one_seen_is_told() {
    let of = |seen: u32| {
        let more = format!(r#", "struck": Int(1), "seen": Int({seen})"#);
        let scene = Scene::new("camp")
            .plotting("dwarf-0", "dwarf-1", &more)
            .minds_regard("dwarf-2", "dwarf-1", 500)
            .minds_regard("dwarf-0", "dwarf-2", 10)
            .minds_regard("dwarf-3", "dwarf-1", -500)
            .with("dwarf-1-heart", "Health", "amount", "Int(0)");
        let [killer, dead, friend, foe] =
            ["dwarf-0", "dwarf-1", "dwarf-2", "dwarf-3"].map(|id| scene.slot(id));
        let world = scene.play(6);
        assert!(noted(&world, killer, MURDERED, dead));
        let felt = values(&world, "Regard").into_iter();
        let mut felt = felt.filter(|(_, it)| it[0] == friend && it[2] == killer);
        (
            told(&world, killer, ACCUSED),
            noted(&world, friend, SUSPECTED, foe),
            felt.next().map_or(0, |(_, it)| it[4].cast_signed()),
        )
    };
    let (accused, suspects, felt) = of(0);
    assert!(accused.is_none() && suspects && felt > -200, "{felt}");
    let (accused, suspects, felt) = of(2);
    assert!(accused == Some(2) && !suspects);
    assert!(felt <= -400, "a friend of the dead: {felt}");
}

#[test]
fn one_that_lives_tells_who_it_was_and_the_judge_has_it_pay() {
    let scene = Scene::new("camp").plotting("dwarf-0", "dwarf-1", r#", "struck": Int(1)"#);
    let (one, other) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let (world, tells) = scene.play_until(620, |world| told(world, one, ACCUSED).is_some());
    assert!(tells && noted(&world, one, ACCUSED, other));
    let (_, tried) = scene.play_until(3000, |world| noted(world, one, CONDEMNED, other));
    assert!(tried);
}

#[test]
fn one_that_falls_a_level_hurts_its_legs_and_whom_it_lands_on() {
    let scene = Scene::new("lair")
        .hollowed()
        .with("air-0-0", "Air", "row7", "Int(8)")
        .lowered("dwarf-0", (3, 7), 0)
        .lowered("dwarf-1", (3, 7), 1);
    let (one, under) = (scene.slot("dwarf-0"), scene.slot("dwarf-1"));
    let world = scene.play(4);
    assert_eq!(told(&world, one, FELL), Some(1), "one level");
    assert_eq!(value(&world, "Walker", one).unwrap()[6], 1);
    assert!(lacks(&world, one) >= 10, "{}", lacks(&world, one));
    assert!(noted(&world, under, LANDED_ON, one) && lacks(&world, under) > 0);
}

#[test]
fn one_dead_below_is_drawn_up_the_stair_to_its_grave() {
    let grave = super::room::marked("grave", 23, (10, 3));
    let loss = r#"(id: "loss", components: {"Loss": {"who": Signal(Entity("dwarf-1")), "of": Signal(Entity("dwarf-0")), "x": Int(3), "y": Int(6), "z": Int(1), "since": Int(0), "told": Signal(None), "weight": Int(500)}}),"#;
    let scene = Scene::new("lair")
        .hollowed()
        .work_add(&grave)
        .work_add(loss)
        .lowered("dwarf-0", (3, 6), 1)
        .with("dwarf-0-heart", "Health", "amount", "Int(0)");
    let body = scene.slot("dwarf-0");
    let (_, laid) = scene.play_until(1500, |world| {
        let walker = value(world, "Walker", body).unwrap();
        (walker[0], walker[1], walker[6]) == (10, 3, 0)
    });
    assert!(laid);
}

#[test]
fn one_awake_may_notice_it_come_and_then_it_is_a_fight() {
    // Two tiles off, and the other digs: of a few worlds it turns round in some.
    let scene = Scene::new("minds-pool")
        .minds_regard("dwarf-0", "dwarf-1", -900)
        .plotting("dwarf-0", "dwarf-1", r#", "from": Int(7)"#)
        .lowered("dwarf-0", (17, 12), 0);
    let one = scene.slot("dwarf-0");
    let all: BTreeSet<u32> = (1..40_u32)
        .filter_map(|seed| {
            let of = |text: &str| text.replacen("seed: 1,", &format!("seed: {seed},"), 1);
            told(&scene.play_composed(24, of), one, AMBUSHED)
        })
        .collect();
    assert_eq!(all, BTreeSet::from([0, 1]));
}

#[test]
fn a_plot_told_of_is_over_in_a_while() {
    let more = r#", "struck": Int(1), "told": Bool(true)"#;
    let scene = Scene::new("minds-pair").plotting("dwarf-0", "dwarf-1", more);
    let one = scene.slot("dwarf-0");
    let plot = |ticks| value(&scene.play_with(ticks, &["melee"]), "Plot", one);
    assert!(plot(1700).is_some(), "not yet");
    assert!(plot(1810).is_none(), "{:?}", plot(1810));
}

#[test]
fn a_broken_shin_lames_the_foot_under_it_till_it_heals() {
    let broken = r#""kind": Int(4), "left": Int(40), "tended": Bool(true), "known": Bool(true)"#;
    let scene = Scene::new("minds-pair").bears("dwarf-0-shin-0", "Wound", broken);
    let feet = ["dwarf-0-foot-0", "dwarf-0-foot-1"].map(|id| scene.slot(id));
    let lame = |ticks| {
        let world = scene.play_with(ticks, &["injury"]);
        feet.map(|foot| value(&world, "Lame", foot).is_some())
    };
    assert_eq!(lame(5), [true, false]);
    assert_eq!(lame(60), [false, false]);
}
