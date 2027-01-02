//! Loading what the world looks like, and drawing it.

use crate::Framing;
use crate::broadcast::{Alerts, Director};
use crate::burst::Stains;
use crate::card::{Dials, Settings};
use crate::controls::Input;
use crate::insight::Almanac;
use crate::sheet::{pick_all, pick_drawn};
use crate::ui::{Open, Ui};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_gui::Laid;
use antwika_ports::data_source::DataSource;
use antwika_render_wgpu::appearance::{Appearance, Inspect, parse_appearance, parse_moves};
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::figure::{Book, Figures, parse_figures, parse_models};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::scene::Scene;
use antwika_render_wgpu::season::Turning;
use antwika_render_wgpu::shadow::{Lit, Solid};
use antwika_render_wgpu::tileset::{Tileset, parse_tileset};
use antwika_render_wgpu::tongue::{Tongue, fill, parse_tongue, say, speak};
use antwika_render_wgpu::{Image, Layers, Renderer, render_offscreen};
use std::rc::Rc;

/// The appearance, the tileset and its atlas.
#[derive(Clone, Debug)]
pub struct Assets {
    /// How entities are drawn.
    pub appearance: Appearance,
    /// The tiles.
    pub tileset: Tileset,
    /// The tiles' pixels.
    pub atlas: Image,
    /// The creatures of pieces, if the appearance has any (D-559).
    pub figures: Option<Rc<Book>>,
    /// What is written, in every language there is (D-710).
    pub words: Words,
}

/// What is written (D-710): the appearance's file, which is in English, the languages
/// there are beside that, and what whoever looks at it speaks, as the browser or the
/// system has it: `ko-KR`.
#[derive(Clone, Debug, Default)]
pub struct Words {
    source: String,
    tongues: Vec<Rc<Tongue>>,
    /// Empty, for English.
    pub locale: String,
}

/// The folder of the languages' files, beside the appearance's.
const TONGUES: &str = "lang";

impl Words {
    /// The languages that `appearance`'s folder in `data` has a file for, by their names;
    /// none, if it has no such folder.
    fn load(source: &str, appearance: &str, data: &dyn DataSource) -> Result<Self, String> {
        let folder = resolve(appearance, TONGUES);
        let files = data.list(&folder).unwrap_or_default();
        let files = files.iter().filter(|name| name.ends_with(".ron"));
        let tongues = files.map(|name| {
            let path = format!("{folder}/{name}");
            let tongue = parse_tongue(&text(data, &path)?);
            tongue.map(Rc::new).map_err(|e| format!("{path}: {e}"))
        });
        Ok(Self {
            source: source.to_string(),
            tongues: tongues.collect::<Result<_, _>>()?,
            locale: String::new(),
        })
    }

    /// The language of `locale`, if there is one beside English: `ko-KR`, `ko_KR.UTF-8`
    /// and `ko` are all Korean.
    #[must_use]
    pub fn tongue(&self, locale: &str) -> Option<Rc<Tongue>> {
        let is = |code: &str| self.tongues.iter().find(|it| it.code == code).cloned();
        is(locale).or_else(|| is(locale.split(['-', '_', '.']).next()?))
    }

    /// All there are, English first: each its code, and its name in itself.
    fn all(&self) -> Vec<(String, String)> {
        let english = ("en".to_string(), "English".to_string());
        let others = self.tongues.iter();
        let others = others.map(|it| (it.code.clone(), it.name.clone()));
        std::iter::once(english).chain(others).collect()
    }

    /// Has all be written in `tongue` from now on, `inspect` with it.
    fn speak(&self, tongue: Option<Rc<Tongue>>, inspect: &mut Option<Inspect>) {
        speak(tongue);
        // It was read before, as it is.
        let read = parse_appearance(&self.source).ok();
        fn calls(it: &mut Inspect) -> Option<&mut antwika_render_wgpu::appearance::Calls> {
            let deeper = it.broadcast.as_mut()?.deeper.as_mut()?;
            Some(&mut deeper.fights.calls)
        }
        // The moves of a fight are of another file.
        let had = inspect.as_mut().and_then(calls).map(|it| it.moves.clone());
        let read = read.and_then(|it| it.inspect).map(|mut read| {
            let to = calls(&mut read).zip(had);
            to.into_iter().for_each(|(calls, had)| calls.moves = had);
            read
        });
        *inspect = read.or_else(|| inspect.take());
    }
}

impl Assets {
    /// The inspection in the language of whoever looks at it, which is spoken from now
    /// on.
    fn spoken(&self) -> Option<Inspect> {
        let mut inspect = self.appearance.inspect.clone();
        match self.words.tongue(&self.words.locale) {
            None => speak(None),
            tongue => self.words.speak(tongue, &mut inspect),
        }
        inspect
    }

    /// What the seasons are to make of its tiles (D-662).
    pub(crate) fn turning(&self) -> Turning {
        Turning::new(self.appearance.seasons.as_ref(), &self.tileset, &self.atlas)
    }

    /// The scene of `world` with these.
    ///
    /// # Errors
    ///
    /// An appearance that does not fit the world.
    pub fn scene(&self, world: &World) -> Result<Scene, String> {
        let wrong = |error| format!("{error:?}");
        let scene = Scene::new(world, &self.appearance, &self.tileset).map_err(wrong)?;
        let Some(book) = &self.figures else {
            return Ok(scene);
        };
        scene
            .figured(world, &self.appearance, &self.tileset, Rc::clone(book))
            .map_err(wrong)
    }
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
    let source = text(data, appearance_path)?;
    let mut appearance =
        parse_appearance(&source).map_err(|e| format!("{appearance_path}: {e}"))?;
    let words = Words::load(&source, appearance_path, data)?;
    // What the moves of a fight are called, as the game lists them (D-688).
    let cast = appearance.inspect.as_mut();
    let deeper = cast.and_then(|it| it.broadcast.as_mut()?.deeper.as_mut());
    let calls = deeper.map(|deeper| &mut deeper.fights.calls);
    if let Some(calls) = calls.filter(|calls| !calls.listed.is_empty()) {
        let path = resolve(appearance_path, &calls.listed);
        let moves = parse_moves(&text(data, &path)?);
        calls.moves = moves.map_err(|e| format!("{path}: {e}"))?;
    }
    let tileset_path = resolve(appearance_path, &appearance.tileset);
    let tileset =
        parse_tileset(&text(data, &tileset_path)?).map_err(|e| format!("{tileset_path}: {e}"))?;
    let atlas_path = resolve(&tileset_path, &tileset.image);
    let bytes = data
        .read(&atlas_path)
        .map_err(|error| format!("{atlas_path}: {}", error.reason))?;
    let mut atlas = Image::from_png(&bytes).map_err(|e| format!("{atlas_path}: {e}"))?;
    brightened(&mut atlas, appearance.brighten);
    let mut figures = None;
    if !appearance.figures.is_empty() {
        let path = resolve(appearance_path, &appearance.figures);
        let tones = tones(appearance.brighten);
        let file = parse_figures(&text(data, &path)?);
        let file = file.and_then(|file| modelled(file, data, &path));
        let book = file
            .and_then(|file| Book::new(file, &tileset, &atlas, |tone| tones[usize::from(tone)]));
        figures = Some(Rc::new(book.map_err(|e| format!("{path}: {e}"))?));
    }
    Ok(Assets {
        figures,
        appearance,
        tileset,
        atlas,
        words,
    })
}

/// The figures of `path` with the models it names, if any (D-593).
fn modelled(mut file: Figures, data: &dyn DataSource, path: &str) -> Result<Figures, String> {
    let models = std::mem::take(&mut file.models);
    if models.is_empty() {
        return Ok(file);
    }
    let models = resolve(path, &models);
    let made = parse_models(&text(data, &models)?).map_err(|e| format!("{models}: {e}"))?;
    file.with(made)
}

/// Each tone brighter by `by` hundredths, the middle ones the most (D-544).
fn tones(by: u32) -> Vec<u8> {
    let power = 1.0 / (1.0 + by as f32 / 100.0);
    let of = |value: u8| ((f32::from(value) / 255.0).powf(power) * 255.0).round() as u8;
    (0..=255).map(of).collect()
}

/// `image` brighter by `by` hundredths (D-544).
fn brightened(image: &mut Image, by: u32) {
    let tones = tones(by);
    for pixel in image
        .rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .filter(|_| by > 0)
    {
        for value in &mut pixel[..3] {
            *value = tones[usize::from(*value)];
        }
    }
}

