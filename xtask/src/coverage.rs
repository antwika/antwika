//! Reads `cargo llvm-cov --show-missing-lines`, or the lcov files of
//! the tests run in parts, merged, and applies `coverage.ron`.

use serde::Deserialize;

/// A file allowed to have uncovered lines, and why.
#[derive(Clone, Debug, Deserialize)]
pub struct Exception {
    /// The file, relative to the workspace.
    pub file: String,
    /// Why it cannot be covered.
    pub reason: String,
}

/// Parses `coverage.ron`.
///
/// # Errors
///
/// Text that is not an exceptions list.
pub fn parse(text: &str) -> Result<Vec<Exception>, String> {
    ron::from_str(text).map_err(|error| format!("coverage.ron: {error}"))
}

/// The uncovered files in llvm-cov's report, relative to `root`, with
/// their line ranges, leaving out the exceptions.
#[must_use]
pub fn uncovered(report: &str, root: &str, exceptions: &[Exception]) -> Vec<String> {
    let Some((_, missing)) = report.split_once("Uncovered Lines:") else {
        return Vec::new();
    };
    missing
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(file, lines)| {
            let file = file
                .trim()
                .strip_prefix(root)
                .unwrap_or(file.trim())
                .trim_start_matches('/');
            (file.to_string(), lines.trim().to_string())
        })
        .filter(|(file, _)| !exceptions.iter().any(|e| e.file == *file))
        .map(|(file, lines)| format!("{file}: {lines}"))
        .collect()
}

/// The report llvm-cov's `--show-missing-lines` gives, of the lcov files
/// `parts`, each of a part of the tests: every line no part ran, in
/// ranges, by file. A line any part ran is covered.
#[must_use]
pub fn merged(parts: &[&str]) -> String {
    use std::collections::BTreeMap;
    let mut hits: BTreeMap<String, BTreeMap<u64, u64>> = BTreeMap::new();
    for part in parts {
        let mut file = String::new();
        for line in part.lines() {
            if let Some(name) = line.strip_prefix("SF:") {
                file = name.to_string();
            } else if let Some((at, count)) = line
                .strip_prefix("DA:")
                .and_then(|data| data.split_once(','))
            {
                let (Ok(at), Ok(count)) = (
                    at.parse::<u64>(),
                    count.split(',').next().unwrap_or("").parse::<u64>(),
                ) else {
                    continue;
                };
                let seen = hits.entry(file.clone()).or_default().entry(at).or_insert(0);
                *seen = (*seen).max(count);
            }
        }
    }
    let mut report = String::from("Uncovered Lines:\n");
    for (file, lines) in hits {
        let missing: Vec<u64> = lines
            .into_iter()
            .filter(|&(_, count)| count == 0)
            .map(|(at, _)| at)
            .collect();
        if missing.is_empty() {
            continue;
        }
        let mut ranges: Vec<(u64, u64)> = Vec::new();
        for at in missing {
            match ranges.last_mut() {
                Some((_, end)) if *end + 1 == at => *end = at,
                _ => ranges.push((at, at)),
            }
        }
        let ranges: Vec<String> = ranges
            .into_iter()
            .map(|(start, end)| {
                if start == end {
                    start.to_string()
                } else {
                    format!("{start}-{end}")
                }
            })
            .collect();
        report.push_str(&format!("{file}: {}\n", ranges.join(", ")));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_merged_leave_uncovered_only_what_no_part_ran() {
        // Line 3 run by the second part only, 5 and 6 by none, 7 by both.
        let first = "SF:/w/a.rs\nDA:3,0\nDA:5,0\nDA:6,0\nDA:7,2\nend_of_record\nSF:/w/b.rs\nDA:1,1\nend_of_record\n";
        let second = "SF:/w/a.rs\nDA:3,4\nDA:5,0\nDA:6,0\nDA:7,1\nDA:x,1\nend_of_record\n";
        assert_eq!(merged(&[first, second]), "Uncovered Lines:\n/w/a.rs: 5-6\n");
        assert_eq!(merged(&[first]), "Uncovered Lines:\n/w/a.rs: 3, 5-6\n");
    }

    #[test]
    fn leaves_out_exceptions() {
        let exceptions = parse(include_str!("../../coverage.ron")).unwrap();
        assert!(exceptions.iter().all(|e| !e.reason.is_empty()));
        let report =
            "TOTAL ...\nUncovered Lines:\n/w/a/src/lib.rs: 3, 5-7\n/w/xtask/src/main.rs: 1\n";
        assert_eq!(
            uncovered(report, "/w", &exceptions),
            vec!["a/src/lib.rs: 3, 5-7"]
        );
        assert!(uncovered("all covered", "/w", &exceptions).is_empty());
        assert!(parse("(").is_err());
    }
}
