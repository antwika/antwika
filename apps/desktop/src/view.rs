//! Loading what the world looks like, and drawing it.

use crate::Options;
use antwika_composition::{Instance, resolve};
use antwika_domain::world::World;
use antwika_ports::data_source::DataSource;
use antwika_render_wgpu::appearance::{Appearance, parse_appearance};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::scene::Scene;
use antwika_render_wgpu::tileset::{Tileset, parse_tileset};
use antwika_render_wgpu::{Image, Renderer, render_offscreen};

/// The appearance, the tileset and its atlas.
#[derive(Clone, Debug)]
pub struct Assets {
    /// How entities are drawn.
    pub appearance: Appearance,
    /// The tiles.
    pub tileset: Tileset,
    /// The tiles' pixels.
    pub atlas: Image,
}

fn text(data: &dyn DataSource, path: &str) -> Result<String, String> {
    let bytes = data
        .read(path)
        .map_err(|error| format!("{path}: {}", error.reason))?;
    String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8"))
}

/// Loads the appearance the composition names, and its tileset.
///
/// # Errors
///
/// No appearance in the composition, or a file that does not load.
pub fn load_assets(instance: &Instance, data: &dyn DataSource) -> Result<Assets, String> {
    let relative = instance
        .composition
        .appearance
        .as_deref()
        .ok_or("the composition names no appearance")?;
    let appearance_path = resolve(&instance.path, relative);
    let appearance = parse_appearance(&text(data, &appearance_path)?)
        .map_err(|e| format!("{appearance_path}: {e}"))?;
    let tileset_path = resolve(&appearance_path, &appearance.tileset);
    let tileset =
        parse_tileset(&text(data, &tileset_path)?).map_err(|e| format!("{tileset_path}: {e}"))?;
    let atlas_path = resolve(&tileset_path, &tileset.image);
    let bytes = data
        .read(&atlas_path)
        .map_err(|error| format!("{atlas_path}: {}", error.reason))?;
    let atlas = Image::from_png(&bytes).map_err(|e| format!("{atlas_path}: {e}"))?;
    Ok(Assets {
        appearance,
        tileset,
        atlas,
    })
}

/// Draws `world` without a window, as the options say.
///
/// # Errors
///
/// An appearance that does not fit the world, or no GPU.
pub fn screenshot(assets: &Assets, world: &World, options: &Options) -> Result<Image, String> {
    let scene = Scene::new(world, &assets.appearance, &assets.tileset)
        .map_err(|error| format!("{error:?}"))?;
    let size = (options.size.0 as f32, options.size.1 as f32);
    let mut camera = Camera::fit(scene.bounds(), size);
    if let Some(zoom) = options.zoom {
        camera.zoom = zoom;
    }
    if let Some(center) = options.center {
        camera.center = center;
    }
    let keys = scene.keys(world);
    let background = assets.appearance.background;
    render_offscreen(
        &assets.tileset,
        &assets.atlas,
        background,
        scene.bounds(),
        &keys,
        &camera,
        options.size,
    )
}

/// A window's drawing: the scene, the renderer and the camera.
pub struct View {
    scene: Scene,
    renderer: Renderer,
    /// Where the view looks.
    pub camera: Camera,
}

impl View {
    /// Prepares drawing `world` to targets of `format`.
    ///
    /// # Errors
    ///
    /// An appearance that does not fit the world.
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        assets: &Assets,
        world: &World,
        screen: (u32, u32),
    ) -> Result<Self, String> {
        let scene = Scene::new(world, &assets.appearance, &assets.tileset)
            .map_err(|error| format!("{error:?}"))?;
        let renderer = Renderer::new(
            device,
            queue,
            format,
            &assets.tileset,
            &assets.atlas,
            assets.appearance.background,
        );
        let camera = Camera::fit(scene.bounds(), (screen.0 as f32, screen.1 as f32));
        Ok(Self {
            scene,
            renderer,
            camera,
        })
    }

    /// Shows the whole world again.
    pub fn fit(&mut self, screen: (u32, u32)) {
        self.camera = Camera::fit(self.scene.bounds(), (screen.0 as f32, screen.1 as f32));
    }

    /// Draws the current state of `world`.
    pub fn draw(&mut self, world: &World, target: &wgpu::TextureView, screen: (u32, u32)) {
        self.renderer
            .upload(self.scene.bounds(), &self.scene.keys(world));
        self.renderer.draw(target, &self.camera, screen);
    }
}
