//! Compiles the test fixture plugins with `rustc`: a plugin written
//! without this workspace's crates checks the C layout independently.

use std::path::Path;
use std::process::Command;

fn main() {
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/plugin.rs");
    println!("cargo::rerun-if-changed={}", source.display());
    println!("cargo::rustc-env=FIXTURE_DIR={out}");
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/runtime.rs");
    println!("cargo::rerun-if-changed={}", runtime.display());
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let compile = |source: &Path, name: &str, dir: &str, cfgs: &[&str]| {
        std::fs::create_dir_all(dir).expect("a fixture folder");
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
                dir,
            ])
            .arg(source);
        for cfg in cfgs {
            command.args(["--cfg", cfg]);
        }
        assert!(
            command.status().expect("rustc runs").success(),
            "the fixture {name} compiles"
        );
    };
    for (name, cfgs) in [
        ("fixture", &[][..]),
        ("fixture_old", &["wrong_abi"][..]),
        ("fixture_empty", &["no_entry"][..]),
        ("fixture_null", &["null_entry"][..]),
    ] {
        compile(&source, name, &out, cfgs);
    }
    // Engine and composition libraries, for the current ABI and an old one.
    for (dir, extra) in [("runtime", &[][..]), ("runtime-old", &["wrong_abi"][..])] {
        let dir = format!("{out}/{dir}");
        compile(
            &runtime,
            "antwika_engine",
            &dir,
            &[&["engine"][..], extra].concat(),
        );
        compile(&runtime, "antwika_composition", &dir, extra);
    }
}
