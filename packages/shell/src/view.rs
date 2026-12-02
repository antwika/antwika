//! Loading what the world looks like, and drawing it.

use crate::Framing;
use crate::controls::Input;
use crate::sheet::{frame, paint, panel, pick, place, sheet};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_gui::{Event, Laid, Response, Scroll, lay, respond};
use antwika_ports::data_source::DataSource;
use antwika_render_wgpu::appearance::{Appearance, Inspect, parse_appearance};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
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
            overlay: &Overlay::default(),
        },
        &camera,
        options.size,
    )
}

/// A window's drawing: the scene, the renderer and the camera, and what
/// is picked, whose sheet it shows (D-93).
pub struct View {
    scene: Scene,
    renderer: Renderer,
    /// Where the view looks.
    pub camera: Camera,
    position: String,
    inspect: Option<Inspect>,
    picked: Option<Entity>,
    /// The sheet's panel as last laid out, and how far it is scrolled
    /// (D-94).
    laid: Option<Laid>,
    scroll: Scroll,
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
            position: assets.appearance.position.clone(),
            inspect: assets.appearance.inspect.clone(),
            picked: None,
            laid: None,
            scroll: Scroll::default(),
        })
    }

    /// Picks what is under the pixel `pixel` on the level shown, if the
    /// appearance has a sheet for it; otherwise picks nothing.
    pub fn pick(&mut self, world: &World, pixel: (f32, f32), screen: (u32, u32)) {
        let at = self
            .camera
            .world_at(pixel, (screen.0 as f32, screen.1 as f32));
        let tile = (at.0.floor() as i32, at.1.floor() as i32);
        let level = self.level();
        self.picked = self
            .inspect
            .as_ref()
            .and_then(|inspect| pick(world, inspect, &self.position, tile, level));
        self.scroll = Scroll::default();
    }

    /// Offers `input` to the panel on screen: whether it took it, as it
    /// takes all that is over it. A click on its close box puts it away.
    pub fn offer(&mut self, input: &Input) -> bool {
        let event = match *input {
            Input::Wheel { lines, at } => Event::Wheel { lines, at },
            Input::Click(at) => Event::Click(at),
            Input::Drag { by, at } => Event::Drag { by, at },
            Input::Key(_) | Input::KeyUp(_) => return false,
        };
        let response = self.laid.as_ref().map_or(Response::Ignored, |laid| {
            respond(laid, &mut self.scroll, event)
        });
        if response == Response::Close {
            self.unpick();
        }
        response != Response::Ignored
    }

    /// The sheet's panel as last drawn, if one is open.
    #[must_use]
    pub fn panel(&self) -> Option<&Laid> {
        self.laid.as_ref()
    }

    /// What is picked.
    #[must_use]
    pub fn picked(&self) -> Option<Entity> {
        self.picked
    }

    /// Picks nothing.
    pub fn unpick(&mut self) {
        self.picked = None;
        self.laid = None;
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
        let lines = self
            .inspect
            .as_ref()
            .zip(self.picked)
            .and_then(|(inspect, picked)| sheet(world, inspect, picked));
        let screen_size = (screen.0 as f32, screen.1 as f32);
        self.laid = lines.map(|lines| lay(&panel(&lines), screen_size, &mut self.scroll));
        let mut overlay = Overlay::default();
        // A frame round what is picked, if it is on the level shown.
        let placed = self
            .inspect
            .as_ref()
            .zip(self.picked)
            .and_then(|(inspect, picked)| place(world, inspect, &self.position, picked))
            .filter(|&(_, level)| level == self.level());
        if let Some(((x, y), _)) = placed {
            let camera = &self.camera;
            let corner = (
                (x - camera.center.0) * camera.zoom + screen.0 as f32 / 2.0,
                (y - camera.center.1) * camera.zoom + screen.1 as f32 / 2.0,
            );
            frame(&mut overlay, corner, camera.zoom);
        }
        // The panel over all else.
        if let Some(laid) = &self.laid {
            paint(&mut overlay, &laid.paints);
        }
        self.renderer.draw(
            target,
            &self.camera,
            screen,
            self.scene.sprites(),
            blend,
            &overlay,
        );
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
