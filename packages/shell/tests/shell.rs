//! The session, the controls and the view, without a window. The session
//! drives the engine through its C table, linked in.

use antwika_abi::runtime::{RawPlugin, RawPluginHost};
use antwika_host_static::StaticHost;
use antwika_ports::data_source::{DataError, DataSource};
use antwika_ports::plugin_host::PluginError;
use antwika_runtime::Runtime;
use antwika_shell::{
    Action, Assets, Controls, Framing, Input, KeyName, Pointer, RuntimeLoader, SPEEDS, Session,
    View, load_assets, screenshot, sheet, status,
};
use antwika_storage_fs::{FsData, FsStorage};
use antwika_test_kit::MemoryData;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

const RINGS: &str = "../../packages/fixture/compositions/rings.ron";
const APPEARANCE: &str = "../../packages/fixture/data/appearance.ron";

/// One test at a time on the GPU: the software Vulkan driver the tests
/// run on in CI crashes, now and then, with devices made on several
/// threads at once.
fn gpu() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    GPU.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn built_in() -> StaticHost {
    StaticHost::new().with("fixture", antwika_fixture::descriptor)
}

fn loader() -> RuntimeLoader {
    Box::new(|| Runtime::linked(antwika_engine::api(), antwika_composition::api()))
}

fn session_at(path: &str, saves: &Path, host: impl RawPluginHost + 'static) -> Session {
    session_of(&FsData, path, saves, host)
}

fn session_of(
    data: &dyn DataSource,
    path: &str,
    saves: &Path,
    host: impl RawPluginHost + 'static,
) -> Session {
    Session::new(
        loader(),
        path,
        data,
        Box::new(host),
        Box::new(FsStorage::new(saves)),
    )
    .unwrap()
}

/// The colony on its camp's ground alone, its dwarves as they always are: at play
/// each world draws its own (D-647).
struct Camp;

