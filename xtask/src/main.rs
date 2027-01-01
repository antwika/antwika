//! `cargo xtask <task>`: build and check tasks (D-44). What each task
//! decides is in the library; this file runs programs.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use xtask::{boundaries, coverage, floats, numbers, plugins, serve, wiki};

const USAGE: &str = "usage: cargo xtask <task>

  plugins [--release] [--windows]   build the plugins into target/<profile>/plugins/
  web [--release] [--modules]       build the web app into target/web/; --modules: only compile it
  serve [--port N]                  serve target/web/ on http://localhost:N, 8080 if not given
  wiki                              make the colony's wiki into target/wiki/
  pages                             the web app (release), the wiki and the scene tests' recordings as one site in target/pages/
  check-boundaries                  crates use only what boundaries.ron allows
  check-floats                      state crates hold no floats
  check-numbers                     the colony's code and minds hold no magic numbers
  art                               the art made of its 3D models: creatures, sheets, atlases
  check-art                         the art lints, its tests pass, and it is as its models make it
  coverage                          every line is covered, apart from coverage.ron
  coverage-merge <lcov files>       the same, of the tests run in parts, each its lcov file
  check [--quick]                   everything CI checks; --quick: no coverage, slow tests nor web build";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the workspace")
        .to_path_buf()
}

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("$ {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(root())
        .status()
        .map_err(|e| format!("{program}: {e}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| format!("{program} {} failed", args.join(" ")))
}

fn output(program: &str, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(program);
    // With a display (WSLg, or xvfb-run in CI) the window test runs too.
    let display = ["DISPLAY", "WAYLAND_DISPLAY"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| !value.is_empty()));
    if display {
        command.env("ANTWIKA_DISPLAY_TESTS", "1");
    }
    let out = command
        .args(args)
        .current_dir(root())
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{program} {} failed:\n{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn workspace() -> Result<(boundaries::Boundaries, Vec<boundaries::Package>), String> {
    let rules = boundaries::parse(
        &std::fs::read_to_string(root().join("boundaries.ron")).map_err(|e| e.to_string())?,
    )?;
    let metadata = output("cargo", &["metadata", "--format-version", "1", "--no-deps"])?;
    Ok((rules, boundaries::packages(&metadata)?))
}

fn report(task: &str, problems: Vec<String>) -> Result<(), String> {
    if problems.is_empty() {
        eprintln!("{task}: ok");
        return Ok(());
    }
    Err(format!("{task}:\n  {}", problems.join("\n  ")))
}

fn check_boundaries() -> Result<(), String> {
    let (rules, packages) = workspace()?;
    report("check-boundaries", boundaries::check(&rules, &packages))
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path);
        }
    }
}

fn check_floats() -> Result<(), String> {
    let (rules, packages) = workspace()?;
    let mut problems = Vec::new();
    for package in packages
        .iter()
        .filter(|p| rules.state.iter().any(|s| boundaries::matches(s, &p.name)))
    {
        let mut files = Vec::new();
        rust_files(&Path::new(&package.dir).join("src"), &mut files);
        files.sort();
        for file in files {
            let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
            let relative = file
                .strip_prefix(root())
                .unwrap_or(&file)
                .display()
                .to_string();
            let types = rules
                .state_types
                .iter()
                .any(|s| boundaries::matches(s, &package.name));
            problems.extend(floats::problems(&relative, &source, types));
        }
    }
    report("check-floats", problems)
}

/// The colony's code and minds hold no magic numbers (D-390).
fn check_numbers() -> Result<(), String> {
    let colony = root().join("packages/games/colony");
    let relative = |file: &Path| {
        file.strip_prefix(root())
            .unwrap_or(file)
            .display()
            .to_string()
    };
    let mut problems = Vec::new();
    let mut files = Vec::new();
    rust_files(&colony.join("src"), &mut files);
    files.sort();
    for file in files {
        let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        problems.extend(numbers::problems(&relative(&file), &source));
    }
    let mut minds: Vec<PathBuf> = std::fs::read_dir(colony.join("data/minds"))
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "ron"))
        .collect();
    minds.sort();
    for file in minds {
        let source = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        problems.extend(numbers::mind_problems(&relative(&file), &source));
    }
    report("check-numbers", problems)
}

