//! Runs a world forward with recorded input.

use crate::tick::{TickError, run_ticks};
use crate::wiring::Schedule;
use antwika_domain::input::InputEvent;
use antwika_domain::world::World;
use antwika_ports::compute::Compute;

/// Replays `ticks` ticks from `start`, feeding `inputs` at their ticks.
///
/// # Errors
///
/// The first tick that fails.
pub fn replay(
    mut start: World,
    inputs: Vec<InputEvent>,
    ticks: u64,
    schedule: &Schedule,
    compute: Option<&dyn Compute>,
) -> Result<World, TickError> {
    start.push_inputs(inputs);
    run_ticks(start, schedule, compute, ticks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{Spawner, descriptor, schema};
    use crate::wiring::wire;
    use antwika_domain::schema::FieldKind;
    use antwika_domain::snapshot::{SnapshotHash, encode};
    use antwika_domain::system_config::SystemConfig;
    use antwika_ports::system::System;
    use std::sync::Arc;

    #[test]
    fn a_replay_reaches_the_recorded_state() {
        let mut world = World::new(vec![schema("A", &[FieldKind::U32])], 0).unwrap();
        world
            .set_systems(vec![SystemConfig {
                name: "spawn".into(),
                ..SystemConfig::default()
            }])
            .unwrap();
        let systems: Vec<Arc<dyn System>> =
            vec![Arc::new(Spawner(descriptor("spawn", &[], &[], None)))];
        let schedule = wire(&world, &systems).unwrap();
        let log = vec![
            InputEvent {
                tick: 1,
                kind: 0,
                words: vec![5],
            },
            InputEvent {
                tick: 3,
                kind: 0,
                words: vec![6],
            },
        ];
        let mut live = world.clone();
        for tick in 0..4 {
            live.push_inputs(log.iter().filter(|e| e.tick == tick).cloned());
            live = crate::tick::run_tick(&live, &schedule, None).unwrap().world;
        }
        let replayed = replay(world, log, 4, &schedule, None).unwrap();
        assert_eq!(
            SnapshotHash::of(&encode(&replayed)),
            SnapshotHash::of(&encode(&live))
        );
        assert_eq!(replayed.sets()[0].values(), &[5, 6]);
    }
}
