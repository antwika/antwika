//! The browser glue: a canvas, the event loop, and a GPU requested
//! asynchronously, as browsers require.

use antwika_shell::{Assets, Controls, Input, KeyName, Pointer, View, load_assets};
use std::cell::RefCell;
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
    pointer: Pointer,
    touches: crate::touch::Touches,
}

thread_local! {
    /// Presses and releases of the page's buttons, for the next frame.
    static PRESSES: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
    /// The buttons the page draws for a phone, as (key, label).
    static PAD: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
}

/// A button of the page's pad goes down, or up: as if `key` were pressed
/// or released.
#[wasm_bindgen]
pub fn press(key: &str, down: bool) {
    PRESSES.with(|presses| presses.borrow_mut().push((key.to_string(), down)));
}

/// The pad's buttons for the game being played, as key and label pairs,
/// one after another.
#[wasm_bindgen]
pub fn pad() -> Vec<String> {
    PAD.with(|pad| {
        pad.borrow()
            .iter()
            .flat_map(|(key, label)| [key.clone(), label.clone()])
            .collect()
    })
}

fn now() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or(0.0, |p| p.now())
}

fn log(message: &str) {
    web_sys::console::error_1(&message.into());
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
    let session = crate::session(crate::composition(&hash))?;
    let assets = load_assets(session.manifest().appearance.as_deref(), &crate::data())?;
    launch(session, assets)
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

/// Plays the recording at `url`, the page titled by its test.
async fn play_scene(url: &str) -> Result<(), String> {
    let recording = crate::scene::Recording::read(&fetch_text(url).await?)?;
    if let Some(document) = web_sys::window().and_then(|window| window.document()) {
        document.set_title(&format!("{} (play {})", recording.test, recording.play));
    }
    let mut session = recording.session(crate::data())?;
    // Paused where the test stopped, its thing made (D-378).
    session.halt_at(Some(recording.ticks));
    let files = recording.files(crate::data())?;
    let assets = load_assets(session.manifest().appearance.as_deref(), &files)?;
    launch(session, assets)
}

/// Runs `session` in the page, drawn with `assets`.
fn launch(session: antwika_shell::Session, assets: Assets) -> Result<(), String> {
    let buttons = crate::touch::pad(&session.manifest().inputs);
    PAD.with(|pad| *pad.borrow_mut() = buttons);
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    event_loop.spawn_app(App {
        controls: Controls::new(session),
        assets,
        window: None,
        gpu: Rc::new(RefCell::new(None)),
        view: None,
        last: now(),
        pointer: Pointer::default(),
        touches: crate::touch::Touches::default(),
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
        key => KeyName::Char(key.to_string()),
    }
}

fn key_name(key: &Key) -> Option<KeyName> {
    Some(match key {
        Key::Named(NamedKey::Space) => KeyName::Space,
        Key::Named(NamedKey::Escape) => KeyName::Escape,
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
        if let Err(error) = self.controls.session.advance(elapsed) {
            log(&error);
        }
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
                Ok(view) => self.view = Some(view),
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
        if let Some(view) = self.view.as_mut() {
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
                if let Some(gpu) = self.gpu.borrow_mut().as_mut() {
                    gpu.config.width = size.width.max(1);
                    gpu.config.height = size.height.max(1);
                    gpu.surface.configure(&gpu.device, &gpu.config);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.controls.shift = modifiers.state().shift_key()
            }
            // Games hold keys down, so releases count too; repeats do not.
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
                if let Some(name) = key_name(&event.logical_key) {
                    let input = if event.state == ElementState::Pressed {
                        Input::Key(name)
                    } else {
                        Input::KeyUp(name)
                    };
                    self.input(input);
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