fn check_coverage() -> Result<(), String> {
    let exceptions = coverage::parse(
        &std::fs::read_to_string(root().join("coverage.ron")).map_err(|e| e.to_string())?,
    )?;
    let report_text = output(
        "cargo",
        &["llvm-cov", "--workspace", "--show-missing-lines"],
    )?;
    let root = root().display().to_string();
    report(
        "coverage",
        coverage::uncovered(&report_text, &root, &exceptions),
    )
}

/// The coverage of the tests run in parts, each its lcov file of `files`,
/// merged and checked as [`check_coverage`] checks one run's (CI runs the
/// tests in parts side by side).
fn merge_coverage(files: &[String]) -> Result<(), String> {
    let exceptions = coverage::parse(
        &std::fs::read_to_string(root().join("coverage.ron")).map_err(|e| e.to_string())?,
    )?;
    let parts = files
        .iter()
        .map(|file| std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}")))
        .collect::<Result<Vec<String>, String>>()?;
    if parts.is_empty() {
        return Err("coverage-merge: give the lcov files of the parts".into());
    }
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let root = root().display().to_string();
    report(
        "coverage",
        coverage::uncovered(&coverage::merged(&parts), &root, &exceptions),
    )
}

fn build_plugins(release: bool, windows: bool) -> Result<(), String> {
    let (_, packages) = workspace()?;
    let dir = root()
        .join("target")
        .join(plugins::build_dir(windows, release));
    std::fs::create_dir_all(dir.join("plugins")).map_err(|e| e.to_string())?;
    for package in packages.iter().filter(|p| p.plugin) {
        let mut args = vec!["build", "-p", &package.name, "--features", "export"];
        if release {
            args.push("--release");
        }
        if windows {
            args.extend(["--target", plugins::WINDOWS]);
        }
        run("cargo", &args)?;
        let file = plugins::library_file(&package.name, windows);
        std::fs::copy(dir.join(&file), dir.join("plugins").join(&file))
            .map_err(|e| format!("{file}: {e}"))?;
    }
    eprintln!("plugins in {}", dir.join("plugins").display());
    Ok(())
}

/// What names the sources a web build is made from: the page and its
/// worker, built apart, each carry it, and work together only if it is the
/// same (D-480), as it is not when a browser kept one of them from before.
fn web_sources() -> Result<String, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    output("git", &["rev-parse", "HEAD"])?.hash(&mut hasher);
    output("git", &["diff", "HEAD"])?.hash(&mut hasher);
    output("git", &["status", "--porcelain"])?.hash(&mut hasher);
    Ok(format!("{:016x}", hasher.finish()))
}

/// What the linker is told for a module whose memory several workers
/// share: that it is, the most it may grow to, which it has to say, and
/// what each worker sets its own part of it up by.
const SHARED_MEMORY: &str = "-C target-feature=+atomics \
    -C link-arg=--shared-memory -C link-arg=--import-memory \
    -C link-arg=--max-memory=536870912 \
    -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size \
    -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base \
    -C link-arg=--export=__heap_base";

/// Builds the page and the engine's worker, the worker twice: for one
/// thread, and for several that share memory (D-480).
fn build_web(release: bool) -> Result<(), String> {
    let sources = web_sources()?;
    web_module("antwika-web", release, false, &sources, "target/web")?;
    let worker = "antwika-web-worker";
    web_module(worker, release, false, &sources, "target/web/engine")?;
    web_module(worker, release, true, &sources, "target/web/threaded")?;
    for name in ["index.html", "engine.js", "sw.js"] {
        std::fs::copy(
            root().join("apps/web/static").join(name),
            root().join("target/web").join(name),
        )
        .map_err(|e| format!("{name}: {e}"))?;
    }
    eprintln!("web app in {}", root().join("target/web").display());
    Ok(())
}

