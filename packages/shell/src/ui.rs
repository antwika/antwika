//! What a player looks at over the world (D-146): the bar along the top,
//! the sheet of what is picked, at the right, with the way back to what
//! was picked before, a board of the world at the left, a glance at what
//! is under the pointer, and help. Every name in a sheet or a board leads
//! to what it names; the camera may follow what is picked.

use crate::controls::Input;
use crate::sheet::{
    Line, Place, aim, board, brief, frame, frame_in, locate, paint, panel, pick_all, sheet,
    span_of, status, tabs, whereabouts,
};
use antwika_domain::entity::Entity;
use antwika_domain::world::World;
use antwika_gui::{
    Event, Laid, Panel, Rect, Response, Scroll, Side, bar, lay_in, link_at, respond, tip,
};
use antwika_render_wgpu::appearance::Inspect;
use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::shadow::Lit;
use antwika_render_wgpu::tongue::{fill, say};

/// The controls, as help lists them.
pub const HELP: &[&str] = &[
    "click: look at what is there; again: the next thing there",
    "names in a sheet or board: look at what they name (shown on the map)",
    "tabs at the top of a sheet: what more there is to see",
    "b: back to what you looked at before",
    "f: follow what you look at",
    "drag or arrows: pan; wheel or +/-: zoom; Home: fit",
    "< and >: the level above or below",
    "Space: pause; .: a tick; [ and ]: slower, faster",
    "3 and 6: skip 30 minutes, or an hour; Space: stop there",
    "h or ?: this help; Esc: close, then quit",
    "F5 save, F9 load, F10 replay",
    "F3: ticks and frames a second, and what the systems take",
];

/// The controls of a screen pressed with a finger, as help lists them
/// (D-471): its buttons have the keys.
pub const TOUCH_HELP: &[&str] = &[
    "tap: look at what is there; again: the next thing there",
    "tap a name in a sheet or a board: look at what it names",
    "tap a tab at the top of a sheet: what more there is to see",
    "tap a thing in the boxes over a sheet: what it is",
    "drag: move the view, or scroll a sheet or a board",
    "pinch: zoom in or out",
    "the buttons at the foot: pause, slower and faster, a level up or down",
    "looking at something: back to what you looked at before, follow it, or close it",
    "menu: the boards, the maps, the graphs, skipping ahead, and saving and loading",
];

/// A panel on screen: where it was laid, how far it is scrolled, and
/// where its links lead.
#[derive(Default)]
struct Pane {
    laid: Option<Laid>,
    scroll: Scroll,
    targets: Vec<Entity>,
}

impl Pane {
    /// What it makes of `event`: where a link leads, whether it closed,
    /// whether it took it.
    fn offer(&mut self, event: Event) -> Response {
        self.laid.as_ref().map_or(Response::Ignored, |laid| {
            respond(laid, &mut self.scroll, event)
        })
    }

    fn lay(&mut self, panel: &Panel, targets: Vec<Entity>, area: Rect, screen: (f32, f32)) {
        self.laid = Some(lay_in(panel, area, screen, &mut self.scroll));
        self.targets = targets;
    }
}

/// Which board is open: one the appearance lists, or help.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// The board at this place in the appearance's list.
    Board(usize),
    /// The controls.
    Help,
}

/// How many columns what a watch says is wrapped to (D-403).
const SAID_COLUMNS: usize = 30;

/// What a player looks at, and how.
#[derive(Default)]
pub struct Ui {
    picked: Option<Entity>,
    history: Vec<Entity>,
    /// Whether the camera follows what is picked.
    pub follow: bool,
    /// Whether the camera goes once to what is picked, at the next frame.
    pub jump: bool,
    open: Option<Open>,
    hover: Option<(f32, f32)>,
    /// What the inventory beside the sheet covers, as last drawn (D-461).
    covered: Option<antwika_gui::Rect>,
    sheet: Pane,
    board: Pane,
    /// The sheet's tab shown, kept from one sheet to the next that has it
    /// (D-291), and the tabs of the sheet open.
    tab: Option<String>,
    tabs: Vec<String>,
    /// What watches have said (D-403), and where on the shown level what
    /// it was said of is drawn: shown over it.
    pub said: Vec<((f32, f32), String)>,
    /// Where what is picked (or what holds it) is drawn between the
    /// ticks, if it is drawn: its frame and the dots from it go there, as
    /// the camera that follows it does, or they shook (D-416).
    pub picked_at: Option<(f32, f32)>,
    /// Where what the picked is headed for is drawn between the ticks,
    /// if it is headed for something that moves (D-466).
    pub aimed_at: Option<(f32, f32)>,
    /// Whether the screen was taller than wide when last drawn, as a
    /// phone held upright (D-471): one panel at a time, the sheet at the
    /// foot, a board in its place while it is open.
    tall: bool,
    /// The part of the screen no panel covered when last drawn, and how high
    /// the bar was.
    clear: Rect,
    /// Whether what was picked last has still to be brought out from
    /// under the panels, on a tall screen.
    reveal: bool,
    /// The ties to draw on the shown level, each with the tile its thing
    /// is drawn as, if any (D-467); and how far along its tie each thing
    /// has slid, from none to all of the way.
    pub ties: Vec<(Option<u16>, crate::sheet::Tied)>,
    /// See `ties`.
    pub tie_phase: f32,
    /// How far from what it follows the view looks, in tiles (D-466):
    /// dragged while following, the view stays so far off it.
    pub aside: (f32, f32),
    /// The map over the ground shown, by its place in the appearance's
    /// list, if any (D-420).
    pub heat: Option<usize>,
    /// Whether the bar's figures are shown over time, and what they were,
    /// a sample a minute of play, the newest last (D-420).
    pub graphs: bool,
    /// The engine's pace and load, shown or not, and its samples (D-427).
    pub pacing: bool,
    pub pace: Vec<crate::Pace>,
    sampled: Vec<(u64, Vec<(String, i64)>)>,
}

/// The ticks between two samples of the bar's figures: a minute of play
/// at fifteen ticks a second (D-420).
const SAMPLE_EVERY: u64 = 900;

/// How many samples a graph shows, the newest: two hours of play.
const SAMPLES: usize = 120;

/// The map `heat` over the ground of a level, as a camera shows it on a
/// screen of so many pixels, `share` of it to be seen: each tile tinted by its
/// share of the most there is (D-420).
pub(crate) fn heated(
    overlay: &mut Overlay,
    world: &World,
    inspect: &Inspect,
    heat: &antwika_render_wgpu::appearance::Heat,
    (camera, size, level): (&Camera, (f32, f32), i32),
    share: f32,
) {
    let tiles = crate::sheet::heat_tiles(world, inspect, heat, level);
    // With a tint for what is less than nothing (D-499), both by their share
    // of what is farthest from it either way, so that a little bad does not
    // look as much as the best is good; the least of either still seen.
    let farthest = tiles.values().map(|value| value.abs()).max();
    let most = farthest.unwrap_or(1).max(1);
    let least = if heat.below.is_some() { 60 } else { 30 };
    for (&(x, y), &value) in &tiles {
        let below = heat.below.filter(|_| value < 0);
        // Of a map of kinds, each its own (D-501).
        let kind = usize::try_from(value.saturating_sub(1)).ok();
        let kind = kind.and_then(|at| heat.kinds.get(at));
        let tint = kind.map(|&(_, tint)| tint).or(below);
        let (r, g, b) = tint.unwrap_or(heat.color);
        let much = if kind.is_some() {
            KIND_TINT
        } else {
            value.abs().saturating_mul(200) / most
        };
        let alpha = much.saturating_add(least).min(230) as f32 * share;
        overlay.fill(
            (
                (x as f32 - camera.center.0) * camera.zoom + size.0 / 2.0,
                (y as f32 - camera.center.1) * camera.zoom + size.1 / 2.0,
            ),
            (camera.zoom, camera.zoom),
            [r, g, b, alpha as u8],
        );
    }
}

impl Ui {
    /// What is picked.
    #[must_use]
    pub fn picked(&self) -> Option<Entity> {
        self.picked
    }

    /// Where the pointer is, if it is over the screen.
    #[must_use]
    pub fn hover(&self) -> Option<(f32, f32)> {
        self.hover
    }

    /// Says what of the screen the inventory drawn beside the sheet
    /// covers, if one is (D-461): the pointer over it glances at no tile
    /// under it.
    pub fn cover(&mut self, covered: Option<antwika_gui::Rect>) {
        self.covered = covered;
    }

    /// The sheet's panel as last laid out, if one is open.
    #[must_use]
    pub fn sheet_laid(&self) -> Option<&Laid> {
        self.sheet.laid.as_ref()
    }

    /// The board's panel as last laid out, if one is open.
    #[must_use]
    pub fn board_laid(&self) -> Option<&Laid> {
        self.board.laid.as_ref()
    }