/// `overlay`, under it what flies where something just happened (D-562), and what
/// of it has come to lie, which is under whoever walks there (D-573).
fn flying(
    overlay: Overlay,
    stains: &mut Stains,
    eyes: Option<crate::Eyes<'_>>,
    (camera, size, level): (&Camera, (u32, u32), i32),
    (blend, passed): (f32, f32),
    drawn: &dyn Fn(Entity) -> Option<(f32, f32)>,
) -> (Overlay, Overlay) {
    let mut layers = <(Overlay, Overlay)>::default();
    let size = (size.0 as f32, size.1 as f32);
    eyes.iter().for_each(|eyes| {
        let sight = (camera, size, level);
        crate::burst::bursts(&mut layers, stains, eyes, sight, blend, drawn);
    });
    let (decals, mut flies) = layers;
    let brawls = eyes
        .as_ref()
        .is_some_and(|eyes| crate::burst::brawls(eyes, (camera, size, level)));
    // Closing in, and opening again after (D-611).
    let to = f32::from(u8::from(brawls));
    stains.tunnel += (to - stains.tunnel) * (1.0 - (-2.5 * passed).exp());
    if stains.tunnel > 0.01 {
        flies.tunnel(size, stains.tunnel * 0.8);
    }
    flies.append(overlay);
    (flies, decals)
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

/// How many ticks what no light goes through is kept.
const WALLED: u64 = 10;

/// What no light goes through on `level` (D-599), within `bounds`.
fn walls(
    eyes: Option<crate::Eyes<'_>>,
    level: i32,
    bounds: antwika_render_wgpu::scene::Bounds,
) -> Rc<Solid> {
    let (wide, high) = (bounds.width as i32 / 2, bounds.height as i32 / 2);
    let middle = (bounds.x + wide, bounds.y + high);
    let solid = eyes.map(|eyes| eyes.solids(middle, wide.max(high) + 1, level));
    Rc::new(Solid::new(&solid.unwrap_or_default()))
}

/// What lights level `level` of `world`, each light where it is `drawn`, and how dark
/// it is elsewhere, if the inspection says it is dark there (D-427).
fn lit(
    world: &World,
    inspect: Option<&Inspect>,
    position: &str,
    (level, walls): (i32, &Rc<Solid>),
    drawn: impl Fn(Entity) -> Option<(f32, f32)>,
) -> Lit {
    let Some((inspect, lighting)) = inspect
        .and_then(|inspect| Some((inspect, inspect.lighting.as_ref()?)))
        .filter(|(_, lighting)| level > lighting.below)
    else {
        return Lit::default();
    };
    let lights = crate::sheet::lights(world, inspect, position, level).into_iter();
    Lit {
        // Where it is drawn: one not drawn lights nothing seen.
        lights: lights
            .filter_map(|(entity, radius)| Some((drawn(entity)?, radius)))
            .collect(),
        dark: Some(lighting.dark),
        solid: Rc::clone(walls),
    }
}

/// `overlay`, under it the dark where no light of `lit` reaches (D-427).
fn darkened(overlay: Overlay, lit: &Lit, camera: &Camera, screen: (u32, u32)) -> Overlay {
    let Some(much) = lit.dark else {
        return overlay;
    };
    let mut dark = Overlay::default();
    crate::ui::darkness(&mut dark, lit, camera, screen, much);
    dark.append(overlay);
    dark
}

/// What the picked carries, drawn in `overlay` as boxes left of its
/// sheet, if a sheet is open and the inspection reads an inventory
/// (D-427), and under them what it makes, if it is at work the
/// inspection's making names (D-442); on a screen with no room left of
/// the sheet, a phone's with it along the bottom, over it at its right
/// (D-441). As large as the panels on a screen of `screen` pixels. A
/// thing in it under the pointer is told of, its name and what its sheet
/// says of it, in a box by the pointer (D-461); and the screen it covers
/// is the ui's to know, so that no tile under it is glanced at too.
fn carried(
    overlay: &mut Overlay,
    ui: &mut Ui,
    inspect: Option<&Inspect>,
    world: &World,
    scene: &Scene,
    screen: (u32, u32),
) {
    ui.cover(None);
    let Some(frame) = ui.sheet_laid().map(|laid| laid.frame) else {
        return;
    };
    let picked = inspect.zip(ui.picked());
    let places =
        picked.and_then(|(inspect, picked)| crate::sheet::inventory(world, inspect, picked));
    // And what it makes, under what it carries (D-442).
    let making = picked.and_then(|(inspect, picked)| {
        Some((
            crate::sheet::making(world, inspect, picked)?,
            inspect.making.as_ref()?,
        ))
    });
    let panels = antwika_gui::unit((screen.0 as f32, screen.1 as f32));
    let gap = 4.0 * panels;
    // Over the sheet of a tall screen, in a strip as wide as it (D-471).
    let tall = screen.1 > screen.0;
    let boxes = crate::ui::Boxes {
        panels,
        across: tall.then_some(frame.w),
    };
    let carrying = places.as_ref().map_or((0.0, 0.0), |places| {
        crate::ui::inventory_size(places, boxes)
    });
    let made = making
        .as_ref()
        .map_or((0.0, 0.0), |(made, _)| crate::ui::making_size(made, panels));
    let between = if carrying.1 > 0.0 && made.1 > 0.0 {
        gap
    } else {
        0.0
    };
    let size = (carrying.0.max(made.0), carrying.1 + between + made.1);
    if size.1 <= 0.0 {
        return;
    }
    let at = inventory_at(frame, size, panels);
    // Not over a board beside it: that is read, and closed, first (D-544).
    let over = ui.board_laid().is_some_and(|board| {
        let board = board.frame;
        at.0 - size.0 < board.x + board.w && at.1 < board.y + board.h && !tall
    });
    if over {
        return;
    }
    let below = (at.0, at.1 + carrying.1 + between);
    ui.cover(Some(antwika_gui::Rect {
        x: at.0 - size.0,
        y: at.1,
        w: size.0,
        h: size.1,
    }));
    places.as_ref().map(|places| {
        crate::ui::inventory(overlay, places, at, boxes, |thing| {
            let tile = scene.icon(world, thing.slot)?;
            Some((tile, scene.picture(tile)))
        })
    });
    // Named by what it makes, its first thing (D-467).
    let title = making
        .as_ref()
        .zip(inspect)
        .map_or_else(String::new, |((made, _), inspect)| {
            if let Some(title) = &made.title {
                return title.clone();
            }
            let first = made
                .makes
                .first()
                .map(|&(kind, _)| crate::sheet::kind_name(inspect, kind));
            let name = first.map(|name| fill("making {name}", &[("name", &name)]));
            name.unwrap_or_else(|| say("making"))
        });
    making.as_ref().map(|(making, setting)| {
        crate::ui::making(overlay, making, &title, below, panels, |kind| {
            scene.icon_of(world, &setting.kind.0, kind)
        })
    });
    // What the pointer is over, last, over the boxes: a thing carried,
    // or a kind of what is made (D-466).
    let size = (screen.0 as f32, screen.1 as f32);
    let made = ui.hover().zip(making.as_ref()).zip(inspect);
    if let Some(((pointer, (making, _)), inspect)) = made {
        let kinds = making.takes.iter().chain(&making.makes);
        let told: Vec<Vec<String>> = kinds
            .map(|&(kind, count)| crate::sheet::kind_details(world, inspect, kind, count))
            .collect();
        crate::ui::making_told(overlay, making, (below, panels), pointer, size, &told);
    }
    let told = ui.hover().zip(places.as_ref()).zip(inspect);
    if let Some(((pointer, places), inspect)) = told {
        let tell = |thing| crate::sheet::details(world, inspect, thing);
        crate::ui::inventory_told(overlay, places, (at, boxes), pointer, size, tell);
    }
}

/// Where an inventory of `size` goes beside a sheet laid in `frame`, its
/// top right: left of it where there is room, else over it at its right
/// (D-441).
fn inventory_at(frame: antwika_gui::Rect, size: (f32, f32), panels: f32) -> (f32, f32) {
    let gap = 4.0 * panels;
    if frame.x - gap >= size.0 {
        (frame.x - gap, frame.y)
    } else {
        (frame.x + frame.w, (frame.y - gap - size.1).max(0.0))
    }
}

/// Draws `world` without a window, framed as asked.
///
/// # Errors
///
/// An appearance that does not fit the world, or no GPU.
pub fn screenshot(assets: &Assets, world: &World, options: &Framing) -> Result<Image, String> {
    let mut scene = assets.scene(world)?;
    scene.show_level(options.level);
    scene.update(world);
    scene.pose(1.0);
    let size = (options.size.0 as f32, options.size.1 as f32);
    let mut camera = Camera::fit(scene.start(), size);
    if let Some(zoom) = options.zoom {
        camera.zoom = zoom;
    }
    if let Some(center) = options.center {
        camera.center = center;
    }
    // What a player would see over it: what the options pick, open and
    // point at (D-146).
    let inspect = assets.spoken();
    let inspect = inspect.as_ref();
    let position = &assets.appearance.position;
    let mut ui = Ui::default();
    if let Some((x, y)) = options.pick {
        let here = inspect.map_or_else(Vec::new, |inspect| {
            pick_all(world, inspect, position, (x, y), options.level)
        });
        ui.click(&here);
    }
    if let Some(key) = options.open.as_deref() {
        // A map over the ground, or the figures over time (D-420), or a
        // board.
        if let Some(at) =
            inspect.and_then(|inspect| inspect.heats.iter().position(|heat| heat.key == key))
        {
            ui.heat = Some(at);
        } else if inspect.is_some_and(|inspect| !inspect.graphs.is_empty() && inspect.graphs == key)
        {
            ui.graphs = true;
        } else if let Some(open) = opening(inspect, key) {
            ui.toggle(open);
        }
    }
    if let Some(at) = options.hover {
        ui.offer(&Input::Hover(at));
    }
    (ui.ties, ui.tie_phase) = tied(world, inspect, position, options.level, &scene, 1.0);
    let session = fill("tick {tick}", &[("tick", &world.tick().to_string())]);
    let mut overlay = ui.overlay(
        world,
        inspect,
        position,
        &camera,
        options.size,
        options.level,
        &session,
    );
    carried(&mut overlay, &mut ui, inspect, world, &scene, options.size);
    // And what a player would have been alerted of of late (D-540).
    if let Some(eyes) = crate::eyes(world, inspect, position) {
        let alerts = Alerts::of_late(&eyes);
        let view = (&camera, size, options.level);
        alerted(
            &mut overlay,
            &eyes,
            &alerts,
            view,
            (ui.sides(size.0), ui.bar_height()),
            &|entity| scene.drawn_at(entity, 0.0),
            &|look| looked(&scene, world, inspect, look),
        );
    }
    let walls = walls(
        crate::eyes(world, inspect, position),
        options.level,
        scene.bounds(),
    );
    let lit = lit(
        world,
        inspect,
        position,
        (options.level, &walls),
        |entity| scene.drawn_at(entity, 0.0),
    );
    let overlay = darkened(overlay, &lit, &camera, options.size);
    let (overlay, decals) = flying(
        overlay,
        &mut Stains::default(),
        crate::eyes(world, inspect, position),
        (&camera, options.size, options.level),
        (0.0, 9.0),
        &|entity| scene.drawn_at(entity, 0.0),
    );
    let background = assets.appearance.background;
    render_offscreen(
        &assets.tileset,
        &assets
            .turning()
            .whole(world, &assets.tileset, assets.atlas.clone()),
        background,
        scene.bounds(),
        Layers {
            keys: scene.layers(),
            sprites: scene.sprites(),
            pictures: &scene.pictured(),
            decals: (&decals, scene.floor()),
            lit: Some(&lit),
            overlay: &overlay,
            cut: None,
        },
        &camera,
        options.size,
    )
}

/// Plays `session`'s channel (D-541) without a window for `seconds`, at one
/// tick a frame, as at its own pace, from where the world is: a picture every
/// `every` seconds, each given to `picture` with its number, and each thing
/// shown and what was said of it, a line each, in order.
///
/// # Errors
///
/// An appearance with no channel, or that does not fit the world, no GPU, or
/// a tick that fails.
pub fn televised(
    assets: &Assets,
    session: &mut crate::Session,
    size: (u32, u32),
    (seconds, every): (f32, f32),
    mut picture: impl FnMut(usize, &Image) -> Result<(), String>,
) -> Result<Vec<String>, String> {
    let inspect = assets.spoken();
    let inspect = inspect.as_ref();
    let position = &assets.appearance.position;
    let mut scene = assets.scene(session.world())?;
    let screen = (size.0 as f32, size.1 as f32);
    let none = "the appearance has no channel";
    let mut director = {
        let eyes = crate::eyes(session.world(), inspect, position).ok_or(none)?;
        Director::new(&eyes, Camera::fit(scene.start(), screen), 0)
    };
    let clock = inspect
        .and_then(|inspect| inspect.broadcast.as_ref())
        .map_or(1, |cast| cast.clock.max(1));
    let frame = 1.0 / clock as f32;
    let (mut said, mut pictures) = (Vec::new(), 0_usize);
    let (mut stains, mut dials) = (Stains::default(), Dials::default());
    let mut on: Option<(crate::Event, String)> = None;
    let mut sync = Sync::default();
    let mut heard = session.world().tick();
    let mut due = 0.0_f32;
    for at in 0..(seconds * clock as f32) as u32 {
        // As fast as the channel wants it (D-544); and ahead little by little, as
        // in a window, where it does a tick a frame.
        let ahead = crate::broadcast::DELAY as usize * clock as usize;
        session.foresee(ahead.min((at as usize + 1) * 4));
        rolls(&mut director, session, (inspect, position));
        heard = heard.max(session.world().tick());
        due += director.tempo();
        if due >= 1.0 {
            session.run(1)?;
            due -= 1.0;
        }
        let world = session.world();
        let ahead = session.ahead();
        let ahead = ahead.and_then(|ahead| crate::eyes(ahead, inspect, position));
        ahead
            .iter()
            .for_each(|ahead| director.foresee(ahead, world.tick()));
        let eyes = crate::eyes(world, inspect, position).ok_or(none)?;
        director.hear(&eyes, &eyes.events(heard, world.tick()));
        let place = |_| None;
        let seen = director.step(&eyes, frame, screen, &place);
        let (camera, level) = seen.unwrap_or((Camera::fit(scene.start(), screen), 0));
        let time = at as f32 * frame;
        let opened = director.bout().filter(|bout| bout.1 < frame);
        let opened = opened.map(|(bill, _)| match &bill.cry {
            Some(cry) => format!("{} {cry}", bill.names.join(" ").trim()),
            None => bill.names.join(" VS "),
        });
        said.extend(opened.map(|names| format!("{time:>5.1}s L{level} [{names}]")));
        let shot = director.shot().filter(|_| director.replaying().is_none());
        shot.into_iter().for_each(|shot| sync.watch(&eyes, shot));
        sync.paces(&director);
        let again = director.replaying().filter(|it| it.1 <= frame * 1.5);
        said.extend(again.map(|(event, _)| format!("{time:>5.1}s L{} [REPLAY]", event.level)));
        said.extend(
            shot.into_iter()
                .flat_map(|shot| said_of(shot, &mut on, time)),
        );
        bouts(Some(&mut director), &scene, world, screen);
        if time < pictures as f32 * every {
            continue;
        }
        scene.show_level(level);
        scene.update(world);
        scene.pose(1.0);
        let bout = bouts(Some(&mut director), &scene, world, screen);
        let mut overlay = Overlay::default();
        let faces = |look: crate::Look| looked(&scene, world, inspect, look);
        aired(&mut overlay, &eyes, &director, screen, &faces);
        geared(&mut overlay, &mut dials, &eyes, &director, (screen, every));
        let walls = walls(crate::eyes(world, inspect, position), level, scene.bounds());
        let lit = lit(world, inspect, position, (level, &walls), |entity| {
            scene.drawn_at(entity, 1.0)
        });
        let overlay = darkened(overlay, &lit, &camera, size);
        let (overlay, decals) = flying(
            overlay,
            &mut stains,
            crate::eyes(world, inspect, position),
            (&camera, size, level),
            (1.0, every),
            &|entity| scene.drawn_at(entity, 1.0),
        );
        let image = render_offscreen(
            &assets.tileset,
            &assets
                .turning()
                .whole(world, &assets.tileset, assets.atlas.clone()),
            assets.appearance.background,
            scene.bounds(),
            Layers {
                keys: scene.layers(),
                sprites: scene.sprites(),
                pictures: &scene.pictured(),
                decals: (&decals, scene.floor()),
                lit: Some(&lit),
                overlay: &overlay,
                cut: bout.as_ref().map(crate::versus::Bout::cut),
            },
            &camera,
            size,
        )?;
        picture(pictures, &image)?;
        pictures += 1;
    }
    said.push(sync.pace(seconds));
    said.extend(sync.told(clock));
    Ok(said)
}

/// How well what is said goes with what is seen (D-585): for each thing that
/// happened, how many ticks after it the first word on it came; and of what goes
/// on, for how many of the ticks its first line was on it did.
#[derive(Debug, Default)]
struct Sync {
    last: Option<(crate::Of, Entity, u64)>,
    events: Vec<i64>,
    /// Each by its title: for how many ticks it went on, and of how many.
    scenes: Vec<(String, u32, u32)>,
    /// How fast it goes for who watches: how many shots there were, how many times it
    /// went to somebody else, to another level, and how many words it said.
    shots: u32,
    turns: u32,
    dives: u32,
    words: usize,
    paced: Paced,
}

/// What was on last, for how fast it goes: whom it was of, its line, and whether it
/// was on its way to another level.
#[derive(Debug, Default)]
struct Paced {
    of: Option<(crate::Of, Entity, u64)>,
    who: Option<Entity>,
    line: String,
    dives: bool,
}

impl Sync {
    fn watch(&mut self, eyes: &crate::Eyes<'_>, shot: &crate::Shot) {
        let event = shot.event;
        let (line, _) = shot.line();
        // While it is read, by whoever it is of: the opening is of nobody.
        let read = shot.age < crate::broadcast::reading(line);
        let first = shot.lines.first().is_some_and(|first| first == line);
        if line.is_empty() || !first || !read || shot.title == eyes.cast.channel.to_uppercase() {
            return;
        }
        let is = (event.of, event.who, event.when);
        let new = self.last.replace(is) != Some(is);
        match event.of {
            crate::Of::Story(_) if new => {
                let late = eyes.world.tick().cast_signed() - event.when.cast_signed();
                self.events.push(late);
            }
            crate::Of::Scene(at) if at < eyes.cast.scenes.len() => {
                let going = eyes.scenes();
                let on = going
                    .iter()
                    .any(|it| (it.of, it.who) == (event.of, event.who));
                if new {
                    self.scenes.push((shot.title.clone(), 0, 0));
                }
                self.scenes.iter_mut().last().into_iter().for_each(|it| {
                    it.1 += u32::from(on);
                    it.2 += 1;
                });
            }
            _ => {}
        }
    }

    /// Counts how fast it goes, whatever it shows (D-683).
    fn paces(&mut self, director: &Director) {
        let dives = director.travel().is_some_and(|way| way.age < way.lasts);
        self.dives += u32::from(dives && !self.paced.dives);
        self.paced.dives = dives;
        let shot = director.shot().filter(|shot| !shot.line().0.is_empty());
        let Some(shot) = shot.filter(|_| director.replaying().is_none()) else {
            return;
        };
        let event = shot.event;
        let is = Some((event.of, event.who, event.when));
        self.shots += u32::from(self.paced.of != is);
        self.paced.of = is;
        let who = Some(event.who).filter(|&who| who != Entity::NONE);
        let before = self.paced.who;
        self.turns += u32::from(who.is_some() && before.is_some() && who != before);
        self.paced.who = who.or(before);
        let line = shot.line().0;
        if self.paced.line != line {
            self.words += line.split_whitespace().count();
            self.paced.line = line.to_string();
        }
    }

    /// How fast it went, over so many seconds.
    fn pace(&self, seconds: f32) -> String {
        let each = |many: f32| many * 60.0 / seconds.max(1.0);
        format!(
            "pace: {:.1} shots, {:.1} turns to somebody else, {:.1} levels and {:.0} words a minute",
            each(self.shots as f32),
            each(self.turns as f32),
            each(self.dives as f32),
            each(self.words as f32)
        )
    }

    fn told(&self, clock: u32) -> Vec<String> {
        let seconds = |ticks: i64| ticks as f32 / clock as f32;
        let each: Vec<String> = self
            .events
            .iter()
            .map(|&late| format!("{:+.1}", seconds(late)))
            .collect();
        let (seen, of) = self
            .scenes
            .iter()
            .fold((0, 0), |sum, it| (sum.0 + it.1, sum.1 + it.2));
        let each_on = self.scenes.iter();
        let each_on = each_on.map(|it| format!("{} {}/{}", it.0, it.1, it.2));
        let each_on: Vec<String> = each_on.collect();
        vec![
            format!(
                "sync: {} events told, seconds after: {}",
                each.len(),
                each.join(" ")
            ),
            format!(
                "sync: what goes on did for {seen} of {of} ticks of its line; {}",
                each_on.join(", ")
            ),
        ]
    }
}

/// Has `session` show the moment `director` cuts to (D-585), or goes back to, to
/// show something again (D-581), or then goes on from.
fn rolls(
    director: &mut Director,
    session: &mut crate::Session,
    (inspect, position): (Option<&Inspect>, &str),
) {
    director.reels(session.tape());
    let eyes = crate::eyes(session.world(), inspect, position);
    let clock = eyes.as_ref().map_or(1, |eyes| eyes.cast.clock.max(1));
    let now = session.world().tick();
    let resumes = eyes.as_ref().and_then(|eyes| director.resumes(eyes));
    let (cuts, recalls) = (director.cuts(), director.recalls(clock));
    if let Some(tick) = cuts {
        let could = session.seek(tick);
        director.cut(could);
    } else if let Some(tick) = resumes {
        session.seek(tick);
    } else if let Some(tick) = recalls {
        let could = session.seek(tick);
        let eyes = crate::eyes(session.world(), inspect, position);
        let eyes = eyes.iter();
        eyes.for_each(|eyes| director.replays(could, (tick, now), eyes));
    }
}

/// What a script has of `shot`, `time` seconds in, if it says something else
/// than what was `on`: a line of what it is, if that is new, and what it says.
fn said_of(shot: &crate::Shot, on: &mut Option<(crate::Event, String)>, time: f32) -> Vec<String> {
    let of = |event: &crate::Event| (event.of, event.who, event.when);
    let line = shot.line().0.to_string();
    if line.is_empty() {
        return Vec::new();
    }
    let before = on.replace((shot.event, line.clone()));
    let before = before.filter(|(event, _)| of(event) == of(&shot.event));
    if before.as_ref().is_some_and(|(_, said)| *said == line) {
        return Vec::new();
    }
    let level = shot.event.level;
    let head = format!("{time:>5.1}s L{level} [{}] {}", shot.title, shot.link);
    let head = before.is_none().then_some(head);
    head.into_iter()
        .chain([format!("           {line}")])
        .collect()
}

/// What the key `key` opens: help, or the board it names.
#[must_use]
pub fn opening(inspect: Option<&Inspect>, key: &str) -> Option<Open> {
    if key == "h" || key == "?" {
        return Some(Open::Help);
    }
    inspect?
        .boards
        .iter()
        .position(|board| board.key == key)
        .map(Open::Board)
}

/// What a scene is drawn for: a world, its tick and a level.
type Stamp = Option<(u64, u64, i32)>;

/// A window's drawing: the scene, the renderer and the camera, and what
/// is picked, whose sheet it shows (D-93).
pub struct View {
    scene: Scene,
    renderer: Renderer,
    /// Where the view looks.
    pub camera: Camera,
    /// Where it is drawn looking, easing toward `camera` frame by frame
    /// (D-426): a zoom or a jump glides, and following, the view slides.
    shown: Camera,
    position: String,
    inspect: Option<Inspect>,
    /// What the player looks at over the world (D-146).
    pub ui: Ui,
    /// What watches have said over what (D-403).
    said: Vec<(Entity, String)>,
    /// How far between the ticks the last frame was drawn, for a click
    /// to hit what moves where it was seen (D-427).
    blend: f32,
    /// The world, by its lineage and tick, and the level the scene was
    /// last drawn for (D-455).
    drawn_for: Stamp,
    /// What the creatures were posed for last: that, and how far between two ticks.
    posed: Option<(Stamp, u32)>,
    /// The alerts of what has happened (D-540), up to which tick they have
    /// heard of it, and where their boxes were last drawn.
    alerts: Alerts,
    heard: Option<(u64, u64)>,
    alert_boxes: Vec<(antwika_gui::Rect, crate::Event)>,
    /// The channel, while it is on (D-541).
    director: Option<Director>,
    /// The world counted over time while the channel is off (D-545).
    almanac: Almanac,
    /// The seconds since the last frame, as [`Self::passed`] was told.
    since: f32,
    /// Whether the player has paused the game, as [`Self::foresee`] was told: for
    /// what is shown over it no time goes by either (D-630).
    paused: bool,
    /// How far a skip has got, and the seconds of play left of it (D-566).
    skipping: Option<(f32, u64)>,
    /// What was thrown and lies where it fell (D-573).
    stains: Stains,
    /// The gear of the channel and what it sets (D-625).
    dials: Dials,
    /// The land above as the season has it (D-662).
    turning: Turning,
    /// What no light goes through, and when and on which level it was looked for.
    walls: (Option<(u64, i32)>, Rc<Solid>),
    /// What is written, in all languages, the code of the one that is spoken, and whether
    /// the channel began in another (D-710).
    words: Words,
    spoken: String,
    respoken: bool,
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
        let mut scene = assets.scene(world)?;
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
        // In its season from the first, and then as it turns.
        let mut turning = assets.turning();
        renderer.paint(&turning.turn(world, false));
        // On what the appearance says to start on (D-455), not all of a
        // wide map, its dwarves a few pixels each.
        let mut camera = Camera::fit(scene.start(), (screen.0 as f32, screen.1 as f32));
        // On a phone, tiles large enough to see and to press (D-471).
        if antwika_gui::touch() {
            camera.zoom = camera.zoom.max(TOUCH_TILE * antwika_gui::density());
        }
        let mut dials = Dials::default();
        dials.tongues = assets.words.all();
        let mut view = Self {
            scene,
            renderer,
            camera,
            shown: camera,
            position: assets.appearance.position.clone(),
            inspect: assets.appearance.inspect.clone(),
            ui: Ui::default(),
            said: Vec::new(),
            blend: 0.0,
            drawn_for: None,
            posed: None,
            alerts: Alerts::default(),
            heard: None,
            alert_boxes: Vec::new(),
            director: None,
            almanac: Almanac::default(),
            since: 0.0,
            paused: false,
            skipping: None,
            stains: Stains::default(),
            dials,
            turning,
            walls: Default::default(),
            words: assets.words.clone(),
            spoken: "en".to_string(),
            respoken: false,
        };
        speak(None);
        view.respeak();
        Ok(view)
    }

    /// Has all be written in the language that was chosen, or, with none, in that of
    /// whoever looks at it, if there is one for it (D-710).
    fn respeak(&mut self) {
        let chosen = self.dials.settings.language();
        let tongue = self.words.tongue(chosen.unwrap_or(&self.words.locale));
        let code = tongue
            .as_ref()
            .map_or("en", |tongue| &tongue.code)
            .to_string();
        if self.spoken == code {
            return;
        }
        let all = self.dials.tongues.iter();
        self.dials.spoken = all.take_while(|it| it.0 != code).count();
        self.spoken = code;
        self.words.speak(tongue, &mut self.inspect);
        // What was said in the other is not said again, nor left standing.
        self.alerts.clear();
        self.ui.respoken(self.inspect.as_ref());
        self.respoken = self.director.is_some();
    }

    /// Has the channel begin anew, if another language is spoken than when it did: all
    /// it has to say of what it has shown is in that one.
    fn reopened(&mut self, world: &World) {
        if !std::mem::take(&mut self.respoken) {
            return;
        }
        let eyes = crate::eyes(world, self.inspect.as_ref(), &self.position);
        let director = eyes.map(|eyes| Director::new(&eyes, self.shown, self.level()));
        let was = self.director.take().zip(director);
        self.director = was.map(|(was, mut director)| {
            director.almanac = was.almanac;
            director.close = was.close;
            director
        });
    }

    /// Picks what is under the pixel `pixel` on the level shown, if the
    /// appearance has a sheet for it, the next thing there clicked again;
    /// otherwise picks nothing (D-146).
    pub fn pick(&mut self, world: &World, pixel: (f32, f32), screen: (u32, u32)) {
        // Through the camera as shown, easing, as the world is drawn
        // (D-427).
        let at = self
            .shown
            .world_at(pixel, (screen.0 as f32, screen.1 as f32));
        let level = self.level();
        let (scene, blend) = (&self.scene, self.blend);
        let found = |at: (f32, f32)| {
            self.inspect.as_ref().map_or_else(Vec::new, |inspect| {
                pick_drawn(world, inspect, &self.position, at, level, |entity| {
                    scene.drawn_at(entity, blend)
                })
            })
        };
        let mut here = found(at);
        // A finger that found nothing, the nearest thing about it (D-471).
        if here.is_empty() && antwika_gui::touch() {
            let reach = FINGER * antwika_gui::density() / self.shown.zoom;
            here = about(reach)
                .map(|(x, y)| found((at.0 + x, at.1 + y)))
                .find(|here| !here.is_empty())
                .unwrap_or_default();
        }
        self.ui.click(&here);
    }

    /// Offers `input` to the panels on screen: whether they took it.
    pub fn offer(&mut self, input: &Input) -> bool {
        self.ui.offer(input)
    }

    /// Offers `input` to the gear of the channel, and, open, to what it sets (D-625):
    /// whether they took it.
    pub fn settle(&mut self, input: &Input) -> bool {
        let took = self.dials.take(input);
        if took {
            self.set(self.dials.settings.clone());
        }
        took
    }

    /// The code of the language that is spoken, and the inspection in it (D-710).
    #[must_use]
    pub fn spoken(&self) -> (&str, Option<&Inspect>) {
        (&self.spoken, self.inspect.as_ref())
    }

    /// Has all be as `settings` have it: the picture, and what is over it.
    pub fn set(&mut self, settings: Settings) {
        self.renderer.grade(settings.grade(), settings.tube());
        antwika_gui::set_larger(settings.scale());
        self.dials.settings = settings;
        self.respeak();
    }

    /// How loud all is to be, as the gear of the channel has it (D-705).
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.dials.settings.volume()
    }

    /// Where the gear of the channel was last drawn for a press, if it was (D-625).
    #[must_use]
    pub fn gear(&self) -> Option<antwika_gui::Rect> {
        self.dials.gear()
    }

    /// What is set, to be kept, if any of it was since this was last asked.
    pub fn unkept(&mut self) -> Option<String> {
        self.dials.unkept()
    }

    /// The sheet's panel as last drawn, if one is open.
    #[must_use]
    pub fn panel(&self) -> Option<&Laid> {
        self.ui.sheet_laid()
    }

    /// The board's panel as last drawn, if one is open (D-146).
    #[must_use]
    pub fn board(&self) -> Option<&Laid> {
        self.ui.board_laid()
    }

    /// The camera as shown this frame, easing toward [`Self::camera`]
    /// (D-426): what a pixel on the screen shows.
    #[must_use]
    pub fn shown(&self) -> Camera {
        self.shown
    }

    /// Where `entity` was drawn last frame, its top left corner, between
    /// the ticks (D-427).
    #[must_use]
    pub fn drawn(&self, entity: Entity) -> Option<(f32, f32)> {
        self.scene.drawn_at(entity, self.blend)
    }

    /// What is picked.
    #[must_use]
    pub fn picked(&self) -> Option<Entity> {
        self.ui.picked()
    }

    /// Opens the board, or help, that `key` opens, or closes it: whether
    /// the key opens anything (D-146).
    pub fn toggle(&mut self, key: &str) -> bool {
        // A map over the ground, shown or hidden (D-420).
        let heat = self
            .inspect
            .as_ref()
            .and_then(|inspect| inspect.heats.iter().position(|heat| heat.key == key));
        if let Some(at) = heat {
            self.ui.heat = (self.ui.heat != Some(at)).then_some(at);
            return true;
        }
        // The bar's figures over time, shown or hidden (D-420).
        if self
            .inspect
            .as_ref()
            .is_some_and(|inspect| !inspect.graphs.is_empty() && inspect.graphs == key)
        {
            self.ui.toggle_graphs();
            return true;
        }
        let open = opening(self.inspect.as_ref(), key);
        if let Some(open) = open {
            self.ui.toggle(open);
        }
        open.is_some()
    }

    /// The keys of what is shown (D-471): each board, map or graph open,
    /// and `f` while following; for buttons to show which are pressed.
    #[must_use]
    pub fn active(&self) -> Vec<String> {
        let mut keys = Vec::new();
        let inspect = self.inspect.as_ref();
        keys.extend(self.ui.open().and_then(|open| match open {
            Open::Help => Some("h".to_string()),
            Open::Board(at) => Some(inspect?.boards.get(at)?.key.clone()),
        }));
        let heat = self.ui.heat.zip(inspect);
        keys.extend(heat.and_then(|(at, inspect)| Some(inspect.heats.get(at)?.key.clone())));
        let graphs = inspect.filter(|_| self.ui.graphs);
        keys.extend(graphs.map(|inspect| inspect.graphs.clone()));
        keys.extend(self.ui.pacing.then(|| "F3".into()));
        keys.extend(self.ui.follow.then(|| "f".into()));
        let cast = inspect.and_then(|inspect| inspect.broadcast.as_ref());
        let cast = cast.filter(|_| self.director.is_some());
        keys.extend(cast.map(|cast| cast.key.clone()));
        keys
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

    /// The lines of the board `key` opens, as it reads now; none if no
    /// board opens for it.
    #[must_use]
    pub fn board_lines(&self, world: &World, key: &str) -> Vec<crate::sheet::Line> {
        let Some(inspect) = self.inspect.as_ref() else {
            return Vec::new();
        };
        match opening(Some(inspect), key) {
            Some(Open::Board(at)) => inspect
                .boards
                .get(at)
                .map_or_else(Vec::new, |board| crate::sheet::board(world, inspect, board)),
            _ => Vec::new(),
        }
    }

    /// Shows the tiles round `entities`, `margin` tiles beyond the
    /// farthest each way, on the level of the first that has a place.
    pub fn frame_on(
        &mut self,
        world: &World,
        entities: &[Entity],
        margin: i32,
        screen: (u32, u32),
    ) {
        let Some(inspect) = self.inspect.as_ref() else {
            return;
        };
        let places: Vec<((f32, f32), i32)> = entities
            .iter()
            .filter_map(|&entity| crate::sheet::whereabouts(world, inspect, &self.position, entity))
            .collect();
        let Some(&(_, level)) = places.first() else {
            return;
        };
        // The tiles they stand on, on that level: the first among them.
        let (left, right, top, bottom) = places
            .iter()
            .filter(|&&(_, z)| z == level)
            .map(|&((x, y), _)| (x.floor() as i32, y.floor() as i32))
            .fold(
                (i32::MAX, i32::MIN, i32::MAX, i32::MIN),
                |(left, right, top, bottom), (x, y)| {
                    (left.min(x), right.max(x), top.min(y), bottom.max(y))
                },
            );
        let bounds = antwika_render_wgpu::scene::Bounds {
            x: left.saturating_sub(margin),
            y: top.saturating_sub(margin),
            width: right
                .saturating_sub(left)
                .saturating_add(margin.saturating_mul(2))
                .saturating_add(1)
                .unsigned_abs(),
            height: bottom
                .saturating_sub(top)
                .saturating_add(margin.saturating_mul(2))
                .saturating_add(1)
                .unsigned_abs(),
        };
        // No farther than the world goes (D-470).
        let world = self.scene.bounds();
        let clip = |from: i32, size: u32, low: i32, most: u32| {
            let end = from.saturating_add_unsigned(size);
            let end = end.min(low.saturating_add_unsigned(most));
            let from = from.max(low);
            (from, end.saturating_sub(from).max(1).unsigned_abs())
        };
        let (x, width) = clip(bounds.x, bounds.width, world.x, world.width);
        let (y, height) = clip(bounds.y, bounds.height, world.y, world.height);
        // Most of a small world is all of it: its middle in the view's.
        let most = |part: u32, all: u32| part.saturating_mul(4) >= all.saturating_mul(3);
        let bounds = if most(width, world.width) && most(height, world.height) {
            world
        } else {
            antwika_render_wgpu::scene::Bounds {
                x,
                y,
                width,
                height,
            }
        };
        self.scene.show_level(level);
        self.camera = Camera::fit(bounds, (screen.0 as f32, screen.1 as f32));
    }

    /// Takes the engine's pace and load to show, if there is a sample
    /// newer than it has (D-427).
    pub fn pace(&mut self, pace: &[crate::Pace]) {
        if self.ui.pace.last() != pace.last() {
            self.ui.pace = pace.to_vec();
        }
    }

    /// What watches have said over what, to show over each (D-403).
    pub fn say(&mut self, said: Vec<(Entity, String)>) {
        self.said = said;
    }

    /// Tells it that `passed` went by since the last frame, for what moves
    /// by the clock on the wall and not the world's (D-541).
    pub fn passed(&mut self, passed: std::time::Duration) {
        self.since += passed.as_secs_f32();
    }

    /// Whether the channel is on (D-541).
    #[must_use]
    pub fn on_air(&self) -> bool {
        self.director.is_some()
    }

    /// How fast the world should go, of its own pace (D-544): the channel slows
    /// it while the view is on its way.
    #[must_use]
    pub fn tempo(&self) -> f32 {
        self.director.as_ref().map_or(1.0, Director::tempo)
    }

    /// The tones of the alerts come since this was last asked (D-705).
    pub fn fresh_alerts(&mut self) -> Vec<antwika_render_wgpu::appearance::Tone> {
        self.alerts.fresh()
    }

    /// The channel's director, while it is on.
    #[must_use]
    pub fn director(&self) -> Option<&Director> {
        self.director.as_ref()
    }

    /// Has `session` run ahead of what is shown while the channel is on, and
    /// the channel take note of what comes (D-550): as a broadcast is some way
    /// behind what it films, and knows where to be. To be called each frame.
    pub fn foresee(&mut self, session: &mut crate::Session) {
        self.skipping = session.skipping();
        self.paused = session.paused();
        let clock = self.inspect.as_ref().and_then(|it| it.broadcast.as_ref());
        let clock = clock.map_or(0, |cast| cast.clock.max(1));
        let Some(director) = self.director.as_mut() else {
            return session.foresee(0);
        };
        // Nor is anything cut to, or looked for, while no time goes by.
        if self.paused {
            return;
        }
        session.foresee(crate::broadcast::DELAY as usize * clock as usize);
        rolls(director, session, (self.inspect.as_ref(), &self.position));
        let now = session.world().tick();
        let ahead = session
            .ahead()
            .and_then(|world| crate::eyes(world, self.inspect.as_ref(), &self.position));
        ahead.iter().for_each(|ahead| director.foresee(ahead, now));
    }

    /// The channel turned on, or off again, the view staying where it was
    /// (D-541): nothing, if the appearance has none.
    pub fn toggle_channel(&mut self, world: &World) {
        if self.off_air() {
            return;
        }
        let eyes = crate::eyes(world, self.inspect.as_ref(), &self.position);
        let mut director = eyes.map(|eyes| Director::new(&eyes, self.shown, self.level()));
        // What was counted while it was off is known to it (D-545).
        if let Some(director) = director.as_mut() {
            director.almanac = std::mem::take(&mut self.almanac);
        }
        self.director = director;
        if self.director.is_some() {
            while self.ui.close() {}
        }
    }

    /// Turns the channel off, if it is on: whether it was. The view stays
    /// where it was, the player's own again.
    pub fn off_air(&mut self) -> bool {
        self.dials.close();
        let was = self.director.take();
        let on = was.is_some();
        if let Some(was) = was {
            self.camera = self.shown;
            self.almanac = was.almanac;
        }
        on
    }

    /// Brings the channel's camera closer by `factor`, or less than one,
    /// farther: whether it is on.
    pub fn closer(&mut self, factor: f32) -> bool {
        let Some(director) = self.director.as_mut() else {
            return false;
        };
        let was = director.close;
        director.close = (was * factor).clamp(0.4, 4.0);
        // Paused, it does not ease there: it is closer at once (D-630).
        if self.paused {
            let by = director.close / was;
            director.nears(by);
            self.shown.zoom *= by;
            self.camera = self.shown;
        }
        true
    }

    /// The boxes of the alerts as last drawn, the newest first, each with what
    /// it is of (D-540).
    #[must_use]
    pub fn alert_boxes(&self) -> &[(antwika_gui::Rect, crate::Event)] {
        &self.alert_boxes
    }

    /// Whether `key` is one of the broadcast's, and what it does if so: the
    /// channel's turns it on or off, the alerts' goes to the latest.
    pub fn broadcast_key(&mut self, world: &World, key: &str) -> bool {
        let Some(cast) = self.inspect.as_ref().and_then(|it| it.broadcast.as_ref()) else {
            return false;
        };
        if cast.key == key {
            self.toggle_channel(world);
            return true;
        }
        if cast.alerts != key {
            return false;
        }
        self.off_air();
        if let Some(alert) = self.alerts.visit() {
            let (who, at, level) = (alert.event.who, alert.event.at, alert.event.level);
            self.visit(who, at, level);
        }
        true
    }

    /// Looks at `who`, last seen at `at` on `level`, and goes there.
    fn visit(&mut self, who: Entity, at: (f32, f32), level: i32) {
        self.scene.show_level(level);
        self.camera.center = (at.0 + 0.5, at.1 + 0.5);
        self.ui.go(who);
        self.ui.jump = true;
    }

    /// Goes to the alert whose box is under the pixel `at`, if one is.
    pub fn visit_alert(&mut self, at: (f32, f32)) -> bool {
        let boxed = self.alert_boxes.iter().find(|(rect, _)| rect.contains(at));
        let Some(&(_, event)) = boxed else {
            return false;
        };
        self.visit(event.who, event.at, event.level);
        true
    }

    /// What has happened in `world` since it last looked, told to the
    /// alerts and to the channel (D-540, D-541).
    fn hear(&mut self, world: &World) {
        let now = (world.lineage(), world.tick());
        if self.heard == Some(now) {
            return;
        }
        // What the channel goes back to on its tape has been heard (D-585).
        let director = self.director.as_ref();
        let back = self.heard.map(|heard| heard.1).filter(|&tick| tick > now.1);
        let known = back.zip(director);
        if known.is_some_and(|(heard, director)| director.has_both(heard, now.1)) {
            return;
        }
        let before = self.heard.replace(now);
        let Some((_, from)) = before.filter(|&(_, tick)| tick <= now.1) else {
            // Another world, or an earlier moment of it: nothing told of
            // the one is of the other.
            self.alerts.clear();
            self.off_air();
            return;
        };
        let Some(eyes) = crate::eyes(world, self.inspect.as_ref(), &self.position) else {
            return;
        };
        let events = eyes.events(from, now.1);
        self.alerts.hear(&eyes, &events);
        if self.director.is_none() {
            self.almanac.count(&eyes);
        }
        if let Some(director) = self.director.as_mut() {
            director.hear(&eyes, &events);
        }
    }

    /// Shows the whole world again.
    pub fn fit(&mut self, screen: (u32, u32)) {
        self.camera = Camera::fit(self.scene.bounds(), (screen.0 as f32, screen.1 as f32));
    }

    /// Where the view looks to have the tile drawn at `at` in the middle
    /// of what the panels leave of the screen.
    fn centred(&self, at: (f32, f32), screen: (u32, u32)) -> (f32, f32) {
        let off = self.ui.off_middle((screen.0 as f32, screen.1 as f32));
        (
            at.0 + 0.5 - off.0 / self.camera.zoom,
            at.1 + 0.5 - off.1 / self.camera.zoom,
        )
    }

    /// How long went by since the last frame for what is over the world: paused,
    /// nothing, but for a tick's time for each tick it was stepped on (D-630).
    fn goes_by(&mut self, world: &World) -> f32 {
        let passed = std::mem::take(&mut self.since);
        if !self.paused {
            return passed;
        }
        let drawn = self.drawn_for.filter(|drawn| drawn.0 == world.lineage());
        let ticks = drawn.map_or(0, |drawn| world.tick().saturating_sub(drawn.1));
        let cast = self.inspect.as_ref().and_then(|it| it.broadcast.as_ref());
        let clock = cast.map_or(1, |cast| cast.clock.max(1));
        ticks as f32 / clock as f32
    }

    /// Draws the scene anew, only for another tick, world or level (D-455):
    /// a world the session follows changes only with its ticks, and between
    /// two what moves is placed by its sprite. The tiles that changed.
    fn redrawn(&mut self, world: &World) -> Vec<usize> {
        let stamp = Some((world.lineage(), world.tick(), self.level()));
        if self.drawn_for == stamp {
            return Vec::new();
        }
        self.drawn_for = stamp;
        self.scene.update(world)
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
        status: &str,
    ) {
        self.reopened(world);
        self.hear(world);
        let passed = self.goes_by(world);
        self.alerts.wait(passed);
        let size = (screen.0 as f32, screen.1 as f32);
        // Drawn for this tick before the channel looks where all is: by the
        // last one's places, those it shows were a step back for a frame at
        // each tick, and their names shook (D-549).
        self.blend = blend;
        let mut changed = self.redrawn(world);
        // The channel's camera, while it is on (D-541).
        let shot = {
            let scene = &self.scene;
            let drawn = |entity: Entity| scene.drawn_at(entity, blend);
            crate::eyes(world, self.inspect.as_ref(), &self.position)
                .zip(self.director.as_mut())
                // It picks and cuts by the frame: with no time gone by it is not
                // asked (D-630).
                .filter(|_| passed > 0.0 || !self.paused)
                .and_then(|(eyes, director)| director.step(&eyes, passed, size, &drawn))
        };
        if let Some((camera, level)) = shot {
            self.scene.show_level(level);
            (self.camera, self.shown) = (camera, camera);
        }
        // Following what is picked, or going to it once, the camera
        // looks at it, on its level (D-146).
        let looked = self.ui.target(world, self.inspect.as_ref(), &self.position);
        if let Some((_, (_, level))) = looked
            && level != self.level()
        {
            self.scene.show_level(level);
        }
        changed.extend(self.redrawn(world));
        // Paused, they are as they were: more of their pictures would be painted with
        // each frame, and change them (D-630).
        let posed = Some((self.drawn_for, blend.to_bits()));
        if !self.paused || self.posed != posed {
            self.scene.pose(blend);
            self.posed = posed;
        }
        // Nor is more of a fight to come made ready.
        let opens = self.director.as_mut();
        let opens = opens.filter(|it| passed > 0.0 || !self.paused || it.bout().is_some());
        let bout = bouts(opens, &self.scene, world, size);
        // Where it is drawn between the ticks, not where it was at the
        // last: a camera at the tick's place stepped once a tick while
        // what it followed slid, and shook (D-289).
        if let Some((entity, (at, _))) = looked {
            let at = self.scene.drawn_at(entity, blend).unwrap_or(at);
            // As far off it as the view was dragged while following
            // (D-466).
            let aside = self.ui.aside;
            self.camera.center = self.centred(at, screen);
            self.camera.center.0 += aside.0;
            self.camera.center.1 += aside.1;
        }
        self.renderer.update(self.scene.layers(), &changed);
        let level = self.level();
        // What is picked, where it is drawn between the ticks (D-416).
        self.ui.picked_at = self
            .inspect
            .as_ref()
            .zip(self.ui.picked())
            .and_then(|(inspect, picked)| {
                crate::sheet::locate(world, inspect, &self.position, picked)
            })
            .and_then(|(holder, _)| self.scene.drawn_at(holder, blend));
        // What it is headed for, where that is drawn between the ticks
        // (D-466): a dwarf walking was pointed at on the tile it had left.
        let scene = &self.scene;
        let drawn = |held: Entity| scene.drawn_at(held, blend);
        let headed = self.inspect.as_ref().zip(self.ui.picked());
        self.ui.aimed_at = headed.and_then(|(inspect, picked)| {
            crate::sheet::aim_drawn(world, inspect, &self.position, picked, &drawn)
        });
        // The ties on the shown level, each end where it is drawn between
        // the ticks, and the thing each is tied by sliding along it once
        // every `TIE_TICKS` ticks (D-467).
        let inspect = self.inspect.as_ref();
        (self.ui.ties, self.ui.tie_phase) =
            tied(world, inspect, &self.position, level, scene, blend);
        // What watches said, over where its speaker is drawn between the
        // ticks, as the camera follows it: at the tick's place it
        // stepped, a tile a tick, and was hard to read (D-403).
        self.ui.said = self.inspect.as_ref().map_or_else(Vec::new, |inspect| {
            self.said
                .iter()
                .filter_map(|(entity, text)| {
                    let (holder, (at, on)) =
                        crate::sheet::locate(world, inspect, &self.position, *entity)?;
                    let at = self.scene.drawn_at(holder, blend).unwrap_or(at);
                    (on == level).then(|| (at, text.clone()))
                })
                .collect()
        });
        // What was just picked, brought out from under its own sheet on a
        // tall screen (D-471).
        if let Some(at) = self.ui.picked_at {
            let size = (screen.0 as f32, screen.1 as f32);
            let pixel = (
                (at.0 + 0.5 - self.camera.center.0) * self.camera.zoom + size.0 / 2.0,
                (at.1 + 0.5 - self.camera.center.1) * self.camera.zoom + size.1 / 2.0,
            );
            if self.ui.hidden(pixel) {
                self.camera.center = self.centred(at, screen);
            }
        }
        self.shown = eased(self.shown, self.camera);
        let mut overlay = self.ui.overlay(
            world,
            self.inspect.as_ref(),
            &self.position,
            &self.shown,
            screen,
            level,
            status,
        );
        carried(
            &mut overlay,
            &mut self.ui,
            self.inspect.as_ref(),
            world,
            &self.scene,
            screen,
        );
        let overlay = self.told(world, overlay, size, (blend, passed));
        let scene = &self.scene;
        // Looked for anew now and then: walls are dug and built slowly.
        let of = (world.tick() / WALLED, level);
        if self.walls.0 != Some(of) {
            let eyes = crate::eyes(world, self.inspect.as_ref(), &self.position);
            self.walls = (Some(of), walls(eyes, level, scene.bounds()));
        }
        let lit = lit(
            world,
            self.inspect.as_ref(),
            &self.position,
            (level, &self.walls.1),
            |entity| scene.drawn_at(entity, blend),
        );
        let overlay = darkened(overlay, &lit, &self.shown, screen);
        let (overlay, decals) = flying(
            overlay,
            &mut self.stains,
            crate::eyes(world, self.inspect.as_ref(), &self.position),
            (&self.shown, screen, level),
            (blend, passed),
            &|entity| scene.drawn_at(entity, blend),
        );
        let mut overlay = overlay;
        self.skipping
            .into_iter()
            .for_each(|skipping| crate::screen::skipping(&mut overlay, skipping, size));
        self.renderer.picture(&self.scene.fresh());
        let turned = self.turning.turn(world, true);
        self.renderer.paint(&turned);
        self.renderer.light(Some(lit));
        self.renderer.draw(
            target,
            &self.shown,
            screen,
            (self.scene.sprites(), blend),
            (&decals, self.scene.floor()),
            (&overlay, bout.as_ref().map(crate::versus::Bout::cut)),
        );
    }
}

