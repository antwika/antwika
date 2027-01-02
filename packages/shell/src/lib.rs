//! The shell: what the desktop and web apps share. A [`Session`] runs an
//! instance in real time, [`Controls`] turn input into actions and
//! camera moves, and a [`View`] draws the world and, over it, what a
//! player looks at: the sheet of what is picked, boards, a bar and a
//! glance at what is under the pointer (D-93, D-146). None of it needs a
//! window, so all of it is tested headless.
#![forbid(unsafe_code)]

mod ahead;
mod brawl;
mod broadcast;
mod burst;
mod callouts;
mod card;
mod controls;
mod deeper;
mod insight;
mod report;
mod screen;
mod session;
mod sheet;
mod sound;
mod ui;
mod variety;
mod vary;
mod versus;
mod view;
mod watch;
mod works;
mod zones;

pub use antwika_render_wgpu::Image;
pub use broadcast::{Alert, Alerts, Director, Event, Eyes, Of, Shot, Travel};
pub use card::{Bag, Card, KEPT, Look, Settings, Shelf, Step};
pub use controls::{Controls, Input, KeyName, Pointer};
pub use insight::{About, Almanac, Insight};
pub use session::{Action, PACES, Pace, RuntimeLoader, SPEEDS, Session};
pub use sheet::{
    Carrier, Line, board, brief, frame, inventory, lights, paint, panel, pick, pick_all,
    pick_drawn, place, sheet, status,
};
pub use sound::{RATE, Sound};
pub use ui::{HELP, Open, TOUCH_HELP, Ui};
pub use view::{Assets, View, Words, load_assets, opening, screenshot, televised};
pub use watch::{Effect, Fired, Trigger, Watch, Watcher};

/// The size and framing of a screenshot, and what it shows over the
/// world (D-146).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Framing {
    /// Pixels across and down.
    pub size: (u32, u32),
    /// Pixels per tile, or fit the world.
    pub zoom: Option<f32>,
    /// The tile at the center, or the world's center.
    pub center: Option<(f32, f32)>,
    /// The level shown.
    pub level: i32,
    /// The tile whose first thing is picked, its sheet shown.
    pub pick: Option<(i32, i32)>,
    /// The key of the board, or help, shown open.
    pub open: Option<String>,
    /// Where the pointer is, a glance at what is under it shown.
    pub hover: Option<(f32, f32)>,
}

/// What the world is told of with, if `inspect` says how (D-541).
#[must_use]
pub fn eyes<'a>(
    world: &'a antwika_domain::world::World,
    inspect: Option<&'a antwika_render_wgpu::appearance::Inspect>,
    position: &'a str,
) -> Option<Eyes<'a>> {
    let inspect = inspect?;
    Some(Eyes {
        world,
        cast: inspect.broadcast.as_ref()?,
        inspect,
        position,
    })
}