    /// Looks at `entity`, keeping what was looked at before to go back to.
    pub fn go(&mut self, entity: Entity) {
        if let Some(before) = self.picked.filter(|&before| before != entity) {
            self.history.push(before);
        }
        self.picked = Some(entity);
        self.sheet.scroll = Scroll::default();
        self.reveal = true;
    }

    /// Which board is open, or help.
    #[must_use]
    pub fn open(&self) -> Option<Open> {
        self.open
    }

    /// Whether there is something to go back to.
    #[must_use]
    pub fn has_back(&self) -> bool {
        !self.history.is_empty()
    }

    /// How far, in pixels, the middle of what no panel covers is from the
    /// middle of a screen of `screen` pixels (D-471): on a tall screen,
    /// where what the view follows is shown; none on a wide one, whose
    /// panels are at its sides.
    #[must_use]
    pub fn off_middle(&self, screen: (f32, f32)) -> (f32, f32) {
        if !self.tall {
            return (0.0, 0.0);
        }
        (
            self.clear.x + self.clear.w / 2.0 - screen.0 / 2.0,
            self.clear.y + self.clear.h / 2.0 - screen.1 / 2.0,
        )
    }

    /// How high the bar along the top was when last drawn (D-540).
    #[must_use]
    pub fn bar_height(&self) -> f32 {
        self.clear.y
    }

    /// What is free of a screen `across` pixels wide between the board and the
    /// sheet, if they stand at its sides; none, if there is no room there: what
    /// a player reads is not covered, nor its close box (D-544).
    #[must_use]
    pub fn sides(&self, across: f32) -> Option<(f32, f32)> {
        let frame = |pane: &Pane| pane.laid.as_ref().map(|laid| laid.frame);
        let left = frame(&self.board).map_or(0.0, |it| it.x + it.w);
        let right = frame(&self.sheet).map_or(across, |it| it.x);
        if self.tall {
            return Some((0.0, across));
        }
        (right - left >= across / 4.0).then_some((left, right))
    }

    /// Whether what was just picked, drawn at the pixel `at`, is under a
    /// panel of a tall screen, for the view to bring it out (D-471): told
    /// once, when its sheet is first drawn.
    pub fn hidden(&mut self, at: (f32, f32)) -> bool {
        let ready = self.reveal && self.sheet.laid.is_some();
        self.reveal &= !ready;
        ready && self.tall && !self.clear.contains(at)
    }

    /// Looks at what a link leads to, if anything, the camera going there
    /// too if `jump`.
    fn lead(&mut self, to: Option<Entity>, jump: bool) {
        if let Some(entity) = to {
            self.go(entity);
            // On a tall screen the view goes to whatever is looked at, and
            // the board that led there makes way for its sheet (D-471).
            self.jump = jump || self.tall;
            if self.tall {
                self.open = None;
                self.board = Pane::default();
            }
        }
    }

    /// Goes back to what was looked at before, if anything was.
    pub fn back(&mut self) {
        if let Some(before) = self.history.pop() {
            self.picked = Some(before);
            self.sheet.scroll = Scroll::default();
            self.jump = true;
        }
    }

    /// Looks at nothing, and forgets the way back.
    pub fn unpick(&mut self) {
        self.picked = None;
        self.history.clear();
        (self.follow, self.aside) = (false, (0.0, 0.0));
        self.sheet = Pane::default();
    }

    /// Picks among `here`, what a click on a tile finds: the one after
    /// what is picked, if that is among them, else the first.
    pub fn click(&mut self, here: &[Entity]) {
        let next = self
            .picked
            .and_then(|picked| here.iter().position(|&found| found == picked))
            .map_or(0, |at| (at + 1) % here.len().max(1));
        match here.get(next) {
            Some(&entity) => self.go(entity),
            None => self.unpick(),
        }
    }

    /// Opens `open`, or, open, closes it.
    pub fn toggle(&mut self, open: Open) {
        self.open = (self.open != Some(open)).then_some(open);
        self.board = Pane::default();
        // One at a time on a tall screen (D-471).
        if self.tall && self.open.is_some() {
            (self.graphs, self.pacing) = (false, false);
        }
    }

    /// Shows the bar's figures over time, or the engine's pace, or hides
    /// what is shown of them; on a tall screen each in place of the other
    /// and of a board (D-471).
    pub fn toggle_graphs(&mut self) {
        self.graphs = !self.graphs;
        if self.tall && self.graphs {
            (self.pacing, self.open) = (false, None);
        }
    }

    /// See [`Self::toggle_graphs`].
    pub fn toggle_pacing(&mut self) {
        self.pacing = !self.pacing;
        if self.tall && self.pacing {
            (self.graphs, self.open) = (false, None);
        }
    }

    /// Closes what is open: a board first, then the sheet; whether
    /// anything was.
    pub fn close(&mut self) -> bool {
        if self.open.take().is_some() {
            self.board = Pane::default();
            return true;
        }
        let picked = self.picked.is_some();
        self.unpick();
        picked
    }

    /// Another language is spoken, `inspect` in it (D-710): its tabs are called otherwise,
    /// and so is what was counted.
    pub(crate) fn respoken(&mut self, inspect: Option<&Inspect>) {
        self.tab = None;
        let stats = inspect.map_or(&[][..], |inspect| &inspect.status[..]);
        for (_, figures) in &mut self.sampled {
            for ((label, _), stat) in figures.iter_mut().zip(stats) {
                stat.label().clone_into(label);
            }
        }
    }

    /// Offers `input` to the panels on screen: whether they took it. A
    /// link leads to what it names; a board's, and the camera goes there.
    pub fn offer(&mut self, input: &Input) -> bool {
        let event = match *input {
            Input::Wheel { lines, at } => Event::Wheel { lines, at },
            Input::Click(at) => Event::Click(at),
            Input::Drag { by, at } => Event::Drag { by, at },
            Input::Hover(at) => {
                self.hover = Some(at);
                return false;
            }
            Input::Leave => {
                self.hover = None;
                return false;
            }
            Input::Key(_) | Input::KeyUp(_) => return false,
        };
        // A press on the inventory is for the thing there, told of as if
        // pointed at (D-471): a finger points at nothing before it
        // presses. Pressed elsewhere, a finger points there no more.
        if let Input::Click(at) = *input {
            let covered = self.covered.is_some_and(|covered| covered.contains(at));
            if covered {
                self.hover = Some(at);
                return true;
            }
            self.hover = self.hover.filter(|&hover| hover == at);
        }
        let board = self.board.offer(event);
        match board {
            Response::Link(at) => {
                self.lead(self.board.targets.get(at).copied(), true);
                return true;
            }
            Response::Close => {
                self.toggle(self.open.unwrap_or(Open::Help));
                return true;
            }
            Response::Used | Response::Tab(_) => return true,
            Response::Ignored => {}
        }
        match self.sheet.offer(event) {
            Response::Link(at) => {
                self.lead(self.sheet.targets.get(at).copied(), false);
                true
            }
            Response::Close => {
                self.unpick();
                true
            }
            Response::Tab(which) => {
                self.tab = self.tabs.get(which).cloned();
                self.sheet.scroll = Scroll::default();
                true
            }
            Response::Used => true,
            Response::Ignored => false,
        }
    }

    /// Where the camera should look, following what is picked or going
    /// to it once: what has the place (the picked, or what holds it), its
    /// tile and level.
    #[must_use]
    pub fn target(
        &mut self,
        world: &World,
        inspect: Option<&Inspect>,
        position: &str,
    ) -> Option<(Entity, Place)> {
        if !(self.follow || self.jump) {
            return None;
        }
        self.jump = false;
        let (inspect, picked) = inspect.zip(self.picked)?;
        locate(world, inspect, position, picked)
    }