impl DataSource for Camp {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        FsData.read(&path.replace("data/world.ron", "data/scenes/camp.ron"))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

/// The colony, its first founder with a pack on its back: they come with
/// nothing (D-516), not a key among them (D-521).
struct Packed;

impl DataSource for Packed {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        let read = Camp.read(path)?;
        if !path.ends_with("data/world.ron") {
            return Ok(read);
        }
        let first = "        (id: \"dwarf-0\",";
        let pack = r#"        (id: "pack-0", at: (18, 15), components: {"Stack": {"kind": Int(10), "count": Int(1)}, "Container": {"capacity": Int(6)}, "Owner": {"by": Signal(Entity("dwarf-0"))}, "Attached": {"to": Signal(Entity("dwarf-0")), "how": Int(4)}, "Tile": {"x": X(0), "y": Y(0)}, "Position": {"x": X(0), "y": Y(0)}}),"#;
        let world = String::from_utf8(read).unwrap();
        Ok(world
            .replacen(first, &format!("{pack}\n{first}"), 1)
            .into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

/// The colony with fifty dwarves, each with its pack and pick.
struct Fifty;

impl DataSource for Fifty {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        FsData.read(&path.replace("data/world.ron", "data/scenes/scale-50.ron"))
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

fn session(saves: &Path) -> Session {
    session_at(RINGS, saves, built_in())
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
fn the_engines_pace_is_sampled_a_second_of_real_time_apart() {
    // D-427: the first frame starts the count; a second later, a sample:
    // ticks and frames a second, a tick's time and the busiest systems.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    session.advance(Duration::ZERO).unwrap();
    assert!(session.pace().is_empty());
    session.advance(Duration::from_millis(500)).unwrap();
    assert!(session.pace().is_empty(), "half a second");
    session.advance(Duration::from_millis(500)).unwrap();
    let pace = session.pace().last().unwrap();
    assert!((pace.tps - 60.0).abs() < 0.5, "{pace:?}");
    assert!((pace.fps - 2.0).abs() < 0.01, "{pace:?}");
    assert!(pace.tick_ms >= 0.0 && !pace.systems.is_empty(), "{pace:?}");
}

#[test]
fn a_tick_due_while_another_is_under_way_waits_its_turn() {
    // D-479: sixty ticks a second, drawn two frames to a tick. One
    // tick in five has no time to spare, and is still under way as the
    // next is due; the others have all they need. None is forgotten:
    // before, each that came due so was, and the game ran the slower.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    let frame = Duration::from_micros(8_333);
    let mut overlapped = 0;
    for _ in 0..400 {
        let hurried = session.world().tick().is_multiple_of(5);
        overlapped += u32::from(session.tick_under_way());
        session.advance_within(frame, &mut || !hurried).unwrap();
    }
    assert!(overlapped > 60, "ticks under way over frames: {overlapped}");
    let ran = session.world().tick();
    assert!(ran >= 196, "{ran} of two hundred");
}

#[test]
fn a_tick_is_worked_out_in_pieces_while_the_frame_has_time_to_spare() {
    // D-462: sixty ticks a second, drawn four frames to a tick. A frame
    // with no time to spare works out one piece of the tick due: it is
    // under way, the world as it was; the frames after finish it, a piece
    // each, and what is drawn moves from when it was done.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    let frame = Duration::from_micros(4_167);
    let mut none = || false;
    // Frames with no time to spare, till a tick is under way.
    let begun = |session: &mut Session| {
        let before = session.world().tick();
        for _ in 0..8 {
            if session.tick_under_way() {
                break;
            }
            assert_eq!(session.advance_within(frame, &mut || false).unwrap(), 0);
        }
        assert!(session.tick_under_way());
        assert_eq!(session.world().tick(), before, "as it was, under way");
    };
    begun(&mut session);
    // Paused, it waits; let go, with time to spare, it is done at once.
    session.act(Action::TogglePause).unwrap();
    assert_eq!(session.advance_within(frame, &mut || true).unwrap(), 0);
    assert!(session.tick_under_way());
    session.act(Action::TogglePause).unwrap();
    assert_eq!(session.advance_within(frame, &mut || true).unwrap(), 1);
    assert_eq!(session.world().tick(), 1);
    assert!(!session.tick_under_way());
    assert!(session.blend() < 0.01, "done just now: {}", session.blend());
    // It came five frames after the start, a frame over a tick's
    // interval, and what it moved is drawn over as long (D-466): a
    // frame on, a fifth of the way.
    assert_eq!(session.advance_within(frame, &mut none).unwrap(), 0);
    assert!((session.blend() - 0.2).abs() < 0.01, "{}", session.blend());
    // With no time to spare, a piece a frame all the same: it comes to an
    // end, and the ticks due meanwhile wait, the game the slower for it.
    begun(&mut session);
    let mut frames = 0;
    while session.advance_within(frame, &mut none).unwrap() == 0 {
        frames += 1;
        assert!(frames < 100, "a piece each frame comes to an end");
    }
    assert_eq!(session.world().tick(), 2);
    assert_eq!(session.tick_interval(), Duration::from_nanos(16_666_666));
    // D-466: that tick came later than a tick's interval after the one
    // before, and what is drawn moves over as long: a frame on, it is a
    // frame of that time along, not a quarter of an interval, so that it
    // is not at its step's end, and still, before the next tick comes.
    let slow = session.blend();
    assert!(slow < 0.01, "just done: {slow}");
    assert_eq!(session.advance_within(frame, &mut none).unwrap(), 0);
    let along = session.blend();
    assert!(
        along > 0.0 && along < 0.25,
        "slower than a tick's pace: {along}"
    );
    // One under way is the first of a step taken by hand.
    begun(&mut session);
    session.act(Action::TogglePause).unwrap();
    session.act(Action::Step).unwrap();
    assert_eq!(session.world().tick(), 3);
    assert!(!session.tick_under_way());
    session.act(Action::TogglePause).unwrap();
    // And of the ticks a frame as long as a tick runs whole: there is no
    // frame to spread a tick over, in pieces or not.
    begun(&mut session);
    let long = frame * 4;
    let done = session.advance_within(long, &mut || true).unwrap();
    assert!(done >= 2, "the one under way, and the one due: {done}");
    assert_eq!(session.world().tick(), 3 + u64::from(done));
    // Several due at once, as after a stall, are run whole too: as many
    // as the frame has time for, one at least, the rest forgotten.
    let before = session.world().tick();
    let done = session.advance_within(long * 3, &mut || true).unwrap();
    assert!(done >= 3, "{done}");
    assert_eq!(session.world().tick(), before + u64::from(done));
    assert_eq!(session.advance_within(long * 9, &mut none).unwrap(), 1);
    assert_eq!(session.advance_within(frame, &mut none).unwrap(), 0);
    let mut two = {
        let mut left = 1;
        move || std::mem::replace(&mut left, 0) > 0
    };
    assert_eq!(session.advance_within(long * 9, &mut two).unwrap(), 2);
    // The same world as one played whole.
    let ticks = session.world().tick();
    let other = tempfile::tempdir().unwrap();
    let mut whole = self::session(other.path());
    whole.run(ticks).unwrap();
    assert_eq!(session.world(), whole.world());
}

#[test]
fn runs_at_the_composition_rate_and_speed() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    assert_eq!(session.manifest().appearance.as_deref(), Some(APPEARANCE));
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 30);
    assert_eq!(session.status(), "rings · tick 30 · 1x");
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
    assert_eq!(session.blend(), 0.0, "paused, as it was (D-630)");
    assert_eq!(session.act(Action::Step).unwrap(), "stepped to tick 1");
    assert!(session.status().ends_with("paused"));
    assert_eq!(session.act(Action::TogglePause).unwrap(), "running");
}

#[test]
fn a_time_is_skipped_as_fast_as_can_be_and_stopped_at_will() {
    // D-566: sixty ticks a second of play; a minute of it is 3,600.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    let frame = Duration::from_millis(16);
    assert_eq!(session.skipping(), None);
    // The engine ahead, as while the channel is on: from what is shown.
    session.foresee(50);
    session.run(3).unwrap();
    session.act(Action::TogglePause).unwrap();
    assert_eq!(session.act(Action::Skip(1)).unwrap(), "skipping 1 minutes");
    assert!(!session.paused() && session.skipping() == Some((0.0, 60)));
    session.foresee(50);
    assert!(session.ahead().is_none());
    // A frame does as much as it has time for, one tick at least.
    assert_eq!(session.advance_within(frame, &mut || false).unwrap(), 1);
    assert!(session.advance(frame).unwrap() >= 1);
    // Stopped wherever it is, it goes on from there at its own pace.
    assert_eq!(
        session.act(Action::TogglePause).unwrap(),
        "stopped skipping"
    );
    let at = session.world().tick();
    assert!(session.skipping().is_none() && !session.paused());
    session.advance(frame).unwrap();
    assert!(session.world().tick() <= at + 1);
    // Asked again while it skips, it skips as much more.
    let from = session.world().tick();
    session.act(Action::Skip(1)).unwrap();
    assert_eq!(session.act(Action::Skip(1)).unwrap(), "skipping 2 minutes");
    let mut frames = 0;
    while session.skipping().is_some() {
        session.advance_within(frame, &mut || true).unwrap();
        frames += 1;
        assert!(frames < 100);
    }
    assert_eq!(session.world().tick(), from + 7200);
    assert!(!session.paused());
    // Elsewhere, the same.
    let _state = elsewhere(&mut session, "this");
    session.advance_within(frame, &mut || true).unwrap();
    session.act(Action::Skip(1)).unwrap();
    let from = session.world().tick();
    for _ in 0..6000 {
        session.advance_within(frame, &mut || true).unwrap();
        if session.skipping().is_none() {
            break;
        }
    }
    assert!(session.runs_away() && session.world().tick() >= from + 3600);
}

#[test]
fn halts_once_at_the_tick_asked_then_plays_on() {
    // D-378: a recorded scene pauses where its test stopped, even within
    // one frame's ticks; toggled on, it plays past it.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    session.halt_at(Some(10));
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 10);
    assert!(session.paused());
    assert!(session.status().contains("tick 10"));
    assert_eq!(session.blend(), 1.0, "stopped by itself, it is as it is");
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 0);
    assert_eq!(session.act(Action::TogglePause).unwrap(), "running");
    assert_eq!(session.advance(Duration::from_millis(500)).unwrap(), 30);
    assert!(!session.paused());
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
    let error = Session::new(failing, RINGS, &FsData, Box::new(built_in()), storage()).err();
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
        RINGS,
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
        left: 1,
    };
    let storage = Box::new(FsStorage::new(&missing));
    let mut session = Session::new(loader, RINGS, &FsData, Box::new(host), storage).unwrap();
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
    // Absolute, not canonical: Windows' canonical `\\?\` paths take no `/`,
    // which the composition's own paths are joined with.
    let game = std::path::absolute("../../packages/fixture").unwrap();
    let composition = std::fs::read_to_string(game.join("compositions/rings.ron"))
        .unwrap()
        // Backslashes escaped, as a RON string needs a Windows path's.
        .replace(
            "../data",
            &game.join("data").to_string_lossy().replace('\\', "\\\\"),
        )
        .replace(
            "(name: \"blink\", run_on: Cpu",
            "(name: \"blink\", run_on: Gpu",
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
        ..Framing::default()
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
    let game = "../../packages/fixture";
    let read = |p: &str| std::fs::read(format!("{game}/{p}")).unwrap();
    let base = MemoryData::new();
    let appearance = "game/data/appearance.ron";
    let cases = [
        base.clone().with(appearance, vec![0xff]),
        base.clone().with(appearance, "("),
        base.clone().with(appearance, read("data/appearance.ron")),
        base.clone()
            .with(appearance, read("data/appearance.ron"))
            .with("game/data/tilesets/lamps.ron", "("),
        base.clone()
            .with(appearance, read("data/appearance.ron"))
            .with(
                "game/data/tilesets/lamps.ron",
                read("data/tilesets/lamps.ron"),
            ),
        base.with(appearance, read("data/appearance.ron"))
            .with(
                "game/data/tilesets/lamps.ron",
                read("data/tilesets/lamps.ron"),
            )
            .with("game/data/tilesets/lamps.png", "junk"),
    ];
    for data in cases {
        assert!(load_assets(Some(appearance), &data).is_err());
    }
    let whole = MemoryData::new()
        .with("a/data/appearance.ron", read("data/appearance.ron"))
        .with("a/data/tilesets/lamps.ron", read("data/tilesets/lamps.ron"))
        .with("a/data/tilesets/lamps.png", read("data/tilesets/lamps.png"));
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
    // With no boards nor places in its appearance, a view reads no board
    // and frames nothing (D-402).
    assert!(view.board_lines(session.world(), "r").is_empty());
    view.frame_on(session.world(), &[], 2, (64, 48));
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
        "",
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
    let (mut view, device) = view(session.world());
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
    // Half an hour on, and an hour more, a bar over the world; and stopped
    // (D-566).
    press(&mut controls, &mut view, KeyName::Char("3".into()));
    press(&mut controls, &mut view, KeyName::Char("6".into()));
    assert_eq!(controls.message, "skipping 90 minutes");
    let shown = |view: &mut View, controls: &Controls| {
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
        let seen = target.create_view(&Default::default());
        view.draw(controls.session.world(), &seen, (64, 48), 1.0, "");
    };
    view.foresee(&mut controls.session);
    shown(&mut view, &controls);
    press(&mut controls, &mut view, KeyName::Space);
    assert_eq!(controls.message, "stopped skipping");
    press(&mut controls, &mut view, KeyName::Space);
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
    // Up is the fixture's own key, so not this one's.
    for key in [KeyName::Left, KeyName::Right] {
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
    let session = session(dir.path());
    assert_eq!(session.input_kind("ArrowUp"), Some(0));
    assert_eq!(session.input_kind("F1"), None);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut view = View::new(device, queue, format, &assets, session.world(), (64, 48)).unwrap();
    let mut controls = Controls::new(session);
    let screen = (64, 48);
    let camera = view.camera;
    assert!(controls.handle(Input::Key(KeyName::F5), &mut view, screen));
    // Up raises the tallies instead of panning; its release goes to the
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
    let world = controls.session.world();
    let tally = world.set(world.component_id("Tally").unwrap()).unwrap();
    assert!(tally.values().iter().all(|count| *count >= 100), "pressed");
    assert!(controls.handle(Input::Key(KeyName::F10), &mut view, screen));
    assert_eq!(controls.message, "replayed 13 ticks: same state");
}

#[test]
fn what_is_to_be_kept_goes_where_the_saves_go_and_a_pointer_gone_is_over_nothing() {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut session = session(one.path());
    assert_eq!(session.kept("a"), None);
    session.keep("a", "this").unwrap();
    assert_eq!(session.kept("a").as_deref(), Some("this"));
    session.store_in(Box::new(FsStorage::new(two.path())));
    assert_eq!(session.kept("a"), None);
    // D-628.
    let _gpu = gpu();
    let (mut view, _) = view(session.world());
    let mut controls = Controls::new(session);
    controls.handle(Input::Hover((9.0, 9.0)), &mut view, (64, 48));
    assert_eq!(view.ui.hover(), Some((9.0, 9.0)));
    controls.handle(Input::Leave, &mut view, (64, 48));
    assert_eq!(view.ui.hover(), None);
}

#[test]
fn a_press_let_go_in_place_clicks_and_one_moved_far_drags() {
    let mut pointer = Pointer::default();
    assert_eq!(
        pointer.moved((10.0, 10.0)),
        Some(Input::Hover((10.0, 10.0))),
        "not held, it hovers"
    );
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
    let session = session_of(&Camp, colony, dir.path(), host);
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
    // The colony claims no keys: up and down pan the view, and back.
    let before = view.camera;
    for key in [KeyName::Up, KeyName::Down] {
        assert!(controls.handle(Input::Key(key), &mut view, screen));
    }
    assert_eq!(view.camera, before);
    // The middle of a tile on screen.
    let pixel = |view: &View, (x, y): (f32, f32)| {
        let camera = view.camera;
        (
            (x + 0.5 - camera.center.0) * camera.zoom + screen.0 as f32 / 2.0,
            (y + 0.5 - camera.center.1) * camera.zoom + screen.1 as f32 / 2.0,
        )
    };
    // Rock picks nothing; the first dwarf, at (18, 15), in the middle of
    // the map (D-455), is Dorna.
    assert!(controls.handle(Input::Click(pixel(&view, (1.0, 1.0))), &mut view, screen));
    assert_eq!(view.picked(), None);
    assert!(controls.handle(Input::Click(pixel(&view, (18.0, 15.0))), &mut view, screen));
    let picked = view.picked().unwrap();
    let inspect = assets.appearance.inspect.as_ref().unwrap();
    let lines: Vec<String> = sheet(controls.session.world(), inspect, picked, None)
        .unwrap()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert_eq!(lines[0], "Dorna");
    for line in [
        "Task: mining rock",
        "Age: 27 years",
        "Chose: nothing 0",
        "Habit: resting",
    ] {
        assert!(lines.contains(&line.to_string()), "{line:?} in {lines:?}");
    }
    // Needs as bars, and a row that names nothing left out (D-291).
    assert!(!lines.contains(&"With:".to_string()), "{lines:?}");
    let food = sheet(controls.session.world(), inspect, picked, Some("Now"))
        .unwrap()
        .into_iter()
        .find(|line| line.text == "Food");
    assert_eq!(food.and_then(|line| line.gauge), Some((933, String::new())));
    // Why it does what it does (D-117): nothing thought yet.
    assert!(
        lines.contains(&"Over: nothing 0, nothing 0".to_string()),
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
        "",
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
        "",
    );
    // The site its founders marked for their drafting table, at (21,
    // 19), where the colony starts with no workshop (D-415). (A workshop
    // picked from any of its tiles, D-292, is the sheet's own test now.)
    assert!(controls.handle(Input::Click(pixel(&view, (21.0, 19.0))), &mut view, screen));
    let site = view.picked().unwrap();
    let lines = sheet(controls.session.world(), inspect, site, None).unwrap();
    assert_eq!(lines[0].text, "a workshop's site");
    view.draw(
        controls.session.world(),
        &target.create_view(&Default::default()),
        screen,
        1.0,
        "",
    );
    // Escape puts the sheet away, and then quits.
    assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
    assert_eq!(view.picked(), None);
    view.draw(
        controls.session.world(),
        &target.create_view(&Default::default()),
        screen,
        1.0,
        "",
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
                // The engine's pace shown, and in time hidden (D-427).
                41 if frame < 300 => inputs.push(Input::Key(KeyName::F3)),
                _ => {}
            }
            view.pace(controls.session.pace());
            // Every so often, straight onto a dwarf, where it is drawn: its
            // Position, which a click picks by, a tick behind its walking.
            if frame % 100 == 45 {
                let world = controls.session.world();
                let dwarf = world
                    .set(world.component_id("Mind").unwrap())
                    .unwrap()
                    .slots()[0];
                let positions = world.set(world.component_id("Position").unwrap()).unwrap();
                let index = positions
                    .slots()
                    .iter()
                    .position(|&slot| slot == dwarf)
                    .unwrap();
                let words = positions.words() as usize;
                let position = &positions.values()[index * words..][..words];
                // Where it was drawn, through the camera as shown (D-427).
                let camera = view.shown();
                let drawn = view
                    .drawn(world.entities().entity_at(dwarf).unwrap())
                    .unwrap_or((position[0] as i32 as f32, position[1] as i32 as f32));
                let tile = (drawn.0 + 0.5, drawn.1 + 0.5);
                let pixel = (
                    (tile.0 - camera.center.0) * camera.zoom + size.0 / 2.0,
                    (tile.1 - camera.center.1) * camera.zoom + size.1 / 2.0,
                );
                // Over it first, where it stands with what it holds: a
                // glance at more than one thing.
                inputs.extend(pointer.moved(pixel));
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
                "",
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
            // Put away, if the sweep's clicks on the open ground have not:
            // with nothing open it would quit.
            if frame % 100 == 90 && view.picked().is_some() {
                assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
                assert_eq!(view.picked(), None);
            }
        }
        // What the level is laid out for, each area its colour, with their
        // key (D-501).
        assert!(view.toggle("z"));
        view.draw(
            controls.session.world(),
            &target.create_view(&Default::default()),
            screen,
            controls.session.blend(),
            "",
        );
        // At the colony's fifteen ticks a second (D-155, D-290): 6.4 s of
        // frames, some 96 ticks.
        assert!(controls.session.world().tick() > 80, "time passed");
        assert!(sheets > 0, "a sheet was opened on {screen:?}");
    }
}

#[test]
fn a_played_back_scene_reads_its_dwarves_board_and_frames_them() {
    // A scene played back in the web app is told from its Dwarves board,
    // and framed round its dwarves (D-402).
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let session = session_of(&Camp, colony, dir.path(), host);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let screen = (1200, 800);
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
    let lines = view.board_lines(session.world(), "r");
    let dwarves: Vec<_> = lines.iter().filter_map(|line| line.link).collect();
    assert_eq!(dwarves.len(), 5, "{lines:?}");
    assert!(
        view.board_lines(session.world(), "q").is_empty(),
        "no board"
    );
    assert!(
        view.board_lines(session.world(), "h").is_empty(),
        "help is no board"
    );
    // A map over the ground shows on its key, and hides on it again
    // (D-420); a key that opens nothing, nothing.
    assert!(view.toggle("t"));
    assert_eq!(view.ui.heat, Some(0));
    assert!(view.toggle("t"));
    assert_eq!(view.ui.heat, None);
    assert!(!view.toggle("q"));
    // The bar's figures over time likewise; the colony's whole boards.
    assert!(view.toggle("g"));
    assert!(view.ui.graphs);
    assert!(view.toggle("g"));
    assert!(!view.ui.graphs);
    assert!(
        !view.board_lines(session.world(), "n").is_empty(),
        "the inventory"
    );
    // Framed round them, it shows them closer than the whole cave.
    let whole = view.camera;
    view.frame_on(session.world(), &dwarves, 2, screen);
    assert!(
        view.camera.zoom > whole.zoom,
        "{:?} from {whole:?}",
        view.camera
    );
    // With nothing to frame, the camera stays.
    let framed = view.camera;
    view.frame_on(session.world(), &[], 2, screen);
    assert_eq!(view.camera, framed);
    // What a watch said over a dwarf is drawn over it (D-403); over what
    // is nowhere, not at all.
    view.say(vec![
        (dwarves[0], "Going to fetch a pick".into()),
        (antwika_domain::entity::Entity::NONE, "Nowhere".into()),
    ]);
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
        session.world(),
        &target.create_view(&Default::default()),
        (64, 48),
        session.blend(),
        "",
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn a_player_explores_the_colony_from_thing_to_thing() {
    // The colony a minute on (D-146).
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let session = session_of(&Packed, colony, dir.path(), host);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let screen = (1200, 800);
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
    let draw = |view: &mut View, controls: &Controls| {
        view.draw(
            controls.session.world(),
            &target.create_view(&Default::default()),
            screen,
            1.0,
            "colony",
        );
    };
    let pixel = |view: &View, (x, y): (f32, f32)| {
        let camera = view.camera;
        (
            (x + 0.5 - camera.center.0) * camera.zoom + screen.0 as f32 / 2.0,
            (y + 0.5 - camera.center.1) * camera.zoom + screen.1 as f32 / 2.0,
        )
    };
    // A row of a panel, by its place among all its rows.
    let row = |laid: &antwika_gui::Laid, at: usize| {
        (laid.body.x + 2.0, laid.body.y + laid.row * at as f32 + 2.0)
    };
    let key = |controls: &mut Controls, view: &mut View, name: &str| {
        controls.handle(Input::Key(KeyName::Char(name.into())), view, screen)
    };
    let inspect = assets.appearance.inspect.clone().unwrap();
    let world = |controls: &Controls| controls.session.world().clone();
    // Dorna, and on its tile, the things it carries, one click after another.
    let dorna_at = pixel(&view, (18.0, 15.0));
    // A glance first tells there is more there than Dorna.
    controls.handle(Input::Hover(dorna_at), &mut view, screen);
    draw(&mut view, &controls);
    controls.handle(Input::Click(dorna_at), &mut view, screen);
    let dorna = view.picked().unwrap();
    controls.handle(Input::Click(dorna_at), &mut view, screen);
    let carried = view.picked().unwrap();
    assert_ne!(carried, dorna);
    let lines: Vec<String> = sheet(&world(&controls), &inspect, carried, None)
        .unwrap()
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert!(lines.contains(&"Where".to_string()), "{lines:?}");
    assert!(
        lines.iter().any(|line| line.starts_with("worn by")),
        "{lines:?}"
    );
    // Back to Dorna, by its link and by the key.
    draw(&mut view, &controls);
    let laid = view.panel().unwrap().clone();
    let back = laid.links.iter().position(Option::is_some).unwrap();
    assert_eq!(laid.links[back], Some(0), "the way back first");
    controls.handle(Input::Click(row(&laid, back)), &mut view, screen);
    assert_eq!(view.picked(), Some(dorna));
    controls.handle(Input::Click(dorna_at), &mut view, screen);
    key(&mut controls, &mut view, "b");
    assert_eq!(view.picked(), Some(dorna));
    // Its sheet: its body, its family and what it carries, which leads on.
    let lines = sheet(&world(&controls), &inspect, dorna, None).unwrap();
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    // Sections that list nothing, a newcomer's family, are left out
    // (D-291).
    for heading in ["Body", "Needs", "Carrying"] {
        assert!(texts.contains(&heading), "{texts:?}");
    }
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("  neck: 50/50 hp")),
        "{texts:?}"
    );
    assert!(!texts.contains(&"Family"), "{texts:?}");
    // Its tabs: a click on one shows it (D-291).
    draw(&mut view, &controls);
    let laid = view.panel().unwrap().clone();
    let &(on, first, _, _) = laid.tabs.iter().find(|tab| tab.3 == 2).unwrap();
    let tab = (
        laid.body.x + laid.cell * (first as f32 + 1.5),
        laid.body.y + laid.row * on as f32 + 2.0,
    );
    controls.handle(Input::Click(tab), &mut view, screen);
    draw(&mut view, &controls);
    let laid = view.panel().unwrap().clone();
    let purse_row = laid.links.iter().position(Option::is_some).unwrap();
    // Over a name, what it names is shown on the map before a click.
    controls.handle(Input::Hover(row(&laid, purse_row)), &mut view, screen);
    draw(&mut view, &controls);
    controls.handle(Input::Click(row(&laid, purse_row)), &mut view, screen);
    assert_ne!(view.picked(), Some(dorna), "a link leads to what it names");
    key(&mut controls, &mut view, "b");
    // Followed, the camera goes where it is, on its level.
    controls.handle(Input::Key(KeyName::Char(">".into())), &mut view, screen);
    key(&mut controls, &mut view, "f");
    controls.handle(
        Input::Drag {
            by: (300.0, 300.0),
            at: (20.0, 400.0),
        },
        &mut view,
        screen,
    );
    draw(&mut view, &controls);
    // Dragged while following, the view looks so far off what it follows
    // (D-466), and goes on following it from there.
    let aside = 300.0 / view.camera.zoom;
    let off = (18.5 - aside, 15.5 - aside);
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
    assert!(near(view.camera.center, off), "{:?}", view.camera.center);
    assert_eq!(view.level(), 0);
    draw(&mut view, &controls);
    assert!(near(view.camera.center, off), "still so far off it");
    // Let go and followed again, it is looked at in the middle.
    key(&mut controls, &mut view, "f");
    key(&mut controls, &mut view, "f");
    draw(&mut view, &controls);
    assert_eq!((view.camera.center, view.level()), ((18.5, 15.5), 0));
    key(&mut controls, &mut view, "f");
    // A minute on, the boards: the dwarves, which lead to each, the
    // events, the relations and help; each closes again.
    controls.session.run(3600).unwrap();
    // What it has thought by then, in its own words, the latest first
    // (D-527).
    let thoughts = sheet(&world(&controls), &inspect, dorna, Some("Thoughts")).unwrap();
    let thoughts: Vec<&str> = thoughts.iter().map(|line| line.text.as_str()).collect();
    assert!(thoughts.contains(&"Thoughts"), "{thoughts:?}");
    // What it thinks of having, by its name.
    assert!(!thoughts.concat().contains('#'), "{thoughts:?}");
    let said = |line: &&str| line.contains("  ") && line.trim().len() > 6;
    assert!(
        thoughts.iter().filter(|line| said(line)).count() >= 4,
        "{thoughts:?}"
    );
    assert!(key(&mut controls, &mut view, "r"));
    draw(&mut view, &controls);
    let roster = view.board().unwrap().clone();
    // Five by then, and a sixth if a newcomer has come: when one comes
    // follows how the colony's first minute goes, which each change to
    // the dwarves' habits moves (D-276, D-277).
    assert!(
        roster.links.iter().flatten().count() >= 5,
        "five dwarves or more"
    );
    controls.handle(Input::Click(row(&roster, 1)), &mut view, screen);
    let brakk = view.picked().unwrap();
    assert_ne!(brakk, dorna);
    draw(&mut view, &controls);
    controls.handle(
        Input::Wheel {
            lines: -1.0,
            at: row(&roster, 0),
        },
        &mut view,
        screen,
    );
    for board in ["e", "w", "h"] {
        assert!(key(&mut controls, &mut view, board));
        draw(&mut view, &controls);
        assert!(view.board().is_some(), "{board}");
    }
    // ? is help too: open, it closes it, and opens it again.
    key(&mut controls, &mut view, "?");
    draw(&mut view, &controls);
    assert!(view.board().is_none());
    key(&mut controls, &mut view, "?");
    draw(&mut view, &controls);
    let help = view.board().unwrap().clone();
    controls.handle(
        Input::Click((help.close.x + 2.0, help.close.y + 2.0)),
        &mut view,
        screen,
    );
    draw(&mut view, &controls);
    assert!(view.board().is_none(), "closed");
    assert!(
        key(&mut controls, &mut view, "q"),
        "a key that opens nothing does nothing"
    );
    // A glance at what is under the pointer, none over a panel.
    controls.handle(Input::Hover(dorna_at), &mut view, screen);
    draw(&mut view, &controls);
    let over = view
        .panel()
        .map(|laid| (laid.body.x + 2.0, laid.body.y + 2.0))
        .unwrap();
    controls.handle(Input::Hover(over), &mut view, screen);
    draw(&mut view, &controls);
    // What the bar counts.
    let counts = status(&world(&controls), &inspect);
    assert!(counts.contains(&"dwarves 5".to_string()), "{counts:?}");
    assert!(
        counts.iter().any(|count| count.starts_with("coins ")),
        "{counts:?}"
    );
    // Escape closes the board, then the sheet, then quits.
    key(&mut controls, &mut view, "r");
    assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
    draw(&mut view, &controls);
    assert!(view.board().is_none());
    assert!(controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
    assert_eq!(view.picked(), None);
    assert!(!controls.handle(Input::Key(KeyName::Escape), &mut view, screen));
    // A screenshot shows what it is asked to: a sheet, a board, a glance.
    let framing = Framing {
        size: (320, 200),
        pick: Some((18, 15)),
        open: Some("e".into()),
        hover: Some((160.0, 100.0)),
        ..Framing::default()
    };
    let image = screenshot(&assets, controls.session.world(), &framing).unwrap();
    assert_eq!((image.width, image.height), (320, 200));
    // What a crafter makes, under what it carries (D-442): every dwarf
    // set to make the first recipe, a sheet picked.
    let mut crafting = controls.session.world().clone();
    let id = |name: &str| crafting.component_id(name).unwrap();
    let (mind, recipe, walker) = (id("Mind"), id("Recipe"), id("Walker"));
    let schemas = crafting.schemas().to_vec();
    let field = |component: u32, name: &str| {
        usize::try_from(schemas[component as usize].field(name).unwrap().0).unwrap()
    };
    let (task, make, number) = (
        field(mind, "task"),
        field(mind, "make"),
        field(recipe, "number"),
    );
    let words = schemas[mind as usize].words() as usize;
    let first = crafting.set(recipe).unwrap().values()[number];
    for value in crafting.sets_mut()[mind as usize]
        .values_mut()
        .chunks_mut(words)
    {
        value[task] = 6;
        value[make] = first;
    }
    // Not what it shows of the same dwarf at something else.
    let mut idle = crafting.clone();
    for value in idle.sets_mut()[mind as usize]
        .values_mut()
        .chunks_mut(words)
    {
        value[task] = 0;
    }
    // Where a dwarf stands, to pick it, on its own level; of them all, as
    // other things may lie where one does, and be picked before it. With
    // the pointer on the screen, over what it makes or not (D-466).
    let dwarves = crafting.set(mind).unwrap().slots().to_vec();
    let told = dwarves.iter().filter(|&&dwarf| {
        let stands = crafting.set(walker).unwrap().get(dwarf).unwrap();
        let at = |axis: &str| stands[field(walker, axis)].cast_signed();
        let picking = Framing {
            size: (320, 200),
            pick: Some((at("x"), at("y"))),
            level: at("z"),
            hover: Some((160.0, 100.0)),
            ..Framing::default()
        };
        let image = screenshot(&assets, &crafting, &picking).unwrap();
        assert_eq!((image.width, image.height), (320, 200));
        image != screenshot(&assets, &idle, &picking).unwrap()
    });
    assert!(told.count() > 0, "what is made is told of");
    let dwarf = dwarves[0];
    let unopened = Framing {
        size: (320, 200),
        open: Some("nothing".into()),
        ..Framing::default()
    };
    screenshot(&assets, controls.session.world(), &unopened).unwrap();
    // A deal shown (D-467): every dwarf dealing for a thing the first
    // carries, each is tied to it by dots, and the screenshot is another.
    let mut dealing = controls.session.world().clone();
    let attached = dealing.component_id("Attached").unwrap();
    let to = usize::try_from(schemas[attached as usize].field("to").unwrap().0).unwrap();
    let hangs = schemas[attached as usize].words() as usize;
    let links = dealing.set(attached).unwrap();
    let carried = links
        .slots()
        .iter()
        .zip(links.values().chunks(hangs))
        .find(|(_, link)| link[to] == dwarf)
        .and_then(|(&slot, _)| dealing.entities().entity_at(slot))
        .unwrap();
    let aid = usize::try_from(schemas[mind as usize].field("aid").unwrap().0).unwrap();
    for value in dealing.sets_mut()[mind as usize]
        .values_mut()
        .chunks_mut(words)
    {
        value[task] = 15;
        value[aid..aid + 2].copy_from_slice(&carried.to_words());
    }
    let plain = Framing {
        size: (320, 200),
        ..Framing::default()
    };
    let tied = screenshot(&assets, &dealing, &plain).unwrap();
    let untied = screenshot(&assets, controls.session.world(), &plain).unwrap();
    assert!(tied.rgba != untied.rgba, "the ties drawn");
    view.draw(
        &dealing,
        &target.create_view(&Default::default()),
        screen,
        1.0,
        "colony",
    );
    // A map over the ground, and the figures over time (D-420).
    for key in ["t", "g"] {
        let shown = Framing {
            size: (320, 200),
            open: Some(key.into()),
            ..Framing::default()
        };
        screenshot(&assets, controls.session.world(), &shown).unwrap();
    }
    // The surface as dark as below (D-427): lit only by the dwarves'
    // lamps, burning, in a screenshot and in a frame drawn.
    let mut lit = assets.clone();
    if let Some(lighting) = lit
        .appearance
        .inspect
        .as_mut()
        .and_then(|inspect| inspect.lighting.as_mut())
    {
        lighting.below = -1;
    }
    let dark = Framing {
        size: (320, 200),
        ..Framing::default()
    };
    screenshot(&lit, controls.session.world(), &dark).unwrap();
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let mut view = View::new(
        device.clone(),
        queue,
        format,
        &lit,
        controls.session.world(),
        screen,
    )
    .unwrap();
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
        "colony",
    );
    let lights = antwika_shell::lights(
        controls.session.world(),
        lit.appearance.inspect.as_ref().unwrap(),
        &lit.appearance.position,
        0,
    );
    // Those of the five that are up there: some have gone below by now.
    assert!((1..=5).contains(&lights.len()), "a lamp a dwarf");
}

