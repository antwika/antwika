//! A run kept on file, to go back into (D-543): the whole world every so
//! many ticks, each frame written as what differs from the one before, and
//! the settings changed on the way. The world being the same each time it is
//! played on from a frame, any tick is a frame and a few seconds away.
//!
//! The file only grows: a run stopped half way leaves all but the frame it
//! was writing.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

/// What a tape begins with.
const MAGIC: &[u8; 8] = b"COLTAPE1";
/// A frame in so many is whole, the rest made from the one before.
const WHOLE: usize = 30;
/// The bytes that must be alike for them to be copied from the frame before.
const BLOCK: usize = 16;
/// How long a frame's head is: its tick, its sort, and how long its counts,
/// its data and its world are.
const HEAD: usize = 8 + 1 + 4 + 4 + 4;

/// The sort of a frame.
const KEY: u8 = 0;
const DELTA: u8 = 1;
const SETTING: u8 = 2;

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

/// `new` written as copies out of `old` and what is in neither: runs of how
/// many bytes are given, from where and how many are copied, and those given.
fn delta(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut blocks: HashMap<&[u8], usize> = HashMap::new();
    for at in (0..old.len().saturating_sub(BLOCK)).step_by(BLOCK) {
        blocks.entry(&old[at..at + BLOCK]).or_insert(at);
    }
    let mut out = Vec::new();
    let (mut at, mut given, mut shift) = (0, 0, 0_isize);
    let mut run = |given: &[u8], from: usize, many: usize| {
        for value in [given.len(), from, many] {
            out.extend(u32::try_from(value).unwrap().to_le_bytes());
        }
        out.extend(given);
    };
    while at + BLOCK <= new.len() {
        let block = &new[at..at + BLOCK];
        // Where the last copy would go on, before anywhere else.
        let on = at.checked_add_signed(shift);
        let on = on.filter(|&from| old.get(from..from + BLOCK) == Some(block));
        let Some(from) = on.or_else(|| blocks.get(block).copied()) else {
            at += 4;
            continue;
        };
        let alike = old[from..].iter().zip(&new[at..]);
        let many = alike.take_while(|(a, b)| a == b).count() / 4 * 4;
        run(&new[given..at], from, many);
        shift = from as isize - at as isize;
        at += many;
        given = at;
    }
    run(&new[given..], 0, 0);
    out
}

/// The bytes [`delta`] made `changes` of, from `old`.
fn patched(old: &[u8], changes: &[u8], size: usize) -> Vec<u8> {
    let (mut new, mut at) = (Vec::with_capacity(size), 0);
    while at + 12 <= changes.len() {
        let (given, from, many) = (
            word(changes, at),
            word(changes, at + 4),
            word(changes, at + 8),
        );
        at += 12;
        new.extend(&changes[at..at + given]);
        at += given;
        new.extend(&old[from..from + many]);
    }
    new
}

/// A tape being written.
pub struct Recorder {
    file: File,
    /// Its name.
    pub name: String,
    /// The ticks between two frames.
    pub every: u64,
    last: Vec<u8>,
    since: usize,
}

impl Recorder {
    /// A new tape in the file `name`, over what was there.
    pub fn new(name: &str, every: u64) -> Result<Self, String> {
        let mut file = File::create(name).map_err(|error| format!("{name}: {error}"))?;
        file.write_all(MAGIC).map_err(|error| error.to_string())?;
        Ok(Self {
            file,
            name: name.into(),
            every: every.max(1),
            last: Vec::new(),
            since: 0,
        })
    }

    fn write(&mut self, tick: u64, sort: u8, counts: &str, data: &[u8], size: usize) {
        let mut frame = tick.to_le_bytes().to_vec();
        frame.push(sort);
        for value in [counts.len(), data.len(), size] {
            frame.extend(u32::try_from(value).unwrap().to_le_bytes());
        }
        frame.extend(counts.as_bytes());
        frame.extend(data);
        self.file.write_all(&frame).expect("the tape is written");
    }

