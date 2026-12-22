//! A project made by `ae new` has to build, pass its tests and run.

use std::path::Path;
use std::process::Command;

#[test]
fn a_new_project_builds_and_runs() {
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let parent = tempfile::tempdir().unwrap();
    let ae = Command::new(env!("CARGO_BIN_EXE_ae"))
        .args(["new", "my-game", "--engine"])
        .arg(&engine)
        .current_dir(parent.path())
        .output()
        .unwrap();
    assert!(ae.status.success(), "{ae:?}");

    let project = parent.path().join("my-game");
    // The same versions as the engine, and nothing to download.
    std::fs::copy(engine.join("Cargo.lock"), project.join("Cargo.lock")).unwrap();
    // Kept between runs, so only the first one builds everything.
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("projects");
    for args in [
        &["test", "--quiet"][..],
        // The client is part of the workspace, so the tests have built it too.
        &[
            "run",
            "--quiet",
            "-p",
            "my-game-server",
            "--",
            "--address",
            "127.0.0.1:0",
        ],
    ] {
        let output = Command::new(env!("CARGO"))
            .args(args)
            .current_dir(&project)
            .env("CARGO_TARGET_DIR", &target)
            .env("AE_EXIT_AFTER_TICKS", "3")
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "cargo {args:?}:\n{error}");
    }
}