#[test]
fn a_dwarf_looked_at_shows_the_rock_it_digs_and_whom_it_heads_for() {
    // The colony's first minutes, each dwarf looked at in turn: one at a
    // rock has its digging shown (D-477), and one that heads for a thing
    // that lies there is pointed at where that is drawn (D-466).
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let mut session = session_at(colony, dir.path(), host);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let screen = (800, 600);
    let (device, queue) = antwika_render_wgpu::headless().unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let world = session.world();
    let mut view = View::new(device.clone(), queue, format, &assets, world, screen).unwrap();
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
    let (mut digs, mut heads) = (false, false);
    for _ in 0..200 {
        session.run(20).unwrap();
        let world = session.world();
        let set = |name: &str| world.set(world.component_id(name).unwrap()).unwrap();
        let minds: Vec<u32> = set("Mind").slots().to_vec();
        for slot in minds {
            view.ui.go(world.entities().entity_at(slot).unwrap());
            view.draw(
                world,
                &target.create_view(&Default::default()),
                screen,
                1.0,
                "colony",
            );
            digs |= set("Toil").get(slot).is_some_and(|toil| toil[7] > 0);
            heads |= view.ui.aimed_at.is_some();
        }
        if digs && heads {
            break;
        }
    }
    assert!(digs && heads, "digs {digs}, heads {heads}");
}

