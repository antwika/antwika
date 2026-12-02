//! Generates the game's own component types from `data/schemas`.

use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/schemas");
    println!("cargo::rerun-if-changed={}", dir.display());
    let code = antwika_codegen::generate_dir(&dir).unwrap_or_else(|error| panic!("{error}"));
    let out =
        Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("components.rs");
    std::fs::write(out, code).expect("OUT_DIR is writable");
}