    /// The overlay over `world` as `camera` shows it on a screen of
    /// `screen` pixels at level `level`: the bar, with `session`'s words
    /// first, frames round what is picked and what is under the pointer,
    /// the sheet, the board and a glance.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub fn overlay(
        &mut self,
        world: &World,
        inspect: Option<&Inspect>,
        position: &str,
        camera: &Camera,
        screen: (u32, u32),
        level: i32,
        session: &str,
    ) -> Overlay {
        let size = (screen.0 as f32, screen.1 as f32);
        self.tall = size.1 > size.0;
        let mut overlay = Overlay::default();
        let corner = |(x, y): (f32, f32)| {
            (
                (x - camera.center.0) * camera.zoom + size.0 / 2.0,
                (y - camera.center.1) * camera.zoom + size.1 / 2.0,
            )
        };
        let tile_at = |pixel: (f32, f32)| {
            let at = camera.world_at(pixel, size);
            (at.0.floor() as i32, at.1.floor() as i32)
        };
        // What is under the pointer, if it is not over a panel.
        let over_panel = |at: (f32, f32)| {
            [&self.sheet, &self.board].iter().any(|pane| {
                pane.laid
                    .as_ref()
                    .is_some_and(|laid| laid.frame.contains(at))
            }) || self.covered.is_some_and(|covered| covered.contains(at))
        };
        let hovered = self
            .hover
            .filter(|&at| !over_panel(at))
            .zip(inspect)
            .map(|(at, inspect)| (at, pick_all(world, inspect, position, tile_at(at), level)))
            .filter(|(_, here)| !here.is_empty());
        // Where nothing is under the pointer, what the ground is (D-424).
        let grounded = self
            .hover
            .filter(|&at| hovered.is_none() && !over_panel(at))
            .zip(inspect)
            .and_then(|(at, inspect)| {
                Some((
                    at,
                    crate::sheet::ground(world, inspect, tile_at(at), level)?,
                ))
            });
        if let Some((at, _)) = &hovered {
            let (x, y) = tile_at(*at);
            frame_in(
                &mut overlay,
                corner((x as f32, y as f32)),
                camera.zoom,
                [200, 200, 220, 160],
            );
        }
        // The map over the ground shown, each tile tinted by its share of
        // the most on the level (D-420).
        let shown = self.heat.zip(inspect);
        let shown = shown.and_then(|(at, inspect)| Some((inspect.heats.get(at)?, inspect)));
        if let Some((heat, inspect)) = shown {
            heated(
                &mut overlay,
                world,
                inspect,
                heat,
                (camera, size, level),
                1.0,
            );
        }
        // The key of a map of kinds, down the left side (D-501).
        let kinds = self
            .heat
            .zip(inspect)
            .and_then(|(at, inspect)| inspect.heats.get(at))
            .map_or(&[][..], |heat| &heat.kinds[..]);
        for (at, (name, (r, g, b))) in kinds.iter().enumerate() {
            let y = KEY_TOP + at as f32 * KEY_LINE;
            overlay.fill((8.0, y), (KEY_LINE * 6.0, KEY_LINE), [12, 12, 20, 200]);
            overlay.fill(
                (10.0, y + 3.0),
                (KEY_LINE - 6.0, KEY_LINE - 6.0),
                [*r, *g, *b, 255],
            );
            overlay.text((8.0 + KEY_LINE, y + 5.0), 1.0, [230, 230, 235, 255], name);
        }
        // A frame round what is picked, where it is, if on this level.
        let placed = inspect
            .zip(self.picked)
            .and_then(|(inspect, picked)| whereabouts(world, inspect, position, picked))
            .filter(|&(_, at)| at == level)
            .map(|(at, on)| (self.picked_at.unwrap_or(at), on));
        // Round all it covers, a workshop's three by three (D-292).
        if let Some((at, _)) = placed {
            let span = inspect
                .zip(self.picked)
                .map_or(0, |(inspect, picked)| span_of(world, inspect, picked))
                as f32;
            frame(
                &mut overlay,
                corner((at.0 - span, at.1 - span)),
                camera.zoom * (span * 2.0 + 1.0),
            );
        }
        // The ties (D-467): a deal's buyer and seller joined by dots, and
        // the ware over their heads, sliding from the seller to the buyer
        // again and again while they deal.
        for (icon, tie) in &self.ties {
            let (from, to) = (corner(tie.from), corner(tie.to));
            trail(&mut overlay, from, to, camera.zoom, tie.color);
            let small = camera.zoom * TIE_ICON;
            let along = self.tie_phase.clamp(0.0, 1.0);
            let middle = (camera.zoom - small) / 2.0;
            let at = (
                to.0 + (from.0 - to.0) * along + middle,
                to.1 + (from.1 - to.1) * along + middle - small / 2.0,
            );
            icon.iter()
                .for_each(|&tile| overlay.icon(at, (small, small), tile));
        }
        // Where it is headed: dots from it to a frame there (D-291).
        let headed = inspect
            .zip(self.picked)
            .and_then(|(inspect, picked)| aim(world, inspect, picked))
            .filter(|&(_, z)| z == level);
        if let Some(((x, y), _)) = headed {
            let to = self.aimed_at.unwrap_or((x as f32, y as f32));
            frame_in(&mut overlay, corner(to), camera.zoom, AIM);
            placed.into_iter().for_each(|(from, _)| {
                trail(&mut overlay, corner(from), corner(to), camera.zoom, AIM);
            });
        }
        // What a name in a panel under the pointer names, framed where it
        // is, before it is clicked (D-291).
        let named = self.hover.and_then(|at| {
            [&self.sheet, &self.board].iter().find_map(|pane| {
                let laid = pane.laid.as_ref()?;
                pane.targets.get(link_at(laid, at)?).copied()
            })
        });
        let shown_at = named
            .zip(inspect)
            .and_then(|(named, inspect)| whereabouts(world, inspect, position, named))
            .filter(|&(_, at)| at == level);
        if let Some((at, _)) = shown_at {
            frame_in(&mut overlay, corner(at), camera.zoom, NAMED);
            placed.into_iter().for_each(|(from, _)| {
                trail(&mut overlay, corner(from), corner(at), camera.zoom, AIM);
            });
        }
        // The bar along the top.
        // The font has no middle dot.
        let mut items: Vec<String> = session.split(" · ").map(Into::into).collect();
        items.push(match level {
            0 => say("level 0"),
            _ => fill("level {level}", &[("level", &level.to_string())]),
        });
        items.extend(inspect.and_then(|inspect| crate::sheet::season(world, inspect)));
        if self.follow {
            items.push(say("following"));
        }
        if let Some(heat) = self
            .heat
            .zip(inspect)
            .and_then(|(at, inspect)| inspect.heats.get(at))
        {
            items.push(fill("map: {title}", &[("title", &heat.title)]));
        }
        items.extend(
            inspect
                .map(|inspect| status(world, inspect))
                .unwrap_or_default(),
        );
        if !antwika_gui::touch() {
            items.push(say("h: help"));
        }
        let (paints, height) = bar(&items, size);
        paint(&mut overlay, &paints);
        // The bar's figures over time (D-420): sampled a minute of play
        // apart, and drawn, each a row of bars, while shown.
        if let Some(inspect) = inspect {
            let now = world.tick();
            let due = self
                .sampled
                .last()
                .is_none_or(|&(at, _)| now >= at.saturating_add(SAMPLE_EVERY) || now < at);
            if due {
                self.sampled
                    .push((now, crate::sheet::figures(world, inspect)));
                let over = self.sampled.len().saturating_sub(SAMPLES);
                self.sampled.drain(..over);
            }
        }
        if self.graphs {
            graphs(
                &mut overlay,
                &self.sampled,
                (8.0, height + 8.0),
                graph_scale(size),
            );
        }
        if self.pacing {
            pacing(
                &mut overlay,
                &self.pace,
                (
                    size.0 - (PACE_WIDTH + 24.0) * graph_scale(size),
                    height + 8.0,
                ),
                graph_scale(size),
            );
        }
        let area = Rect {
            x: 0.0,
            y: height,
            w: size.0,
            h: (size.1 - height).max(0.0),
        };
        // The sheet at the right, of the tab shown; gone, nothing picked.
        self.tabs = inspect
            .zip(self.picked)
            .map(|(inspect, picked)| tabs(world, inspect, picked))
            .unwrap_or_default();
        let shown = self
            .tab
            .as_ref()
            .and_then(|tab| self.tabs.iter().position(|found| found == tab))
            .unwrap_or(0);
        let lines = inspect.zip(self.picked).and_then(|(inspect, picked)| {
            sheet(
                world,
                inspect,
                picked,
                self.tabs.get(shown).map(String::as_str),
            )
        });
        // On a tall screen a board is shown in the sheet's place (D-471):
        // the two together left nothing of the world to see.
        let stands_aside = self.tall && self.open.is_some();
        match lines {
            Some(_) if stands_aside => self.sheet.laid = None,
            Some(mut lines) => {
                if let Some(&before) = self.history.last()
                    && let Some(inspect) = inspect
                {
                    let name = brief(world, inspect, before).into_iter().next();
                    let name = name.unwrap_or_else(|| say("before"));
                    let back = fill("< back to {name}", &[("name", &name)]);
                    lines.insert(1, Line::text(back).leading_to(before));
                }
                let (panel, targets) = panel(&lines, &self.tabs, shown);
                self.sheet.lay(&panel, targets, area, size);
            }
            None => {
                if self.picked.is_some() {
                    self.unpick();
                }
                self.sheet = Pane::default();
            }
        }
        // The board at the left.
        let opened = self.open.and_then(|open| match open {
            Open::Help => Some(help(inspect)),
            Open::Board(at) => {
                let inspect = inspect?;
                let listed = inspect.boards.get(at)?;
                let mut lines = vec![Line::heading(listed.title.clone())];
                lines.extend(board(world, inspect, listed));
                if lines.len() == 1 {
                    lines.push(Line::text("-"));
                }
                Some(lines)
            }
        });
        match opened {
            Some(lines) => {
                let (mut panel, targets) = panel(&lines, &[], 0);
                // At the foot of a tall screen, as the sheet is, where a
                // thumb reaches it (D-471).
                panel.side = if self.tall { Side::Right } else { Side::Left };
                self.board.lay(&panel, targets, area, size);
            }
            None => self.board = Pane::default(),
        }
        let foot = [&self.board, &self.sheet]
            .iter()
            .filter_map(|pane| Some(pane.laid.as_ref()?.frame.y))
            .fold(size.1, f32::min);
        // What the inventory covers, as it was last drawn.
        let foot = self.covered.map_or(foot, |covered| foot.min(covered.y));
        self.clear = Rect {
            h: (foot - height).max(0.0),
            ..area
        };
        // What watches have said, in the world over what it was said of
        // (D-403, D-473), under the panels.
        labels(&mut overlay, &self.said, camera, size);
        for pane in [&self.board, &self.sheet] {
            if let Some(laid) = &pane.laid {
                paint(&mut overlay, &laid.paints);
            }
        }
        // A glance at what is under the pointer; where nothing is, what
        // the ground is (D-424).
        if let Some(((at, here), inspect)) = hovered.zip(inspect) {
            let mut lines = brief(world, inspect, here[0]);
            if here.len() > 1 {
                let more = (here.len() - 1).to_string();
                lines.push(fill("and {more} more: click again", &[("more", &more)]));
            }
            paint(&mut overlay, &tip(&lines, at, size));
        } else if let Some((at, ground)) = grounded {
            paint(&mut overlay, &tip(&[ground], at, size));
        }
        overlay
    }
}

