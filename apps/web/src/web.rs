//! The browser glue: a canvas, the event loop, and a GPU requested
//! asynchronously, as browsers require.

use antwika_ports::storage::{Storage, StorageError};
use antwika_runtime::distant::Distant;
use antwika_shell::{Assets, Controls, Input, KeyName, Pointer, View, load_assets};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use wasm_bindgen::prelude::*;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys, WindowExtWebSys};
use winit::window::{Window, WindowId};

struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
}

struct App {
    controls: Controls,
    assets: Assets,
    window: Option<Arc<Window>>,
    gpu: Rc<RefCell<Option<Gpu>>>,
    view: Option<View>,
    last: f64,
    /// The milliseconds of each frame given to working out a tick, and
    /// what the tick under way has cost so far (D-462).
    share: f64,
    cost: f64,
    last_frame: f64,
    pointer: Pointer,
    touches: crate::touch::Touches,
    /// A scene test played back, told as it plays, if one is.
    showing: Option<Showing>,
    /// The game's sound and the page's speaker, if there are both (D-705).
    sound: Option<(antwika_shell::Sound, crate::speaker::Speaker)>,
}

/// The sound of `session`'s game, for the page's speaker, if it has both.
fn sound(
    session: &antwika_shell::Session,
) -> Option<(antwika_shell::Sound, crate::speaker::Speaker)> {
    let speaker = crate::speaker::Speaker::new()?;
    let path = session.manifest().sounds.as_deref();
    let loaded = antwika_shell::Sound::load(path, &crate::data(), session.world(), speaker.rate());
    match loaded {
        Ok(sound) => Some((sound?, speaker)),
        Err(error) => {
            log(&error);
            None
        }
    }
}

/// A scene test played back, and what has been told of it: the tick it
/// stops at, its note, whether its dwarves were framed, each dwarf's line
/// on the Dwarves board as last told, and as it reads now with the tick it
/// first did, the last tick looked at, and whether the end was shown.
struct Showing {
    until: u64,
    note: String,
    framed: bool,
    told: std::collections::BTreeMap<u64, String>,
    seen: std::collections::BTreeMap<u64, (String, u64)>,
    looked: Option<u64>,
    ended: bool,
}

/// How long a dwarf's line must hold before the log tells it, in ticks: a
/// second of play, so that a task taken up and dropped at once, as a miner
/// picking up what it dug, does not crowd the log.
const HELD: u64 = 15;

/// The board that lists what each dwarf does.
const DWARVES: &str = "r";

/// `tick` as minutes and seconds of play, fifteen ticks a second.
fn clock(tick: u64) -> String {
    let seconds = tick / 15;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// `text` safe to set as a page's HTML.
fn esc(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The page's element `id`, made with `html` if it is not there yet.
fn element(id: &str, style: &str) -> Option<web_sys::Element> {
    let document = web_sys::window()?.document()?;
    if let Some(found) = document.get_element_by_id(id) {
        return Some(found);
    }
    let made = document.create_element("div").ok()?;
    made.set_id(id);
    made.set_attribute("style", style).ok()?;
    document.body()?.append_child(&made).ok()?;
    Some(made)
}

/// The panel a played-back scene is told in, at the foot of the page, out
/// of the way of the game's own panels at the top: its title, what to
/// watch for and the keys, folded away on a phone, and the log under them.
fn caption(title: &str, play: u32, note: &str) {
    let hint = "Space pause · . step · [ ] slower, faster · wheel zoom · Home whole cave · r dwarves · e events";
    let phone = touched();
    // Its keys are buttons there.
    let hint = if phone { "" } else { hint };
    if let Some(panel) = element(
        "scene",
        "display:flex;flex-direction:column;box-sizing:border-box;padding:6px 10px;\
         background:rgba(12,14,20,0.85);border:1px solid #3a4152;border-radius:8px;\
         color:#d8dce6;font:13px sans-serif;",
    ) {
        let note = if note.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div style="margin:4px 0;color:#b8bfcc">{}</div>"#,
                esc(note)
            )
        };
        let open = if phone { "" } else { " open" };
        panel.set_inner_html(&format!(
            concat!(
                r#"<details{open} style="flex:none"><summary style="cursor:pointer">"#,
                r#"<b style="overflow-wrap:anywhere">{title}</b> <span style="color:#8890a0">(play {play})</span></summary>"#,
                r#"{note}<div style="color:#8890a0;font-size:11px;margin-bottom:4px">{hint}</div></details>"#,
                r#"<div id="story" style="flex:1 1 auto;min-height:0;overflow-y:auto;"#,
                r#"margin-top:4px;color:#c8cdd8;font:12px monospace"></div>"#,
            ),
            open = open,
            title = esc(title),
            play = play,
            note = note,
            hint = hint,
        ));
    }
    if let Some(document) = web_sys::window().and_then(|window| window.document())
        && let Ok(hints) = document.query_selector_all("p.mouse, p.touch")
    {
        for at in 0..hints.length() {
            if let Some(hint) = hints.get(at)
                && let Some(parent) = hint.parent_node()
            {
                let _ = parent.remove_child(&hint);
            }
        }
    }
}

