//! The session, the controls and the view, without a window. The session
//! drives the engine through its C table, linked in.

use antwika_abi::runtime::{RawPlugin, RawPluginHost};
use antwika_host_static::StaticHost;
use antwika_ports::plugin_host::PluginError;
use antwika_runtime::Runtime;
use antwika_shell::{
    Action, Assets, Controls, Framing, Input, KeyName, Pointer, RuntimeLoader, SPEEDS, Session,
    View, load_assets, screenshot, sheet,
};
use antwika_storage_fs::{FsData, FsStorage};
use antwika_test_kit::MemoryData;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const SINGLE_CLOCK: &str = "../../packages/games/logic-gates/compositions/single-clock.ron";
const APPEARANCE: &str = "../../packages/games/logic-gates/data/appearance.ron";

/// One test at a time on the GPU: the software Vulkan driver the tests
/// run on in CI crashes, now and then, with devices made on several
/// threads at once.
fn gpu() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    GPU.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn built_in() -> StaticHost {
    StaticHost::new()
        .with("logic_gates_nand", logic_gates_nand::descriptor)
        .with(
            "logic_gates_segment_display",
            logic_gates_segment_display::descriptor,
        )
}

fn loader() -> RuntimeLoader {
    Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()))
}

fn session_at(path: &str, saves: &Path, host: impl RawPluginHost + 'static) -> Session {
    Session::new(
        loader(),
        path,
        &FsData,
        Box::new(host),
        Box::new(FsStorage::new(saves)),
    )
    .unwrap()
}

fn session(saves: &Path) -> Session {
    session_at(SINGLE_CLOCK, saves, built_in())
}

fn assets() -> Assets {
    load_assets(Some(APPEARANCE), &FsData).unwrap()
}

/// Serves plugins `left` times, then refuses.
struct Flaky {
    inner: StaticHost,
    left: u32,
}

impl RawPluginHost for Flaky {
    fn raw(&mut self, name: &str) -> Result<RawPlugin, PluginError> {
        if self.left == 0 {
            return Err(PluginError::NotFound(name.into()));
        }
        self.left -= 1;
        self.inner.raw(name)
    }
}

#[test]
fn runs_at_the_composition_rate_and_speed() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    assert_eq!(session.manifest().appearance.as_deref(), Some(APPEARANCE));
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 30);
    assert_eq!(session.status(), "single-clock · tick 30 · 1x");
    // Half a tick on, things are drawn halfway from the last tick.
    assert_eq!(session.advance(Duration::from_micros(8_333)).unwrap(), 0);
    assert!((session.blend() - 0.5).abs() < 0.01, "{}", session.blend());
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
    assert_eq!(session.blend(), 1.0, "paused, as it is");
    assert_eq!(session.act(Action::Step).unwrap(), "stepped to tick 1");
    assert!(session.status().ends_with("paused"));
    assert_eq!(session.act(Action::TogglePause).unwrap(), "running");
}

#[test]
fn saves_loads_replays_and_swaps_plugins_and_the_engine() {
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
    assert_eq!(
        session.act(Action::ReloadEngine).unwrap(),
        "reloaded the engine at tick 50"
    );
    session.run(10).unwrap();
    assert_eq!(session.world().tick(), 60);
}

#[test]
fn refuses_to_start_without_a_runtime_composition_or_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let storage = || Box::new(FsStorage::new(dir.path()));
    let failing: RuntimeLoader = Box::new(|| Err("no engine".into()));
    let error = Session::new(
        failing,
        SINGLE_CLOCK,
        &FsData,
        Box::new(built_in()),
        storage(),
    )
    .err();
    assert_eq!(error.as_deref(), Some("no engine"));
    assert!(
        Session::new(
            loader(),
            "/nonexistent.ron",
            &FsData,
            Box::new(built_in()),
            storage()
        )
        .is_err()
    );
    let error = Session::new(
        loader(),
        SINGLE_CLOCK,
        &FsData,
        Box::new(StaticHost::new()),
        storage(),
    )
    .err()
    .unwrap();
    assert!(error.starts_with("plugin: NotFound"), "{error}");
}

