//! The session and the view, without a window.

use antwika_composition::{Instance, compose};
use antwika_host_static::StaticHost;
use antwika_shell::{Action, Framing, SPEEDS, Session, load_assets, screenshot};
use antwika_storage_fs::{FsData, FsStorage};
use std::time::Duration;

fn built_in() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_clock_source",
            logic_gates_clock_source::descriptor,
        )
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

const SINGLE_CLOCK: &str = "../../packages/games/logic-gates/compositions/single-clock.ron";

fn instance(path: &str) -> Instance {
    compose(path, &FsData, &mut built_in()).unwrap()
}

fn session(saves: &std::path::Path) -> Session {
    Session::new(
        instance(SINGLE_CLOCK),
        Box::new(FsStorage::new(saves)),
        Box::new(built_in()),
    )
}

#[test]
fn runs_at_the_composition_rate_and_speed() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 30);
    assert_eq!(session.status(), "single-clock · tick 30 · 1x");
    session.act(Action::Slower).unwrap();
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 15);
    assert!(session.status().ends_with("1/2x"));
    for _ in 0..SPEEDS.len() {
        session.act(Action::Faster).unwrap();
        session.act(Action::Slower).unwrap();
        session.act(Action::Faster).unwrap();
    }
    assert!(session.status().ends_with("64x"));
    // A long stall runs at most 256 ticks and forgets the rest.
    assert_eq!(session.advance(Duration::from_secs(60)).unwrap(), 256);
    assert_eq!(session.advance(Duration::ZERO).unwrap(), 0);
    for _ in 0..SPEEDS.len() {
        session.act(Action::Slower).unwrap();
    }
    assert!(session.status().ends_with("1/8x"));
}

#[test]
fn pauses_and_steps() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    assert_eq!(
        session.act(Action::Step),
        Err("pause first, then step".into())
    );
    assert_eq!(session.act(Action::TogglePause).unwrap(), "paused");
    assert!(session.paused());
    assert_eq!(session.advance(Duration::from_secs(1)).unwrap(), 0);
    assert_eq!(session.act(Action::Step).unwrap(), "stepped to tick 1");
    assert!(session.status().ends_with("paused"));
    assert_eq!(session.act(Action::TogglePause).unwrap(), "running");
}

#[test]
fn saves_loads_and_replays_to_the_same_state() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    assert_eq!(
        session.act(Action::Replay),
        Err("save first, then replay".into())
    );
    session.run(50).unwrap();
    assert_eq!(
        session.act(Action::Save).unwrap(),
        "saved tick 50 to snapshot.bin"
    );
    assert_eq!(
        session.act(Action::SaveTexture).unwrap(),
        "saved tick 50 to snapshot.png"
    );
    session.run(200).unwrap();
    assert_eq!(
        session.act(Action::Replay).unwrap(),
        "replayed 200 ticks: same state"
    );
    assert_eq!(session.act(Action::Load).unwrap(), "loaded tick 50");
    assert_eq!(session.world().tick(), 50);
    assert_eq!(
        session.act(Action::Reload).unwrap(),
        "reloaded plugins at tick 50"
    );
    assert_eq!(session.instance().composition.name, "single-clock");
}

#[test]
fn reports_what_could_not_be_done() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let mut session = Session::new(
        instance(SINGLE_CLOCK),
        Box::new(FsStorage::new(&missing)),
        Box::new(StaticHost::new()),
    );
    assert!(session.act(Action::Save).is_err());
    assert!(session.act(Action::SaveTexture).is_err());
    assert!(session.act(Action::Load).is_err());
    assert!(
        session
            .act(Action::Reload)
            .unwrap_err()
            .starts_with("plugin:")
    );
    std::fs::create_dir(&missing).unwrap();
    std::fs::write(missing.join("snapshot.bin"), b"junk").unwrap();
    assert!(
        session
            .act(Action::Load)
            .unwrap_err()
            .starts_with("snapshot.bin")
    );
    std::fs::remove_file(missing.join("snapshot.bin")).unwrap();
    session.act(Action::Save).unwrap();
    assert!(
        session
            .act(Action::Load)
            .unwrap_err()
            .starts_with("plugin:")
    );
}