/// Builds `package` for the web, `threaded` with a memory that workers may
/// share: where its module is. For that the standard library is built too, since
/// the one that comes with the toolchain is not made for it; a stable
/// toolchain does so only when told that it may (`RUSTC_BOOTSTRAP`).
fn web_build(
    package: &str,
    release: bool,
    threaded: bool,
    sources: &str,
) -> Result<String, String> {
    // Apart, so that neither build undoes the other's.
    let target = if threaded {
        "target/threaded"
    } else {
        "target"
    };
    let mut command = Command::new("cargo");
    command.current_dir(root()).env("ANTWIKA_BUILD", sources);
    command.args(["build", "-p", package, "--target", "wasm32-unknown-unknown"]);
    command.args(["--target-dir", target]);
    if release {
        command.arg("--release");
    }
    if threaded {
        command.arg("-Zbuild-std=std,panic_abort");
        command.env("RUSTC_BOOTSTRAP", "1");
        command.env("RUSTFLAGS", SHARED_MEMORY);
    }
    let status = command.status().map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err(format!("{package} did not build for the web"));
    }
    let profile = if release { "release" } else { "debug" };
    let name = package.replace('-', "_");
    Ok(format!(
        "{target}/wasm32-unknown-unknown/{profile}/{name}.wasm"
    ))
}

/// Builds what the web app is made of, without the scripts to load it by:
/// that it does build.
fn web_modules(release: bool) -> Result<(), String> {
    web_build("antwika-web", release, false, "")?;
    web_build("antwika-web-worker", release, false, "")?;
    web_build("antwika-web-worker", release, true, "").map(|_| ())
}

/// Builds `package` for the web, as [`web_build`] does, and the script the
/// page loads it by, into `out`.
fn web_module(
    package: &str,
    release: bool,
    threaded: bool,
    sources: &str,
    out: &str,
) -> Result<(), String> {
    let wasm = web_build(package, release, threaded, sources)?;
    let mut args = vec!["--target", "web", "--no-typescript", "--out-dir", out];
    if release {
        // A third of the module, of use only to who profiles it.
        args.push("--remove-name-section");
    }
    args.push(&wasm);
    run("wasm-bindgen", &args)
}

fn serve_web(port: u16) -> Result<(), String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    eprintln!("serving target/web/ on http://localhost:{port}");
    // Each connection on its own thread: a browser asks for the page, the
    // script and the wasm side by side, and the wasm is large.
    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || respond(stream));
    }
    Ok(())
}

/// How long a connection may wait for its next request before it is
/// closed.
const IDLE: std::time::Duration = std::time::Duration::from_secs(60);

/// Answers the requests on `stream`, one after another, and keeps it open
/// for the next: the client closes it once it has what it asked for, as
/// `Content-Length` tells it. Closing it here instead, right after an
/// answer, loses the end of a large one behind a forwarder that closes
/// both ways when the server does (VS Code's port forwarding: the wasm's
/// "Response body loading was aborted"). Each request head is read whole
/// first: closed with request bytes unread, a connection is reset and the
/// end of its answer lost (`ERR_CONTENT_LENGTH_MISMATCH`). It is closed
/// here only when the client asks, or after `IDLE`.
fn respond(stream: std::net::TcpStream) {
    let _ = stream.set_read_timeout(Some(IDLE));
    let mut reader = BufReader::new(&stream);
    loop {
        let mut line = String::new();
        if !reader.read_line(&mut line).is_ok_and(|read| read > 0) {
            return;
        }
        let mut closes = false;
        let mut header = String::new();
        while reader.read_line(&mut header).is_ok_and(|read| read > 0) && header.trim() != "" {
            closes |= serve::asks_to_close(&header);
            header.clear();
        }
        let connection = if closes { "close" } else { "keep-alive" };
        let file = serve::requested(&line).map(|path| root().join("target/web").join(path));
        let response = match file.and_then(|path| Some((std::fs::read(&path).ok()?, path))) {
            Some((body, path)) => {
                // With these the page's workers may share memory (D-480).
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\n\
                     Cross-Origin-Opener-Policy: same-origin\r\n\
                     Cross-Origin-Embedder-Policy: require-corp\r\n\
                     Connection: {connection}\r\n\r\n",
                    serve::content_type(&path.to_string_lossy()),
                    body.len()
                );
                [header.into_bytes(), body].concat()
            }
            None => format!(
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: {connection}\r\n\r\n"
            )
            .into_bytes(),
        };
        let mut writer = &stream;
        if writer
            .write_all(&response)
            .and_then(|()| writer.flush())
            .is_err()
        {
            return;
        }
        if closes {
            // Done; what the client still sends is read and dropped until
            // it closes, so that nothing is left unread.
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
            return;
        }
    }
}

