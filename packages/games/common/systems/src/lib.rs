//! The systems games share, one plugin of thirteen (D-70). Each owns the
//! components it writes; a game drives them through the components it
//! writes itself:
//!
//! - `place` draws things where they are: Position from a Body, a Walker
//!   or a Tile, less the View for things that Scroll, hidden ones out of
//!   sight.
//! - `walk` moves each Walker a step at a time toward its Destination,
//!   round rock and Solid things, eight ways and up and down Stairs,
//!   flying over and through Air on Wings or falling through it without,
//!   planning long ways over an atlas of the ground it keeps (D-85,
//!   D-87).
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
//!   sees with its eyes and holds (D-78), round rock (D-84) and through
//!   air to other levels (D-89), and from what it is told (D-92).
//! - `energy` moves energy between bodies, food and the earth: bodies
//!   burn it working, mouths eat it, stomachs digest it into the blood,
//!   hearts send the blood to every part, growing things draw it, and
//!   none is ever made or lost (D-79, D-90).
//! - `water` moves water the same way: bodies lose it to the earth and
//!   drink it from pools, which the earth seeps back into (D-80).
//! - `rest` tires bodies awake and rests them asleep (D-80).
//! - `hear` lets bodies with ears hear what is said near them (D-92).
//! - `health` hurts parts, starves those with no energy left and mends
//!   those with energy to spare (D-90).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod camera;
mod energy;
mod flow;
mod grasp;
mod health;
mod hear;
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
    Air, Attached, Body, Bouncy, Chunk, Contact, Container, Deed, Destination, Drink, Ear, Earth,
    Energy, Exertion, Eye, Fat, Follow, Foot, Gravity, Grip, Grow, Hand, Harm, Health, Heard,
    Heart, Held, Hide, Kick, Lie, Limb, Lock, Motor, Mouth, Number, Paddle, Position, Readout,
    Recall, Rest, Route, Scrolls, Seep, Shove, Size, Solid, Stair, Stomach, Sweat, Tile, Upkeep,
    Utterance, Velocity, View, Vital, Walker, Water, Wing,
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
static WALK_READS: [FfiStr; 15] = [
    FfiStr::new(Destination::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Rest::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Stair::NAME),
    FfiStr::new(Air::NAME),
    FfiStr::new(Wing::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Foot::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Vital::NAME),
    FfiStr::new(Shove::NAME),
];
static WALK_WRITES: [FfiStr; 4] = [
    FfiStr::new(Walker::NAME),
    FfiStr::new(Exertion::NAME),
    FfiStr::new(Route::NAME),
    FfiStr::new(Harm::NAME),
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
static GRASP_READS: [FfiStr; 7] = [
    FfiStr::new(Grip::NAME),
    FfiStr::new(Hand::NAME),
    FfiStr::new(Container::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Lock::NAME),
    FfiStr::new(Health::NAME),
];
static GRASP_WRITES: [FfiStr; 3] = [
    FfiStr::new(Attached::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Deed::NAME),
];
static PERCEIVE_READS: [FfiStr; 12] = [
    FfiStr::new(Eye::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Lock::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Air::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Heard::NAME),
    FfiStr::new(Vital::NAME),
];
static PERCEIVE_WRITES: [FfiStr; 1] = [FfiStr::new(Recall::NAME)];
static ENERGY_READS: [FfiStr; 11] = [
    FfiStr::new(Exertion::NAME),
    FfiStr::new(Upkeep::NAME),
    FfiStr::new(Grow::NAME),
    FfiStr::new(Earth::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Heart::NAME),
    FfiStr::new(Stomach::NAME),
    FfiStr::new(Fat::NAME),
    FfiStr::new(Vital::NAME),
];
static ENERGY_WRITES: [FfiStr; 1] = [FfiStr::new(Energy::NAME)];
static WATER_READS: [FfiStr; 10] = [
    FfiStr::new(Sweat::NAME),
    FfiStr::new(Seep::NAME),
    FfiStr::new(Earth::NAME),
    FfiStr::new(Drink::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Mouth::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Heart::NAME),
];
static WATER_WRITES: [FfiStr; 1] = [FfiStr::new(Water::NAME)];
static HEALTH_READS: [FfiStr; 5] = [
    FfiStr::new(Harm::NAME),
    FfiStr::new(Energy::NAME),
    FfiStr::new(Water::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Vital::NAME),
];
static HEALTH_WRITES: [FfiStr; 1] = [FfiStr::new(Health::NAME)];
static HEAR_READS: [FfiStr; 11] = [
    FfiStr::new(Utterance::NAME),
    FfiStr::new(Ear::NAME),
    FfiStr::new(Attached::NAME),
    FfiStr::new(Walker::NAME),
    FfiStr::new(Tile::NAME),
    FfiStr::new(Chunk::NAME),
    FfiStr::new(Air::NAME),
    FfiStr::new(Solid::NAME),
    FfiStr::new(Size::NAME),
    FfiStr::new(Health::NAME),
    FfiStr::new(Vital::NAME),
];
static HEAR_WRITES: [FfiStr; 1] = [FfiStr::new(Heard::NAME)];
static REST_READS: [FfiStr; 1] = [FfiStr::new(Lie::NAME)];
static REST_WRITES: [FfiStr; 1] = [FfiStr::new(Rest::NAME)];
static SCHEMAS: [SchemaEntry; 58] = [
    Shove::SCHEMA,
    Vital::SCHEMA,
    Ear::SCHEMA,
    Utterance::SCHEMA,
    Heard::SCHEMA,
    Fat::SCHEMA,
    Health::SCHEMA,
    Harm::SCHEMA,
    Limb::SCHEMA,
    Foot::SCHEMA,
    Heart::SCHEMA,
    Stomach::SCHEMA,
    Air::SCHEMA,
    Wing::SCHEMA,
    Chunk::SCHEMA,
    Stair::SCHEMA,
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
static SYSTEMS: [SystemEntry; 13] = [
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
        name: FfiStr::new("health"),
        reads: FfiSlice::new(&HEALTH_READS),
        writes: FfiSlice::new(&HEALTH_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<health::Mend>,
    },
    SystemEntry {
        name: FfiStr::new("hear"),
        reads: FfiSlice::new(&HEAR_READS),
        writes: FfiSlice::new(&HEAR_WRITES),
        spawns: FfiSlice::new(&[]),
        wgsl: FfiStr::EMPTY,
        cpu: run_kernel::<hear::Hear>,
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
