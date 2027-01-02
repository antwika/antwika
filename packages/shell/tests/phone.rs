//! The colony looked at on a phone held upright and pressed with a finger
//! (D-471). A process of its own: that the screen is a phone's is the
//! process's.

use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_runtime::Runtime;
use antwika_shell::{Controls, Input, KeyName, Session, View, load_assets};
use antwika_storage_fs::{FsData, FsStorage};

/// The colony, its world one of its scenes', whose dwarves carry a pack and
/// a pick: its founders come with nothing (D-516).
struct Kitted;

impl DataSource for Kitted {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        FsData.read(&path.replace("data/world.ron", "data/scenes/plan-pair.ron"))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";
/// A phone of 390 by 700 points, three pixels to a point.
const SCREEN: (u32, u32) = (1170, 2100);

#[test]
fn a_phone_shows_one_panel_at_a_time_and_a_finger_reaches_all_of_it() {
    antwika_gui::set_density(3.0);
    antwika_gui::set_touch(true);
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let session = Session::new(
        Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api())),
        COLONY,
        &Kitted,
        Box::new(host),
        Box::new(FsStorage::new(dir.path())),
    )
    .unwrap();
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, SCREEN).unwrap();
    assert!(view.camera.zoom >= 48.0, "a tile large enough to press");
    let mut controls = Controls::new(session);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SCREEN.0,
            height: SCREEN.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let draw = |view: &mut View, controls: &Controls| {
        // As many frames as the view takes to get where it goes.
        for _ in 0..40 {
            view.draw(
                controls.session.world(),
                &target.create_view(&Default::default()),
                SCREEN,
                1.0,
                "colony \u{b7} tick 0",
            );
        }
    };
    let key = |controls: &mut Controls, view: &mut View, name: &str| {
        controls.handle(Input::Key(KeyName::Char(name.into())), view, SCREEN);
    };
    draw(&mut view, &controls);
    let pixel = |view: &View, (x, y): (f32, f32)| {
        let camera = view.shown();
        (
            (x - camera.center.0) * camera.zoom + SCREEN.0 as f32 / 2.0,
            (y - camera.center.1) * camera.zoom + SCREEN.1 as f32 / 2.0,
        )
    };

    // A board opens at the foot, and is told of as open; a name in it
    // leads to its sheet, in the board's place.
    let lines = view.board_lines(controls.session.world(), "r");
    let dwarf = lines[0].link.unwrap();
    key(&mut controls, &mut view, "r");
    draw(&mut view, &controls);
    assert_eq!(view.active(), ["r"]);
    let board = view.board().unwrap().clone();
    assert!(board.frame.y > SCREEN.1 as f32 / 2.0, "{:?}", board.frame);
    let row = board.links.iter().position(Option::is_some).unwrap();
    let press = (
        board.body.x + 9.0,
        // The blank half of the taller row.
        board.body.y + board.row * (row as f32 + 1.5),
    );
    controls.handle(Input::Click(press), &mut view, SCREEN);
    assert_eq!(view.picked(), Some(dwarf));
    draw(&mut view, &controls);
    assert!(view.board().is_none() && view.panel().is_some());
    // The dwarf is over its sheet, not under it.
    let at = view.drawn(dwarf).unwrap();
    let seen = pixel(&view, (at.0 + 0.5, at.1 + 0.5));
    let sheet = view.panel().unwrap().frame;
    assert!(seen.1 > 0.0 && seen.1 < sheet.y, "{seen:?} over {sheet:?}");

    // A press on what it carries, over the sheet, tells of the thing and
    // picks nothing under it; pressed elsewhere, it is told of no more.
    let carried = (sheet.x + 40.0, sheet.y - 60.0);
    controls.handle(Input::Click(carried), &mut view, SCREEN);
    assert_eq!(view.picked(), Some(dwarf));
    assert_eq!(view.ui.hover(), Some(carried));
    draw(&mut view, &controls);
    // And drawn along the row, of each thing it comes to.
    for along in (1..=8).map(|at| at as f32 * 70.0) {
        controls.handle(
            Input::Hover((carried.0 + along, carried.1)),
            &mut view,
            SCREEN,
        );
        draw(&mut view, &controls);
    }
    let title = (sheet.x + 9.0, sheet.y + 9.0);
    controls.handle(Input::Click(title), &mut view, SCREEN);
    assert_eq!(view.ui.hover(), None);

    // With a board open over it the sheet waits; the board closed, it is
    // back.
    key(&mut controls, &mut view, "h");
    draw(&mut view, &controls);
    assert_eq!(view.active(), ["h"]);
    assert!(view.panel().is_none() && view.picked() == Some(dwarf));
    key(&mut controls, &mut view, "h");
    draw(&mut view, &controls);
    assert!(view.panel().is_some());

    // Followed, what is followed stays in the middle of what is left.
    key(&mut controls, &mut view, "f");
    draw(&mut view, &controls);
    assert_eq!(view.active(), ["f"]);
    let seen = pixel(&view, (at.0 + 0.5, at.1 + 0.5));
    assert!((seen.0 - SCREEN.0 as f32 / 2.0).abs() < 2.0);
    assert!(seen.1 > sheet.y / 4.0 && seen.1 < sheet.y * 3.0 / 4.0);
    assert!(!view.ui.has_back());
    controls.handle(Input::Key(KeyName::Escape), &mut view, SCREEN);

    // One graph at a time, and in a board's place.
    key(&mut controls, &mut view, "r");
    key(&mut controls, &mut view, "g");
    draw(&mut view, &controls);
    assert_eq!(view.active(), ["g"]);
    controls.handle(Input::Key(KeyName::F3), &mut view, SCREEN);
    draw(&mut view, &controls);
    assert_eq!(view.active(), ["F3"]);
    key(&mut controls, &mut view, "t");
    key(&mut controls, &mut view, "e");
    assert_eq!(view.active(), ["e", "t"], "a map under a board");
    key(&mut controls, &mut view, "e");

    // A press a little beside a dwarf finds it; one far from all, none.
    controls.handle(Input::Key(KeyName::Home), &mut view, SCREEN);
    draw(&mut view, &controls);
    let at = view.drawn(dwarf).unwrap();
    let beside = pixel(&view, (at.0 + 0.5, at.1 + 1.0));
    let beside = (beside.0, beside.1 + 9.0);
    controls.handle(Input::Click(beside), &mut view, SCREEN);
    assert!(view.picked().is_some());
    controls.handle(Input::Key(KeyName::Escape), &mut view, SCREEN);
    controls.handle(Input::Click((3.0, 900.0)), &mut view, SCREEN);

    // Picked low on the screen, where its sheet opens, it is brought out
    // from under it.
    view.frame_on(controls.session.world(), &[dwarf], 2, SCREEN);
    let up = SCREEN.1 as f32 * 0.3;
    view.camera.pan((0.0, up));
    draw(&mut view, &controls);
    let low = pixel(&view, (at.0 + 0.5, at.1 + 0.5));
    assert!(low.1 > SCREEN.1 as f32 * 0.7, "{low:?}");
    controls.handle(Input::Click(low), &mut view, SCREEN);
    draw(&mut view, &controls);
    let seen = pixel(&view, (at.0 + 0.5, at.1 + 0.5));
    let sheet = view.panel().unwrap().frame;
    assert!(seen.1 > 0.0 && seen.1 < sheet.y, "{seen:?} over {sheet:?}");
    controls.handle(Input::Key(KeyName::Escape), &mut view, SCREEN);

    // A small world is framed whole; round one dwarf of a large one, not.
    view.frame_on(controls.session.world(), &[dwarf], 2, SCREEN);
    let near = view.camera.zoom;
    view.frame_on(controls.session.world(), &[dwarf], 200, SCREEN);
    assert!(view.camera.zoom < near);
    let framed = view.camera;
    view.fit(SCREEN);
    assert_eq!(view.camera, framed, "all of it");

    // The channel's gear (D-625), pressed with a finger: what it opens is set, and
    // kept beside the saves, and the channel stays on.
    let air = |view: &mut View, controls: &Controls| {
        let seen = target.create_view(&Default::default());
        for _ in 0..12 {
            view.passed(std::time::Duration::from_millis(100));
            view.draw(controls.session.world(), &seen, SCREEN, 1.0, "");
        }
    };
    assert!(view.gear().is_none());
    view.toggle_channel(controls.session.world());
    air(&mut view, &controls);
    let gear = view.gear().unwrap();
    assert!(gear.w >= 120.0, "as large as a finger asks for: {gear:?}");
    let gear = (gear.x + gear.w / 2.0, gear.y + gear.h / 2.0);
    controls.handle(Input::Click(gear), &mut view, SCREEN);
    air(&mut view, &controls);
    // Down the right of its slab, where each is set to more.
    let more = |controls: &mut Controls, view: &mut View| {
        let mut down = (300..1000_u16).step_by(20);
        down.find_map(|y| {
            let at = (SCREEN.0 as f32 - 90.0, f32::from(y));
            controls.handle(Input::Click(at), view, SCREEN);
            controls.session.kept(antwika_shell::KEPT)
        })
    };
    let kept = more(&mut controls, &mut view).unwrap();
    assert!(view.on_air());
    assert!(kept.starts_with("Brightness 110"), "{kept}");
    // As bright the next time, and as large.
    view.set(antwika_shell::Settings::default());
    controls.opened(&mut view);
    let set = antwika_shell::Settings::read(&kept);
    assert_eq!(set.grade(), (1.1, 1.0));
    view.set(antwika_shell::Settings::read("UI scale 120"));
    assert_eq!(antwika_gui::larger(), 1.2);
    air(&mut view, &controls);
    // Where it cannot be kept it says so.
    std::fs::remove_dir_all(dir.path()).unwrap();
    more(&mut controls, &mut view);
    assert!(controls.message.starts_with("error: "));
}