impl View {
    /// `overlay` with the alerts over it (D-540), or, while the channel is
    /// on, what that shows in its place (D-541).
    fn told(
        &mut self,
        world: &World,
        mut overlay: Overlay,
        size: (f32, f32),
        (blend, passed): (f32, f32),
    ) -> Overlay {
        self.alert_boxes.clear();
        let Some(eyes) = crate::eyes(world, self.inspect.as_ref(), &self.position) else {
            return overlay;
        };
        if let Some(director) = &self.director {
            let mut screen = Overlay::default();
            let scene = &self.scene;
            let faces = |look: crate::Look| looked(scene, world, eyes.inspect.into(), look);
            aired(&mut screen, &eyes, director, size, &faces);
            pointed(
                &mut screen,
                &eyes,
                director,
                self.ui.hover().filter(|&at| !self.dials.covers(at)),
                size,
                &|entity| scene.drawn_at(entity, blend),
            );
            geared(
                &mut screen,
                &mut self.dials,
                &eyes,
                director,
                (size, passed),
            );
            return screen;
        }
        let scene = &self.scene;
        self.alert_boxes = alerted(
            &mut overlay,
            &eyes,
            &self.alerts,
            (&self.shown, size, scene.shown_level()),
            (self.ui.sides(size.0), self.ui.bar_height()),
            &|entity| scene.drawn_at(entity, blend),
            &|look| looked(scene, world, eyes.inspect.into(), look),
        );
        overlay
    }
}

