//! The systems games share, one plugin of twelve (D-70). Each owns the
//! components it writes; a game drives them through the components it
//! writes itself:
//!
//! - `place` draws things where they are: Position from a Body, a Walker
//!   or a Tile, less the View for things that Scroll, hidden ones out of
//!   sight.
//! - `chart` charts each Chunk of the ground as Hops between its gates,
//!   again only when its ground changes (D-85).
//! - `walk` moves each Walker a step at a time toward its Destination,
//!   round rock and Solid things, eight ways and up and down Stairs,
//!   planning long ways over the chart (D-85).
//! - `physics` moves each Body by its Velocity, which its Motor, Kicks
//!   and Gravity change, and stops it against Solid tiles, those a Size
//!   covers too, or bounces it off them if it is Bouncy, noting the
//!   Contact.
//! - `camera` keeps the View on the body that is Followed.
//! - `paddles` moves each Paddle's Tile while its keys are held.
//! - `readout` shows each Number on the readouts of its source.
//! - `grasp` carries out what hands are asked to do: take a thing, put
//!   it in a container, a hand, a mouth or on the ground, as bodies can
//!   (D-76, D-77).
//! - `perceive` keeps what each body remembers of things, from what it
//!   sees with its eyes and holds (D-78), round rock (D-84).
//! - `energy` moves energy between bodies, food and the earth: bodies
//!   burn it working, mouths eat it, growing things draw it, and none is
//!   ever made or lost (D-79).
//! - `water` moves water the same way: bodies lose it to the earth and
//!   drink it from pools, which the earth seeps back into (D-80).
//! - `rest` tires bodies awake and rests them asleep (D-80).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod camera;
mod chart;
mod energy;
mod flow;
mod grasp;
mod paddles;
mod perceive;
mod physics;
mod place;
mod readout;
mod rest;
mod walk;
mod water;

use antwika_abi::descriptor::{FfiSlice, FfiStr, PluginDescriptor, SchemaEntry, SystemEntry};
use antwika_abi::kernel::run_kernel;
use antwika_abi::{ABI_VERSION, export_plugin};
use common_components::{
    Attached, Body, Bouncy, Charted, Chunk, Contact, Container, Deed, Destination, Drink, Earth,
    Energy, Exertion, Eye, Follow, Gravity, Grip, Grow, Hand, Held, Hide, Hop, Kick, Lie, Lock,
    Motor, Mouth, Number, Paddle, Position, Readout, Recall, Rest, Route, Scrolls, Seep, Size,
    Solid, Stair, Sweat, Tile, Upkeep, Velocity, View, Walker, Water,
};

pub use physics::{advance, span};

