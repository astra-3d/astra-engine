//! The proof of M0: a headless application runs with a gem from this repository and one
//! from outside it, and leaving a gem out leaves no trace in the binary.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(program: &Path) -> String {
    let output = Command::new(program)
        .env("AE_EXIT_AFTER_TICKS", "5")
        .env_remove("AE_LOG")
        .output()
        .expect("the server starts");
    let text = [output.stdout, output.stderr].map(|t| String::from_utf8_lossy(&t).into_owned());
    let text = text.concat();
    assert!(output.status.success(), "{text}");
    text
}

fn mentions(program: &Path, name: &str) -> bool {
    let bytes = std::fs::read(program).expect("the program is readable");
    bytes.windows(name.len()).any(|w| w == name.as_bytes())
}

#[test]
fn a_gem_that_is_left_out_leaves_no_trace() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = root.join("tests/outside");
    // The same versions as the engine, and nothing to download.
    std::fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock")).expect("lock file");
    // Kept between runs, so only the first one builds everything.
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("projects");
    let status = Command::new(env!("CARGO"))
        .args(["build", "--workspace", "--quiet"])
        .current_dir(&project)
        .env("CARGO_TARGET_DIR", &target)
        .status()
        .expect("cargo runs");
    assert!(status.success());

    let program = |name: &str| {
        target
            .join("debug")
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    let (with, without) = (program("outside-with"), program("outside-without"));

    let text = run(&with);
    assert!(text.contains("outside gem counted to 3"), "{text}");
    assert!(text.contains("average="), "{text}");
    let text = run(&without);
    assert!(text.contains("outside gem counted to 3"), "{text}");
    assert!(!text.contains("average="), "{text}");

    for name in ["ae-gem-diagnostics", "ae_gem_diagnostics"] {
        // The first check shows that the search can find it.
        assert!(mentions(&with, name), "{name}");
        assert!(!mentions(&without, name), "{name}");
    }
}