#[test]
fn a_watch_fires_as_what_it_watches_for_appears_says_it_and_holds_the_world() {
    // The colony watched for a note in its chronicle, a dwarf's thing
    // happening: none at the start counts; at the first new one, said over
    // it for two seconds, the world held still for one (D-403). Watches for
    // a component or a field there is not never fire.
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let mut session = session_at(colony, dir.path(), host);
    let watches: Vec<antwika_shell::Watch> = ron::from_str(
        r#"[
            (when: Appears(component: "Note"), then: [Say(text: "Something happened", seconds: 2.0), Pause(seconds: 1.0)]),
            (when: Appears(component: "Nothing"), then: [Pause(seconds: 60.0)]),
            (when: Appears(component: "Note", is: [("nowhere", 1)]), then: [Pause(seconds: 60.0)], every: true),
        ]"#,
    )
    .unwrap();
    session.watch(watches);
    let frame = Duration::from_millis(200);
    let mut frames = 0;
    while session.sayings().is_empty() {
        session.advance(frame).unwrap();
        frames += 1;
        assert!(frames < 2000, "no note in {} ticks", session.world().tick());
    }
    let said = session.sayings();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].1, "Something happened");
    // Paused, it stays over whom it is said of (D-630).
    session.act(Action::TogglePause).unwrap();
    assert_eq!(session.advance(Duration::from_secs(9)).unwrap(), 0);
    assert_eq!(session.sayings().len(), 1);
    session.act(Action::TogglePause).unwrap();
    // Held: no tick runs for its second, then the world goes on.
    let held = session.world().tick();
    assert_eq!(session.advance(Duration::from_millis(600)).unwrap(), 0);
    assert_eq!(session.advance(Duration::from_millis(600)).unwrap(), 0);
    assert!(session.advance(frame).unwrap() > 0);
    assert!(session.world().tick() > held);
    // What was said fades after its two seconds; the watch fired once.
    session.advance(Duration::from_secs(2)).unwrap();
    for _ in 0..50 {
        session.advance(frame).unwrap();
    }
    assert!(session.sayings().is_empty());
}

