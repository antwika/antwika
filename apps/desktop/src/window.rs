//! The winit window. It needs a display, so it only translates events
//! into [`Input`]s for [`Controls`] and frames into
//! [`Session::advance`] and [`View::draw`].

use antwika_audio::Output;
use antwika_compute_wgpu::WgpuCompute;
use antwika_shell::{Assets, Controls, Input, KeyName, Pointer, Session, Sound, View};
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// The shortest time between title changes.
const TITLE_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    view: View,
}

struct App {
    controls: Controls,
    assets: Assets,
    gpu: Option<Gpu>,
    last: Instant,
    /// When the title last changed. Changing it redraws the title bar,
    /// which every frame would be wasted work.
    titled: Option<Instant>,
    frames_left: Option<u64>,
    error: Option<String>,
    pointer: Pointer,
    /// The game's sound, and what plays it, if it is to be heard.
    sound: Option<(Sound, Output)>,
}

/// Opens the window and runs until it closes.
///
/// # Errors
///
/// No display, no GPU, or a tick that fails.
pub fn run(
    session: Session,
    assets: Assets,
    frames: Option<u64>,
    sound: Option<(Sound, Output)>,
) -> Result<(), String> {
    let event_loop = event_loop()?;
    let mut app = App {
        controls: Controls::new(session),
        assets,
        gpu: None,
        last: Instant::now(),
        titled: None,
        frames_left: frames,
        error: None,
        pointer: Pointer::default(),
        sound,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| error.to_string())?;
    app.error.map_or(Ok(()), Err)
}

/// The event loop. Under WSL it uses X11 (XWayland) when a display is
/// there: WSLg's Wayland compositor drops this app's connection now and
/// then ("Io error: Broken pipe"), its X11 server does not.
#[cfg(target_os = "linux")]
fn event_loop() -> Result<EventLoop<()>, String> {
    let mut builder = EventLoop::builder();
    let wsl = std::env::var_os("WSL_DISTRO_NAME").is_some();
    let x11 = std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty());
    if wsl && x11 {
        winit::platform::x11::EventLoopBuilderExtX11::with_x11(&mut builder);
    }
    builder.build().map_err(|error| error.to_string())
}

/// The event loop.
#[cfg(not(target_os = "linux"))]
fn event_loop() -> Result<EventLoop<()>, String> {
    EventLoop::new().map_err(|error| error.to_string())
}

fn key_name(key: &Key) -> Option<KeyName> {
    Some(match key {
        Key::Named(NamedKey::Escape) => KeyName::Escape,
        Key::Named(NamedKey::Space) => KeyName::Space,
        Key::Named(NamedKey::F3) => KeyName::F3,
        Key::Named(NamedKey::F5) => KeyName::F5,
        Key::Named(NamedKey::F6) => KeyName::F6,
        Key::Named(NamedKey::F7) => KeyName::F7,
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
    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<Gpu, String> {
        let attributes = Window::default_attributes().with_title("antwika");
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let display = Box::new(event_loop.owned_display_handle());
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(display),
        );
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| e.to_string())?;
        let options = wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter =
            pollster::block_on(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        let request = adapter.request_device(&wgpu::DeviceDescriptor::default());
        let (device, queue) = pollster::block_on(request).map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the surface does not fit the adapter")?;
        let formats = surface.get_capabilities(&adapter).formats;
        config.format = formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(config.format);
        surface.configure(&device, &config);
        let compute =
            WgpuCompute::from_device(device.clone(), queue.clone(), adapter.get_info().name);
        self.controls
            .session
            .set_compute(std::sync::Arc::new(compute));
        let screen = (config.width, config.height);
        let world = self.controls.session.world();
        let mut view = View::new(
            device.clone(),
            queue.clone(),
            config.format,
            &self.assets,
            world,
            screen,
        )?;
        self.controls.opened(&mut view);
        Ok(Gpu {
            window,
            surface,
            device,
            queue,
            config,
            view,
        })
    }

    fn input(&mut self, input: Input, event_loop: &ActiveEventLoop) {
        if let Some(gpu) = self.gpu.as_mut() {
            let screen = (gpu.config.width, gpu.config.height);
            if let Some((sound, _)) = self.sound.as_mut() {
                sound.input(&input);
            }
            if !self.controls.handle(input, &mut gpu.view, screen) {
                event_loop.exit();
            }
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let elapsed = self.last.elapsed();
        self.last = Instant::now();
        // As fast as the channel wants it, if that is on (D-544).
        let tempo = self.gpu.as_ref().map_or(1.0, |gpu| gpu.view.tempo());
        let played = elapsed.mul_f32(tempo);
        if let Err(error) = self.controls.session.advance(played) {
            self.error = Some(error);
            return event_loop.exit();
        }
        let Some(gpu) = self.gpu.as_mut() else { return };
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => return gpu.surface.configure(&gpu.device, &gpu.config),
        };
        let target = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        gpu.view.passed(elapsed);
        if let Some((sound, _)) = self.sound.as_mut() {
            sound.frame(&self.controls, &mut gpu.view);
        }
        gpu.view.foresee(&mut self.controls.session);
        gpu.view.say(self.controls.session.sayings());
        gpu.view.pace(self.controls.session.pace());
        gpu.view.draw(
            self.controls.session.world(),
            &target,
            (gpu.config.width, gpu.config.height),
            self.controls.session.blend(),
            &self.controls.session.status(),
        );
        gpu.queue.present(frame);
        if self
            .titled
            .is_none_or(|titled| titled.elapsed() >= TITLE_INTERVAL)
        {
            gpu.window.set_title(&self.controls.title());
            self.titled = Some(Instant::now());
        }
        if let Some(left) = self.frames_left.as_mut() {
            *left = left.saturating_sub(1);
            if *left == 0 {
                event_loop.exit();
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            match self.open(event_loop) {
                Ok(gpu) => self.gpu = Some(gpu),
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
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
                    self.input(input, event_loop);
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
                    self.input(input, event_loop);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let now = (position.x as f32, position.y as f32);
                if let Some(input) = self.pointer.moved(now) {
                    self.input(input, event_loop);
                }
            }
            WindowEvent::CursorLeft { .. } => self.input(Input::Leave, event_loop),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(position) => position.y as f32 / 40.0,
                };
                self.input(
                    Input::Wheel {
                        lines,
                        at: self.pointer.at(),
                    },
                    event_loop,
                );
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}
