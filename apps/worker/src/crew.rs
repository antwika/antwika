//! The threads that help the engine's (D-480). A browser's worker cannot
//! start a thread and wait for it: the page's script starts a few, each a
//! worker with the same memory, and they wait here for work, take up what
//! is offered, and wait again.

use antwika_domain::cores::Machine;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Work for whoever is idle.
struct Offer {
    id: u64,
    help: &'static (dyn Fn() + Sync),
    /// How many more may take it up, and how many are at it.
    places: usize,
    at_it: usize,
}

#[derive(Default)]
struct Board {
    offers: Vec<Offer>,
    made: u64,
    /// How many threads help.
    helpers: usize,
}

/// The helping threads, and the work offered to them.
pub struct Crew {
    board: Mutex<Board>,
    /// Told when there is work, and when an offer's last helper is done.
    work: Condvar,
    done: Condvar,
    now: fn() -> Duration,
}

/// An offer, taken back when dropped, however the work beside it ended:
/// nobody takes it up any more, and whoever is at it is waited for.
struct Offered<'a>(&'a Crew, u64);

impl Drop for Offered<'_> {
    fn drop(&mut self) {
        let Self(crew, id) = *self;
        let mut board = crew.board();
        loop {
            let at = board.offers.iter().position(|offer| offer.id == id);
            let Some(at) = at else { return };
            board.offers[at].places = 0;
            if board.offers[at].at_it == 0 {
                board.offers.remove(at);
                return;
            }
            board = crew
                .done
                .wait(board)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

/// A place at an offer, left when dropped, however the work ended.
struct Place<'a>(&'a Crew, u64);

impl Drop for Place<'_> {
    fn drop(&mut self) {
        let Self(crew, id) = *self;
        let mut board = crew.board();
        // It is there until nobody is at it.
        for offer in board.offers.iter_mut().filter(|offer| offer.id == id) {
            offer.at_it -= 1;
            // A helper leaves once nothing is left to do.
            offer.places = 0;
        }
        drop(board);
        crew.done.notify_all();
    }
}

impl Crew {
    /// Nobody yet, with a clock to time work by.
    #[must_use]
    pub const fn new(now: fn() -> Duration) -> Self {
        Self {
            board: Mutex::new(Board {
                offers: Vec::new(),
                made: 0,
                helpers: 0,
            }),
            work: Condvar::new(),
            done: Condvar::new(),
            now,
        }
    }

    /// The board: whole even after a panic, each change to it being one.
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many are at work that was offered.
    #[must_use]
    pub fn busy(&self) -> usize {
        self.board().offers.iter().map(|offer| offer.at_it).sum()
    }

    /// The calling thread joins, and helps for as long as `on` says at
    /// each offer it has done its share of.
    pub fn help(&self, on: impl Fn() -> bool) {
        self.board().helpers += 1;
        while on() {
            let (help, _place) = self.taken();
            help();
        }
        self.board().helpers -= 1;
    }

    /// A place at the newest offer with one free, once there is one: the
    /// newest is what the others wait on.
    fn taken(&self) -> (&'static (dyn Fn() + Sync), Place<'_>) {
        let mut board = self.board();
        loop {
            let free = board.offers.iter_mut().rev().find(|offer| offer.places > 0);
            if let Some(offer) = free {
                offer.places -= 1;
                offer.at_it += 1;
                return (offer.help, Place(self, offer.id));
            }
            board = self
                .work
                .wait(board)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Machine for Crew {
    fn cores(&self) -> usize {
        self.board().helpers + 1
    }

    fn now(&self) -> Duration {
        (self.now)()
    }

    fn beside(&self, most: usize, help: &(dyn Fn() + Sync), own: &mut dyn FnMut()) {
        // SAFETY: `help` is called only from its offer on the board, by
        // threads counted there, and `offered` takes the offer off and
        // waits until none is in it before this returns or unwinds, so
        // it is not used after its borrow ends.
        let help: &'static (dyn Fn() + Sync) = unsafe { std::mem::transmute(help) };
        let mut board = self.board();
        let places = most.min(board.helpers);
        board.made += 1;
        let id = board.made;
        board.offers.push(Offer {
            id,
            help,
            places,
            at_it: 0,
        });
        drop(board);
        let _offered = Offered(self, id);
        for _ in 0..places {
            self.work.notify_one();
        }
        own();
    }
}
