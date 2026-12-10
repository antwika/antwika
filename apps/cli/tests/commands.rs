//! The app's commands, through its library and its binary.

use antwika_cli::{CliError, load, run, save_inputs};
use antwika_domain::input::InputEvent;
use std::process::Command;

const SINGLE_CLOCK: &str = "../../packages/games/logic-gates/compositions/single-clock.ron";

fn call(args: &[&str]) -> Result<String, CliError> {
    let mut out = Vec::new();
    run(
        &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        &mut out,
    )?;
    Ok(String::from_utf8(out).unwrap())
}

/// One test at a time on the GPU: the software Vulkan driver the tests
/// run on without a GPU crashes, now and then, with devices made on
/// several threads at once.
fn gpu() -> std::sync::MutexGuard<'static, ()> {
    static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GPU.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn prints_usage() {
    assert!(call(&["help"]).unwrap().starts_with("usage:"));
}

#[test]
fn runs_saves_and_replays_to_the_same_hash() {
    let dir = tempfile::tempdir().unwrap();
    let path = |name: &str| dir.path().join(name).to_string_lossy().to_string();
    let full = call(&[
        "run",
        "--composition",
        SINGLE_CLOCK,
        "--ticks",
        "300",
        "--threads",
        "1",
    ])
    .unwrap();
    assert!(full.starts_with("tick 300 hash "));
    let (bin, png, inputs) = (path("half.bin"), path("half.png"), path("inputs.log"));
    call(&[
        "run",
        "--composition",
        SINGLE_CLOCK,
        "--ticks",
        "150",
        "--save",
        &bin,
        "--texture",
        &png,
    ])
    .unwrap();
    assert_eq!(load(&bin).unwrap(), load(&png).unwrap());
    save_inputs(
        &inputs,
        &[InputEvent {
            tick: 200,
            kind: 0,
            words: vec![],
        }],
    )
    .unwrap();
    for snapshot in [&bin, &png] {
        let rest = call(&[
            "run",
            "--composition",
            SINGLE_CLOCK,
            "--ticks",
            "150",
            "--snapshot",
            snapshot,
            "--inputs",
            &inputs,
        ])
        .unwrap();
        assert_eq!(rest, full);
    }
}

#[test]
fn checks_determinism() {
    let out = call(&["check", "--composition", SINGLE_CLOCK, "--ticks", "250"]).unwrap();
    assert!(out.ends_with("deterministic after 250 ticks\n"));
}

#[test]
fn every_game_is_the_same_however_many_threads_run_it() {
    // A game's systems split across threads only where they can (D-17):
    // these runs force many small chunks.
    for game in [
        "colony",
        "pong",
        "breakout",
        "snake",
        "sudoku",
        "defense",
        "dungeon",
        "idle",
        "platformer",
        "race",
        "gems",
    ] {
        let composition = format!("../../packages/games/{game}/compositions/{game}.ron");
        let out = call(&["check", "--composition", &composition, "--ticks", "120"]);
        assert!(out.is_ok_and(|out| out.contains("deterministic")), "{game}");
    }
}

#[test]
fn cpu_and_gpu_kernels_agree() {
    let _gpu = gpu();
    let out = call(&["parity", "--composition", SINGLE_CLOCK, "--ticks", "250"]).unwrap();
    assert!(
        out.ends_with("CPU and GPU agree after 250 ticks\n"),
        "{out}"
    );
}

#[test]
fn ants_merging_on_the_gpu_agree_with_the_cpu() {
    let _gpu = gpu();
    // A thousand ants, many to a tile, merge their scent atomically on
    // the GPU (D-71).
    let ants = "../../packages/games/ants/compositions/ants.ron";
    let out = call(&["parity", "--composition", ants, "--ticks", "300"]).unwrap();
    assert!(
        out.ends_with("CPU and GPU agree after 300 ticks\n"),
        "{out}"
    );
}

#[test]
fn names_what_failed() {
    let _gpu = gpu();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing").to_string_lossy().to_string();
    let junk = dir.path().join("junk.png").to_string_lossy().to_string();
    std::fs::write(&junk, b"junk").unwrap();
    let junk_bin = dir.path().join("junk.bin").to_string_lossy().to_string();
    std::fs::write(&junk_bin, b"junk").unwrap();
    assert_eq!(
        call(&["run"]),
        Err(CliError("--composition is required".into()))
    );
    assert!(call(&["run", "--composition", &missing]).is_err());
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--snapshot", &missing]).is_err());
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--snapshot", &junk]).is_err());
    assert!(
        call(&[
            "run",
            "--composition",
            SINGLE_CLOCK,
            "--snapshot",
            &junk_bin
        ])
        .is_err()
    );
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--inputs", &missing]).is_err());
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--inputs", &junk]).is_err());
    let no_dir = dir.path().join("no/x").to_string_lossy().to_string();
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--save", &no_dir]).is_err());
    assert!(call(&["run", "--composition", SINGLE_CLOCK, "--texture", &no_dir]).is_err());
    assert_eq!(CliError("x".into()).to_string(), "x");

    // NAND placed on the GPU, with no GPU adapter in this app.
    // Absolute, not canonical: Windows' canonical `\\?\` paths take no `/`,
    // which the composition's own paths are joined with.
    let game = std::path::absolute("../../packages/games/logic-gates").unwrap();
    let composition = std::fs::read_to_string(game.join("compositions/single-clock.ron"))
        .unwrap()
        // Backslashes escaped, as a RON string needs a Windows path's.
        .replace(
            "../data",
            &game.join("data").to_string_lossy().replace('\\', "\\\\"),
        )
        .replace(
            "(name: \"nand\", run_on: Cpu",
            "(name: \"nand\", run_on: Gpu",
        );
    let gpu = dir.path().join("gpu.ron").to_string_lossy().to_string();
    std::fs::write(&gpu, composition).unwrap();
    assert_eq!(
        call(&["run", "--composition", &gpu, "--ticks", "1"]),
        Err(CliError("NoCompute(\"nand\")".into()))
    );
    assert_eq!(
        call(&["check", "--composition", &gpu, "--ticks", "1"]),
        Err(CliError("NoCompute(\"nand\")".into()))
    );
    // With --gpu it runs. Its hash differs from a CPU run's because the
    // snapshot records each system's placement (D-12); `parity` compares
    // the same composition placed both ways.
    let on_gpu = call(&["run", "--composition", &gpu, "--ticks", "250", "--gpu"]).unwrap();
    assert!(on_gpu.starts_with("tick 250 hash "));
}

#[test]
fn the_binary_reports_success_and_failure() {
    let binary = env!("CARGO_BIN_EXE_antwika-cli");
    let ok = Command::new(binary)
        .args(["run", "--composition", SINGLE_CLOCK, "--ticks", "3"])
        .output()
        .unwrap();
    assert!(ok.status.success());
    assert!(String::from_utf8_lossy(&ok.stdout).starts_with("tick 3 hash "));
    let failed = Command::new(binary).arg("fly").output().unwrap();
    assert!(!failed.status.success());
    assert_eq!(
        String::from_utf8_lossy(&failed.stderr),
        "error: unknown command `fly`\n"
    );
}