/// `alerts` over the world as a camera shows it on a screen of so many
/// pixels at a level (D-540): each in its box from `top` down, and a mark
/// where it is; the boxes, each with what it is of.
fn alerted(
    overlay: &mut Overlay,
    eyes: &crate::Eyes<'_>,
    alerts: &Alerts,
    (camera, size, shown_level): (&Camera, (f32, f32), i32),
    (sides, top): (Option<(f32, f32)>, f32),
    drawn: &dyn Fn(Entity) -> Option<(f32, f32)>,
    faces: crate::card::Faces<'_>,
) -> Vec<(antwika_gui::Rect, crate::Event)> {
    let shown: Vec<&crate::broadcast::Alert> = alerts.shown().collect();
    for alert in &shown {
        let event = alert.event;
        let found = crate::sheet::locate(eyes.world, eyes.inspect, eyes.position, event.who);
        let (at, level) = found.map_or((event.at, event.level), |(holder, (at, level))| {
            (drawn(holder).unwrap_or(at), level)
        });
        if level == shown_level {
            let name = eyes.called(event.who.slot);
            crate::screen::mark(overlay, (alert, &name), at, camera, size);
        }
    }
    // Their boxes, if there is room for them between the panels.
    let told = &eyes.cast.alerts;
    let boxes =
        sides.map(|it| crate::screen::alerts(overlay, &shown, size, (it, top), told, faces));
    let boxes = boxes.unwrap_or_default();
    let whom = shown.iter().map(|alert| alert.event);
    boxes.into_iter().zip(whom).collect()
}