#[test]
fn a_watch_follows_a_field_to_the_entity_it_names_and_fires_at_each() {
    // A dwarf's mind come to aim at a thing, a stack, through its `aid`:
    // the watch follows the field to what it names (D-403), and, watching
    // every one, fires at each dwarf in turn. Following a field there is
    // not, or to a component nothing has, never fires. What is said of a
    // dwarf aiming at a thing lasts as long as it does.
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    // Fifty, for two to aim at a thing before long: five that come with
    // nothing (D-516) seldom do.
    let mut session = session_of(&Fifty, colony, dir.path(), host);
    let watches: Vec<antwika_shell::Watch> = ron::from_str(
        r#"[
            (when: Appears(component: "Mind", also: [("Mood", [])], via: [("Mind", "aid", [("Stack", []), ("Attached", [])])]), then: [Say(text: "Aiming at a thing", seconds: 0.1, lasting: true)], every: true),
            (when: Appears(component: "Mind", via: [("Mind", "aid", [])]), then: [Say(text: "Aiming at anything", seconds: 30.0)]),
            (when: Appears(component: "Mind", is: [("working", 1)]), then: [Say(text: "At work", seconds: 30.0)]),
            (when: Appears(component: "Mind", via: [("Mind", "nowhere", [])]), then: [Pause(seconds: 60.0)]),
            (when: Appears(component: "Mind", via: [("Mind", "aid", [("Nothing", [])])]), then: [Pause(seconds: 60.0)]),
            (when: Appears(component: "Mind", via: [("Nothing", "aid", [])]), then: [Pause(seconds: 60.0)]),
        ]"#,
    )
    .unwrap();
    session.watch(watches);
    let mut frames = 0;
    let aiming = |session: &Session| {
        session
            .sayings()
            .into_iter()
            .filter(|(_, text)| text == "Aiming at a thing")
            .map(|(entity, _)| entity)
            .collect::<std::collections::BTreeSet<_>>()
    };
    // Said for a tenth of a second, but lasting while the dwarf aims at
    // it: some still said two tenths on.
    let mut lasted = false;
    // Said once, for half a minute, at the first aim of all.
    let mut anything = false;
    let mut each = std::collections::BTreeSet::new();
    while each.len() < 2 || !lasted {
        let before = aiming(&session);
        assert!(!session.paused(), "held by a watch that cannot fire");
        session.advance(Duration::from_millis(200)).unwrap();
        lasted |= before.intersection(&aiming(&session)).next().is_some();
        each.extend(aiming(&session));
        let mut said = session.sayings().into_iter();
        anything |= said.any(|(_, text)| text == "Aiming at anything");
        frames += 1;
        assert!(frames < 2000, "{:?}", session.sayings());
    }
    assert!(anything);
    while !session.sayings().iter().any(|(_, text)| text == "At work") {
        session.advance(Duration::from_millis(200)).unwrap();
        frames += 1;
        assert!(frames < 4000, "{:?}", session.sayings());
    }
}

