//! The systems games share, one plugin of fourteen (D-70). Each owns the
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
//!   (D-76, D-77); of a Stack, as many as asked, splitting it, and
//!   merges stacks of a kind that come to one place (D-106); no more
//!   than hands can grip and bodies carry (D-107).
//! - `perceive` keeps what each body remembers of things, from what it
//!   sees with its eyes and holds (D-78), round rock (D-84) and through
//!   air to other levels (D-89), and from what it is told (D-92); past
//!   its most, a body forgets its least Vivid memories first (D-105).
//! - `energy` moves energy between bodies, food and the earth: bodies
//!   burn it working, mouths eat it, stomachs digest it into the blood,
//!   hearts send the blood to every part, growing things draw it, and
//!   none is ever made or lost (D-79, D-90).
//! - `water` moves water the same way: bodies lose it to the earth and
//!   drink it from pools, which the earth seeps back into (D-80); it lies
//!   on the floor in puddles that dry, soaks the feet that step in it,
//!   and is poured out where things are asked to pour it (D-216 to
//!   D-219).
//! - `rest` tires bodies awake and rests them asleep (D-80).
//! - `hear` lets bodies with ears hear what is said near them (D-92).
//! - `health` hurts parts, starves those with no energy left and mends
//!   those with energy to spare (D-90).
//! - `chronicle` forgets the notes of what happened to whom in time
//!   (D-102).
#![deny(
    clippy::float_arithmetic,
    clippy::as_conversions,
    clippy::arithmetic_side_effects
)]

mod camera;
mod chronicle;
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
    Air, Attached, Body, Bouncy, Brawn, Chunk, Contact, Container, Deed, Destination, Drink, Ear,
    Earth, Energy, Exertion, Eye, Fat, Fill, Film, Follow, Foot, Gravity, Grip, Grow, Hand, Harm,
    Health, Heard, Heart, Held, Hide, Kick, Kind, Lame, Lie, Limb, Lock, Motor, Mouth, Note,
    Number, Paddle, Position, Pour, Puddle, Readout, Recall, Rest, Rots, Route, Scrolls, Seep,
    Shove, Size, Sole, Solid, Stack, Stair, Stomach, Sweat, Tile, Upkeep, Utterance, Velocity,
    View, Vital, Vivid, Walker, Wary, Water, Wing,
};

pub use physics::{advance, span};