#[test]
fn reports_what_could_not_be_done_and_keeps_running() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing");
    let mut calls = 0;
    let loader: RuntimeLoader = Box::new(move || {
        calls += 1;
        if calls > 1 {
            Err("the engine library is gone".into())
        } else {
            Runtime::linked(antwika_engine::api(), antwika_composition::api())
        }
    });
    let host = Flaky {
        inner: built_in(),
        left: 2,
    };
    let storage = Box::new(FsStorage::new(&missing));
    let mut session = Session::new(loader, SINGLE_CLOCK, &FsData, Box::new(host), storage).unwrap();
    assert!(session.act(Action::Save).is_err());
    assert!(session.act(Action::SaveTexture).is_err());
    assert!(session.act(Action::Load).is_err());
    assert!(
        session
            .act(Action::Reload)
            .unwrap_err()
            .starts_with("plugin:")
    );
    assert_eq!(
        session.act(Action::ReloadEngine).err().as_deref(),
        Some("the engine library is gone")
    );
    std::fs::create_dir(&missing).unwrap();
    std::fs::write(missing.join("snapshot.bin"), b"junk").unwrap();
    assert!(
        session
            .act(Action::Load)
            .unwrap_err()
            .starts_with("snapshot.bin: snapshot:")
    );
    session.run(3).unwrap();
    session.act(Action::Save).unwrap();
    assert!(
        session
            .act(Action::Replay)
            .unwrap_err()
            .starts_with("plugin:")
    );
    assert_eq!(session.world().tick(), 3);
}

#[test]
fn fails_ticks_on_the_gpu_without_a_gpu_and_runs_them_with_one() {
    let _gpu = gpu();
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
    let mut session = session_at(&path.to_string_lossy(), dir.path(), built_in());
    assert!(session.run(1).is_err());
    assert!(session.advance(Duration::from_secs(1)).is_err());
    session.act(Action::Save).unwrap();
    session.act(Action::TogglePause).unwrap();
    assert!(session.act(Action::Step).is_err());
    session.set_compute(Arc::new(antwika_compute_wgpu::WgpuCompute::new().unwrap()));
    session.act(Action::Step).unwrap();
    assert_eq!(
        session.act(Action::Replay).unwrap(),
        "replayed 1 ticks: same state"
    );
    session.act(Action::ReloadEngine).unwrap();
    session.act(Action::Step).unwrap();
}

#[test]
fn loads_assets_and_draws_screenshots() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let assets = assets();
    assert_eq!(assets.tileset.columns, 16);
    let mut framing = Framing {
        size: (64, 48),
        zoom: None,
        center: None,
    };
    let fitted = screenshot(&assets, session.world(), &framing).unwrap();
    assert_eq!((fitted.width, fitted.height), (64, 48));
    framing.zoom = Some(16.0);
    framing.center = Some((0.5, 0.5));
    assert_ne!(
        screenshot(&assets, session.world(), &framing).unwrap(),
        fitted
    );
    let mut broken = assets;
    broken.appearance.position = "Nope".into();
    assert!(screenshot(&broken, session.world(), &framing).is_err());
}

#[test]
fn names_assets_that_do_not_load() {
    assert_eq!(
        load_assets(None, &FsData).unwrap_err(),
        "the composition names no appearance"
    );
    assert!(
        load_assets(Some(APPEARANCE), &MemoryData::new())
            .unwrap_err()
            .contains("appearance.ron")
    );
    let game = "../../packages/games/logic-gates";
    let read = |p: &str| std::fs::read(format!("{game}/{p}")).unwrap();
    let base = MemoryData::new();
    let appearance = "game/data/appearance.ron";
    let cases = [
        base.clone().with(appearance, vec![0xff]),
        base.clone().with(appearance, "("),
        base.clone().with(appearance, read("data/appearance.ron")),
        base.clone()
            .with(appearance, read("data/appearance.ron"))
            .with("game/data/tilesets/gates.ron", "("),
        base.clone()
            .with(appearance, read("data/appearance.ron"))
            .with(
                "game/data/tilesets/gates.ron",
                read("data/tilesets/gates.ron"),
            ),
        base.with(appearance, read("data/appearance.ron"))
            .with(
                "game/data/tilesets/gates.ron",
                read("data/tilesets/gates.ron"),
            )
            .with("game/data/tilesets/gates.png", "junk"),
    ];
    for data in cases {
        assert!(load_assets(Some(appearance), &data).is_err());
    }
    let whole = MemoryData::new()
        .with("a/data/appearance.ron", read("data/appearance.ron"))
        .with("a/data/tilesets/gates.ron", read("data/tilesets/gates.ron"))
        .with("a/data/tilesets/gates.png", read("data/tilesets/gates.png"));
    assert!(load_assets(Some("a/data/appearance.ron"), &whole).is_ok());
}