/// An engine somewhere else, as a session has it: a keeper that does what
/// it was sent only once `works`, and is gone once `gone`.
struct Elsewhere {
    keeper: antwika_runtime::distant::Keeper,
    asked: Vec<Vec<u8>>,
    told: std::collections::VecDeque<Vec<u8>>,
    state: std::rc::Rc<std::cell::Cell<(bool, bool)>>,
}

impl antwika_runtime::distant::Distant for Elsewhere {
    fn send(&mut self, ask: Vec<u8>) {
        self.asked.push(ask);
    }

    fn told(&mut self) -> Result<Option<Vec<u8>>, String> {
        let (works, gone) = self.state.get();
        if gone {
            return Err("gone".into());
        }
        if works {
            for ask in self.asked.drain(..) {
                self.told.extend(self.keeper.hear(&ask));
            }
        }
        Ok(self.told.pop_front())
    }
}

/// A clock by which a tick, asked before and after, takes two
/// milliseconds.
fn ticking() -> Duration {
    static MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    Duration::from_millis(MS.fetch_add(2, std::sync::atomic::Ordering::Relaxed))
}

/// An engine somewhere else, with nothing to tell yet.
fn apart(state: std::rc::Rc<std::cell::Cell<(bool, bool)>>) -> Elsewhere {
    let runtime = loader()().unwrap();
    let host = Box::new(built_in());
    Elsewhere {
        keeper: antwika_runtime::distant::Keeper::new(runtime, host, ticking),
        asked: Vec::new(),
        told: std::collections::VecDeque::new(),
        state,
    }
}

/// Has `session`'s engine run elsewhere, ready there built from `build`:
/// whether it works, and whether it is gone.
fn elsewhere(session: &mut Session, build: &str) -> std::rc::Rc<std::cell::Cell<(bool, bool)>> {
    let state = std::rc::Rc::new(std::cell::Cell::new((true, false)));
    let build = build.into();
    let ready = antwika_runtime::distant::Told::Ready { build };
    let mut there = apart(state.clone());
    there.told.push_back(ready.encode());
    session.run_at(Box::new(there), "this");
    state
}