/// A line of what happened, `text` at `tick`, at the foot of the log.
fn tell(tick: u64, text: &str) {
    let Some(log) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("story"))
    else {
        return;
    };
    let line = format!(
        r#"<div><span style="color:#8890a0">{}</span>  {}</div>"#,
        clock(tick),
        esc(text)
    );
    let _ = log.insert_adjacent_html("beforeend", &line);
    log.set_scroll_top(log.scroll_height());
}

/// At the end of a scene: the moment its test checks, and the way back.
fn ending(tick: u64, note: &str) {
    if let Some(card) = element(
        "ending",
        "box-sizing:border-box;padding:14px 16px;\
         background:rgba(12,14,20,0.94);border:1px solid #5a6582;border-radius:10px;\
         color:#d8dce6;font:15px sans-serif;text-align:center;",
    ) {
        let note = if note.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div style="margin-top:8px;color:#b8bfcc;font-size:13px">{}</div>"#,
                esc(note)
            )
        };
        let button = "margin:4px;padding:6px 12px;font:14px sans-serif;";
        card.set_inner_html(&format!(
            concat!(
                r#"<div><b>The end: the test checks this moment</b> "#,
                r#"<span style="color:#8890a0">({clock})</span></div>{note}"#,
                r#"<div style="margin-top:10px">"#,
                r#"<button style="{button}" onclick="location.reload()">Watch again</button>"#,
                r#"<button style="{button}" onclick="this.closest('#ending').remove()">Look around</button>"#,
                r#"<a style="margin:4px;color:#9fb4ff;white-space:nowrap" href="wiki/scenes.html">All scenes</a></div>"#,
            ),
            clock = clock(tick),
            note = note,
            button = button,
        ));
    }
}

thread_local! {
    /// Presses and releases of the page's buttons, for the next frame.
    static PRESSES: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
    /// The buttons the page draws for a phone.
    static PAD: RefCell<Vec<crate::touch::Button>> = const { RefCell::new(Vec::new()) };
    /// The language they are written in.
    static SPOKEN: RefCell<String> = const { RefCell::new(String::new()) };
    /// The keys whose buttons are lit, and `looking` and `back`, while
    /// something is looked at and there is something to go back to.
    static LIT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The tick the world shown is at, for the page to read.
    static TICK: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// The tick the world shown is at: what a page, or one driving it to
/// measure its frames, reads the game's progress by.
#[wasm_bindgen]
pub fn tick() -> f64 {
    TICK.with(std::cell::Cell::get)
}

/// A button of the page's pad goes down, or up: as if `key` were pressed
/// or released.
#[wasm_bindgen]
pub fn press(key: &str, down: bool) {
    PRESSES.with(|presses| presses.borrow_mut().push((key.to_string(), down)));
}

/// The buttons for the game being played, once it is: where each is, its
/// key and its label, one after another.
#[wasm_bindgen]
pub fn pad() -> Vec<String> {
    PAD.with(|pad| {
        pad.borrow()
            .iter()
            .flat_map(|button| {
                [
                    button.place.clone(),
                    button.key.clone(),
                    button.label.clone(),
                ]
            })
            .collect()
    })
}

/// The language all is written in, by its code, once there is a game (D-710): in
/// another, the page writes its buttons anew.
#[wasm_bindgen]
pub fn spoken() -> String {
    SPOKEN.with(|spoken| spoken.borrow().clone())
}

/// `text` of the page's own in that language.
#[wasm_bindgen]
pub fn said(text: &str) -> String {
    antwika_render_wgpu::tongue::say(text)
}

/// The keys whose buttons are lit now: what is open, followed or paused;
/// `looking` while there is something to close, and `back` while there is
/// something to go back to.
#[wasm_bindgen]
pub fn lit() -> Vec<String> {
    LIT.with(|lit| lit.borrow().clone())
}

/// Whether the page is on a phone or a tablet, pressed with a finger.
fn touched() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(hover: none) and (pointer: coarse)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

/// The milliseconds of a frame the page gives to working out a tick
/// (D-462): at least, at most, and how much more than the last tick's
/// cost spread evenly over its frames.
const SHARE_LEAST: f64 = 4.0;
const SHARE_MOST: f64 = 40.0;
const SHARE_MORE: f64 = 1.25;

fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |p| p.now())
}