#[test]
fn fails_ticks_on_the_gpu_without_a_gpu_and_runs_them_with_one() {
    let dir = tempfile::tempdir().unwrap();
    let game = std::fs::canonicalize("../../packages/games/logic-gates").unwrap();
    let composition = std::fs::read_to_string(game.join("compositions/single-clock.ron"))
        .unwrap()
        .replace("../data", &game.join("data").to_string_lossy())
        .replace(
            "(name: \"nand\", run_on: Cpu",
            "(name: \"nand\", run_on: Gpu",
        );
    let path = dir.path().join("gpu.ron");
    std::fs::write(&path, composition).unwrap();
    let mut session = Session::new(
        instance(&path.to_string_lossy()),
        Box::new(FsStorage::new(dir.path())),
        Box::new(built_in()),
    );
    assert!(session.run(1).is_err());
    assert!(session.advance(Duration::from_secs(1)).is_err());
    session.act(Action::Save).unwrap();
    session.act(Action::TogglePause).unwrap();
    assert!(session.act(Action::Step).is_err());
    session.set_compute(Box::new(antwika_compute_wgpu::WgpuCompute::new().unwrap()));
    session.act(Action::Step).unwrap();
    assert_eq!(
        session.act(Action::Replay).unwrap(),
        "replayed 1 ticks: same state"
    );
}

#[test]
fn loads_assets_and_draws_screenshots() {
    let instance = instance(SINGLE_CLOCK);
    let assets = load_assets(&instance, &FsData).unwrap();
    assert_eq!(assets.tileset.columns, 16);
    let mut options = Framing {
        size: (64, 48),
        zoom: None,
        center: None,
    };
    let fitted = screenshot(&assets, &instance.world, &options).unwrap();
    assert_eq!((fitted.width, fitted.height), (64, 48));
    options.zoom = Some(16.0);
    options.center = Some((0.5, 0.5));
    let close = screenshot(&assets, &instance.world, &options).unwrap();
    assert_ne!(close, fitted);
}

#[test]
fn names_assets_that_do_not_load() {
    let mut instance = instance(SINGLE_CLOCK);
    let data = antwika_test_kit::MemoryData::new();
    assert!(
        load_assets(&instance, &data)
            .unwrap_err()
            .contains("appearance.ron")
    );
    instance.composition.appearance = None;
    assert_eq!(
        load_assets(&instance, &FsData).unwrap_err(),
        "the composition names no appearance"
    );
    let game = "../../packages/games/logic-gates";
    let read = |p: &str| std::fs::read(format!("{game}/{p}")).unwrap();
    let mut instance = self::instance(SINGLE_CLOCK);
    instance.path = "game/compositions/single-clock.ron".into();
    let base = antwika_test_kit::MemoryData::new();
    let cases = [
        base.clone().with("game/data/appearance.ron", vec![0xff]),
        base.clone().with("game/data/appearance.ron", "("),
        base.clone()
            .with("game/data/appearance.ron", read("data/appearance.ron")),
        base.clone()
            .with("game/data/appearance.ron", read("data/appearance.ron"))
            .with("game/data/tilesets/gates.ron", "("),
        base.clone()
            .with("game/data/appearance.ron", read("data/appearance.ron"))
            .with(
                "game/data/tilesets/gates.ron",
                read("data/tilesets/gates.ron"),
            ),
        base.with("game/data/appearance.ron", read("data/appearance.ron"))
            .with(
                "game/data/tilesets/gates.ron",
                read("data/tilesets/gates.ron"),
            )
            .with("game/data/tilesets/gates.png", "junk"),
    ];
    for data in cases {
        assert!(load_assets(&instance, &data).is_err());
    }
    let mut assets = load_assets(&self::instance(SINGLE_CLOCK), &FsData).unwrap();
    assets.appearance.position = "Nope".into();
    let options = Framing {
        size: (8, 8),
        zoom: None,
        center: None,
    };
    assert!(screenshot(&assets, &self::instance(SINGLE_CLOCK).world, &options).is_err());
}