/// The frame where what is picked is headed, and round what a name
/// under the pointer names (D-291).
/// How strongly a map of kinds tints its tiles (D-501), and where its key
/// starts and how tall a line of it is.
const KIND_TINT: i64 = 60;
const KEY_TOP: f32 = 40.0;
const KEY_LINE: f32 = 20.0;
const AIM: [u8; 4] = [120, 220, 200, 220];
const NAMED: [u8; 4] = [130, 200, 250, 255];
/// How many of the font's pixels are as wide as a tile in what is said
/// over a thing (D-473): a letter an eighth of a tile high.
const SAID_TILE: f32 = 56.0;
/// How far over the tile of what it is said of it stands, in tiles: just
/// clear of a dwarf's head.
const SAID_OVER: f32 = 0.06;

/// What is said, `said`, each over the tile whose corner it comes with, as
/// `camera` shows them on a screen of `screen` pixels (D-473): as large as
/// the world it is in, so that it grows as the view zooms in; its middle
/// over the tile's, its foot just over the tile, clear of who stands
/// there. What would lie over another's stands on it.
fn labels(
    overlay: &mut Overlay,
    said: &[((f32, f32), String)],
    camera: &Camera,
    screen: (f32, f32),
) {
    let scale = camera.zoom / SAID_TILE;
    let (cell, row) = (
        antwika_gui::CELL.0 * scale,
        (antwika_gui::CELL.1 + 1.0) * scale,
    );
    let margin = 2.0 * scale;
    let mut drawn: Vec<Rect> = Vec::new();
    for ((x, y), text) in said {
        let lines: Vec<String> = text
            .split('\n')
            .flat_map(|line| antwika_gui::wrap(line, SAID_COLUMNS))
            .collect();
        let wide = |line: &String| antwika_gui::cells(line) as f32 * cell;
        let w = lines.iter().map(wide).fold(0.0, f32::max) + margin * 2.0;
        let h = lines.len() as f32 * row + margin * 2.0;
        let middle = (x + 0.5 - camera.center.0) * camera.zoom + screen.0 / 2.0;
        let foot = (y - SAID_OVER - camera.center.1) * camera.zoom + screen.1 / 2.0;
        let mut rect = Rect {
            x: middle - w / 2.0,
            y: foot - h,
            w,
            h,
        };
        let crossed = |rect: &Rect, drawn: &[Rect]| {
            drawn
                .iter()
                .find(|other| {
                    rect.x < other.x + other.w
                        && other.x < rect.x + rect.w
                        && rect.y < other.y + other.h
                        && other.y < rect.y + rect.h
                })
                .map(|other| other.y)
        };
        while let Some(top) = crossed(&rect, &drawn) {
            rect.y = top - h - scale;
        }
        drawn.push(rect);
        overlay.fill((rect.x, rect.y), (rect.w, rect.h), [18, 18, 26, 190]);
        for (at, line) in lines.iter().enumerate() {
            let color = if at == 0 {
                [240, 200, 90, 255]
            } else {
                [230, 230, 225, 255]
            };
            let left = middle - wide(line) / 2.0;
            let top = rect.y + margin + scale / 2.0 + row * at as f32;
            overlay.text((left, top), scale, color, line);
        }
    }
}

/// How large the thing of a tie is drawn, of a tile (D-467).
const TIE_ICON: f32 = 0.6;

/// Dots from the middle of the tile at `from` to that at `to`, both
/// corners on screen, tiles `size` pixels a side: a path drawn straight,
/// to show what goes where (D-291).
fn trail(overlay: &mut Overlay, from: (f32, f32), to: (f32, f32), size: f32, color: [u8; 4]) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = ((dx.abs().max(dy.abs()) / size) * 3.0).ceil() as usize;
    let dot = (size / 8.0).max(2.0);
    for step in 1..steps {
        let t = step as f32 / steps as f32;
        let at = (
            from.0 + dx * t + (size - dot) / 2.0,
            from.1 + dy * t + (size - dot) / 2.0,
        );
        overlay.fill(at, (dot, dot), color);
    }
}

/// The bar's figures over time in `overlay` from `at`, its top left
/// (D-420): a row for each, its label, its newest value and its least and
/// most, over a bar for each sample, as high as its share between them.
/// Drawn `k` times as large as on a screen of one pixel a point.
fn graphs(overlay: &mut Overlay, history: &[(u64, Vec<(String, i64)>)], at: (f32, f32), k: f32) {
    let (scale, line, wide, bars) = (text_scale(k), 56.0 * k, 360.0 * k, 28.0 * k);
    let Some((_, newest)) = history.last() else {
        return;
    };
    let rows = newest.len() as f32;
    overlay.fill(
        at,
        (wide + 16.0 * k, rows * line + 8.0 * k),
        [20, 18, 26, 220],
    );
    let width = (wide / SAMPLES as f32).max(1.0);
    for (row, (label, value)) in newest.iter().enumerate() {
        let values: Vec<i64> = history
            .iter()
            .filter_map(|(_, figures)| figures.get(row).map(|&(_, value)| value))
            .collect();
        let (least, most) = (
            values.iter().copied().min().unwrap_or(0),
            values.iter().copied().max().unwrap_or(0),
        );
        let top = at.1 + 4.0 * k + row as f32 * line;
        overlay.text(
            (at.0 + 8.0 * k, top),
            scale,
            [230, 225, 210, 255],
            &fill(
                "{label} {value}  ({least} to {most})",
                &[
                    ("label", label),
                    ("value", &value.to_string()),
                    ("least", &least.to_string()),
                    ("most", &most.to_string()),
                ],
            ),
        );
        let base = top + 18.0 * k + bars;
        let span = (most - least).max(1) as f32;
        for (at_x, &sampled) in values.iter().enumerate() {
            let share = (sampled - least) as f32 / span;
            let high = (share * bars).max(1.0);
            overlay.fill(
                (at.0 + 8.0 * k + at_x as f32 * width, base - high),
                (width.max(1.0), high),
                [120, 200, 170, 230],
            );
        }
    }
}

/// How many times as large as at a scale of two the graphs are drawn on a
/// screen of `screen` pixels: as much as its text is (D-471, D-544).
fn graph_scale(screen: (f32, f32)) -> f32 {
    (antwika_gui::unit(screen) / 2.0).max(1.0)
}