fn log(message: &str) {
    web_sys::console::error_1(&message.into());
}

/// What came from the worker the engine runs in, or why nothing does any
/// more.
type Heard = Rc<RefCell<VecDeque<Result<Vec<u8>, String>>>>;

/// The engine in a worker of the page (D-480): `engine.js`, beside it.
struct Background {
    worker: web_sys::Worker,
    heard: Heard,
    _told: Closure<dyn FnMut(web_sys::MessageEvent)>,
    _failed: Closure<dyn FnMut(web_sys::Event)>,
}

impl Background {
    /// Starts the worker; it tells when the engine is there.
    fn start() -> Result<Self, String> {
        let options = web_sys::WorkerOptions::new();
        options.set_type(web_sys::WorkerType::Module);
        let worker = web_sys::Worker::new_with_options("./engine.js", &options)
            .map_err(|error| format!("engine.js: {error:?}"))?;
        let heard = Heard::default();
        let to = Rc::clone(&heard);
        let told = Closure::new(move |event: web_sys::MessageEvent| {
            let bytes = js_sys::Uint8Array::new(&event.data()).to_vec();
            to.borrow_mut().push_back(Ok(bytes));
        });
        let to = Rc::clone(&heard);
        let failed = Closure::new(move |event: web_sys::Event| {
            // One that did not even load says nothing of why.
            let message = js_sys::Reflect::get(&event, &"message".into());
            let message = message.ok().and_then(|message| message.as_string());
            let reason = message.unwrap_or_else(|| "did not load".into());
            to.borrow_mut()
                .push_back(Err(format!("engine.js: {reason}")));
        });
        worker.set_onmessage(Some(told.as_ref().unchecked_ref()));
        worker.set_onerror(Some(failed.as_ref().unchecked_ref()));
        worker
            .post_message(&"start".into())
            .map_err(|error| format!("engine.js: {error:?}"))?;
        Ok(Self {
            worker,
            heard,
            _told: told,
            _failed: failed,
        })
    }
}

impl Distant for Background {
    fn send(&mut self, ask: Vec<u8>) {
        let bytes = js_sys::Uint8Array::from(ask.as_slice());
        if let Err(error) = self.worker.post_message(&bytes) {
            let reason = format!("engine.js: {error:?}");
            self.heard.borrow_mut().push_back(Err(reason));
        }
    }

    fn told(&mut self) -> Result<Option<Vec<u8>>, String> {
        self.heard.borrow_mut().pop_front().transpose()
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.worker.terminate();
    }
}

/// Starts the app when the page loads it.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    if let Err(error) = run() {
        log(&error);
    }
}

fn run() -> Result<(), String> {
    let hash = web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .unwrap_or_default();
    // A scene test played back (D-316): its recording fetched beside
    // the page, then played as the colony.
    if let Some(name) = hash.strip_prefix("#scene=") {
        let url = format!("scenes/{name}.ron");
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(error) = play_scene(&url).await {
                log(&error);
            }
        });
        return Ok(());
    }
    // `?seed=N` (or `#seed=N`) starts another colony (D-432).
    let search = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    let mut session = crate::seeded(crate::seed_in(&format!("{search}{hash}")))?;
    // The engine moves to a worker once that is there (D-480); a scene
    // test played back is small, and watched after every tick.
    match Background::start() {
        Ok(there) => session.run_at(
            Box::new(there),
            option_env!("ANTWIKA_BUILD").unwrap_or_default(),
        ),
        Err(error) => log(&error),
    }
    let mut assets = load_assets(session.manifest().appearance.as_deref(), &crate::data())?;
    let language = web_sys::window().and_then(|window| window.navigator().language());
    assets.words.locale = language.unwrap_or_default();
    launch(session, assets, None)
}