    /// The world `bytes` at `tick`, and the session's `counts`.
    pub fn frame(&mut self, tick: u64, bytes: Vec<u8>, counts: &str) {
        if self.since.is_multiple_of(WHOLE) {
            self.write(tick, KEY, counts, &bytes, bytes.len());
        } else {
            let changes = delta(&self.last, &bytes);
            self.write(tick, DELTA, counts, &changes, bytes.len());
        }
        self.since += 1;
        self.last = bytes;
    }

    /// The setting `change`, `KEY VALUE`, made at `tick`.
    pub fn setting(&mut self, tick: u64, change: &str) {
        self.write(tick, SETTING, "", change.as_bytes(), 0);
    }

    /// The ticks till the next frame is due, at `tick`.
    pub fn due(&self, tick: u64) -> u64 {
        self.every - tick % self.every
    }
}

/// A frame's place on a tape.
struct Frame {
    tick: u64,
    sort: u8,
    counts: usize,
    data: usize,
    size: usize,
    /// Where its counts begin in the file.
    at: u64,
}

/// A tape to go back into.
pub struct Tape {
    file: File,
    frames: Vec<Frame>,
}

impl Tape {
    /// The tape in the file `name`.
    pub fn open(name: &str) -> Result<Self, String> {
        let told = |error: std::io::Error| format!("{name}: {error}");
        let mut file = File::open(name).map_err(told)?;
        let long = file.metadata().map_err(told)?.len();
        let mut magic = [0; 8];
        file.read_exact(&mut magic).map_err(told)?;
        if &magic != MAGIC {
            return Err(format!("{name} is no tape"));
        }
        let (mut frames, mut at) = (Vec::new(), 8_u64);
        let mut head = [0; HEAD];
        while file.seek(SeekFrom::Start(at)).is_ok() && file.read_exact(&mut head).is_ok() {
            let frame = Frame {
                tick: u64::from_le_bytes(head[..8].try_into().unwrap()),
                sort: head[8],
                counts: word(&head, 9),
                data: word(&head, 13),
                size: word(&head, 17),
                at: at + HEAD as u64,
            };
            at = frame.at + (frame.counts + frame.data) as u64;
            if at > long {
                break;
            }
            frames.push(frame);
        }
        Ok(Self { file, frames })
    }

    /// The ticks of its frames, in order.
    pub fn ticks(&self) -> impl Iterator<Item = u64> + '_ {
        let worlds = self.frames.iter().filter(|frame| frame.sort != SETTING);
        worlds.map(|frame| frame.tick)
    }

    fn read(&mut self, at: usize) -> (String, Vec<u8>) {
        let frame = &self.frames[at];
        let mut bytes = vec![0; frame.counts + frame.data];
        self.file
            .seek(SeekFrom::Start(frame.at))
            .and_then(|_| self.file.read_exact(&mut bytes))
            .expect("the tape is read");
        let data = bytes.split_off(frame.counts);
        (String::from_utf8_lossy(&bytes).into_owned(), data)
    }

    /// The last world on or before `tick`: its bytes and the counts with it.
    pub fn at(&mut self, tick: u64) -> Option<(Vec<u8>, String)> {
        let fits = |frame: &Frame| frame.sort != SETTING && frame.tick <= tick;
        let last = self.frames.iter().rposition(fits)?;
        let first = self.frames[..=last].iter().rposition(|it| it.sort == KEY)?;
        let (mut counts, mut world) = self.read(first);
        for at in first + 1..=last {
            if self.frames[at].sort == DELTA {
                let size = self.frames[at].size;
                let (told, changes) = self.read(at);
                (counts, world) = (told, patched(&world, &changes, size));
            }
        }
        Some((world, counts))
    }

    /// The settings made on it till `tick`, in order.
    pub fn settings(&mut self, tick: u64) -> Vec<String> {
        let made = |frame: &Frame| frame.sort == SETTING && frame.tick <= tick;
        let places = (0..self.frames.len()).filter(|&at| made(&self.frames[at]));
        let places: Vec<usize> = places.collect();
        let mut settings = Vec::new();
        for at in places {
            settings.push(String::from_utf8_lossy(&self.read(at).1).into_owned());
        }
        settings
    }
}
