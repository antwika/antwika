//! An engine that runs somewhere else (D-480): on a page, in a worker of
//! its own, so that a tick holds no frame up. What is said to it and what
//! it says are bytes, and the copy of the world on this side follows it by
//! its deltas, as it follows an engine beside it.
//!
//! [`Ask`] is what is said to it and [`Told`] what it says; a [`Keeper`]
//! is its side, doing what is asked with an engine of its own.

use crate::{EngineInstance, Runtime};
use antwika_abi::runtime::RawPluginHost;
use antwika_domain::input::InputEvent;
use antwika_domain::snapshot::{ByteReader, ByteWriter, SnapshotError};
use std::time::Duration;

/// The way to an engine somewhere else, and back.
pub trait Distant {
    /// Sends it an [`Ask`]'s bytes; they arrive in the order sent.
    fn send(&mut self, ask: Vec<u8>);

    /// The next [`Told`]'s bytes that arrived, if any did.
    ///
    /// # Errors
    ///
    /// Why it is gone: nothing comes from it any more.
    fn told(&mut self) -> Result<Option<Vec<u8>>, String>;
}

/// What is asked of an engine somewhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Go on from `snapshot`, with `plugins`; what is told from then on
    /// is of `run`, by which what was still on its way is known.
    Load {
        run: u32,
        plugins: Vec<String>,
        snapshot: Vec<u8>,
    },
    /// Queue an input event for the tick it names.
    Input(InputEvent),
    /// Run so many ticks, and tell what they changed.
    Ticks(u32),
}

/// What an engine somewhere else tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// It is there, built from the sources `build` names.
    Ready { build: String },
    /// The ticks asked for are done: how long they took, as they were
    /// timed, and what they changed, a delta's bytes.
    Ticked {
        run: u32,
        ticks: u32,
        took: Duration,
        timings: Vec<(String, Duration, u64)>,
        delta: Vec<u8>,
    },
    /// What was asked could not be done.
    Failed { run: u32, reason: String },
}

fn broken(error: SnapshotError) -> String {
    format!("a message: {error:?}")
}

/// `time` as nanoseconds, some six hundred years at most.
fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

fn put(out: &mut ByteWriter, bytes: &[u8]) {
    out.len(bytes.len());
    out.raw(bytes);
}

fn got(input: &mut ByteReader<'_>) -> Result<Vec<u8>, SnapshotError> {
    let len = input.len()?;
    Ok(input.take(len)?.to_vec())
}

impl Ask {
    /// As bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = ByteWriter::default();
        match self {
            Self::Load {
                run,
                plugins,
                snapshot,
            } => {
                out.u32(0);
                out.u32(*run);
                out.len(plugins.len());
                plugins.iter().for_each(|name| out.string(name));
                put(&mut out, snapshot);
            }
            Self::Input(event) => {
                out.u32(1);
                out.u64(event.tick);
                out.u32(event.kind);
                out.len(event.words.len());
                out.words(&event.words);
            }
            Self::Ticks(count) => {
                out.u32(2);
                out.u32(*count);
            }
        }
        out.into_bytes()
    }

    /// From bytes.
    ///
    /// # Errors
    ///
    /// Bytes that are no such message.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let input = &mut ByteReader::new(bytes);
        match input.u32().map_err(broken)? {
            0 => Self::load(input).map_err(broken),
            1 => Self::input(input).map_err(broken),
            2 => input.u32().map(Self::Ticks).map_err(broken),
            other => Err(format!("a message of kind {other}")),
        }
    }

    fn load(input: &mut ByteReader<'_>) -> Result<Self, SnapshotError> {
        let run = input.u32()?;
        let plugins = (0..input.len()?)
            .map(|_| input.string())
            .collect::<Result<_, _>>()?;
        let snapshot = got(input)?;
        Ok(Self::Load {
            run,
            plugins,
            snapshot,
        })
    }

    fn input(input: &mut ByteReader<'_>) -> Result<Self, SnapshotError> {
        let (tick, kind, len) = (input.u64()?, input.u32()?, input.len()?);
        let words = input.words(len)?;
        Ok(Self::Input(InputEvent { tick, kind, words }))
    }
}

impl Told {
    /// As bytes.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = ByteWriter::default();
        match self {
            Self::Ready { build } => {
                out.u32(0);
                out.string(build);
            }
            Self::Ticked {
                run,
                ticks,
                took,
                timings,
                delta,
            } => {
                out.u32(1);
                out.u32(*run);
                out.u32(*ticks);
                out.u64(nanos(*took));
                out.len(timings.len());
                for (name, took, runs) in timings {
                    out.string(name);
                    out.u64(nanos(*took));
                    out.u64(*runs);
                }
                put(&mut out, delta);
            }
            Self::Failed { run, reason } => {
                out.u32(2);
                out.u32(*run);
                out.string(reason);
            }
        }
        out.into_bytes()
    }

    /// From bytes.
    ///
    /// # Errors
    ///
    /// Bytes that are no such message.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let input = &mut ByteReader::new(bytes);
        match input.u32().map_err(broken)? {
            0 => input.string().map(|build| Self::Ready { build }),
            1 => Self::ticked(input),
            2 => Self::failed(input),
            other => return Err(format!("a message of kind {other}")),
        }
        .map_err(broken)
    }

    fn ticked(input: &mut ByteReader<'_>) -> Result<Self, SnapshotError> {
        let (run, ticks) = (input.u32()?, input.u32()?);
        let took = Duration::from_nanos(input.u64()?);
        let timings = (0..input.len()?)
            .map(|_| {
                let name = input.string()?;
                Ok((name, Duration::from_nanos(input.u64()?), input.u64()?))
            })
            .collect::<Result<_, _>>()?;
        let delta = got(input)?;
        Ok(Self::Ticked {
            run,
            ticks,
            took,
            timings,
            delta,
        })
    }

    fn failed(input: &mut ByteReader<'_>) -> Result<Self, SnapshotError> {
        let (run, reason) = (input.u32()?, input.string()?);
        Ok(Self::Failed { run, reason })
    }
}

