//! Compiles the test fixture plugins with `rustc`: a plugin written
//! without this workspace's crates checks the C layout independently.

use std::path::Path;
use std::process::Command;

fn main() {
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/plugin.rs");
    println!("cargo::rerun-if-changed={}", source.display());
    println!("cargo::rustc-env=FIXTURE_DIR={out}");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    for (name, cfg) in [
        ("fixture", None),
        ("fixture_old", Some("wrong_abi")),
        ("fixture_empty", Some("no_entry")),
    ] {
        let mut command = Command::new(&rustc);
        command
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "cdylib",
                "-O",
                "--crate-name",
                name,
                "--out-dir",
                &out,
            ])
            .arg(&source);
        if let Some(cfg) = cfg {
            command.args(["--cfg", cfg]);
        }
        let status = command.status().expect("rustc runs");
        assert!(status.success(), "the fixture {name} compiles");
    }
}
