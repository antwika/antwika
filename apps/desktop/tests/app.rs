//! The app's entry points, without a window.

use std::process::Command;

const COLONY: &str = "../../packages/games/colony/compositions/colony.ron";

fn run(args: &[&str]) -> Result<(), String> {
    antwika_desktop::run(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

#[test]
fn writes_screenshots() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("shot.png");
    run(&[
        "--composition",
        COLONY,
        "--screenshot",
        &out.to_string_lossy(),
        "--ticks",
        "5",
        "--size",
        "32x16",
    ])
    .unwrap();
    assert!(std::fs::read(&out).unwrap().starts_with(b"\x89PNG"));
    let nowhere = dir.path().join("no/shot.png");
    assert!(
        run(&[
            "--composition",
            COLONY,
            "--screenshot",
            &nowhere.to_string_lossy()
        ])
        .is_err()
    );
}

#[test]
fn refuses_bad_starts() {
    let engine = run(&["--composition", COLONY, "--engine", "/nonexistent"]).unwrap_err();
    assert!(engine.starts_with("NotFound"), "{engine}");
    assert!(
        run(&[])
            .unwrap_err()
            .starts_with("--composition is required")
    );
    assert!(run(&["--fly", "x"]).is_err());
    assert!(
        run(&["--composition", COLONY, "--plugins", "/nonexistent"])
            .unwrap_err()
            .starts_with("plugin:")
    );
    assert!(run(&["--composition", "/nonexistent.ron"]).is_err());
    assert!(antwika_desktop::USAGE.contains("F10 to replay"));
}

#[test]
fn the_binary_reports_success_and_failure() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("shot.png").to_string_lossy().to_string();
    let binary = env!("CARGO_BIN_EXE_antwika-desktop");
    let ok = Command::new(binary)
        .args([
            "--composition",
            COLONY,
            "--screenshot",
            &out,
            "--size",
            "8x8",
        ])
        .output()
        .unwrap();
    assert!(ok.status.success());
    let failed = Command::new(env!("CARGO_BIN_EXE_antwika-desktop"))
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(
        String::from_utf8_lossy(&failed.stderr).starts_with("error: --composition is required")
    );
}

/// Opens the real window for a few frames. It needs a display, so it runs
/// only when `ANTWIKA_DISPLAY_TESTS=1`; CI sets that under `xvfb-run`.
#[test]
fn opens_a_window_for_a_few_frames() {
    if std::env::var("ANTWIKA_DISPLAY_TESTS").as_deref() != Ok("1") {
        return;
    }
    // In its own process: winit needs the main thread.
    let binary = env!("CARGO_BIN_EXE_antwika-desktop");
    let ok = Command::new(binary)
        .args(["--composition", COLONY, "--frames", "30"])
        .output()
        .unwrap();
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
}