/// The fight `director` opens as a bout is (D-589), on a screen of `size` pixels, if
/// one is; and, before it, a little more of those in it drawn close up.
fn bouts(
    director: Option<&mut Director>,
    scene: &Scene,
    world: &World,
    size: (f32, f32),
) -> Option<crate::versus::Bout> {
    let close =
        |(slot, strikes, way): crate::versus::Wanted| scene.large(world, (slot, strikes), way);
    let director = director?;
    let Some(bill) = director.bill() else {
        scene.let_go();
        return None;
    };
    // One after another, till one is not there yet.
    let ready = bill
        .wants()
        .into_iter()
        .all(|wanted| close(wanted).is_some());
    let (bill, age) = match director.bout() {
        Some(bout) => bout,
        None => {
            director.drawn(ready);
            return None;
        }
    };
    Some(crate::versus::bout(bill, age, size, &close))
}

/// The tile somebody or something looks like (D-546, D-554).
fn looked(
    scene: &Scene,
    world: &World,
    inspect: Option<&Inspect>,
    look: crate::Look,
) -> Option<u16> {
    let inspect = inspect?;
    match look {
        crate::Look::One(slot) => scene.face(world, slot),
        crate::Look::Kind(kind) => scene.icon_of(world, &inspect.kinds.as_ref()?.component, kind),
        crate::Look::Piece(shop, nth) => {
            let first = looked(scene, world, Some(inspect), crate::Look::Shop(shop))?;
            scene.pieces(first).get(nth).copied()
        }
        crate::Look::Shop(shop) => {
            let report = inspect.broadcast.as_ref()?.report.as_ref()?;
            scene.icon_of(world, &report.shop.0, shop)
        }
    }
}