/// The side of an engine that runs somewhere else: does what is asked of
/// it, one thing after another.
pub struct Keeper {
    // The engine instance must be dropped before its runtime.
    engine: Option<EngineInstance>,
    runtime: Runtime,
    host: Box<dyn RawPluginHost>,
    /// The time by its machine's clock.
    now: fn() -> Duration,
    run: u32,
}

impl Keeper {
    /// One without an engine, until it is asked to load a state.
    #[must_use]
    pub fn new(runtime: Runtime, host: Box<dyn RawPluginHost>, now: fn() -> Duration) -> Self {
        Self {
            engine: None,
            runtime,
            host,
            now,
            run: 0,
        }
    }

    /// Does what `ask`, an [`Ask`]'s bytes, says; the bytes of what it
    /// has to tell of it, if anything.
    pub fn hear(&mut self, ask: &[u8]) -> Option<Vec<u8>> {
        let told = Ask::decode(ask).and_then(|ask| self.done(ask));
        let told = told.unwrap_or_else(|reason| {
            Some(Told::Failed {
                run: self.run,
                reason,
            })
        });
        told.map(|told| told.encode())
    }

    fn done(&mut self, ask: Ask) -> Result<Option<Told>, String> {
        match ask {
            Ask::Load {
                run,
                plugins,
                snapshot,
            } => {
                self.run = run;
                self.engine = None;
                self.engine = Some(self.loaded(&plugins, &snapshot)?);
                Ok(None)
            }
            Ask::Input(event) => {
                self.loaded_one()?.push_input(&event);
                Ok(None)
            }
            Ask::Ticks(ticks) => {
                let (run, now) = (self.run, self.now);
                let engine = self.loaded_one()?;
                let began = now();
                engine.tick(u64::from(ticks))?;
                let delta = engine.changes();
                Ok(Some(Told::Ticked {
                    run,
                    ticks,
                    took: now().saturating_sub(began),
                    timings: engine.timings(),
                    delta,
                }))
            }
        }
    }

    /// The engine, once a state was loaded.
    fn loaded_one(&mut self) -> Result<&mut EngineInstance, String> {
        self.engine.as_mut().ok_or("nothing loaded".into())
    }

    /// A new engine at `snapshot`, with `plugins` wired; whoever asked
    /// has the state, and is told only what changes from it on.
    fn loaded(&mut self, plugins: &[String], snapshot: &[u8]) -> Result<EngineInstance, String> {
        let plugins = plugins
            .iter()
            .map(|name| {
                let plugin = self.host.raw(name);
                plugin.map_err(|error| format!("plugin: {error:?}"))
            })
            .collect::<Result<_, _>>()?;
        let mut engine = self.runtime.engine(snapshot)?;
        engine.replace_plugins(plugins)?;
        engine.changes();
        Ok(engine)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_back_as_they_were() {
        let asks = [
            Ask::Load {
                run: 3,
                plugins: vec!["a".into(), "b".into()],
                snapshot: vec![1, 2, 3],
            },
            Ask::Input(InputEvent {
                tick: 1 << 40,
                kind: 2,
                words: vec![7, 8],
            }),
            Ask::Ticks(9),
        ];
        for ask in asks {
            let bytes = ask.encode();
            assert_eq!(Ask::decode(&bytes), Ok(ask));
            let short = |len: usize| Ask::decode(&bytes[..len]).is_err();
            assert!((0..bytes.len()).all(short));
        }
        let told = [
            Told::Ready { build: "x".into() },
            Told::Ticked {
                run: 1,
                ticks: 2,
                took: Duration::from_micros(5),
                timings: vec![("s".into(), Duration::from_nanos(9), 4)],
                delta: vec![4, 5],
            },
            Told::Failed {
                run: 1,
                reason: "why".into(),
            },
        ];
        for told in told {
            let bytes = told.encode();
            assert_eq!(Told::decode(&bytes), Ok(told));
            let short = |len: usize| Told::decode(&bytes[..len]).is_err();
            assert!((0..bytes.len()).all(short));
        }
        let odd = 9u32.to_le_bytes();
        assert_eq!(Ask::decode(&odd), Err("a message of kind 9".into()));
        assert_eq!(Told::decode(&odd), Err("a message of kind 9".into()));
    }
}