fn view(world: &antwika_domain::world::World) -> (View, wgpu::Device) {
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    (
        View::new(device.clone(), queue, format, &assets(), world, (64, 48)).unwrap(),
        device,
    )
}

#[test]
fn a_view_draws_frames_and_fits_the_world() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let (mut view, device) = view(session.world());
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
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    view.draw(
        session.world(),
        &target.create_view(&Default::default()),
        (64, 48),
        session.blend(),
    );
    let mut broken = assets();
    broken.appearance.position = "Nope".into();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    assert!(View::new(device, queue, format, &broken, session.world(), (1, 1)).is_err());
}

#[test]
fn controls_turn_input_into_actions_and_camera_moves() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let session = session(dir.path());
    let (mut view, _device) = view(session.world());
    let mut controls = Controls::new(session);
    let screen = (64, 48);
    let fitted = view.camera;
    let press = |controls: &mut Controls, view: &mut View, key: KeyName| {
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
    press(&mut controls, &mut view, KeyName::F7);
    assert!(controls.title().contains("reloaded the engine"));
    for key in [KeyName::Left, KeyName::Right, KeyName::Up, KeyName::Down] {
        press(&mut controls, &mut view, key);
    }
    assert_eq!(view.camera, fitted);
    for c in ["+", "=", "-", "x"] {
        press(&mut controls, &mut view, KeyName::Char(c.into()));
    }
    assert!(controls.handle(
        Input::Wheel {
            lines: 1.0,
            at: (0.0, 0.0)
        },
        &mut view,
        screen
    ));
    assert!(controls.handle(
        Input::Drag {
            by: (3.0, 4.0),
            at: (1.0, 1.0)
        },
        &mut view,
        screen
    ));
    assert_ne!(view.camera, fitted);
    press(&mut controls, &mut view, KeyName::Home);
    assert_eq!(view.camera, fitted);
    press(&mut controls, &mut view, KeyName::Space);
    press(&mut controls, &mut view, KeyName::Char(".".into()));
    assert_eq!(controls.message, "error: pause first, then step");
    assert!(!controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
}

#[test]
fn keys_the_game_claims_steer_it_and_replay_with_it() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_input", common_input::descriptor)
        .with("common_systems", common_systems::descriptor)
        .with("game_snake", game_snake::descriptor);
    let snake = "../../packages/games/snake/compositions/snake.ron";
    let session = session_at(snake, dir.path(), host);
    assert_eq!(session.input_kind("ArrowUp"), Some(2));
    assert_eq!(session.input_kind("F1"), None);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(device, queue, format, &assets, session.world(), (64, 48)).unwrap();
    let mut controls = Controls::new(session);
    let screen = (64, 48);
    let camera = view.camera;
    assert!(controls.handle(Input::Key(KeyName::F5), &mut view, screen));
    // Up turns the snake instead of panning; its release goes to the
    // game too, and keys it does not claim are let go of quietly.
    assert!(controls.handle(Input::Key(KeyName::Up), &mut view, screen));
    assert!(controls.handle(Input::KeyUp(KeyName::Up), &mut view, screen));
    assert!(controls.handle(Input::KeyUp(KeyName::F5), &mut view, screen));
    assert_eq!(view.camera, camera);
    // A level deeper and back (D-84).
    let key = |c: &str| Input::Key(KeyName::Char(c.into()));
    assert!(controls.handle(key(">"), &mut view, screen));
    assert_eq!(view.level(), 1);
    assert!(controls.handle(key("<"), &mut view, screen));
    assert_eq!(view.level(), 0);
    controls.session.run(13).unwrap();
    let head = controls.session.world().component_id("SnakeHead").unwrap();
    // Its tile, which place draws a tick later (D-70).
    let tile = controls.session.world().component_id("Tile").unwrap();
    let world = controls.session.world();
    let slot = world.set(head).unwrap().slots()[0];
    assert_eq!(
        world.set(tile).unwrap().get(slot).unwrap()[1],
        13,
        "turned up"
    );
    assert!(controls.handle(Input::Key(KeyName::F10), &mut view, screen));
    assert_eq!(controls.message, "replayed 13 ticks: same state");
}

