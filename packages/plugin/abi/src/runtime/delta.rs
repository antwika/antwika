//! What changed in an engine instance since the app last asked: the
//! whole state, or only the values of some columns.

use antwika_domain::snapshot::{ByteReader, ByteWriter, decode};
use antwika_domain::world::World;

const EVERYTHING: u32 = 0;
const VALUES: u32 = 1;

/// A change to follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delta {
    /// The whole state, as snapshot bytes: after creating or loading an
    /// instance, or after a tick that spawned, despawned or changed
    /// which entities have which components.
    Everything(Vec<u8>),
    /// The new tick and the values of the columns systems wrote; which
    /// entities have which components did not change.
    Values {
        /// The tick reached.
        tick: u64,
        /// Component id and all its values, in slot order.
        columns: Vec<(u32, Vec<u32>)>,
    },
}

impl Delta {
    /// The bytes that cross the boundary.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = ByteWriter::default();
        match self {
            Self::Everything(snapshot) => {
                out.u32(EVERYTHING);
                out.raw(snapshot);
            }
            Self::Values { tick, columns } => {
                out.u32(VALUES);
                out.u64(*tick);
                out.len(columns.len());
                for (id, values) in columns {
                    out.u32(*id);
                    out.len(values.len());
                    out.words(values);
                }
            }
        }
        out.into_bytes()
    }

    /// Reads the bytes [`Delta::encode`] writes.
    ///
    /// # Errors
    ///
    /// Bytes that are not a delta.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut input = ByteReader::new(bytes);
        let error = |error| format!("delta: {error:?}");
        match input.u32().map_err(error)? {
            EVERYTHING => Ok(Self::Everything(
                input
                    .take(bytes.len().saturating_sub(4))
                    .map_err(error)?
                    .to_vec(),
            )),
            VALUES => {
                let tick = input.u64().map_err(error)?;
                let columns = (0..input.len().map_err(error)?)
                    .map(|_| {
                        let id = input.u32().map_err(error)?;
                        let count = input.len().map_err(error)?;
                        Ok((id, input.words(count).map_err(error)?))
                    })
                    .collect::<Result<_, String>>()?;
                Ok(Self::Values { tick, columns })
            }
            kind => Err(format!("delta: unknown kind {kind}")),
        }
    }

    /// Brings a copy of the instance's world up to date.
    ///
    /// # Errors
    ///
    /// A snapshot that does not decode, or values that do not fit the
    /// copy's columns.
    pub fn apply(self, world: &mut World) -> Result<(), String> {
        match self {
            Self::Everything(snapshot) => {
                *world = decode(&snapshot).map_err(|error| format!("delta: {error:?}"))?;
            }
            Self::Values { tick, columns } => {
                for (id, values) in columns {
                    let set = usize::try_from(id)
                        .ok()
                        .and_then(|id| world.sets_mut().get_mut(id));
                    let target = set
                        .map(|set| set.values_mut())
                        .filter(|target| target.len() == values.len());
                    target
                        .ok_or_else(|| format!("delta: column {id} does not fit"))?
                        .copy_from_slice(&values);
                }
                world.set_tick(tick);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use antwika_domain::schema::{ComponentSchema, FieldKind, FieldSchema};
    use antwika_domain::snapshot::encode;

    fn world() -> World {
        let schema = ComponentSchema {
            name: "A".into(),
            version: 1,
            fields: vec![FieldSchema {
                name: "v".into(),
                kind: FieldKind::U32,
                merge: None,
                conserved: false,
            }],
        };
        let mut world = World::new(vec![schema], 0).unwrap();
        world.spawn(vec![(0, vec![1])]).unwrap();
        world
    }

    #[test]
    fn round_trips_and_brings_a_copy_up_to_date() {
        let mut source = world();
        let mut copy = World::new(vec![], 9).unwrap();
        let everything = Delta::Everything(encode(&source));
        assert_eq!(Delta::decode(&everything.encode()), Ok(everything.clone()));
        everything.apply(&mut copy).unwrap();
        assert_eq!(copy, source);
        source.sets_mut()[0].values_mut()[0] = 5;
        source.set_tick(3);
        let values = Delta::Values {
            tick: 3,
            columns: vec![(0, vec![5])],
        };
        assert_eq!(Delta::decode(&values.encode()), Ok(values.clone()));
        values.apply(&mut copy).unwrap();
        assert_eq!(copy, source);
    }

    #[test]
    fn refuses_what_does_not_fit() {
        let mut copy = world();
        assert!(
            Delta::Values {
                tick: 0,
                columns: vec![(0, vec![1, 2])]
            }
            .apply(&mut copy)
            .is_err()
        );
        assert!(
            Delta::Values {
                tick: 0,
                columns: vec![(7, vec![1])]
            }
            .apply(&mut copy)
            .is_err()
        );
        assert!(
            Delta::Everything(b"junk".to_vec())
                .apply(&mut copy)
                .is_err()
        );
        assert_eq!(
            Delta::decode(&[9, 0, 0, 0]),
            Err("delta: unknown kind 9".into())
        );
        assert!(Delta::decode(&[1, 0]).is_err());
        assert!(Delta::decode(&[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]).is_err());
    }
}