/// A row of the pace's graphs: its label, its figure and its colour.
type PaceRow = (&'static str, fn(&crate::Pace) -> f32, [u8; 4]);

/// How much of a light there is behind what stops it, thrown back by all else.
const BEHIND: f32 = 0.45;

/// The dark over the tiles on screen, by `camera` (D-427), `dark` of opaque where
/// no light of `lights` reaches, each where it is and how far it does: less toward
/// half its reach and none within, where it is warm of it (D-592). Each tile is told
/// how near a light its corners are, so that it runs from one into the next. Behind
/// what is solid there is but a share of it (D-599).
pub fn darkness(overlay: &mut Overlay, lit: &Lit, camera: &Camera, screen: (u32, u32), dark: u8) {
    let size = (screen.0 as f32, screen.1 as f32);
    let (left, top) = camera.world_at((0.0, 0.0), size);
    let (right, bottom) = camera.world_at(size, size);
    let (left, top) = (left.floor() as i32, top.floor() as i32);
    let (right, bottom) = (right.ceil() as i32, bottom.ceil() as i32);
    // How near a light a corner is: all, in the middle of one's tile, and nothing
    // past its reach.
    let wide = (right - left + 2).max(0) as usize;
    let high = (bottom - top + 2).max(0) as usize;
    let mut near = vec![0_u8; wide * high];
    for &((x, y), radius) in &lit.lights {
        let reach = radius.max(1) as f32;
        let (x, y) = (x + 0.5, y + 0.5);
        let span = |at: f32, from: i32, most: usize| {
            let low = (at - reach).ceil() as i32 - from;
            let high = (at + reach).floor() as i32 - from + 1;
            let within = |at: i32| (at.max(0) as usize).min(most);
            within(low)..within(high)
        };
        for row in span(y, top, high) {
            for column in span(x, left, wide) {
                let corner = ((left + column as i32) as f32, (top + row as i32) as f32);
                let away = (corner.0 - x).hypot(corner.1 - y);
                let own = 255.0 * (1.0 - away / reach).max(0.0);
                let at = &mut near[row * wide + column];
                // Looked for only where it would be the brightest.
                if own as u8 > *at {
                    let past = lit.reaches((x, y), corner);
                    *at = (if past { own } else { own * BEHIND } as u8).max(*at);
                }
            }
        }
    }
    for (row, y) in (top..=bottom).enumerate() {
        for (column, x) in (left..=right).enumerate() {
            let at = (
                (x as f32 - camera.center.0) * camera.zoom + size.0 / 2.0,
                (y as f32 - camera.center.1) * camera.zoom + size.1 / 2.0,
            );
            let corner = row * wide + column;
            let corners = [corner, corner + 1, corner + wide, corner + wide + 1];
            let corners = corners.map(|corner| near[corner]);
            overlay.dark(at, (camera.zoom, camera.zoom), dark, corners);
        }
    }
}

/// How large text is drawn in what is drawn `k` times as large as on a
/// screen of panels at two (D-473).
fn text_scale(k: f32) -> f32 {
    (2.0 * k * antwika_gui::FONT).max(1.0)
}

/// How large a place of an inventory is drawn, in pixels, and how many
/// a row (D-427).
const BOX: f32 = 36.0;
const BOXES_A_ROW: usize = 6;

/// The scale an inventory is drawn at on a screen of the panels' scale
/// `panels`: its own sizes are for panels at two (D-441).
fn inventory_scale(panels: f32) -> f32 {
    panels / 2.0
}

/// How an inventory is drawn: beside panels drawn at the gui's scale
/// `panels`, a place under another; or, `across` so many pixels, one
/// beside another as many as fit, over the sheet of a tall screen (D-471).
#[derive(Clone, Copy, Debug)]
pub struct Boxes {
    /// The gui's scale.
    pub panels: f32,
    /// How wide a strip of them is, if they are drawn in one.
    pub across: Option<f32>,
}

impl From<f32> for Boxes {
    fn from(panels: f32) -> Self {
        Self {
            panels,
            across: None,
        }
    }
}

/// An inventory laid out from its top left corner: how large it is, where
/// each place's label goes, and each place's boxes, the first of them its
/// hand's or what is worn.
struct InventoryLaid {
    size: (f32, f32),
    labels: Vec<(f32, f32)>,
    boxes: Vec<Vec<(f32, f32)>>,
}

/// Where an inventory of `places` is drawn, as `drawn` says.
fn inventory_laid(places: &[crate::Carrier], drawn: Boxes) -> InventoryLaid {
    let k = inventory_scale(drawn.panels);
    let (label, gap, cell) = (18.0 * k, 4.0 * k, BOX * k);
    let step = cell + gap;
    let mut laid = InventoryLaid {
        size: (step * (BOXES_A_ROW as f32 + 1.0) + gap * 2.0, 0.0),
        labels: Vec::new(),
        boxes: Vec::new(),
    };
    let Some(across) = drawn.across else {
        let (left, mut y) = (gap * 2.0, gap * 2.0);
        for place in places {
            laid.labels.push((left, y));
            y += label;
            let mut boxes = vec![(left, y)];
            boxes.extend((0..usize::try_from(place.room).unwrap_or(0)).map(|at| {
                let (column, row) = (at % BOXES_A_ROW, at / BOXES_A_ROW);
                (left + step * (column as f32 + 1.0), y + step * row as f32)
            }));
            laid.boxes.push(boxes);
            y += inventory_rows(place) as f32 * step + gap;
        }
        laid.size.1 = y;
        return laid;
    };
    // As many boxes as fit across, the strip's own edges aside.
    let fit = (((across - gap * 4.0) / step).floor().max(1.0)) as usize;
    let glyph = antwika_render_wgpu::overlay::CELL.0 * text_scale(k);
    // A little room between one place and the next.
    let apart = gap * 2.0;
    let (mut x, mut y, mut rows) = (gap * 2.0, gap * 2.0, 0);
    for place in places {
        let boxes = usize::try_from(place.room).unwrap_or(0) + 1;
        // As wide as its label, if that is wider than its boxes.
        let named = (antwika_gui::cells(&place.label) as f32 * glyph / step).ceil() as usize;
        let wide = boxes.max(named).min(fit);
        if rows > 0 && x + step * wide as f32 > across - gap {
            y += label + rows as f32 * step + gap;
            (x, rows) = (gap * 2.0, 0);
        }
        let left = x;
        laid.labels.push((left, y));
        let spot = |at: usize| {
            (
                left + step * (at % wide) as f32,
                y + label + step * (at / wide) as f32,
            )
        };
        laid.boxes.push((0..boxes).map(spot).collect());
        rows = rows.max(boxes.div_ceil(wide));
        x += step * wide as f32 + apart;
    }
    laid.size = (across, y + label + rows as f32 * step + gap);
    laid
}

/// How many rows of boxes a place takes.
fn inventory_rows(place: &crate::Carrier) -> usize {
    let boxes = usize::try_from(place.room.max(1)).unwrap_or(1);
    boxes.div_ceil(BOXES_A_ROW)
}

/// How wide and high [`inventory`] draws `places`, as `drawn` says.
#[must_use]
pub fn inventory_size(places: &[crate::Carrier], drawn: impl Into<Boxes>) -> (f32, f32) {
    inventory_laid(places, drawn.into()).size
}

/// A box of an inventory: its corner, and what is in it with how many.
type InventoryBox = ((f32, f32), Option<(Entity, u32)>);

/// Each box of an inventory of `places` drawn from `at`, its top right,
/// as `drawn` says: its corner, and what is in it with how many; what is
/// worn first, before the boxes of its places.
fn inventory_boxes(places: &[crate::Carrier], at: (f32, f32), drawn: Boxes) -> Vec<InventoryBox> {
    let laid = inventory_laid(places, drawn);
    let left = at.0 - laid.size.0;
    let mut found = Vec::new();
    for (place, boxes) in places.iter().zip(&laid.boxes) {
        // A hand's one thing; or what is worn, then its places.
        let first = if place.room == 0 {
            place.inside.first().copied()
        } else {
            place.item.map(|item| (item, 1))
        };
        let inside = (0..place.room as usize).map(|at| place.inside.get(at).copied());
        let things = std::iter::once(first).chain(inside);
        found.extend(boxes.iter().map(|&(x, y)| (left + x, at.1 + y)).zip(things));
    }
    found
}

/// The thing in the box of an inventory of `places`, drawn from `at`
/// as `drawn` says, that the pixel `pointer` is over (D-461):
/// what a pointer held over it is told of.
#[must_use]
pub fn inventory_hit(
    places: &[crate::Carrier],
    at: (f32, f32),
    drawn: impl Into<Boxes>,
    pointer: (f32, f32),
) -> Option<Entity> {
    let drawn = drawn.into();
    let cell = BOX * inventory_scale(drawn.panels);
    let over = |corner: (f32, f32)| {
        (corner.0..corner.0 + cell).contains(&pointer.0)
            && (corner.1..corner.1 + cell).contains(&pointer.1)
    };
    inventory_boxes(places, at, drawn)
        .into_iter()
        .find(|&(corner, _)| over(corner))
        .and_then(|(_, thing)| Some(thing?.0))
}

/// What the thing of an inventory under `pointer` is, as `tell` says of
/// it, in a small box beside the pointer on a screen of `screen` pixels,
/// its first line a heading (D-461); nothing with no thing under it. The
/// inventory is of `places`, drawn from `at` as `drawn` says.
pub fn inventory_told(
    overlay: &mut Overlay,
    places: &[crate::Carrier],
    (at, drawn): ((f32, f32), impl Into<Boxes>),
    pointer: (f32, f32),
    screen: (f32, f32),
    tell: impl Fn(Entity) -> Vec<String>,
) {
    let lines = inventory_hit(places, at, drawn, pointer).map_or_else(Vec::new, tell);
    paint(overlay, &tip(&lines, pointer, screen));
}

/// The places `places` carries things in, drawn from `at`, its top
/// right (D-427), as `drawn` says, as large as the panels it is beside
/// (D-441): a row each, or side by side in a strip, its label over a box for each thing it may hold,
/// each thing drawn in its box as it looks, `icon` says, its tile and
/// where in the tile its picture is, with how many it is if more than
/// one; what is worn drawn first, before its boxes. A thing whose
/// picture is smaller than its tile is drawn larger, as large as fits its
/// box, twice at most, by halves (D-461): most things are a quarter of
/// a tile, and were hard to tell apart so small.
/// Returns how wide and high it was drawn.
pub fn inventory(
    overlay: &mut Overlay,
    places: &[crate::Carrier],
    at: (f32, f32),
    drawn: impl Into<Boxes>,
    icon: impl Fn(Entity) -> Option<(u16, (f32, f32, f32, f32))>,
) -> (f32, f32) {
    let drawn = drawn.into();
    let k = inventory_scale(drawn.panels);
    let (scale, cell) = (text_scale(k), BOX * k);
    let laid = inventory_laid(places, drawn);
    let (width, height) = laid.size;
    let left = at.0 - width;
    overlay.fill((left, at.1), (width, height), [24, 20, 30, 235]);
    for (place, &(x, y)) in places.iter().zip(&laid.labels) {
        overlay.text(
            (left + x, at.1 + y),
            scale,
            [230, 225, 210, 255],
            &place.label,
        );
    }
    for (corner, thing) in inventory_boxes(places, at, drawn) {
        overlay.fill(corner, (cell, cell), [60, 54, 70, 255]);
        let side = cell - 4.0 * k;
        overlay.fill(
            (corner.0 + 2.0 * k, corner.1 + 2.0 * k),
            (side, side),
            [36, 32, 44, 255],
        );
        let Some((thing, count)) = thing else {
            continue;
        };
        if let Some((tile, (x, y, wide, high))) = icon(thing) {
            let grow = (2.0 / wide.max(high).max(0.01)).floor().clamp(2.0, 4.0) / 2.0;
            let drawn = side * grow;
            let middle = (corner.0 + cell / 2.0, corner.1 + cell / 2.0);
            let from = (
                middle.0 - (x + wide / 2.0) * drawn,
                middle.1 - (y + high / 2.0) * drawn,
            );
            overlay.icon(from, (drawn, drawn), tile);
        }
        if count > 1 {
            overlay.text(
                (corner.0 + 3.0 * k, corner.1 + cell - 8.0 * scale),
                scale,
                [250, 245, 220, 255],
                &count.to_string(),
            );
        }
    }
    (width, height)
}

/// How wide and high [`making`] draws `making` beside panels drawn at
/// `panels`: as wide as an inventory, a row of boxes under its label, if
/// anything goes in or comes out (D-477), and a bar of how far along under
/// them (D-442).
#[must_use]
pub fn making_size(making: &crate::sheet::Making, panels: f32) -> (f32, f32) {
    let k = inventory_scale(panels);
    let (label, gap, cell) = (18.0 * k, 4.0 * k, BOX * k);
    let width = (cell + gap) * (BOXES_A_ROW as f32 + 1.0) + gap * 2.0;
    let boxes = if bare(making) { 0.0 } else { cell + gap };
    (width, gap * 2.0 + label + boxes + 6.0 * k + gap * 2.0)
}

/// Whether nothing goes into `making` nor comes out of it, as far as is
/// told: digging, felling (D-477).
fn bare(making: &crate::sheet::Making) -> bool {
    making.takes.is_empty() && making.makes.is_empty()
}

/// Where each thing of what is being made is drawn, from `at`, its top
/// right, beside panels at `panels`: the corner of its box, its kind and
/// how many; what goes in, then, past the arrow's room, what comes out.
fn making_boxes(
    making: &crate::sheet::Making,
    at: (f32, f32),
    panels: f32,
) -> Vec<((f32, f32), (u32, u32))> {
    let k = inventory_scale(panels);
    let (label, gap, cell) = (18.0 * k, 4.0 * k, BOX * k);
    let left = at.0 - making_size(making, panels).0 + gap * 2.0;
    let y = at.1 + gap * 2.0 + label;
    let place = |nth: usize| (left + (cell + gap) * nth as f32, y);
    let taken = making.takes.iter().copied().enumerate();
    let made = making.makes.iter().copied().enumerate();
    let past = making.takes.len() + 1;
    taken
        .map(|(nth, thing)| (place(nth), thing))
        .chain(made.map(|(nth, thing)| (place(past + nth), thing)))
        .collect()
}

/// What the thing of what is being made under `pointer` is, in a small
/// box beside the pointer on a screen of `screen` pixels (D-466), as a
/// thing carried is told of (D-461): the lines of `told` for it, which
/// has them for each thing in the order they are drawn, what goes in
/// and then what comes out; nothing with none under the pointer. Drawn
/// from `at` beside panels at `panels`.
pub fn making_told(
    overlay: &mut Overlay,
    making: &crate::sheet::Making,
    (at, panels): ((f32, f32), f32),
    pointer: (f32, f32),
    screen: (f32, f32),
    told: &[Vec<String>],
) {
    let cell = BOX * inventory_scale(panels);
    let over = |corner: (f32, f32)| {
        (corner.0..corner.0 + cell).contains(&pointer.0)
            && (corner.1..corner.1 + cell).contains(&pointer.1)
    };
    let under = making_boxes(making, at, panels)
        .into_iter()
        .position(|(corner, _)| over(corner));
    let lines = under
        .and_then(|nth| told.get(nth))
        .map_or(&[][..], Vec::as_slice);
    paint(overlay, &tip(lines, pointer, screen));
}

/// What is being made, drawn from `at`, its top right, as large as panels
/// drawn at `panels` (D-442): under `title`, which says what, a box for each thing that
/// goes in, an arrow, a box for each that comes out, each drawn as a
/// thing of its kind looks, `icon` says, with how many if more than one;
/// and under them a bar of how far along it is.
pub fn making(
    overlay: &mut Overlay,
    making: &crate::sheet::Making,
    title: &str,
    at: (f32, f32),
    panels: f32,
    icon: impl Fn(u32) -> Option<u16>,
) -> (f32, f32) {
    let k = inventory_scale(panels);
    let (scale, label, gap, cell) = (text_scale(k), 18.0 * k, 4.0 * k, BOX * k);
    let (width, height) = making_size(making, panels);
    let left = at.0 - width;
    overlay.fill((left, at.1), (width, height), [24, 20, 30, 235]);
    let text = [230, 225, 210, 255];
    let mut y = at.1 + gap * 2.0;
    // What it is making, as much of its name as the panel is wide (D-467).
    let glyph = antwika_render_wgpu::overlay::CELL;
    let fits = ((width - gap * 4.0) / (glyph.0 * scale)).floor().max(0.0) as usize;
    let title = antwika_gui::cut(title, fits);
    overlay.text((left + gap * 2.0, y), scale, text, &title);
    y += label;
    // The arrow, in its room between what goes in and what comes out.
    let arrow = left + gap * 2.0 + (cell + gap) * making.takes.len() as f32;
    let arrowed = if bare(making) { "" } else { "->" };
    overlay.text(
        (
            arrow + (cell - glyph.0 * 2.0 * scale) / 2.0,
            y + (cell - glyph.1 * scale) / 2.0,
        ),
        scale,
        text,
        arrowed,
    );
    for ((x, y), (kind, count)) in making_boxes(making, at, panels) {
        overlay.fill((x, y), (cell, cell), [60, 54, 70, 255]);
        let inside = ((x + 2.0 * k, y + 2.0 * k), (cell - 4.0 * k, cell - 4.0 * k));
        overlay.fill(inside.0, inside.1, [36, 32, 44, 255]);
        if let Some(tile) = icon(kind) {
            overlay.icon(inside.0, inside.1, tile);
        }
        if count > 1 {
            overlay.text(
                (x + 3.0 * k, y + cell - 8.0 * scale),
                scale,
                [250, 245, 220, 255],
                &count.to_string(),
            );
        }
    }
    y += if bare(making) { 0.0 } else { cell + gap };
    // How far along.
    let bar = width - gap * 4.0;
    overlay.fill((left + gap * 2.0, y), (bar, 6.0 * k), [48, 48, 60, 255]);
    if let Some(done) = making.done.filter(|&done| done > 0) {
        overlay.fill(
            (left + gap * 2.0, y),
            ((bar * f32::from(done) / 1000.0).max(k), 6.0 * k),
            [220, 176, 60, 255],
        );
    }
    (width, height)
}

/// How wide the pace's graphs are drawn, in pixels.
const PACE_WIDTH: f32 = 300.0;

/// The engine's pace and load over the last minute, in `overlay` from
/// `at`, its top left (D-427): ticks and frames a second and a tick's
/// time, each a row of bars over its newest figure, and the systems
/// that took the most of the newest second's ticks, each its share of a
/// tick drawn as a bar.
fn pacing(overlay: &mut Overlay, pace: &[crate::Pace], at: (f32, f32), k: f32) {
    let (scale, high_row, bars, high_line) = (text_scale(k), 50.0 * k, 26.0 * k, 18.0 * k);
    let wide = PACE_WIDTH * k;
    let Some(newest) = pace.last() else {
        overlay.fill(at, (wide + 16.0 * k, 30.0 * k), [20, 18, 26, 220]);
        overlay.text(
            (at.0 + 8.0 * k, at.1 + 6.0 * k),
            scale,
            [230, 225, 210, 255],
            &say("pace: a second..."),
        );
        return;
    };
    let rows: [PaceRow; 3] = [
        ("ticks/s", |sample| sample.tps, [120, 200, 170, 230]),
        ("frames/s", |sample| sample.fps, [130, 170, 230, 230]),
        ("ms a tick", |sample| sample.tick_ms, [230, 170, 110, 230]),
    ];
    let systems = newest.systems.len() as f32;
    overlay.fill(
        at,
        (
            wide + 16.0 * k,
            rows.len() as f32 * high_row + systems * high_line + 12.0 * k,
        ),
        [20, 18, 26, 220],
    );
    let width = (wide / crate::PACES as f32).max(1.0);
    for (row, (label, of, color)) in rows.iter().enumerate() {
        let top = at.1 + 4.0 * k + row as f32 * high_row;
        let most = pace.iter().map(of).fold(f32::EPSILON, f32::max);
        overlay.text(
            (at.0 + 8.0 * k, top),
            scale,
            [230, 225, 210, 255],
            &fill(
                "{label} {value}  (most {most})",
                &[
                    ("label", &say(label)),
                    ("value", &format!("{:.1}", of(newest))),
                    ("most", &format!("{most:.1}")),
                ],
            ),
        );
        let base = top + 16.0 * k + bars;
        for (x, sample) in pace.iter().enumerate() {
            let high = (of(sample) / most * bars).max(1.0);
            overlay.fill(
                (at.0 + 8.0 * k + x as f32 * width, base - high),
                (width, high),
                *color,
            );
        }
    }
    let top = at.1 + 8.0 * k + rows.len() as f32 * high_row;
    let whole = newest.tick_ms.max(f32::EPSILON);
    for (line, (name, ms)) in newest.systems.iter().enumerate() {
        let y = top + line as f32 * high_line;
        overlay.fill(
            (at.0 + 8.0 * k, y),
            ((ms / whole).min(1.0) * wide, high_line - 4.0 * k),
            [90, 80, 120, 200],
        );
        overlay.text(
            (at.0 + 10.0 * k, y),
            scale,
            [230, 225, 210, 255],
            &format!("{name} {ms:.2} ms"),
        );
    }
}

/// The help board: the controls, and the boards the appearance lists.
fn help(inspect: Option<&Inspect>) -> Vec<Line> {
    let mut lines = vec![Line::heading(say("Help")), Line::heading(say("Controls"))];
    // Its menu has all the rest (D-471).
    if antwika_gui::touch() {
        lines.extend(TOUCH_HELP.iter().map(|line| Line::text(say(line))));
        return lines;
    }
    lines.extend(HELP.iter().map(|line| Line::text(say(line))));
    let boards = inspect.map_or(&[][..], |inspect| &inspect.boards[..]);
    if !boards.is_empty() {
        lines.push(Line::heading(say("Boards")));
        lines.extend(
            boards
                .iter()
                .map(|board| Line::text(format!("{}: {}", board.key, board.title))),
        );
    }
    // The channel and the alerts (D-540, D-541).
    if let Some(cast) = inspect.and_then(|inspect| inspect.broadcast.as_ref()) {
        lines.push(Line::heading(say("As it happens")));
        lines.push(Line::text(fill(
            "{key}: watch it as live television; again, or a drag: look yourself",
            &[("key", &cast.key)],
        )));
        lines.push(Line::text(fill(
            "{key}: go to the latest alert; again: the one before",
            &[("key", &cast.alerts)],
        )));
    }
    // The figures over time, and the maps over the ground, a key each
    // (D-420).
    if let Some(key) = inspect
        .map(|inspect| &inspect.graphs)
        .filter(|key| !key.is_empty())
    {
        lines.push(Line::heading(say("Graphs")));
        lines.push(Line::text(fill(
            "{key}: the bar's figures over time",
            &[("key", key)],
        )));
    }
    let heats = inspect.map_or(&[][..], |inspect| &inspect.heats[..]);
    if !heats.is_empty() {
        lines.push(Line::heading(say("Maps")));
        lines.extend(
            heats
                .iter()
                .map(|heat| Line::text(format!("{}: {}", heat.key, heat.title))),
        );
    }
    lines
}

impl Line {
    fn leading_to(mut self, entity: Entity) -> Self {
        self.link = Some(entity);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_over_a_tile_knows_how_near_a_light_its_corners_are() {
        // D-427, D-592: a camera over tiles 0 to 9, a light of reach 4 in the
        // middle of the tile at (2, 2), and a weaker one by it.
        let camera = Camera {
            center: (5.0, 5.0),
            zoom: 10.0,
        };
        let mut overlay = Overlay::default();
        let lights = [((2.0, 2.0), 4), ((3.0, 2.0), 1)];
        let mut lit = Lit {
            lights: lights.to_vec(),
            ..Lit::default()
        };
        darkness(&mut overlay, &lit, &camera, (100, 100), 200);
        let at = |x: f32, y: f32| {
            let at = ((x - 5.0) * 10.0 + 50.0, (y - 5.0) * 10.0 + 50.0);
            let quad = overlay.quads().iter().find(|quad| quad.at == at).unwrap();
            assert_eq!(quad.dark, Some(200));
            quad.color
        };
        let own = at(2.0, 2.0);
        assert!(own.iter().all(|near| *near > 200), "{own:?}");
        // Less, farther off; and each tile begins as the last one ends.
        let next = at(4.0, 2.0);
        assert!(next[1] < next[0] && next[0] > 100, "{next:?}");
        assert_eq!([next[1], next[3]], [at(5.0, 2.0)[0], at(5.0, 2.0)[2]]);
        assert_eq!(at(9.0, 9.0), [0; 4]);
        // Behind a wall, in its shadow.
        let walls = std::collections::BTreeSet::from([(3, 1), (3, 2), (3, 3)]);
        lit.solid = std::rc::Rc::new(antwika_render_wgpu::shadow::Solid::new(&walls));
        let mut walled = Overlay::default();
        darkness(&mut walled, &lit, &camera, (100, 100), 200);
        let quad = walled.quads().iter().find(|quad| quad.at == (40.0, 20.0));
        assert!(quad.unwrap().color[1] < next[1]);
    }

    #[test]
    fn an_inventory_draws_a_box_for_each_place_and_each_thing_as_it_looks() {
        // D-427: a hand holding three of a thing, its icon 5; a pack of
        // eight places with one thing in it, which no rule draws: a box
        // for the hand, one for the pack and eight for its places, two
        // rows of them; the hand's thing drawn and counted.
        let (coins, pack, flute) = (Entity::new(1, 0), Entity::new(2, 0), Entity::new(3, 0));
        let places = vec![
            crate::Carrier {
                label: "hand".into(),
                item: Some(coins),
                room: 0,
                inside: vec![(coins, 3)],
            },
            crate::Carrier {
                label: "backpack".into(),
                item: Some(pack),
                room: 8,
                inside: vec![(flute, 1)],
            },
        ];
        let mut overlay = Overlay::default();
        let whole = (0.0, 0.0, 1.0, 1.0);
        let (width, height) = inventory(&mut overlay, &places, (500.0, 10.0), 2.0, |thing| {
            (thing == coins).then_some((5, whole))
        });
        let quads = overlay.quads();
        assert_eq!(quads.iter().filter(|quad| quad.tile == Some(5)).count(), 1);
        // The backdrop, and two boxes for each of the ten places.
        assert_eq!(
            quads
                .iter()
                .filter(|quad| quad.glyph.is_none() && quad.tile.is_none())
                .count(),
            1 + 2 * 10
        );
        assert!(quads.iter().any(|quad| quad.glyph == Some('3')));
        assert!(
            width > BOX * BOXES_A_ROW as f32 && height > BOX * 3.0,
            "{width} {height}"
        );
        // D-471: in a strip, the hand's one box and the pack's nine side
        // by side where there is room, and under each other where not; a
        // place wider than the strip goes on in rows; none past its edge.
        let strip = |across: f32| {
            let drawn = super::Boxes {
                panels: 2.0,
                across: Some(across),
            };
            let boxes = super::inventory_boxes(&places, (across, 0.0), drawn);
            assert_eq!(boxes.len(), 10);
            assert!(boxes.iter().all(|&((x, _), _)| x + BOX <= across));
            let tops: std::collections::BTreeSet<i32> =
                boxes.iter().map(|&((_, y), _)| y as i32).collect();
            (tops.len(), super::inventory_size(&places, drawn).1)
        };
        let (wide, narrow) = (strip(480.0), strip(220.0));
        assert_eq!((wide.0, narrow.0), (1, 3));
        assert!(wide.1 < narrow.1 && wide.1 < height);
        // D-461: its picture the whole tile, it is drawn in its box as it
        // is, thirty-two pixels; a quarter of the tile, in its middle,
        // twice as large about the same middle, the picture filling the box.
        let drawn = |picture: (f32, f32, f32, f32)| {
            let mut overlay = Overlay::default();
            inventory(&mut overlay, &places, (500.0, 10.0), 2.0, |thing| {
                (thing == coins).then_some((5, picture))
            });
            let quad = overlay.quads().iter().find(|quad| quad.tile == Some(5));
            quad.map(|quad| (quad.at, quad.size)).unwrap()
        };
        let (at, size) = drawn(whole);
        assert_eq!(size, (32.0, 32.0));
        let (small_at, small_size) = drawn((0.25, 0.25, 0.5, 0.5));
        assert_eq!(small_size, (64.0, 64.0));
        assert_eq!(small_at, (at.0 - 16.0, at.1 - 16.0));
        // A picture a little smaller than its tile, by halves: once and
        // a half.
        assert_eq!(drawn((0.0, 0.0, 0.6, 0.6)).1, (48.0, 48.0));
        // The pointer over the hand's box is over the coins; over the
        // pack's own box, the pack; over its first place, the flute; over
        // an empty place, or beside them all, nothing.
        let hit =
            |dx: f32, dy: f32| inventory_hit(&places, (500.0, 10.0), 2.0, (at.0 + dx, at.1 + dy));
        assert_eq!(hit(10.0, 10.0), Some(coins));
        let down = 18.0 + BOX + 4.0 + 4.0;
        assert_eq!(hit(10.0, down + 10.0), Some(pack));
        assert_eq!(hit(BOX + 4.0 + 10.0, down + 10.0), Some(flute));
        assert_eq!(hit(2.0 * (BOX + 4.0) + 10.0, down + 10.0), None);
        assert_eq!(hit(-40.0, 10.0), None);
        // What it is, in a box by the pointer; over nothing, no box.
        let told = |dx: f32| {
            let mut overlay = Overlay::default();
            let (pointer, screen) = ((at.0 + dx, at.1 + 10.0), (640.0, 480.0));
            let tell = |thing: Entity| vec![format!("thing {}", thing.slot)];
            let drawn = ((500.0, 10.0), 2.0);
            inventory_told(&mut overlay, &places, drawn, pointer, screen, tell);
            overlay.quads().to_vec()
        };
        assert!(told(10.0).iter().any(|quad| quad.glyph == Some('1')));
        assert!(told(-40.0).is_empty());
    }

    #[test]
    fn what_is_said_stands_over_its_tile_and_grows_with_the_world() {
        // D-473.
        let said = vec![
            ((4.0, 5.0), "Crafting\nstone bed".to_string()),
            ((4.0, 5.0), "Made!".to_string()),
        ];
        let screen = (800.0, 600.0);
        let boxes = |zoom: f32| {
            let camera = Camera {
                center: (4.5, 5.5),
                zoom,
            };
            let mut overlay = Overlay::default();
            super::labels(&mut overlay, &said, &camera, screen);
            let boxes: Vec<Rect> = overlay
                .quads()
                .iter()
                .filter(|quad| quad.glyph.is_none())
                .map(|quad| Rect {
                    x: quad.at.0,
                    y: quad.at.1,
                    w: quad.size.0,
                    h: quad.size.1,
                })
                .collect();
            assert_eq!(boxes.len(), 2);
            boxes
        };
        let (near, far) = (boxes(112.0), boxes(56.0));
        // Twice as near, twice as large.
        assert!((near[0].w - far[0].w * 2.0).abs() < 1e-3);
        assert!((near[0].h - far[0].h * 2.0).abs() < 1e-3);
        // Its middle over the tile's, clear of the tile, but only just.
        assert!((near[0].x + near[0].w / 2.0 - 400.0).abs() < 1e-3);
        let gap = 300.0 - 56.0 - (near[0].y + near[0].h);
        assert!(gap > 0.0 && gap < 112.0 / 8.0, "{gap}");
        // The other said of the same stands on it.
        assert!(near[1].y + near[1].h <= near[0].y);
    }

    #[test]
    fn what_is_made_is_drawn_as_what_goes_in_an_arrow_and_what_comes_out() {
        // D-442: two of kind 3 in, six of kind 9 out, a quarter along; the
        // kinds drawn as their tiles.
        let making = crate::sheet::Making {
            takes: vec![(3, 2)],
            makes: vec![(9, 6)],
            done: Some(250),
            title: None,
        };
        let mut overlay = Overlay::default();
        let (width, height) = super::making(
            &mut overlay,
            &making,
            "making",
            (500.0, 10.0),
            2.0,
            |kind| Some(u16::try_from(kind).unwrap()),
        );
        assert_eq!((width, height), making_size(&making, 2.0));
        let quads = overlay.quads();
        for tile in [3, 9] {
            assert_eq!(
                quads.iter().filter(|quad| quad.tile == Some(tile)).count(),
                1
            );
        }
        for glyph in "26>".chars() {
            assert!(
                quads.iter().any(|quad| quad.glyph == Some(glyph)),
                "{glyph}"
            );
        }
        // D-477: of work with nothing in nor out, its title and its bar.
        let digging = crate::sheet::Making {
            takes: Vec::new(),
            makes: Vec::new(),
            done: Some(500),
            title: Some("digging".into()),
        };
        let mut bar = Overlay::default();
        let size = super::making(&mut bar, &digging, "digging", (500.0, 10.0), 2.0, |_| None);
        assert!(size.1 < height && size.0 == width);
        assert_eq!(
            bar.quads()
                .iter()
                .filter(|quad| quad.glyph.is_none())
                .count(),
            3
        );
        assert_eq!(
            bar.quads()
                .iter()
                .filter(|quad| quad.glyph.is_some())
                .count(),
            7
        );
        // D-466: the pointer over what goes in is told of that kind and
        // how many; over what comes out, of that; over the arrow between
        // them, or beside them all, of nothing.
        let told = |x: f32| {
            let mut overlay = Overlay::default();
            let (drawn, screen) = (((500.0, 10.0), 2.0), (640.0, 480.0));
            let told = [vec!["2x3".to_string()], vec!["6x9".to_string()]];
            making_told(&mut overlay, &making, drawn, (x, 46.0), screen, &told);
            let glyphs = overlay.quads().iter().filter_map(|quad| quad.glyph);
            glyphs.collect::<String>()
        };
        assert_eq!((told(230.0), told(310.0)), ("2x3".into(), "6x9".into()));
        assert_eq!((told(270.0), told(100.0)), (String::new(), String::new()));
        // Nothing along: the bar's track alone.
        let mut bare = Overlay::default();
        super::making(
            &mut bare,
            &crate::sheet::Making {
                done: None,
                ..making
            },
            "making a name far too long for a panel no wider than seven boxes",
            (500.0, 10.0),
            2.0,
            |_| None,
        );
        let fills = |overlay: &Overlay| {
            overlay
                .quads()
                .iter()
                .filter(|quad| quad.glyph.is_none() && quad.tile.is_none())
                .count()
        };
        assert_eq!(fills(&overlay), fills(&bare) + 1);
        // D-467: its title says what is made, as much of a long name as
        // the panel is wide: no letter past its right edge.
        let letters = |overlay: &Overlay| -> Vec<(char, f32)> {
            let glyphs = overlay.quads().iter().filter(|quad| quad.glyph.is_some());
            glyphs
                .map(|quad| (quad.glyph.unwrap_or(' '), quad.at.0 + quad.size.0))
                .collect()
        };
        assert!(letters(&overlay).iter().any(|&(glyph, _)| glyph == 'm'));
        assert!(letters(&bare).iter().any(|&(glyph, _)| glyph == 'f'), "far");
        assert!(letters(&bare).iter().all(|&(_, right)| right <= 500.0));
        assert!(
            !letters(&bare).iter().any(|&(glyph, _)| glyph == 'x'),
            "boxes"
        );
        // Three in and three out, the most a recipe has: every box within
        // the panel, none over another.
        let full = crate::sheet::Making {
            title: None,
            takes: vec![(1, 6), (2, 2), (3, 10)],
            makes: vec![(4, 1), (5, 1), (6, 2)],
            done: None,
        };
        let mut most = Overlay::default();
        let (width, _) = super::making(&mut most, &full, "making", (500.0, 10.0), 2.0, |kind| {
            Some(u16::try_from(kind).unwrap())
        });
        let tiles: Vec<_> = most
            .quads()
            .iter()
            .filter(|quad| quad.tile.is_some())
            .collect();
        assert_eq!(tiles.len(), 6);
        for (one, other) in tiles.iter().zip(tiles.iter().skip(1)) {
            assert!(one.at.0 + one.size.0 <= other.at.0, "{one:?} {other:?}");
        }
        assert!(
            tiles
                .iter()
                .all(|quad| quad.at.0 >= 500.0 - width && quad.at.0 + quad.size.0 <= 500.0)
        );
    }

    #[test]
    fn going_nowhere_back_from_nothing_and_closing_nothing_change_nothing() {
        let mut ui = Ui::default();
        ui.lead(None, true);
        ui.back();
        assert!(!ui.close());
        assert_eq!((ui.picked(), ui.jump), (None, false));
        // Help without a game's boards lists only the controls.
        let lines = help(None);
        assert_eq!(lines.len(), HELP.len() + 2);
    }
}