#[test]
fn a_press_let_go_in_place_clicks_and_one_moved_far_drags() {
    let mut pointer = Pointer::default();
    assert_eq!(pointer.moved((10.0, 10.0)), None, "not held");
    pointer.press();
    assert_eq!(
        pointer.moved((11.0, 10.0)),
        Some(Input::Drag {
            by: (1.0, 0.0),
            at: (10.0, 10.0)
        })
    );
    assert_eq!(pointer.release(), Some(Input::Click((11.0, 10.0))));
    assert_eq!(pointer.release(), None, "not held");
    pointer.press();
    pointer.moved((30.0, 10.0));
    assert_eq!(pointer.release(), None, "a drag");
    assert_eq!(pointer.at(), (30.0, 10.0));
}

#[test]
fn a_click_on_a_dwarf_shows_its_sheet_and_escape_puts_it_away() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let session = session_at(colony, dir.path(), host);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let screen = (1000, 700);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(
        device.clone(),
        queue,
        format,
        &assets,
        session.world(),
        screen,
    )
    .unwrap();
    let mut controls = Controls::new(session);
    // The middle of a tile on screen.
    let pixel = |view: &View, (x, y): (f32, f32)| {
        let camera = view.camera;
        (
            (x + 0.5 - camera.center.0) * camera.zoom + screen.0 as f32 / 2.0,
            (y + 0.5 - camera.center.1) * camera.zoom + screen.1 as f32 / 2.0,
        )
    };
    // Rock picks nothing; the first dwarf, at (18, 15), is Dorna.
    assert!(controls.handle(Input::Click(pixel(&view, (1.0, 1.0))), &mut view, screen));
    assert_eq!(view.picked(), None);
    assert!(controls.handle(Input::Click(pixel(&view, (18.0, 15.0))), &mut view, screen));
    let picked = view.picked().unwrap();
    let inspect = assets.appearance.inspect.as_ref().unwrap();
    let lines: Vec<String> = sheet(controls.session.world(), inspect, picked)
        .unwrap()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(lines[0], "Dorna");
    for line in [
        "Task: mining",
        "hand: purse",
        "  10 coin",
        "hand: pick",
        "With: nobody",
    ] {
        assert!(lines.contains(&line.to_string()), "{line:?} in {lines:?}");
    }
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("Energy: 2800/3000")),
        "{lines:?}"
    );
    // Drawn over the world.
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: screen.0,
            height: screen.1,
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
        controls.session.world(),
        &target.create_view(&Default::default()),
        screen,
        1.0,
    );
    // What is over the panel is the panel's: a click there picks
    // nothing else, and the wheel and a drag there leave the camera be.
    let laid = view.panel().unwrap().clone();
    let inside = (laid.body.x + 5.0, laid.body.y + 5.0);
    let camera = view.camera;
    for input in [
        Input::Click(inside),
        Input::Wheel {
            lines: -1.0,
            at: inside,
        },
        Input::Drag {
            by: (0.0, -40.0),
            at: inside,
        },
        Input::KeyUp(KeyName::Left),
    ] {
        assert!(controls.handle(input, &mut view, screen));
    }
    assert_eq!((view.picked(), view.camera), (Some(picked), camera));
    // Its close box puts it away.
    let close = (laid.close.x + 2.0, laid.close.y + 2.0);
    assert!(controls.handle(Input::Click(close), &mut view, screen));
    assert_eq!((view.picked(), view.panel()), (None, None));
    assert!(controls.handle(Input::Click(pixel(&view, (18.0, 15.0))), &mut view, screen));
    view.draw(
        controls.session.world(),
        &target.create_view(&Default::default()),
        screen,
        1.0,
    );
    // Escape puts the sheet away, and then quits.
    assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
    assert_eq!(view.picked(), None);
    view.draw(
        controls.session.world(),
        &target.create_view(&Default::default()),
        screen,
        1.0,
    );
    assert!(!controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
}