#[test]
fn a_view_draws_frames_and_fits_the_world() {
    let instance = instance(SINGLE_CLOCK);
    let assets = load_assets(&instance, &FsData).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = antwika_shell::View::new(
        device.clone(),
        queue,
        format,
        &assets,
        &instance.world,
        (64, 48),
    )
    .unwrap();
    let fitted = view.camera;
    view.camera.zoom *= 2.0;
    view.fit((64, 48));
    assert_eq!(view.camera, fitted);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 48,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    view.draw(
        &instance.world,
        &target.create_view(&Default::default()),
        (64, 48),
    );
    let mut assets = assets;
    assets.appearance.position = "Nope".into();
    assert!(
        antwika_shell::View::new(
            device,
            antwika_render_wgpu::headless().unwrap().1,
            format,
            &assets,
            &instance.world,
            (1, 1)
        )
        .is_err()
    );
}

#[test]
fn controls_turn_input_into_actions_and_camera_moves() {
    use antwika_shell::{Controls, Input, KeyName};
    let dir = tempfile::tempdir().unwrap();
    let instance = instance(SINGLE_CLOCK);
    let assets = load_assets(&instance, &FsData).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view =
        antwika_shell::View::new(device, queue, format, &assets, &instance.world, (64, 48))
            .unwrap();
    let mut controls = Controls::new(session(dir.path()));
    let screen = (64, 48);
    let fitted = view.camera;
    let press = |controls: &mut Controls, view: &mut antwika_shell::View, key: KeyName| {
        assert!(controls.handle(Input::Key(key), view, screen));
    };
    press(&mut controls, &mut view, KeyName::Space);
    assert!(controls.session.paused());
    press(&mut controls, &mut view, KeyName::Char(".".into()));
    assert_eq!(controls.message, "stepped to tick 1");
    press(&mut controls, &mut view, KeyName::Char("]".into()));
    press(&mut controls, &mut view, KeyName::Char("[".into()));
    press(&mut controls, &mut view, KeyName::F5);
    controls.shift = true;
    press(&mut controls, &mut view, KeyName::F5);
    assert_eq!(controls.message, "saved tick 1 to snapshot.png");
    controls.shift = false;
    press(&mut controls, &mut view, KeyName::F10);
    press(&mut controls, &mut view, KeyName::F9);
    press(&mut controls, &mut view, KeyName::F6);
    assert!(controls.title().contains("reloaded plugins"));
    for key in [KeyName::Left, KeyName::Right, KeyName::Up, KeyName::Down] {
        press(&mut controls, &mut view, key);
    }
    assert_eq!(view.camera, fitted);
    press(&mut controls, &mut view, KeyName::Char("+".into()));
    press(&mut controls, &mut view, KeyName::Char("=".into()));
    press(&mut controls, &mut view, KeyName::Char("-".into()));
    press(&mut controls, &mut view, KeyName::Char("x".into()));
    assert!(controls.handle(
        Input::Wheel {
            lines: 1.0,
            at: (0.0, 0.0)
        },
        &mut view,
        screen
    ));
    assert!(controls.handle(Input::Drag((3.0, 4.0)), &mut view, screen));
    assert_ne!(view.camera, fitted);
    press(&mut controls, &mut view, KeyName::Home);
    assert_eq!(view.camera, fitted);
    press(&mut controls, &mut view, KeyName::Space);
    press(&mut controls, &mut view, KeyName::Char(".".into()));
    assert_eq!(controls.message, "error: pause first, then step");
    assert!(!controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
}