/// The text at `url`, beside the page.
async fn fetch_text(url: &str) -> Result<String, String> {
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window().ok_or("no window")?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|error| format!("{url}: {error:?}"))?
        .dyn_into()
        .map_err(|_| format!("{url}: no response"))?;
    if !response.ok() {
        return Err(format!("{url}: {}", response.status()));
    }
    let text = JsFuture::from(response.text().map_err(|error| format!("{error:?}"))?)
        .await
        .map_err(|error| format!("{url}: {error:?}"))?;
    text.as_string().ok_or_else(|| format!("{url}: no text"))
}

/// Plays the recording at `url`, the page titled by its test and
/// captioned with what it shows, as the wiki has it (D-402).
async fn play_scene(url: &str) -> Result<(), String> {
    let recording = crate::scene::Recording::read(&fetch_text(url).await?)?;
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        document.set_title(&format!("{} (play {})", recording.test, recording.play));
    }
    // What each test shows, by its name; none where the wiki is not
    // beside the page.
    let notes: std::collections::BTreeMap<String, (String, String)> =
        fetch_text("wiki/scene-notes.ron")
            .await
            .ok()
            .and_then(|text| ron::from_str(&text).ok())
            .unwrap_or_default();
    let (title, note) = notes
        .get(&recording.test)
        .cloned()
        .unwrap_or_else(|| (recording.test.clone(), String::new()));
    caption(&title, recording.play, &note);
    let mut session = recording.session(crate::data())?;
    // Paused where the test stopped, its thing made (D-378); what the
    // test watches for marked as it happens (D-403).
    session.halt_at(Some(recording.ticks));
    session.watch(recording.watches.clone());
    let files = recording.files(crate::data())?;
    let assets = load_assets(session.manifest().appearance.as_deref(), &files)?;
    launch(
        session,
        assets,
        Some(Showing {
            until: recording.ticks,
            note,
            framed: false,
            told: std::collections::BTreeMap::new(),
            seen: std::collections::BTreeMap::new(),
            looked: None,
            ended: false,
        }),
    )
}

/// What the page keeps (D-625): what whoever watches has set in the browser's own
/// storage, till another time, and all else, the saves, in memory.
#[derive(Default)]
struct Pocket {
    memory: antwika_storage_web::MemoryStorage,
}

impl Pocket {
    /// The browser's storage for `name`, if it is kept there, and the page may use it.
    fn lasting(name: &str) -> Option<web_sys::Storage> {
        let window = web_sys::window().filter(|_| name == antwika_shell::KEPT)?;
        window.local_storage().ok().flatten()
    }
}

impl Storage for Pocket {
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), StorageError> {
        if let Some(lasting) = Self::lasting(name) {
            // One that is full or refuses: kept in memory all the same.
            let _ = lasting.set_item(name, &String::from_utf8_lossy(bytes));
        }
        self.memory.write(name, bytes)
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, StorageError> {
        let had = Self::lasting(name).and_then(|lasting| lasting.get_item(name).ok().flatten());
        had.map_or_else(|| self.memory.read(name), |had| Ok(had.into_bytes()))
    }
}

/// Runs `session` in the page, drawn with `assets`.
fn launch(
    mut session: antwika_shell::Session,
    assets: Assets,
    showing: Option<Showing>,
) -> Result<(), String> {
    session.store_in(Box::new(Pocket::default()));
    antwika_gui::set_touch(touched());
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    let sound = sound(&session);
    event_loop.spawn_app(App {
        sound,
        controls: Controls::new(session),
        assets,
        window: None,
        gpu: Rc::new(RefCell::new(None)),
        view: None,
        last: now(),
        share: SHARE_LEAST,
        cost: 0.0,
        last_frame: now(),
        pointer: Pointer::default(),
        touches: crate::touch::Touches::default(),
        showing,
    });
    Ok(())
}

