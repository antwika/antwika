//! One input event.

/// An input event. Platform input is turned into these before it reaches
/// the simulation, so a replay needs only the events.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputEvent {
    /// The tick that sees the event.
    pub tick: u64,
    /// What happened, as defined by the game.
    pub kind: u32,
    /// The event's data.
    pub words: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_by_tick_first() {
        let early = InputEvent {
            tick: 1,
            kind: 9,
            words: vec![],
        };
        let late = InputEvent {
            tick: 2,
            kind: 0,
            words: vec![],
        };
        assert!(early < late);
    }
}
