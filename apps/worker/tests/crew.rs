//! The worker's engine on its crew of threads (D-480): the same colony, to
//! the byte, as on one. In a process of its own, since the crew is the
//! whole process's.

use antwika_domain::cores::{self, Machine, side_by_side};
use antwika_domain::snapshot::{decode, encode};
use antwika_runtime::Runtime;
use antwika_runtime::distant::{Ask, Told};
use antwika_storage_fs::FsData;
use antwika_web_worker::crew::Crew;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

fn now() -> Duration {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BEGAN.get_or_init(std::time::Instant::now).elapsed()
}

static CREW: Crew = Crew::new(now);

/// The colony after `ticks`, five at a time, as a copy that follows the
/// worker's engine has it.
fn played(ticks: u32) -> Vec<u8> {
    let runtime = Runtime::linked(antwika_engine::api(), antwika_composition::api()).unwrap();
    let path = "../../packages/games/colony/compositions/colony.ron";
    let (snapshot, manifest) = runtime.compose(path, &FsData).unwrap();
    let mut world = decode(&snapshot).unwrap();
    let mut keeper = antwika_web_worker::keeper(now).unwrap();
    let load = Ask::Load {
        run: 1,
        plugins: manifest.plugins,
        snapshot,
    };
    assert_eq!(keeper.hear(&load.encode()), None);
    for _ in 0..ticks / 5 {
        let told = keeper.hear(&Ask::Ticks(5).encode()).unwrap();
        let Ok(Told::Ticked { delta, took, .. }) = Told::decode(&told) else {
            panic!("no ticks");
        };
        assert!(took > Duration::ZERO);
        antwika_abi::runtime::Delta::follow(&delta, &mut world).unwrap();
    }
    encode(&world)
}

#[test]
fn a_colony_is_the_same_on_a_crew_as_on_one_thread() {
    // On one thread: a crew nobody has joined.
    cores::work_on(&CREW);
    assert_eq!(cores::cores(), 1);
    let alone = played(400);
    // Alone, what is offered is left to the one that offers it.
    let nobody = Crew::new(now);
    let mut did = false;
    nobody.beside(3, &|| panic!("nobody is there"), &mut || did = true);
    assert!(did && nobody.cores() == 1);
    let on = AtomicBool::new(true);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| CREW.help(|| on.load(Ordering::Acquire)));
        }
        while cores::cores() < 4 {
            std::thread::yield_now();
        }
        assert!(played(400) == alone, "the same colony");
        // Work inside work, more of it than there are threads.
        let outer: Vec<u64> = (0..40).collect();
        let sums = side_by_side(&outer, 1, |&at| {
            let inner: Vec<u64> = (0..100).collect();
            side_by_side(&inner, 3, |&i| i + at).iter().sum::<u64>()
        });
        let right: Vec<u64> = outer.iter().map(|at| 4950 + 100 * at).collect();
        assert_eq!(sums, right);
        // Helped until the last is done, though the thread that asked has
        // nothing of its own to do.
        let done = AtomicUsize::new(0);
        let slow = || {
            std::thread::sleep(Duration::from_millis(30));
            done.fetch_add(1, Ordering::AcqRel);
        };
        let mut waits = || {
            while CREW.busy() == 0 {
                std::thread::yield_now();
            }
        };
        CREW.beside(1, &slow, &mut waits);
        assert_eq!(done.load(Ordering::Acquire), 1);
        // Let go: each leaves at the end of a last piece of work.
        on.store(false, Ordering::Release);
        while cores::cores() > 1 {
            CREW.beside(3, &|| {}, &mut || {});
        }
    });
    assert!(CREW.now() > Duration::ZERO);
}