async fn open(window: Arc<Window>) -> Result<Gpu, String> {
    // WebGPU only where the browser can hand out an adapter, WebGL 2
    // otherwise: a phone may show `navigator.gpu` and give no adapter.
    let instance = wgpu::util::new_instance_with_webgpu_detection(
        wgpu::InstanceDescriptor::new_without_display_handle(),
    )
    .await;
    let surface = instance
        .create_surface(Arc::clone(&window))
        .map_err(|e| e.to_string())?;
    let options = wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    };
    let adapter = instance
        .request_adapter(&options)
        .await
        .map_err(|e| e.to_string())?;
    let descriptor = wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_webgl2_defaults()
            .using_resolution(adapter.limits()),
        ..Default::default()
    };
    let (device, queue) = adapter
        .request_device(&descriptor)
        .await
        .map_err(|e| e.to_string())?;
    let size = window.inner_size();
    antwika_gui::set_density(window.scale_factor() as f32);
    let mut config = surface
        .get_default_config(&adapter, size.width.max(1), size.height.max(1))
        .ok_or("the canvas does not fit the adapter")?;
    let formats = surface.get_capabilities(&adapter).formats;
    config.format = formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .unwrap_or(config.format);
    surface.configure(&device, &config);
    Ok(Gpu {
        surface,
        device,
        queue,
        config,
    })
}

/// The key a pad's button names.
fn named(key: &str) -> KeyName {
    match key {
        "Space" => KeyName::Space,
        "Escape" => KeyName::Escape,
        "Home" => KeyName::Home,
        "ArrowLeft" => KeyName::Left,
        "ArrowRight" => KeyName::Right,
        "ArrowUp" => KeyName::Up,
        "ArrowDown" => KeyName::Down,
        "F3" => KeyName::F3,
        "F5" => KeyName::F5,
        "F9" => KeyName::F9,
        "F10" => KeyName::F10,
        key => KeyName::Char(key.to_string()),
    }
}

fn key_name(key: &Key) -> Option<KeyName> {
    Some(match key {
        Key::Named(NamedKey::Space) => KeyName::Space,
        Key::Named(NamedKey::Escape) => KeyName::Escape,
        Key::Named(NamedKey::F3) => KeyName::F3,
        Key::Named(NamedKey::F5) => KeyName::F5,
        Key::Named(NamedKey::F9) => KeyName::F9,
        Key::Named(NamedKey::F10) => KeyName::F10,
        Key::Named(NamedKey::Home) => KeyName::Home,
        Key::Named(NamedKey::ArrowLeft) => KeyName::Left,
        Key::Named(NamedKey::ArrowRight) => KeyName::Right,
        Key::Named(NamedKey::ArrowUp) => KeyName::Up,
        Key::Named(NamedKey::ArrowDown) => KeyName::Down,
        Key::Character(c) => KeyName::Char(c.to_string()),
        _ => return None,
    })
}

/// Tells a played-back scene as it goes (D-402): at the first frame,
/// the Dwarves board opened and its dwarves framed; at each tick, the
/// dwarves whose line on the board changed, in the log; at its end, the
/// moment its test checks.
fn show(
    showing: &mut Showing,
    view: &mut View,
    session: &antwika_shell::Session,
    screen: (u32, u32),
) {
    let world = session.world();
    let tick = world.tick();
    if showing.looked == Some(tick) {
        return;
    }
    showing.looked = Some(tick);
    let lines = view.board_lines(world, DWARVES);
    if !showing.framed {
        showing.framed = true;
        // Not on a phone, where it would cover the scene: the log under
        // it tells the same (D-471).
        if !antwika_gui::touch() {
            view.toggle(DWARVES);
        }
        let dwarves: Vec<_> = lines.iter().filter_map(|line| line.link).collect();
        view.frame_on(world, &dwarves, 6, screen);
    }
    let end = tick >= showing.until;
    for line in &lines {
        let Some(entity) = line.link else { continue };
        let key = u64::from(entity.slot);
        let text = line.text.split_whitespace().collect::<Vec<_>>().join(" ");
        // When the line first read so; a change is told once it has held,
        // from when it began, and at the start and the end at once.
        let since = match showing.seen.get(&key) {
            Some((was, since)) if *was == text => *since,
            _ => {
                showing.seen.insert(key, (text.clone(), tick));
                tick
            }
        };
        let held = tick.saturating_sub(since) >= HELD || !showing.told.contains_key(&key) || end;
        if held && showing.told.get(&key) != Some(&text) {
            tell(since, &text);
            showing.told.insert(key, text);
        }
    }
    if !showing.ended && end {
        showing.ended = true;
        ending(tick, &showing.note);
    }
}

