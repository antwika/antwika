//! An allocator for threads that share a memory in a browser (D-480).
//! The one Rust brings there has one lock, taken for every piece asked for
//! and given back: with four threads at a tick they waited for each other
//! longer than they worked. Here each thread keeps the pieces it frees, by
//! size, and gives them out again without a lock; only bundles of them go
//! from thread to thread.

use std::alloc::{GlobalAlloc, Layout, System, handle_alloc_error};
use std::cell::UnsafeCell;
use std::ptr::{NonNull, null_mut};
use std::sync::{Mutex, PoisonError};

/// The sizes kept: 16 bytes apart up to 128, then four to each doubling up
/// to [`LARGEST`]. Larger pieces, few, are the system's.
const SIZES: usize = 40;
const LARGEST: usize = 32768;
/// What every piece kept is aligned to.
const ALIGNED: usize = 16;

/// Which size a piece of `size` bytes is kept as.
fn class(size: usize) -> usize {
    if size <= 128 {
        return size.div_ceil(16).max(1) - 1;
    }
    let doubling = (size - 1).ilog2() as usize;
    8 + (doubling - 7) * 4 + (((size - 1) >> (doubling - 2)) & 3)
}

/// The bytes of a piece of `class`.
fn bytes(class: usize) -> usize {
    if class < 8 {
        return (class + 1) * 16;
    }
    let (doubling, step) = ((class - 8) / 4 + 7, (class - 8) % 4 + 1);
    (1 << doubling) + (step << (doubling - 2))
}

/// How many pieces of `class` make a bundle.
fn bundle(class: usize) -> usize {
    (16384 / bytes(class)).clamp(1, 64)
}

/// A piece nobody uses: the next of its bundle, and, in the first of a
/// bundle, the next bundle.
struct Free {
    next: *mut Free,
    bundle: *mut Free,
}

/// A thread's free pieces of one size: those it gives and takes, and a
/// whole bundle more, or none.
#[derive(Clone, Copy)]
struct Shelf {
    first: *mut Free,
    count: usize,
    spare: *mut Free,
}

/// The bundles no thread has, of one size: the first, by its address.
struct Bundles(Mutex<usize>);

static LEFT: [Bundles; SIZES] = [const { Bundles(Mutex::new(0)) }; SIZES];

impl Bundles {
    fn put(&self, first: *mut Free) {
        let mut top = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // SAFETY: a bundle's first piece, which the caller gives away.
        unsafe { (*first).bundle = std::ptr::with_exposed_provenance_mut(*top) };
        *top = first.expose_provenance();
    }

    fn take(&self) -> *mut Free {
        let mut top = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let first: *mut Free = std::ptr::with_exposed_provenance_mut(*top);
        if !first.is_null() {
            // SAFETY: put there by `put`, and nobody's since.
            *top = unsafe { (*first).bundle }.expose_provenance();
        }
        first
    }
}

thread_local! {
    static SHELVES: UnsafeCell<[Shelf; SIZES]> = const {
        UnsafeCell::new([Shelf { first: null_mut(), count: 0, spare: null_mut() }; SIZES])
    };
}

/// A bundle's worth of new pieces of `class`; the end, with no memory left
/// for so little.
fn cut(class: usize) -> *mut Free {
    let (size, count) = (bytes(class), bundle(class));
    // SAFETY: a power of two to align to, and not empty.
    let (layout, whole) = unsafe {
        let layout = Layout::from_size_align_unchecked(size * count, ALIGNED);
        (layout, System.alloc(layout))
    };
    let whole = NonNull::new(whole).unwrap_or_else(|| handle_alloc_error(layout));
    let mut first = null_mut();
    for at in (0..count).rev() {
        // SAFETY: within what was just given, a piece each, aligned and
        // large enough for a `Free`.
        unsafe {
            let piece = whole.as_ptr().add(at * size).cast::<Free>();
            piece.write(Free {
                next: first,
                bundle: null_mut(),
            });
            first = piece;
        }
    }
    first
}

impl Shelf {
    fn give(&mut self, class: usize) -> *mut u8 {
        if self.first.is_null() {
            self.first = std::mem::replace(&mut self.spare, null_mut());
            if self.first.is_null() {
                self.first = LEFT[class].take();
            }
            if self.first.is_null() {
                self.first = cut(class);
            }
            self.count = bundle(class);
        }
        let piece = self.first;
        // SAFETY: on the shelf, so nobody's but this thread's.
        self.first = unsafe { (*piece).next };
        self.count -= 1;
        piece.cast()
    }

    fn keep(&mut self, class: usize, piece: *mut u8) {
        if self.count == bundle(class) {
            let full = std::mem::replace(&mut self.spare, self.first);
            if !full.is_null() {
                LEFT[class].put(full);
            }
            (self.first, self.count) = (null_mut(), 0);
        }
        let piece = piece.cast::<Free>();
        // SAFETY: given back, so nobody's; large enough and aligned.
        unsafe {
            piece.write(Free {
                next: self.first,
                bundle: null_mut(),
            });
        }
        self.first = piece;
        self.count += 1;
    }
}

/// The allocator.
pub struct Hoard;

fn kept(layout: Layout) -> bool {
    layout.size() <= LARGEST && layout.align() <= ALIGNED
}

