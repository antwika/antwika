//! Builds the games' data and compositions into the app: a browser has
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
    let games = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/games");
    println!("cargo::rerun-if-changed={}", games.display());
    let mut names: Vec<String> = std::fs::read_dir(&games)
        .expect("readable folder")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    let mut files = Vec::new();
    // Every game's data and compositions, and the data games share.
    for game in names {
        for dir in ["data", "compositions"] {
            let path = games.join(&game).join(dir);
            if path.is_dir() {
                println!("cargo::rerun-if-changed={}", path.display());
                walk(&path, &format!("games/{game}/{dir}"), &mut files);
            }
        }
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