/// What time it is, and where the channel looks.
fn stamped(eyes: &crate::Eyes<'_>, director: &Director) -> (String, String) {
    let seconds = eyes.world.tick() / u64::from(eyes.cast.clock.max(1));
    let clock = format!("{}:{:02}", seconds / 60, seconds % 60);
    (clock, director.where_(eyes))
}

/// The gear along the top of the channel, and, open, what it sets (D-625): not before
/// the bars are in, nor over what is shown again.
fn geared(
    overlay: &mut Overlay,
    dials: &mut Dials,
    eyes: &crate::Eyes<'_>,
    director: &Director,
    (size, passed): ((f32, f32), f32),
) {
    if director.age < 0.8 || director.replaying().is_some() {
        return dials.hide();
    }
    let (clock, place) = stamped(eyes, director);
    let nook = crate::screen::nook(size, &eyes.cast.channel, &clock, &place);
    dials.draw(overlay, nook, size, passed);
}

/// What the channel shows over the world: its words, and the world's clock.
pub(crate) fn aired(
    overlay: &mut Overlay,
    eyes: &crate::Eyes<'_>,
    director: &Director,
    size: (f32, f32),
    faces: crate::card::Faces<'_>,
) {
    // Shown again, it is all there is (D-581).
    if let Some(((event, _), again)) = director.replaying().zip(director.again()) {
        let story = eyes.story(&event).map(|story| story.recap.as_str());
        let told = story.and_then(|recap| eyes.fill(recap, &event));
        crate::screen::replaying(overlay, &told.unwrap_or_default(), again, size);
        return;
    }
    let (clock, place) = stamped(eyes, director);
    let name = &eyes.cast.channel;
    let shot = director.shot();
    let seen = shot.zip(director.camera()).into_iter();
    seen.for_each(|(shot, (camera, level))| {
        director.zoned(overlay, (&camera, size, level));
        // A map over the level, coming up as it is told of (D-563).
        let since = shot.age - shot.lands - 0.8;
        let share = (since / 1.2).clamp(0.0, 1.0) * 0.8;
        let heat = shot.heat.filter(|_| share > 0.0);
        let heat = heat.and_then(|at| eyes.inspect.heats.get(at));
        heat.into_iter().for_each(|heat| {
            let sight = (&camera, size, level);
            crate::ui::heated(overlay, eyes.world, eyes.inspect, heat, sight, share);
        });
        // What is being built, and how far it is, where it is seen (D-575).
        if shot.away() == 0.0 {
            let sites = eyes.sites().into_iter();
            sites
                .filter(|built| built.level == level)
                .for_each(|built| {
                    crate::screen::rising(overlay, &built, &camera, size, faces);
                });
        }
        // How it finds the way there, looked for on the map itself (D-631).
        shot.search().into_iter().for_each(|search| {
            let age = shot.age - shot.lands;
            crate::card::searched(overlay, search, (&camera, size), age);
        });
        // Where one goes, while it is told why.
        let why = shot.event.of == crate::Of::Insight(crate::About::Choice);
        let aim = crate::sheet::aim(eyes.world, eyes.inspect, shot.event.who);
        let aim = aim.filter(|&(_, on)| why && on == level && since > 0.0);
        aim.into_iter().for_each(|((x, y), _)| {
            let to = (x as f32, y as f32);
            crate::screen::way(overlay, shot.event.at, to, &camera, size, since);
        });
    });
    crate::screen::channel(overlay, director, size, name, &clock, &place, faces);
}

