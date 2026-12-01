//! Where native plugins are built and copied.

/// The Windows target plugins are cross-built for from WSL.
pub const WINDOWS: &str = "x86_64-pc-windows-gnu";

/// The library file cargo builds for a crate.
#[must_use]
pub fn library_file(name: &str, windows: bool) -> String {
    let stem = name.replace('-', "_");
    if windows {
        format!("{stem}.dll")
    } else {
        format!("lib{stem}.so")
    }
}

/// The folder cargo builds into, below `target`.
#[must_use]
pub fn build_dir(windows: bool, release: bool) -> String {
    let profile = if release { "release" } else { "debug" };
    if windows {
        format!("{WINDOWS}/{profile}")
    } else {
        profile.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_libraries_and_folders() {
        assert_eq!(
            library_file("logic-gates-nand", false),
            "liblogic_gates_nand.so"
        );
        assert_eq!(
            library_file("logic-gates-nand", true),
            "logic_gates_nand.dll"
        );
        assert_eq!(build_dir(false, true), "release");
        assert_eq!(build_dir(true, false), "x86_64-pc-windows-gnu/debug");
    }
}