#[test]
fn an_engine_elsewhere_plays_the_same_world_and_the_one_here_goes_on_when_it_is_gone() {
    // D-480: sixty ticks a second, drawn two frames to a tick.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    let frame = Duration::from_micros(8_334);
    let mut spare = || true;
    session.advance_within(frame * 2, &mut spare).unwrap();
    assert_eq!(session.world().tick(), 1, "here at first");
    session.input(0, true);
    let state = elsewhere(&mut session, "this");
    assert!(!session.runs_away());
    for _ in 0..300 {
        session.advance_within(frame, &mut spare).unwrap();
    }
    assert!(session.runs_away());
    let ran = session.world().tick();
    assert!((148..=151).contains(&ran), "{ran} of a hundred and fifty");
    let pace = session.pace().last().unwrap();
    assert!(!pace.systems.is_empty(), "timed there: {pace:?}");
    // Slow to answer, two ticks are asked of it and no more; input is for
    // the tick after them.
    state.set((false, false));
    let before = session.world().tick();
    for _ in 0..20 {
        assert_eq!(session.advance_within(frame, &mut spare).unwrap(), 0);
    }
    session.input(0, false);
    // Saved with them on their way, the save is of the state shown.
    let saved = session.act(Action::Save).unwrap();
    assert!(saved.starts_with(&format!("saved tick {before} ")));
    assert!(session.act(Action::SaveTexture).is_ok());
    // Paused, what was asked for still comes, and a step is taken there.
    session.act(Action::TogglePause).unwrap();
    state.set((true, false));
    assert_eq!(session.advance_within(frame, &mut spare).unwrap(), 2);
    assert_eq!(session.act(Action::Step), Ok("stepping".into()));
    assert_eq!(session.advance_within(frame, &mut spare).unwrap(), 1);
    assert_eq!(session.world().tick(), before + 3);
    assert_eq!(
        session.act(Action::Replay).unwrap(),
        "replayed 3 ticks: same state"
    );
    assert!(session.act(Action::Reload).is_err());
    // Loaded with a tick on its way, that one is not listened to.
    assert_eq!(session.act(Action::Step), Ok("stepping".into()));
    state.set((false, false));
    session.act(Action::Load).unwrap();
    assert_eq!(session.world().tick(), before);
    state.set((true, false));
    assert_eq!(session.advance_within(frame, &mut spare).unwrap(), 0);
    assert_eq!(session.world().tick(), before);
    // As fast as it goes, many are asked for at once.
    session.act(Action::TogglePause).unwrap();
    for _ in 0..5 {
        session.act(Action::Faster).unwrap();
    }
    for _ in 0..20 {
        session.advance_within(frame, &mut spare).unwrap();
    }
    let fast = session.world().tick();
    assert!(fast > before + 200, "{fast} from {before}");
    // Halted at a tick, it is asked for none past it.
    session.halt_at(Some(fast + 100));
    for _ in 0..40 {
        session.advance_within(frame, &mut spare).unwrap();
    }
    assert!(session.paused());
    assert_eq!(session.world().tick(), fast + 100);
    // Gone, with ticks on their way: the one here goes on from what is
    // shown, and it is the world of one that never was elsewhere.
    session.act(Action::TogglePause).unwrap();
    state.set((false, false));
    session.advance_within(frame, &mut spare).unwrap();
    state.set((false, true));
    let left = session.advance_within(frame, &mut spare);
    assert_eq!(left, Err("the engine elsewhere is left: gone".into()));
    assert!(!session.runs_away());
    session.advance_within(frame, &mut spare).unwrap();
    let ticks = session.world().tick();
    assert!(ticks > fast + 100);
    let other = tempfile::tempdir().unwrap();
    let mut whole = self::session(other.path());
    whole.run(1).unwrap();
    whole.input(0, true);
    whole.run(before + 2 - 1).unwrap();
    whole.input(0, false);
    whole.run(ticks - before - 2).unwrap();
    assert_eq!(session.world().sets(), whole.world().sets());
}

#[test]
fn an_engine_elsewhere_is_used_only_if_it_is_of_the_same_sources_and_nothing_is_watched() {
    // D-480.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    let frame = Duration::from_millis(17);
    elsewhere(&mut session, "that");
    assert_eq!(
        session.advance(frame),
        Err("the engine elsewhere is left: it was built from other sources".into())
    );
    assert!(!session.runs_away());
    session.advance(frame).unwrap();
    assert!(session.world().tick() > 0, "here, then");
    // One that says it could not do what it was asked is left as well.
    let state = elsewhere(&mut session, "this");
    state.set((false, false));
    session.advance(frame).unwrap();
    let failed = antwika_runtime::distant::Told::Failed {
        run: 1,
        reason: "why".into(),
    };
    session.run_at(
        Box::new(Elsewhere {
            told: [
                antwika_runtime::distant::Told::Ready { build: "x".into() }.encode(),
                failed.encode(),
            ]
            .into(),
            ..apart(state)
        }),
        "x",
    );
    let left = session.advance(frame);
    assert_eq!(left, Err("the engine elsewhere is left: why".into()));
    session.advance(frame).unwrap();
    assert!(!session.runs_away());
    // And so is one that says nothing for ten seconds; a frame that took
    // as long, the page not looked at, is not silence.
    let state = elsewhere(&mut session, "this");
    session.advance(frame).unwrap();
    state.set((false, false));
    session.advance(Duration::from_secs(60)).unwrap();
    session.advance(Duration::from_secs(60)).unwrap();
    assert!(session.runs_away());
    let second = Duration::from_secs(1);
    let left = (0..60).find_map(|_| session.advance(second).err());
    let silent = "the engine elsewhere is left: nothing comes from it";
    assert_eq!(left.as_deref(), Some(silent));
    // Nor is one used for a world that is watched.
    let watch = r#"[(when: Appears(component: "Tally"), then: [Pause(seconds: 1.0)])]"#;
    session.watch(ron::from_str(watch).unwrap());
    elsewhere(&mut session, "this");
    session.advance(frame).unwrap();
    assert!(!session.runs_away());
}

#[test]
fn an_engine_elsewhere_says_what_it_cannot_do() {
    // D-480.
    use antwika_runtime::distant::{Ask, Told};
    let mut there = apart(std::rc::Rc::default());
    let mut told = |ask: &Ask| {
        let told = there.keeper.hear(&ask.encode()).unwrap();
        format!("{:?}", Told::decode(&told).unwrap())
    };
    assert!(told(&Ask::Ticks(1)).contains("nothing loaded"));
    let load = |plugin: &str| Ask::Load {
        run: 7,
        plugins: vec![plugin.into()],
        snapshot: Vec::new(),
    };
    let failed = told(&load("none"));
    assert!(failed.contains("run: 7") && failed.contains("plugin: "));
    assert!(told(&load("fixture")).contains("snapshot: "));
}

