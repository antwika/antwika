//! Loading what the world looks like, and drawing it.

use crate::Framing;
use antwika_domain::world::World;
use antwika_ports::data_source::DataSource;
use antwika_render_wgpu::appearance::{Appearance, parse_appearance};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::scene::Scene;
use antwika_render_wgpu::tileset::{Tileset, parse_tileset};
use antwika_render_wgpu::{Image, Layers, Renderer, render_offscreen};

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

/// Loads an appearance file and its tileset and atlas.
///
/// # Errors
///
/// No appearance, or a file that does not load.
pub fn load_assets(appearance: Option<&str>, data: &dyn DataSource) -> Result<Assets, String> {
    let appearance_path = appearance.ok_or("the composition names no appearance")?;
    let appearance = parse_appearance(&text(data, appearance_path)?)
        .map_err(|e| format!("{appearance_path}: {e}"))?;
    let tileset_path = resolve(appearance_path, &appearance.tileset);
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

/// Joins `relative` to the folder of `file`, removing `.` and `..`.
fn resolve(file: &str, relative: &str) -> String {
    let joined = match file.rsplit_once('/') {
        Some((dir, _)) if !relative.starts_with('/') => format!("{dir}/{relative}"),
        _ => relative.to_string(),
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "." => {}
            ".." if parts
                .last()
                .is_some_and(|last| *last != ".." && !last.is_empty()) =>
            {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// Draws `world` without a window, framed as asked.
///
/// # Errors
///
/// An appearance that does not fit the world, or no GPU.
pub fn screenshot(assets: &Assets, world: &World, options: &Framing) -> Result<Image, String> {
    let mut scene = Scene::new(world, &assets.appearance, &assets.tileset)
        .map_err(|error| format!("{error:?}"))?;
    scene.update(world);
    let size = (options.size.0 as f32, options.size.1 as f32);
    let mut camera = Camera::fit(scene.bounds(), size);
    if let Some(zoom) = options.zoom {
        camera.zoom = zoom;
    }
    if let Some(center) = options.center {
        camera.center = center;
    }
    let background = assets.appearance.background;
    render_offscreen(
        &assets.tileset,
        &assets.atlas,
        background,
        scene.bounds(),
        Layers {
            keys: scene.layers(),
            sprites: scene.sprites(),
        },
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
        let mut scene = Scene::new(world, &assets.appearance, &assets.tileset)
            .map_err(|error| format!("{error:?}"))?;
        scene.update(world);
        let mut renderer = Renderer::new(
            device,
            queue,
            format,
            &assets.tileset,
            &assets.atlas,
            assets.appearance.background,
        );
        renderer.upload(scene.bounds(), scene.layers());
        let camera = Camera::fit(scene.bounds(), (screen.0 as f32, screen.1 as f32));
        Ok(Self {
            scene,
            renderer,
            camera,
        })
    }

    /// Shows the level `by` levels down from the one shown, `by` below
    /// nothing going up (D-84).
    pub fn change_level(&mut self, by: i32) {
        let level = self.scene.shown_level().saturating_add(by);
        self.scene.show_level(level);
    }

    /// The level shown.
    #[must_use]
    pub fn level(&self) -> i32 {
        self.scene.shown_level()
    }

    /// Shows the whole world again.
    pub fn fit(&mut self, screen: (u32, u32)) {
        self.camera = Camera::fit(self.scene.bounds(), (screen.0 as f32, screen.1 as f32));
    }

    /// Draws the current state of `world`, sending only the tiles that
    /// changed since the last frame, and what moves `blend` of the way
    /// from where it was at the tick before to where it is.
    pub fn draw(
        &mut self,
        world: &World,
        target: &wgpu::TextureView,
        screen: (u32, u32),
        blend: f32,
    ) {
        let changed = self.scene.update(world);
        self.renderer.update(self.scene.layers(), &changed);
        self.renderer
            .draw(target, &self.camera, screen, self.scene.sprites(), blend);
    }
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn resolves_paths_against_a_file() {
        assert_eq!(resolve("a/b.ron", "../c"), "c");
        assert_eq!(resolve("a/b.ron", "./c"), "a/c");
        assert_eq!(resolve("x.ron", "t.ron"), "t.ron");
        assert_eq!(resolve("a/b.ron", "/abs/t"), "/abs/t");
        assert_eq!(resolve("../a/b.ron", "../../c"), "../../c");
    }
}
