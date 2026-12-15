//! Scenes recorded to be watched (D-316): with `SCENE_RECORD` naming a
//! folder, each scene a test plays is written there as it was played,
//! `TEST.N.ron`, N counting the test's plays: the scene it was made from,
//! the lines its world and the colony's composition differ by from theirs,
//! and the ticks it was played for. The web app plays one back, and the
//! wiki links each test to it.

use std::cell::Cell;
use std::fmt::Write as _;
use std::path::Path;

/// A step of a line patch: keep so many lines of the original, drop so
/// many, or put these in.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    Keep(usize),
    Drop(usize),
    Put(Vec<String>),
}

/// The fewest lines `before` must lose and gain to become `after`, as
/// Myers's diff finds them: keeps, drops and puts, in order.
fn diff(before: &[&str], after: &[&str]) -> Vec<Step> {
    let size = |len: usize| i64::try_from(len).unwrap_or(i64::MAX);
    let index = |at: i64| usize::try_from(at).unwrap_or(0);
    let (n, m) = (size(before.len()), size(after.len()));
    let max = n + m;
    let offset = max + 1;
    let mut v = vec![0i64; index(2 * max + 3)];
    let mut trace: Vec<Vec<i64>> = Vec::new();
    'search: for d in 0..=max {
        trace.push(v.clone());
        for k in (-d..=d).step_by(2) {
            let at = index(k + offset);
            let mut x = if k == -d || (k != d && v[at - 1] < v[at + 1]) {
                v[at + 1]
            } else {
                v[at - 1] + 1
            };
            let mut y = x - k;
            while x < n && y < m && before[index(x)] == after[index(y)] {
                x += 1;
                y += 1;
            }
            v[at] = x;
            if x >= n && y >= m {
                break 'search;
            }
        }
    }
    // Back from the end, each step of the path a keep, a drop or a put.
    let mut edits: Vec<(char, i64)> = Vec::new();
    let (mut x, mut y) = (n, m);
    for (d, v) in trace.iter().enumerate().rev() {
        let d = size(d);
        let k = x - y;
        let down = k == -d || (k != d && v[index(k - 1 + offset)] < v[index(k + 1 + offset)]);
        let prev_k = if down { k + 1 } else { k - 1 };
        let prev_x = v[index(prev_k + offset)];
        let prev_y = prev_x - prev_k;
        while x > prev_x && y > prev_y {
            edits.push(('=', x - 1));
            x -= 1;
            y -= 1;
        }
        if d > 0 {
            edits.push(if down { ('+', y - 1) } else { ('-', x - 1) });
        }
        (x, y) = (prev_x, prev_y);
    }
    edits.reverse();
    let mut steps: Vec<Step> = Vec::new();
    for (op, at) in edits {
        match (op, steps.last_mut()) {
            ('=', Some(Step::Keep(count))) | ('-', Some(Step::Drop(count))) => *count += 1,
            ('=', _) => steps.push(Step::Keep(1)),
            ('-', _) => steps.push(Step::Drop(1)),
            (_, Some(Step::Put(lines))) => lines.push(after[index(at)].to_string()),
            _ => steps.push(Step::Put(vec![after[index(at)].to_string()])),
        }
    }
    steps
}

/// `patch` as RON, a list of `Keep(n)`, `Drop(n)` and `Put([...])`.
fn ron(patch: &[Step]) -> String {
    let steps: Vec<String> = patch
        .iter()
        .map(|step| match step {
            Step::Keep(count) => format!("Keep({count})"),
            Step::Drop(count) => format!("Drop({count})"),
            Step::Put(lines) => {
                let lines: Vec<String> = lines.iter().map(|line| format!("{line:?}")).collect();
                format!("Put([{}])", lines.join(", "))
            }
        })
        .collect();
    format!("[{}]", steps.join(", "))
}

thread_local! {
    /// How many scenes this test has played.
    static PLAYS: Cell<u32> = const { Cell::new(0) };
    /// What the web app is to watch for as it plays this test's scenes
    /// back, as RON, a list of the shell's `Watch` (D-403).
    static WATCHES: std::cell::RefCell<String> = std::cell::RefCell::new("[]".to_string());
}

/// Has the scenes this test plays from now on recorded with `watches`, a
/// RON list of the shell's `Watch`: what the web app looks out for as it
/// plays them back, and does then (D-403).
pub(super) fn watching(watches: &str) {
    WATCHES.with(|kept| *kept.borrow_mut() = watches.to_string());
}

/// The scenes' folder, and the colony's composition, from the tests'.
fn packages() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages"))
}

/// Records `world` played for `ticks` under `composition`, the colony's
/// if none, when `SCENE_RECORD` names a folder; else does nothing.
pub(super) fn record(world: &str, composition: Option<&str>, ticks: u64) {
    let Some(folder) = std::env::var_os("SCENE_RECORD") else {
        return;
    };
    write(Path::new(&folder), world, composition, ticks);
}

fn write(folder: &Path, world: &str, composition: Option<&str>, ticks: u64) {
    let test = std::thread::current()
        .name()
        .unwrap_or("unnamed")
        .replace("::", ".");
    let play = PLAYS.with(|plays| {
        plays.set(plays.get() + 1);
        plays.get()
    });
    let first = world.lines().next().unwrap_or("");
    let scenes = packages().join("games/colony/data/scenes");
    let mut names: Vec<_> = std::fs::read_dir(&scenes)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    names.sort();
    let made_from = names.into_iter().find_map(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        (text.lines().next() == Some(first)).then(|| {
            let name = path.file_stem()?.to_string_lossy().into_owned();
            Some((name, text))
        })?
    });
    let Some((scene, base)) = made_from else {
        return;
    };
    let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
    let (base, world) = (lines(&base), lines(world));
    fn as_refs(lines: &[String]) -> Vec<&str> {
        lines.iter().map(String::as_str).collect()
    }
    let world = diff(&as_refs(&base), &as_refs(&world));
    let colony = std::fs::read_to_string(packages().join("games/colony/compositions/colony.ron"))
        .unwrap_or_default();
    let composition = composition.map_or_else(Vec::new, |text| {
        diff(&as_refs(&lines(&colony)), &as_refs(&lines(text)))
    });
    let watches = WATCHES.with(|kept| kept.borrow().clone());
    let mut out = String::new();
    let _ = writeln!(
        out,
        "(test: {test:?}, play: {play}, scene: {scene:?}, ticks: {ticks}, world: {}, composition: {}, watches: {watches})",
        ron(&world),
        ron(&composition)
    );
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{test}.{play}.ron")), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_patch_is_the_fewest_lines_lost_and_gained() {
        let patch = diff(&["a", "b", "c", "d"], &["a", "x", "c", "d", "e"]);
        assert_eq!(
            patch,
            vec![
                Step::Keep(1),
                Step::Drop(1),
                Step::Put(vec!["x".into()]),
                Step::Keep(2),
                Step::Put(vec!["e".into()]),
            ]
        );
        assert_eq!(
            ron(&patch),
            r#"[Keep(1), Drop(1), Put(["x"]), Keep(2), Put(["e"])]"#
        );
        assert_eq!(diff(&[], &[]), vec![]);
    }
}
