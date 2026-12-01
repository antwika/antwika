//! Builds the game's data and compositions into the app: a browser has
//! no file system.

use std::fmt::Write as _;
use std::path::Path;

fn walk(dir: &Path, prefix: &str, files: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .expect("readable folder")
        .flatten()
        .collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}/{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            walk(&entry.path(), &name, files);
        } else {
            files.push((
                name,
                entry
                    .path()
                    .canonicalize()
                    .expect("a path")
                    .display()
                    .to_string(),
            ));
        }
    }
}

fn main() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games/logic-gates");
    let mut files = Vec::new();
    for dir in ["data", "compositions"] {
        println!("cargo::rerun-if-changed={}", game.join(dir).display());
        walk(&game.join(dir), &format!("game/{dir}"), &mut files);
    }
    let mut code = format!(
        "/// The game's files.\npub static FILES: [(&str, &[u8]); {}] = [\n",
        files.len()
    );
    for (name, path) in files {
        let _ = writeln!(code, "    ({name:?}, include_bytes!({path:?})),");
    }
    code.push_str("];\n");
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("files.rs");
    std::fs::write(out, code).expect("OUT_DIR is writable");
}
