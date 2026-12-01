//! Reads `cargo llvm-cov --show-missing-lines` and applies
//! `coverage.ron`.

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

#[cfg(test)]
mod tests {
    use super::*;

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