impl App {
    /// A position winit gives, in the screen's physical pixels, as a
    /// pixel of the canvas drawn to, which may be sized in CSS pixels.
    fn canvas_point(&self, position: winit::dpi::PhysicalPosition<f64>) -> (f32, f32) {
        let (Some(window), Some(gpu)) = (
            &self.window,
            self.gpu.borrow().as_ref().map(|gpu| gpu.config.width),
        ) else {
            return (position.x as f32, position.y as f32);
        };
        let css = window.canvas().map_or(0, |canvas| canvas.client_width());
        let scale = if css > 0 {
            f64::from(gpu) / f64::from(css) / window.scale_factor()
        } else {
            1.0
        };
        ((position.x * scale) as f32, (position.y * scale) as f32)
    }

    fn input(&mut self, input: Input) {
        let gpu = self.gpu.borrow();
        if let (Some(view), Some(gpu)) = (self.view.as_mut(), gpu.as_ref()) {
            if let Some((sound, _)) = self.sound.as_mut() {
                sound.input(&input);
            }
            self.controls
                .handle(input, view, (gpu.config.width, gpu.config.height));
        }
    }

    fn frame(&mut self) {
        for (key, down) in PRESSES.with(|presses| std::mem::take(&mut *presses.borrow_mut())) {
            let name = named(&key);
            self.input(if down {
                Input::Key(name)
            } else {
                Input::KeyUp(name)
            });
        }
        let time = now();
        let elapsed = Duration::from_secs_f64(((time - self.last) / 1000.0).max(0.0));
        self.last = time;
        // A tick due is worked out a piece at a time, for as long as the
        // frame has time to spare, and the rest in the frames after
        // (D-462): a whole tick at once held every fourth frame up for
        // two or three frames' time, and the page ran at forty a second,
        // in jerks.
        // Its share of each frame, what the last tick cost spread over
        // the frames from one tick to the next, and a quarter more: a
        // colony grown large takes more of each frame, evenly, and the
        // frames slow all alike.
        // At a speed where a tick comes each frame or two they are run
        // whole, as many as fit the most a frame may take.
        let between = self.controls.session.tick_interval().as_secs_f64() * 1000.0;
        let fast = between < 2.0 * (time - self.last_frame).clamp(4.0, 50.0);
        let share = if fast { SHARE_MOST } else { self.share };
        self.last_frame = time;
        let mut spare = || now() - time < share;
        if let Some(view) = self.view.as_mut() {
            view.passed(elapsed);
        }
        // As fast as the channel wants it, if that is on (D-544).
        let tempo = self.view.as_ref().map_or(1.0, View::tempo);
        let played = elapsed.mul_f32(tempo);
        if let Some(view) = self.view.as_mut() {
            view.foresee(&mut self.controls.session);
        }
        match self.controls.session.advance_within(played, &mut spare) {
            Ok(done) => {
                self.cost += now() - time;
                if done > 0 && !fast {
                    let frame = (elapsed.as_secs_f64() * 1000.0).clamp(4.0, 50.0);
                    let frames = (between / frame).max(1.0);
                    self.share = (self.cost / frames * SHARE_MORE).clamp(SHARE_LEAST, SHARE_MOST);
                    self.cost = 0.0;
                }
            }
            Err(error) => log(&error),
        }

        TICK.with(|tick| tick.set(self.controls.session.world().tick() as f64));
        let gpu = self.gpu.borrow();
        let Some(gpu) = gpu.as_ref() else { return };
        let screen = (gpu.config.width, gpu.config.height);
        if self.view.is_none() {
            let world = self.controls.session.world();
            match View::new(
                gpu.device.clone(),
                gpu.queue.clone(),
                gpu.config.format,
                &self.assets,
                world,
                screen,
            ) {
                Ok(mut view) => {
                    self.controls.opened(&mut view);
                    self.view = Some(view);
                }
                Err(error) => return log(&error),
            }
        }
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => return gpu.surface.configure(&gpu.device, &gpu.config),
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        if let (Some(view), Some(showing)) = (self.view.as_mut(), self.showing.as_mut()) {
            show(showing, view, &self.controls.session, screen);
        }
        if let Some(view) = self.view.as_mut() {
            let mut lit = view.active();
            let paused = self.controls.session.paused();
            lit.extend(view.on_air().then(|| "c".to_string()));
            lit.extend(paused.then(|| "Space".to_string()));
            let looking = view.picked().is_some() || view.ui.open().is_some();
            lit.extend(looking.then(|| "looking".to_string()));
            lit.extend(view.ui.has_back().then(|| "back".to_string()));
            LIT.with(|kept| *kept.borrow_mut() = lit);
            let (code, inspect) = view.spoken();
            if SPOKEN.with(|spoken| *spoken.borrow() != code) {
                let inputs = &self.controls.session.manifest().inputs;
                let buttons = crate::touch::buttons(inputs, inspect);
                PAD.with(|pad| *pad.borrow_mut() = buttons);
                SPOKEN.with(|spoken| *spoken.borrow_mut() = code.to_string());
            }
            view.say(self.controls.session.sayings());
            view.pace(self.controls.session.pace());
            if let Some((sound, speaker)) = self.sound.as_mut() {
                sound.frame(&self.controls, view);
                speaker.play(sound);
            }
            let blend = self.controls.session.blend();
            let status = self.controls.session.status();
            view.draw(
                self.controls.session.world(),
                &target,
                screen,
                blend,
                &status,
            );
        }
        gpu.queue.present(frame);
        if let Some(window) = &self.window {
            window.set_title(&self.controls.title());
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("antwika")
            .with_append(true);
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => return log(&error.to_string()),
        };
        self.window = Some(Arc::clone(&window));
        let cell = Rc::clone(&self.gpu);
        wasm_bindgen_futures::spawn_local(async move {
            match open(Arc::clone(&window)).await {
                Ok(gpu) => {
                    *cell.borrow_mut() = Some(gpu);
                    window.request_redraw();
                }
                Err(error) => log(&error),
            }
        });
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                // Panels sized in points, not the canvas's pixels (D-432).
                if let Some(window) = &self.window {
                    antwika_gui::set_density(window.scale_factor() as f32);
                }
                if let Some(gpu) = self.gpu.borrow_mut().as_mut() {
                    gpu.config.width = size.width.max(1);
                    gpu.config.height = size.height.max(1);
                    gpu.surface.configure(&gpu.device, &gpu.config);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.controls.shift = modifiers.state().shift_key()
            }
            // Games hold keys down, so releases count too; repeats do not,
            // but for the keys that move the view (D-424).
            WindowEvent::KeyboardInput { event, .. }
                if !event.repeat
                    || key_name(&event.logical_key).is_some_and(|name| name.repeats()) =>
            {
                if let Some(name) = key_name(&event.logical_key) {
                    let input = if event.state == ElementState::Pressed {
                        Input::Key(name)
                    } else {
                        Input::KeyUp(name)
                    };
                    self.input(input);
                }
            }
            // Held, the wheel's button pans the view as the first does
            // (D-426).
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Middle,
                ..
            } => {
                if state == ElementState::Pressed {
                    self.pointer.press_pan();
                } else {
                    self.pointer.release();
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                if state == ElementState::Pressed {
                    self.pointer.press();
                } else if let Some(input) = self.pointer.release() {
                    self.input(input);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let now = self.canvas_point(position);
                if let Some(input) = self.pointer.moved(now) {
                    self.input(input);
                }
            }
            WindowEvent::CursorLeft { .. } => self.input(Input::Leave),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 40.0,
                };
                self.input(Input::Wheel {
                    lines,
                    at: self.pointer.at(),
                });
            }
            WindowEvent::Touch(touch) => {
                let at = self.canvas_point(touch.location);
                let input = match touch.phase {
                    TouchPhase::Started => self.touches.start(touch.id, at),
                    TouchPhase::Moved => self.touches.moved(touch.id, at),
                    TouchPhase::Ended => self.touches.end(touch.id, false),
                    TouchPhase::Cancelled => self.touches.end(touch.id, true),
                };
                if let Some(input) = input {
                    self.input(input);
                }
            }
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