/// The colony's wiki (D-272), from its data, into `target/wiki/`: its
/// pages, and the atlas they draw their sprites from.
fn build_wiki() -> Result<(), String> {
    build_wiki_with(None)
}

/// The wiki, its scene tests linked to each of their plays recorded in
/// `scenes`, if given (D-316).
fn build_wiki_with(scenes: Option<&Path>) -> Result<(), String> {
    let data = root().join("packages/games/colony/data");
    let mut sources = wiki::Sources::read(&data)?;
    if let Some(scenes) = scenes {
        let names = std::fs::read_dir(scenes)
            .map_err(|e| format!("{}: {e}", scenes.display()))?
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        sources.recordings = Some(names);
    }
    let site = wiki::generate(&sources)?;
    let out = root().join("target/wiki");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    for (name, text) in &site.files {
        std::fs::write(out.join(name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    std::fs::copy(
        data.join("tilesets").join(&site.atlas),
        out.join(&site.atlas),
    )
    .map_err(|e| format!("{}: {e}", site.atlas))?;
    eprintln!(
        "{} pages in {}",
        site.files.len() - 1,
        out.join("index.html").display()
    );
    Ok(())
}

/// Copies the files under `from` into `to`, folders and all.
fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let target = to.join(path.file_name().expect("an entry has a name"));
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            std::fs::copy(&path, &target).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// The site GitHub Pages publishes (D-273), in `target/pages/`: the web
/// app, built for release, at its root, and the colony's wiki in `wiki/`.
/// The scenes the colony's scene tests play, recorded into
/// `target/scenes/` (D-316): the tests run with `SCENE_RECORD` naming it.
fn record_scenes() -> Result<PathBuf, String> {
    let scenes = root().join("target/scenes");
    if scenes.exists() {
        std::fs::remove_dir_all(&scenes).map_err(|e| e.to_string())?;
    }
    let status = Command::new("cargo")
        .args([
            "test",
            "-q",
            "-p",
            "antwika-cli",
            "--test",
            "games",
            "scenes::",
            // The slow ones too: each recipe's demonstration (D-376).
            "--",
            "--include-ignored",
        ])
        .env("SCENE_RECORD", &scenes)
        .current_dir(root())
        .status()
        .map_err(|e| format!("cargo: {e}"))?;
    if !status.success() {
        return Err("the scene tests failed while recording".into());
    }
    Ok(scenes)
}

fn build_pages() -> Result<(), String> {
    build_web(true)?;
    let scenes = record_scenes()?;
    build_wiki_with(Some(&scenes))?;
    let out = root().join("target/pages");
    if out.exists() {
        std::fs::remove_dir_all(&out).map_err(|e| e.to_string())?;
    }
    copy_dir(&root().join("target/web"), &out)?;
    copy_dir(&root().join("target/wiki"), &out.join("wiki"))?;
    // The scene tests' recordings beside the web app, which plays one
    // for an address `#scene=NAME` (D-316).
    copy_dir(&scenes, &out.join("scenes"))?;
    eprintln!("site in {}", out.display());
    Ok(())
}

/// The game's art made of its models (D-593, D-596): the creatures' data, the sheets
/// painted, and the atlases drawn from those; or, `checked`, that all of it is as
/// its models make it.
fn make_art(checked: bool) -> Result<(), String> {
    let how: &[&str] = if checked { &["--check"] } else { &[] };
    let python = |script: &str, more: &[&str]| {
        let args = [&["-B", script], more].concat();
        run("python3", &args)
    };
    python("scripts/art/models.py", how)?;
    let made = "target/sheets.ron";
    python("scripts/art/models.py", &["--sheets", made])?;
    let paint = "run -q -p antwika-render-wgpu --example tiles --";
    let paint: Vec<&str> = paint.split(' ').chain([made]).collect();
    run("cargo", &[&paint[..], how].concat())?;
    python("scripts/tileset.py", how)?;
    // And as the isometric view has it (D-597).
    let folder = "target/iso";
    let iso = format!("--iso={folder}");
    run("cargo", &[&paint[..], &[iso.as_str()]].concat())?;
    python("scripts/isometric.py", &[&[folder], how].concat())
}

/// The art and the atlases drawn from it (D-241): the art's lint, warnings
/// failing too, its tests, and that all of it is as its models make it. `-B` leaves no
/// bytecode behind.
fn check_art() -> Result<(), String> {
    run("python3", &["-B", "scripts/art/lint.py", "--strict"])?;
    run(
        "python3",
        &["-B", "-m", "unittest", "discover", "-s", "scripts/art"],
    )?;
    make_art(true)
}

/// Runs `work` as the step `name` of a check, and says how it went and
/// how long it took, a line in the log for each.
fn step(name: &str, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let started = std::time::Instant::now();
    let result = work();
    let verdict = if result.is_ok() { "PASS" } else { "FAIL" };
    eprintln!(
        "[check] {verdict} {name} ({}s)",
        started.elapsed().as_secs()
    );
    result
}

/// Everything CI checks; `quick`, all but coverage, the slow tests and the
/// web build, for the loop between full checks. Coverage builds in its
/// own target folder, so it runs beside clippy, the slow tests and the
/// web build, which share the workspace's.
fn check(quick: bool) -> Result<(), String> {
    step("fmt", || run("cargo", &["fmt", "--all", "--check"]))?;
    step("art", check_art)?;
    step("boundaries", check_boundaries)?;
    step("floats", check_floats)?;
    step("numbers", check_numbers)?;
    let clippy = || {
        run(
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        )
    };
    if quick {
        step("clippy", clippy)?;
        return step("tests", || run("cargo", &["test", "--workspace"]));
    }
    // Each test runs once: coverage runs every test but the slow ones,
    // and fails on any that fails; the slow ones, left out of a plain
    // `cargo test` for a quick loop and adding nothing to coverage, then
    // run on their own (D-238).
    let coverage = std::thread::spawn(|| step("coverage", check_coverage));
    let rest = step("clippy", clippy)
        .and_then(|()| {
            step("slow tests", || {
                run("cargo", &["test", "--workspace", "--", "--ignored"])
            })
        })
        .and_then(|()| step("web", || web_modules(false)));
    let coverage = coverage
        .join()
        .unwrap_or_else(|_| Err("coverage stopped".to_string()));
    rest.and(coverage)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let result = match args.first().map(String::as_str) {
        Some("plugins") => build_plugins(flag("--release"), flag("--windows")),
        Some("web") if flag("--modules") => web_modules(flag("--release")),
        Some("web") => build_web(flag("--release")),
        Some("serve") => serve::port(&args).and_then(serve_web),
        Some("wiki") => build_wiki(),
        Some("pages") => build_pages(),
        Some("check-boundaries") => check_boundaries(),
        Some("check-floats") => check_floats(),
        Some("check-numbers") => check_numbers(),
        Some("art") => make_art(false),
        Some("check-art") => check_art(),
        Some("coverage") => check_coverage(),
        Some("coverage-merge") => merge_coverage(&args[1..]),
        Some("check") => check(flag("--quick")),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