// SAFETY: a piece is on one shelf, in one bundle or with whoever asked for
// it, never two of them; its size is its class's, no less than asked; and a
// layout is kept or the system's by itself alone, the same when given back.
unsafe impl GlobalAlloc for Hoard {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !kept(layout) {
            // SAFETY: as the caller has it.
            return unsafe { System.alloc(layout) };
        }
        let class = class(layout.size());
        // SAFETY: only this thread's, and nothing called meanwhile comes
        // back here: the system's allocator and a lock do not allocate.
        SHELVES.with(|shelves| unsafe { (&mut *shelves.get())[class].give(class) })
    }

    unsafe fn dealloc(&self, piece: *mut u8, layout: Layout) {
        if !kept(layout) {
            // SAFETY: as the caller has it, and given by the system.
            return unsafe { System.dealloc(piece, layout) };
        }
        let class = class(layout.size());
        // SAFETY: as in `alloc`.
        SHELVES.with(|shelves| unsafe { (&mut *shelves.get())[class].keep(class, piece) });
    }

    unsafe fn realloc(&self, piece: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's size does not overflow with the alignment.
        let new = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (kept(layout), kept(new)) {
            // SAFETY: as the caller has it, and given by the system.
            (false, false) => return unsafe { System.realloc(piece, layout, size) },
            // It has the room already.
            (true, true) if class(layout.size()) == class(size) => return piece,
            _ => {}
        }
        // SAFETY: a new piece, the old one's bytes, and the old one back.
        unsafe {
            let moved = self.alloc(new);
            if !moved.is_null() {
                moved.copy_from_nonoverlapping(piece, layout.size().min(size));
                self.dealloc(piece, layout);
            }
            moved
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_of_any_size_has_room_for_it_and_little_more() {
        for size in 1..=LARGEST {
            let class = class(size);
            assert!(class < SIZES && bytes(class) >= size, "{size}");
            assert!(
                class == 0 || bytes(class - 1) < size,
                "{size}: a size less does"
            );
            assert_eq!(bytes(class) % ALIGNED, 0);
        }
        assert_eq!((class(0), class(LARGEST)), (0, SIZES - 1));
    }

    /// Fills `len` bytes at `piece` with `mark`.
    unsafe fn fill(piece: *mut u8, len: usize, mark: u8) {
        // SAFETY: the caller's, `len` long.
        unsafe { piece.write_bytes(mark, len) };
    }

    #[test]
    fn threads_give_each_other_pieces_and_none_is_two_of_theirs() {
        // Each thread asks for pieces, marks them, hands every other on
        // to the next thread to give back, and finds its own as marked.
        let work = |mark: u8| {
            let mut kept: Vec<(usize, usize)> = Vec::new();
            let mut passed = Vec::new();
            for round in 0..20_000_usize {
                let size = round * 7919 % 700 + 1;
                let layout = Layout::from_size_align(size, 8).unwrap();
                // SAFETY: not empty; each piece given back once, as it was
                // asked for.
                unsafe {
                    let piece = Hoard.alloc(layout);
                    assert_eq!(piece.align_offset(ALIGNED), 0);
                    fill(piece, size, mark);
                    if round % 2 == 0 {
                        passed.push((piece.expose_provenance(), size));
                    } else {
                        kept.push((piece.expose_provenance(), size));
                    }
                }
                if kept.len() > 300 {
                    back(std::mem::take(&mut kept), mark);
                }
            }
            back(kept, mark);
            (passed, mark)
        };
        fn back(pieces: Vec<(usize, usize)>, mark: u8) {
            for (at, size) in pieces {
                let piece: *mut u8 = std::ptr::with_exposed_provenance_mut(at);
                // SAFETY: asked for above with this layout.
                unsafe {
                    let held = std::slice::from_raw_parts(piece, size);
                    assert!(held.iter().all(|&byte| byte == mark), "another's too");
                    Hoard.dealloc(piece, Layout::from_size_align(size, 8).unwrap());
                }
            }
        }
        for _ in 0..3 {
            std::thread::scope(|scope| {
                let all: Vec<_> = (1..=4)
                    .map(|mark| scope.spawn(move || work(mark)))
                    .collect();
                for made in all {
                    let (passed, mark) = made.join().unwrap();
                    scope.spawn(move || back(passed, mark));
                }
            });
        }
    }

    #[test]
    fn a_piece_grown_keeps_what_was_in_it() {
        // Within its room, to another size, to the system's, there, and
        // back; and one aligned to more than those kept are.
        let mut layout = Layout::from_size_align(100, 8).unwrap();
        // SAFETY: each piece as it was last given, with its layout.
        unsafe {
            let mut piece = Hoard.alloc(layout);
            fill(piece, 100, 9);
            for size in [110, 5000, LARGEST + 1, LARGEST * 3, 100] {
                piece = Hoard.realloc(piece, layout, size);
                layout = Layout::from_size_align(size, 8).unwrap();
                let held = std::slice::from_raw_parts(piece, 100);
                assert!(held.iter().all(|&byte| byte == 9), "{size}");
            }
            // To more than there is: nothing, and the piece as it was.
            let most = isize::MAX.cast_unsigned() - 4096;
            assert!(Hoard.realloc(piece, layout, most).is_null());
            assert_eq!(*piece, 9);
            Hoard.dealloc(piece, layout);
            let page = Layout::from_size_align(64, 4096).unwrap();
            let piece = Hoard.alloc(page);
            assert_eq!(piece.align_offset(4096), 0);
            Hoard.dealloc(piece, page);
        }
    }
}