static PLACE_READS: [FfiStr; 7] = [
    FfiStr::new(Tile::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Body::NAME),
    FfiStr::new(Scrolls::NAME),
    FfiStr::new(View::NAME),
    FfiStr::new(Hide::NAME),
    FfiStr::new(Attached::NAME),
];
static PLACE_WRITES: [FfiStr; 1] = [FfiStr::new(Position::NAME)];
static CHART_READS: [FfiStr; 5] = [
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Stair::NAME),
];
static CHART_WRITES: [FfiStr; 2] = [FfiStr::new(Hop::NAME), FfiStr::new(Charted::NAME)];
static WALK_READS: [FfiStr; 9] = [
    FfiStr::new(Destination::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Rest::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Stair::NAME),
    FfiStr::new(Hop::NAME),
];
static WALK_WRITES: [FfiStr; 3] = [
    FfiStr::new(Walker::NAME),
    FfiStr::new(Exertion::NAME),
    FfiStr::new(Route::NAME),
];
static PHYSICS_READS: [FfiStr; 7] = [
    FfiStr::new(Motor::NAME),
    FfiStr::new(Gravity::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Bouncy::NAME),
    FfiStr::new(Kick::NAME),
];
static PHYSICS_WRITES: [FfiStr; 3] = [
    FfiStr::new(Body::NAME),
    FfiStr::new(Velocity::NAME),
    FfiStr::new(Contact::NAME),
];
static PADDLES_READS: [FfiStr; 2] = [FfiStr::new(Held::NAME), FfiStr::new(Paddle::NAME)];
static PADDLES_WRITES: [FfiStr; 1] = [FfiStr::new(Tile::NAME)];
static CAMERA_READS: [FfiStr; 2] = [FfiStr::new(Follow::NAME), FfiStr::new(Body::NAME)];
static CAMERA_WRITES: [FfiStr; 1] = [FfiStr::new(View::NAME)];
static READOUT_READS: [FfiStr; 2] = [FfiStr::new(Number::NAME), FfiStr::new(Position::NAME)];
static READOUT_WRITES: [FfiStr; 1] = [FfiStr::new(Readout::NAME)];
static GRASP_READS: [FfiStr; 6] = [
    FfiStr::new(Grip::NAME),
    FfiStr::new(Hand::NAME),
    FfiStr::new(Container::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Lock::NAME),
];
static GRASP_WRITES: [FfiStr; 3] = [
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Deed::NAME),
];
static PERCEIVE_READS: [FfiStr; 8] = [
    FfiStr::new(Eye::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Lock::NAME),
    FfiStr::new(Chunk::NAME),
];
static PERCEIVE_WRITES: [FfiStr; 1] = [FfiStr::new(Recall::NAME)];
static ENERGY_READS: [FfiStr; 6] = [
    FfiStr::new(Exertion::NAME),
    FfiStr::new(Upkeep::NAME),
    FfiStr::new(Grow::NAME),
    FfiStr::new(Earth::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Mouth::NAME),
];
static ENERGY_WRITES: [FfiStr; 1] = [FfiStr::new(Energy::NAME)];
static WATER_READS: [FfiStr; 8] = [
    FfiStr::new(Sweat::NAME),
    FfiStr::new(Seep::NAME),
    FfiStr::new(Earth::NAME),
    FfiStr::new(Drink::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Attached::NAME),
];
static WATER_WRITES: [FfiStr; 1] = [FfiStr::new(Water::NAME)];
static REST_READS: [FfiStr; 1] = [FfiStr::new(Lie::NAME)];
static REST_WRITES: [FfiStr; 1] = [FfiStr::new(Rest::NAME)];
static SCHEMAS: [SchemaEntry; 46] = [
    Chunk::SCHEMA,
    Stair::SCHEMA,
    Hop::SCHEMA,
    Charted::SCHEMA,
    Route::SCHEMA,
    Held::SCHEMA,
    Paddle::SCHEMA,
    Bouncy::SCHEMA,
    Kick::SCHEMA,
    Size::SCHEMA,
    Body::SCHEMA,
    Contact::SCHEMA,
    Destination::SCHEMA,
    Follow::SCHEMA,
    Gravity::SCHEMA,
    Hide::SCHEMA,
    Motor::SCHEMA,
    Number::SCHEMA,
    Position::SCHEMA,
    Readout::SCHEMA,
    Scrolls::SCHEMA,
    Solid::SCHEMA,
    Tile::SCHEMA,
    Velocity::SCHEMA,
    View::SCHEMA,
    Walker::SCHEMA,
    Attached::SCHEMA,
    Hand::SCHEMA,
    Container::SCHEMA,
    Grip::SCHEMA,
    Deed::SCHEMA,
    Mouth::SCHEMA,
    Lock::SCHEMA,
    Eye::SCHEMA,
    Recall::SCHEMA,
    Energy::SCHEMA,
    Exertion::SCHEMA,
    Upkeep::SCHEMA,
    Grow::SCHEMA,
    Earth::SCHEMA,
    Water::SCHEMA,
    Sweat::SCHEMA,
    Seep::SCHEMA,
    Drink::SCHEMA,
    Rest::SCHEMA,
    Lie::SCHEMA,
];
static SYSTEMS: [SystemEntry; 12] = [
    SystemEntry {
        name: FfiStr::new("paddles"),
        reads: FfiSlice::new(&PADDLES_READS),
        writes: FfiSlice::new(&PADDLES_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<paddles::Paddles>,
    },
    SystemEntry {
        name: FfiStr::new("place"),
        reads: FfiSlice::new(&PLACE_READS),
        writes: FfiSlice::new(&PLACE_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<place::Place>,
    },
    SystemEntry {
        name: FfiStr::new("chart"),
        reads: FfiSlice::new(&CHART_READS),
        writes: FfiSlice::new(&CHART_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<chart::Chart>,
    },
    SystemEntry {
        name: FfiStr::new("walk"),
        reads: FfiSlice::new(&WALK_READS),
        writes: FfiSlice::new(&WALK_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<walk::Walk>,
    },
    SystemEntry {
        name: FfiStr::new("physics"),
        reads: FfiSlice::new(&PHYSICS_READS),
        writes: FfiSlice::new(&PHYSICS_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<physics::Physics>,
    },
    SystemEntry {
        name: FfiStr::new("camera"),
        reads: FfiSlice::new(&CAMERA_READS),
        writes: FfiSlice::new(&CAMERA_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<camera::Camera>,
    },
    SystemEntry {
        name: FfiStr::new("readout"),
        reads: FfiSlice::new(&READOUT_READS),
        writes: FfiSlice::new(&READOUT_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<readout::ShowNumbers>,
    },
    SystemEntry {
        name: FfiStr::new("grasp"),
        reads: FfiSlice::new(&GRASP_READS),
        writes: FfiSlice::new(&GRASP_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<grasp::Grasp>,
    },
    SystemEntry {
        name: FfiStr::new("perceive"),
        reads: FfiSlice::new(&PERCEIVE_READS),
        writes: FfiSlice::new(&PERCEIVE_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<perceive::Perceive>,
    },
    SystemEntry {
        name: FfiStr::new("energy"),
        reads: FfiSlice::new(&ENERGY_READS),
        writes: FfiSlice::new(&ENERGY_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<energy::Flow>,
    },
    SystemEntry {
        name: FfiStr::new("water"),
        reads: FfiSlice::new(&WATER_READS),
        writes: FfiSlice::new(&WATER_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<water::Waters>,
    },
    SystemEntry {
        name: FfiStr::new("rest"),
        reads: FfiSlice::new(&REST_READS),
        writes: FfiSlice::new(&REST_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<rest::Sleep>,
    },
];

export_plugin!(PluginDescriptor {
    abi_version: ABI_VERSION,
    name: FfiStr::new("common_systems"),
    version: FfiStr::new(env!("CARGO_PKG_VERSION")),
    schemas: FfiSlice::new(&SCHEMAS),
    systems: FfiSlice::new(&SYSTEMS),
});

#[cfg(test)]
pub(crate) mod testing {
    use antwika_host_static::load_alone;
    use antwika_ports::system::System;
    use std::sync::Arc;

    /// One of the plugin's systems, by name.
    pub fn system(name: &str) -> Arc<dyn System> {
        load_alone(super::descriptor)
            .unwrap()
            .systems
            .into_iter()
            .find(|system| system.descriptor().name == name)
            .unwrap()
    }
}