static SCHEMAS: [SchemaEntry; 71] = [
    Note::SCHEMA,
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
    Vivid::SCHEMA,
    Stack::SCHEMA,
    Kind::SCHEMA,
    Rots::SCHEMA,
    Brawn::SCHEMA,
    Energy::SCHEMA,
    Exertion::SCHEMA,
    Upkeep::SCHEMA,
    Grow::SCHEMA,
    Earth::SCHEMA,
    Water::SCHEMA,
    Sweat::SCHEMA,
    Seep::SCHEMA,
    Fill::SCHEMA,
    Drink::SCHEMA,
    Puddle::SCHEMA,
    Film::SCHEMA,
    Sole::SCHEMA,
    Pour::SCHEMA,
    Wary::SCHEMA,
    Rest::SCHEMA,
    Lie::SCHEMA,
    Lame::SCHEMA,
];
static SYSTEMS: [SystemEntry; 14] = [
    SystemEntry {
        name: FfiStr::new("chronicle"),
        reads: FfiSlice::new(&chronicle::ChronicleReads::NAMES),
        writes: FfiSlice::new(&chronicle::ChronicleWrites::NAMES),
        spawns: FfiSlice::new(&chronicle::ChronicleWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<chronicle::Chronicle>,
    },
    SystemEntry {
        name: FfiStr::new("paddles"),
        reads: FfiSlice::new(&paddles::PaddlesReads::NAMES),
        writes: FfiSlice::new(&paddles::PaddlesWrites::NAMES),
        spawns: FfiSlice::new(&paddles::PaddlesWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<paddles::Paddles>,
    },
    SystemEntry {
        name: FfiStr::new("place"),
        reads: FfiSlice::new(&place::PlaceReads::NAMES),
        writes: FfiSlice::new(&place::PlaceWrites::NAMES),
        spawns: FfiSlice::new(&place::PlaceWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: true,
        cpu: run_kernel::<place::Place>,
    },
    SystemEntry {
        name: FfiStr::new("walk"),
        reads: FfiSlice::new(&walk::WalkReads::NAMES),
        writes: FfiSlice::new(&walk::WalkWrites::NAMES),
        spawns: FfiSlice::new(&walk::WalkWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<walk::Walk>,
    },
    SystemEntry {
        name: FfiStr::new("physics"),
        reads: FfiSlice::new(&physics::PhysicsReads::NAMES),
        writes: FfiSlice::new(&physics::PhysicsWrites::NAMES),
        spawns: FfiSlice::new(&physics::PhysicsWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<physics::Physics>,
    },
    SystemEntry {
        name: FfiStr::new("camera"),
        reads: FfiSlice::new(&camera::CameraReads::NAMES),
        writes: FfiSlice::new(&camera::CameraWrites::NAMES),
        spawns: FfiSlice::new(&camera::CameraWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<camera::Camera>,
    },
    SystemEntry {
        name: FfiStr::new("readout"),
        reads: FfiSlice::new(&readout::ShowNumbersReads::NAMES),
        writes: FfiSlice::new(&readout::ShowNumbersWrites::NAMES),
        spawns: FfiSlice::new(&readout::ShowNumbersWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<readout::ShowNumbers>,
    },
    SystemEntry {
        name: FfiStr::new("grasp"),
        reads: FfiSlice::new(&grasp::GraspReads::NAMES),
        writes: FfiSlice::new(&grasp::GraspWrites::NAMES),
        spawns: FfiSlice::new(&grasp::GraspWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<grasp::Grasp>,
    },
    SystemEntry {
        name: FfiStr::new("perceive"),
        reads: FfiSlice::new(&perceive::PerceiveReads::NAMES),
        writes: FfiSlice::new(&perceive::PerceiveWrites::NAMES),
        spawns: FfiSlice::new(&perceive::PerceiveWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<perceive::Perceive>,
    },
    SystemEntry {
        name: FfiStr::new("energy"),
        reads: FfiSlice::new(&energy::FlowReads::NAMES),
        writes: FfiSlice::new(&energy::FlowWrites::NAMES),
        spawns: FfiSlice::new(&energy::FlowWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<energy::Flow>,
    },
    SystemEntry {
        name: FfiStr::new("water"),
        reads: FfiSlice::new(&water::WatersReads::NAMES),
        writes: FfiSlice::new(&water::WatersWrites::NAMES),
        spawns: FfiSlice::new(&water::WatersWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<water::Waters>,
    },
    SystemEntry {
        name: FfiStr::new("health"),
        reads: FfiSlice::new(&health::MendReads::NAMES),
        writes: FfiSlice::new(&health::MendWrites::NAMES),
        spawns: FfiSlice::new(&health::MendWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<health::Mend>,
    },
    SystemEntry {
        name: FfiStr::new("hear"),
        reads: FfiSlice::new(&hear::HearReads::NAMES),
        writes: FfiSlice::new(&hear::HearWrites::NAMES),
        spawns: FfiSlice::new(&hear::HearWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
        cpu: run_kernel::<hear::Hear>,
    },
    SystemEntry {
        name: FfiStr::new("rest"),
        reads: FfiSlice::new(&rest::SleepReads::NAMES),
        writes: FfiSlice::new(&rest::SleepWrites::NAMES),
        spawns: FfiSlice::new(&rest::SleepWrites::SPAWNS),
        wgsl: FfiStr::EMPTY,
        split: false,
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