#[test]
fn a_player_plays_the_colony_on_screens_large_and_small() {
    let _gpu = gpu();
    // What the window does, frame by frame: time passes, the player
    // drags, zooms, looks a level down and back, clicks on dwarves and
    // reads their sheets, scrolls them and puts them away.
    let host = || {
        StaticHost::new()
            .with("common_systems", common_systems::descriptor)
            .with("game_colony", game_colony::descriptor)
    };
    let colony = "../../packages/games/colony/compositions/colony.ron";
    for screen in [(1280, 720), (390, 844), (640, 360)] {
        let dir = tempfile::tempdir().unwrap();
        let session = session_at(colony, dir.path(), host());
        let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
        let (device, queue) = antwika_render_wgpu::headless().unwrap();
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut view = View::new(
            device.clone(),
            queue,
            format,
            &assets,
            session.world(),
            screen,
        )
        .unwrap();
        let mut controls = Controls::new(session);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: screen.0,
                height: screen.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let size = (screen.0 as f32, screen.1 as f32);
        let mut pointer = Pointer::default();
        let mut sheets = 0;
        for frame in 0..400u32 {
            controls.session.advance(Duration::from_millis(16)).unwrap();
            // Over the screen in a slow sweep, now and then clicking.
            let at = (
                (frame * 37 % screen.0) as f32,
                (frame * 53 % screen.1) as f32,
            );
            let mut inputs: Vec<Input> = pointer.moved(at).into_iter().collect();
            match frame % 50 {
                5 => pointer.press(),
                6 => inputs.extend(pointer.release()),
                10 => inputs.push(Input::Wheel { lines: 1.0, at }),
                20 => {
                    pointer.press();
                    inputs.extend(pointer.moved((at.0 + 30.0, at.1 + 10.0)));
                    inputs.extend(pointer.release());
                }
                30 => inputs.push(Input::Key(KeyName::Char(">".into()))),
                31 => inputs.push(Input::Key(KeyName::Char("<".into()))),
                40 => inputs.push(Input::Key(KeyName::Home)),
                _ => {}
            }
            // Every so often, straight onto a dwarf.
            if frame % 100 == 45 {
                let walker = &values_of(controls.session.world(), "Walker")[0];
                let camera = view.camera;
                let tile = (walker[0] as f32 + 0.5, walker[1] as f32 + 0.5);
                let pixel = (
                    (tile.0 - camera.center.0) * camera.zoom + size.0 / 2.0,
                    (tile.1 - camera.center.1) * camera.zoom + size.1 / 2.0,
                );
                inputs.push(Input::Click(pixel));
            }
            for input in inputs {
                assert!(controls.handle(input, &mut view, screen));
            }
            view.draw(
                controls.session.world(),
                &target.create_view(&Default::default()),
                screen,
                controls.session.blend(),
            );
            if let Some(panel) = view.panel() {
                sheets += 1;
                // The sheet is always wholly on the screen.
                let frame = panel.frame;
                assert!(
                    frame.x >= 0.0
                        && frame.y >= 0.0
                        && frame.x + frame.w <= size.0
                        && frame.y + frame.h <= size.1
                );
                // Scrolled over, and now and then put away.
                let inside = (frame.x + frame.w / 2.0, frame.y + frame.h / 2.0);
                assert!(controls.handle(
                    Input::Wheel {
                        lines: -1.0,
                        at: inside
                    },
                    &mut view,
                    screen
                ));
            }
            if frame % 100 == 90 {
                assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
            }
        }
        assert!(controls.session.world().tick() > 300, "time passed");
        assert!(sheets > 0, "a sheet was opened on {screen:?}");
    }
}

/// The values of a component, slot by slot.
fn values_of(world: &antwika_domain::world::World, component: &str) -> Vec<Vec<u32>> {
    let set = world.set(world.component_id(component).unwrap()).unwrap();
    let words = set.words() as usize;
    set.values().chunks(words).map(<[u32]>::to_vec).collect()
}