/// What the pointer at `hover` is over while the channel is on (D-544): framed
/// where it is, and told of beside it, so that whoever watches can ask what a
/// thing is and watch on.
fn pointed(
    overlay: &mut Overlay,
    eyes: &crate::Eyes<'_>,
    director: &Director,
    hover: Option<(f32, f32)>,
    size: (f32, f32),
    drawn: &dyn Fn(Entity) -> Option<(f32, f32)>,
) {
    let Some((at, (camera, level))) = hover.zip(director.camera()) else {
        return;
    };
    let (world, inspect, position) = (eyes.world, eyes.inspect, eyes.position);
    let point = camera.world_at(at, size);
    let here = pick_drawn(world, inspect, position, point, level, drawn);
    let lines = match here.first() {
        Some(&first) => {
            let place = crate::sheet::whereabouts(world, inspect, position, first);
            let tile = drawn(first).or(place.map(|(at, _)| at));
            tile.into_iter().for_each(|tile| {
                let corner = (
                    (tile.0 - camera.center.0) * camera.zoom + size.0 / 2.0,
                    (tile.1 - camera.center.1) * camera.zoom + size.1 / 2.0,
                );
                crate::sheet::frame(overlay, corner, camera.zoom);
            });
            let mut lines = crate::sheet::brief(world, inspect, first);
            lines.retain(|line| !line.is_empty());
            lines.extend(here.iter().skip(1).take(3).map(|&other| {
                fill(
                    "and {name}",
                    &[("name", &crate::sheet::name(world, inspect, other))],
                )
            }));
            lines
        }
        None => {
            let tile = (point.0.floor() as i32, point.1.floor() as i32);
            crate::sheet::ground(world, inspect, tile, level)
                .into_iter()
                .collect()
        }
    };
    let tip = (!lines.is_empty()).then(|| antwika_gui::tip(&lines, at, size));
    tip.iter().for_each(|tip| crate::sheet::paint(overlay, tip));
}