#[test]
fn an_engine_ahead_of_what_is_shown_changes_nothing_of_it() {
    // D-550: sixty ticks a second, drawn a tick a frame.
    let dir = tempfile::tempdir().unwrap();
    let (mut plain, mut session) = (session(dir.path()), session(dir.path()));
    let frame = Duration::from_micros(16_667);
    session.foresee(20);
    let same = |session: &Session, plain: &mut Session| {
        while plain.world().tick() < session.world().tick() {
            plain.run(1).unwrap();
        }
        let hash = |world| antwika_domain::snapshot::encode(world);
        assert_eq!(hash(session.world()), hash(plain.world()));
    };
    // It gets ahead little by little, twice as fast as it is shown.
    let mut most = 0;
    for _ in 0..60 {
        session.advance(frame * 2 / 3).unwrap();
        let ahead = session.ahead().unwrap().tick() - session.world().tick();
        most = most.max(ahead);
        same(&session, &mut plain);
    }
    assert!((8..=21).contains(&most), "{most} ahead");
    assert!(session.world().tick() >= 35, "{}", session.world().tick());
    assert!(
        session
            .status()
            .contains(&format!("tick {}", session.world().tick()))
    );
    assert!((0.0..=1.0).contains(&session.blend()));
    // All at once, as far ahead as it should be; saved, it is what is shown.
    session.run(3).unwrap();
    assert!(session.ahead().unwrap().tick() >= session.world().tick() + 19);
    let shown = session.world().tick();
    let saved = session.act(Action::Save).unwrap();
    assert!(saved.starts_with(&format!("saved tick {shown} ")));
    session.run(5).unwrap();
    assert_eq!(
        session.act(Action::Replay).unwrap(),
        "replayed 5 ticks: same state"
    );
    // Paused, a step shows the next of them; halted, it is at what is shown.
    session.act(Action::TogglePause).unwrap();
    session.act(Action::Step).unwrap();
    assert_eq!(session.world().tick(), shown + 6);
    session.act(Action::TogglePause).unwrap();
    session.halt_at(Some(shown + 8));
    for _ in 0..10 {
        session.advance(frame).unwrap();
    }
    assert!(session.paused() && session.world().tick() == shown + 8);
    session.act(Action::TogglePause).unwrap();
    same(&session, &mut plain);
    // No longer wanted ahead, what it is is shown first, and then it goes on.
    session.foresee(0);
    let ahead = session.ahead().unwrap().tick();
    while session.ahead().is_some() {
        session.advance(frame).unwrap();
    }
    assert_eq!(session.world().tick(), ahead);
    session.advance(frame * 2).unwrap();
    assert!(session.world().tick() > ahead);
    same(&session, &mut plain);
    // What would change what is to come has it go back to what is shown.
    let shown = |session: &mut Session| {
        session.foresee(20);
        session.run(1).unwrap();
        (session.world().tick(), session.ahead().is_some())
    };
    let (tick, _) = shown(&mut session);
    session.input(0, true);
    assert!(session.ahead().is_none() && session.world().tick() == tick);
    for action in [Action::Reload, Action::ReloadEngine] {
        let (tick, ahead) = shown(&mut session);
        session.act(action).unwrap();
        assert!(ahead && session.ahead().is_none() && session.world().tick() == tick);
    }
    let (_, ahead) = shown(&mut session);
    session.act(Action::Load).unwrap();
    assert!(ahead && session.ahead().is_none());
}

#[test]
fn any_moment_on_the_tape_is_shown_as_it_was_and_it_goes_on_from_there() {
    // D-585.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    // Only while it is ahead is there a tape.
    assert!(session.tape().is_none() && !session.seek(0));
    session.foresee(12);
    let hash = |session: &Session| antwika_domain::snapshot::encode(session.world());
    let mut was = Vec::new();
    // Longer than from one world kept whole to the next.
    for _ in 0..260 {
        session.run(1).unwrap();
        was.push((session.world().tick(), hash(&session)));
    }
    let now = session.world().tick();
    assert_eq!(session.tape(), Some((0, now + 11)));
    for at in [3, 250, 100, 259, 230] {
        let (tick, world) = &was[at];
        assert!(session.seek(*tick));
        assert!((session.world().tick(), hash(&session)) == (*tick, world.clone()));
    }
    // On from there; and to what was not shown yet.
    session.run(5).unwrap();
    assert!(hash(&session) == was[235].1);
    assert!(session.seek(now + 9) && session.world().tick() == now + 9);
    assert!(!session.seek(now + 500), "not known yet");
    // It gets as far ahead as it was, and what is long ago is let go of.
    session.run(1400).unwrap();
    let (first, last) = session.tape().unwrap();
    let now = session.world().tick();
    assert!(first > 0 && now - first >= 900 && last >= now + 11);
    assert!(!session.seek(first - 1) && session.seek(first));
}

#[test]
fn an_engine_ahead_works_in_pieces_and_elsewhere_too() {
    // D-550: at half the speed, two frames and more to a tick.
    let dir = tempfile::tempdir().unwrap();
    let mut session = session(dir.path());
    session.act(Action::Slower).unwrap();
    session.foresee(10);
    let frame = Duration::from_micros(8_334);
    for spare in [false, true] {
        for _ in 0..80 {
            session.advance_within(frame, &mut || spare).unwrap();
        }
    }
    assert!(session.world().tick() >= 30);
    let ahead = session.ahead().unwrap().tick() - session.world().tick();
    assert!((9..=10).contains(&ahead), "{ahead}");
    // Elsewhere, it is asked for a tick at a time, and gets as far ahead.
    let state = elsewhere(&mut session, "this");
    for _ in 0..80 {
        session.advance_within(frame, &mut || true).unwrap();
    }
    assert!(session.runs_away());
    let ahead = session.ahead().unwrap().tick() - session.world().tick();
    assert!((8..=10).contains(&ahead), "{ahead}");
    // Not in time, what is shown waits for it.
    state.set((false, false));
    for _ in 0..80 {
        session.advance_within(frame, &mut || true).unwrap();
    }
    assert_eq!(session.ahead().unwrap().tick(), session.world().tick());
    state.set((true, false));
    for _ in 0..80 {
        session.advance_within(frame, &mut || true).unwrap();
    }
    // Gone, the one here goes on from what is shown.
    let shown = session.world().tick();
    state.set((true, true));
    assert!(session.advance_within(frame, &mut || true).is_err());
    assert!(session.ahead().is_none() && session.world().tick() == shown);
    session.advance_within(frame * 8, &mut || true).unwrap();
    assert!(session.world().tick() > shown);
}

#[test]
fn what_is_watched_for_is_looked_for_in_what_is_shown() {
    // D-403, D-550: held at once as it is shown, not as the engine is there.
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let mut session = session_of(&Fifty, colony, dir.path(), host);
    session.foresee(30);
    session.run(1).unwrap();
    let watches: Vec<antwika_shell::Watch> = ron::from_str(
        r#"[(when: Appears(component: "Mind", is: [("working", 1)]), then: [Say(text: "At work", seconds: 30.0), Pause(seconds: 1.0)])]"#,
    )
    .unwrap();
    session.watch(watches);
    let mut frames = 0;
    while session.sayings().is_empty() {
        session.advance(Duration::from_millis(100)).unwrap();
        frames += 1;
        assert!(frames < 2000);
    }
    let held = session.world().tick();
    assert_eq!(session.advance(Duration::from_millis(600)).unwrap(), 0);
    assert!(session.world().tick() == held && session.ahead().unwrap().tick() > held);
}

/// A hall with a pool, its dwarf bloody from head to foot.
struct Bloody;

impl DataSource for Bloody {
    fn read(&self, path: &str) -> Result<Vec<u8>, DataError> {
        let path = path.replace("data/world.ron", "data/scenes/minds-pool.ron");
        let read = FsData.read(&path)?;
        if !path.ends_with("minds-pool.ron") {
            return Ok(read);
        }
        let grime = r#"components: {"Grime": {"blood": Int(1000)}, "Mind": "#;
        let world = String::from_utf8(read).unwrap();
        Ok(world
            .replace(r#"components: {"Mind": "#, grime)
            .into_bytes())
    }

    fn list(&self, dir: &str) -> Result<Vec<String>, DataError> {
        FsData.list(dir)
    }
}

#[test]
fn one_that_washes_splashes_water_about() {
    // D-644.
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let host = StaticHost::new()
        .with("common_systems", common_systems::descriptor)
        .with("game_colony", game_colony::descriptor);
    let colony = "../../packages/games/colony/compositions/colony.ron";
    let mut session = session_of(&Bloody, colony, dir.path(), host);
    let assets = load_assets(session.manifest().appearance.as_deref(), &FsData).unwrap();
    let framing = Framing {
        size: (480, 360),
        zoom: Some(96.0),
        center: Some((16.5, 11.5)),
        ..Framing::default()
    };
    // How many pixels are of the colour of the drops.
    let drops = |session: &Session| {
        let image = screenshot(&assets, session.world(), &framing).unwrap();
        let all = image.rgba.chunks(4);
        let of = [120_u8, 184, 236];
        all.filter(|it| it.iter().zip(of).all(|(own, of)| own.abs_diff(of) < 3))
            .count()
    };
    assert_eq!(drops(&session), 0);
    session.run(30).unwrap();
    assert!(drops(&session) > 9);
}