/// How far a shown camera goes toward where it should look, a frame
/// (D-426).
/// The ties to draw on `level` (D-467), each end where `scene` draws it
/// `blend` of the way through the tick, with the tile its thing is drawn
/// as; and how far along its tie each thing has slid, once every
/// `TIE_TICKS` ticks.
fn tied(
    world: &World,
    inspect: Option<&Inspect>,
    position: &str,
    level: i32,
    scene: &Scene,
    blend: f32,
) -> (Vec<(Option<u16>, crate::sheet::Tied)>, f32) {
    let drawn = |held: Entity| scene.drawn_at(held, blend);
    let found = inspect.map_or_else(Vec::new, |inspect| {
        crate::sheet::ties(world, inspect, position, level, &drawn)
    });
    let iconed = |tie: crate::sheet::Tied| (scene.icon(world, tie.thing.slot), tie);
    let phase = ((world.tick() % TIE_TICKS) as f32 + blend) / TIE_TICKS as f32;
    (found.into_iter().map(iconed).collect(), phase)
}

/// How many points a tile is drawn at the least, at first, on a screen
/// pressed with a finger, and how far about it a finger finds things
/// (D-471).
const TOUCH_TILE: f32 = 16.0;
const FINGER: f32 = 22.0;

/// Places about a point, as far as `reach`, the nearer first.
fn about(reach: f32) -> impl Iterator<Item = (f32, f32)> {
    (1..=3_u8).flat_map(move |ring| {
        let far = reach * f32::from(ring) / 3.0;
        (0..8_u8).map(move |turn| {
            let angle = f32::from(turn) * std::f32::consts::FRAC_PI_4;
            (far * angle.cos(), far * angle.sin())
        })
    })
}

const EASE: f32 = 0.25;
/// How many ticks the thing of a tie takes to slide along it (D-467):
/// a second and a third of play.
const TIE_TICKS: u64 = 20;

/// `shown` a frame nearer `target` (D-426): its zoom by a share of the
/// way as a ratio, its center by a share of the way; there once near.
fn eased(shown: Camera, target: Camera) -> Camera {
    let ratio = target.zoom / shown.zoom;
    let (dx, dy) = (
        target.center.0 - shown.center.0,
        target.center.1 - shown.center.1,
    );
    if (ratio - 1.0).abs() < 0.002 && dx.abs() < 0.01 && dy.abs() < 0.01 {
        return target;
    }
    Camera {
        zoom: shown.zoom * ratio.powf(EASE),
        center: (shown.center.0 + dx * EASE, shown.center.1 + dy * EASE),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn somebody_a_kind_of_thing_and_a_shop_each_have_a_look() {
        // D-554: over the colony as it begins, a kind and a shop though there
        // is none of them.
        let dir = tempfile::tempdir().unwrap();
        let host = antwika_host_static::StaticHost::new()
            .with("common_systems", common_systems::descriptor)
            .with("game_colony", game_colony::descriptor);
        let mut session = crate::Session::new(
            Box::new(|| {
                antwika_runtime::Runtime::linked(antwika_engine::api(), antwika_composition::api())
            }),
            "../../packages/games/colony/compositions/colony.ron",
            &antwika_storage_fs::FsData,
            Box::new(host),
            Box::new(antwika_storage_fs::FsStorage::new(dir.path())),
        )
        .unwrap();
        // Its founders are there from the first tick on (D-647).
        session.run(1).unwrap();
        let path = session.manifest().appearance.as_deref();
        let assets = super::load_assets(path, &antwika_storage_fs::FsData).unwrap();
        let world = session.world();
        let scene = super::Scene::new(world, &assets.appearance, &assets.tileset).unwrap();
        let named = world.set(world.component_id("Name").unwrap()).unwrap();
        let inspect = assets.appearance.inspect.as_ref();
        let look = |look| super::looked(&scene, world, inspect, look);
        let one = look(crate::Look::One(named.slots()[0]));
        let (kind, shop) = (look(crate::Look::Kind(1)), look(crate::Look::Shop(1)));
        assert!(one.is_some() && kind.is_some() && shop.is_some());
        assert!(one != kind && kind != shop);
        let none = super::looked(&scene, world, None, crate::Look::Kind(1));
        assert_eq!(none, None);
    }

    #[test]
    fn figures_have_the_models_they_name_and_none_if_they_name_none() {
        // D-593.
        let data = &antwika_storage_fs::FsData;
        let path = "../../packages/games/colony/data/figures.ron";
        let own = super::parse_figures(&super::text(data, path).unwrap()).unwrap();
        let count = |file: &super::Figures| file.figures["dwarf"].pieces.len();
        let whole = super::modelled(own.clone(), data, path).unwrap();
        assert!(count(&whole) > count(&own) + 20);
        let none = super::Figures {
            models: String::new(),
            ..own.clone()
        };
        assert_eq!(super::modelled(none.clone(), data, path), Ok(none));
        // One that is no file of models says which it is.
        let wrong = super::Figures {
            models: "figures.ron".into(),
            ..own
        };
        let error = super::modelled(wrong, data, path).unwrap_err();
        assert!(error.contains("figures.ron: "), "{error}");
    }

    #[test]
    fn an_inventory_goes_left_of_the_sheet_or_over_it_where_there_is_no_room() {
        // D-441: a wide screen's sheet at the right, room left of it; a
        // tall one's along the bottom, the whole width.
        let wide = antwika_gui::Rect {
            x: 1168.0,
            y: 36.0,
            w: 424.0,
            h: 380.0,
        };
        assert_eq!(
            super::inventory_at(wide, (290.0, 250.0), 2.0),
            (1160.0, 36.0)
        );
        let tall = antwika_gui::Rect {
            x: 8.0,
            y: 1820.0,
            w: 1063.0,
            h: 500.0,
        };
        assert_eq!(
            super::inventory_at(tall, (440.0, 380.0), 3.0),
            (1071.0, 1428.0)
        );
        // Taller than the room over it: from the top of the screen.
        assert_eq!(
            super::inventory_at(tall, (440.0, 2000.0), 3.0),
            (1071.0, 0.0)
        );
    }

    use super::{eased, resolve};
    use antwika_render_wgpu::camera::Camera;

    #[test]
    fn the_view_eases_toward_where_it_should_look() {
        // D-426: a quarter of the way a frame, the zoom as a ratio; there
        // once near.
        let (from, to) = (
            Camera {
                center: (0.0, 0.0),
                zoom: 16.0,
            },
            Camera {
                center: (8.0, 4.0),
                zoom: 256.0,
            },
        );
        let next = eased(from, to);
        assert_eq!(next.center, (2.0, 1.0));
        assert!((next.zoom - 32.0).abs() < 1e-3);
        let near = Camera {
            center: (8.001, 4.0),
            zoom: 256.1,
        };
        assert_eq!(eased(near, to), to);
    }

    #[test]
    fn resolves_paths_against_a_file() {
        assert_eq!(resolve("a/b.ron", "../c"), "c");
        assert_eq!(resolve("a/b.ron", "./c"), "a/c");
        assert_eq!(resolve("x.ron", "t.ron"), "t.ron");
        assert_eq!(resolve("a/b.ron", "/abs/t"), "/abs/t");
        assert_eq!(resolve("../a/b.ron", "../../c"), "../../c");
    }
}
