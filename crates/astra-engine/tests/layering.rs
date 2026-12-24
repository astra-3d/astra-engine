//! Enforces the layers described in `docs/architecture.md`.
//!
//! To change them, change [`CRATES`] and that document together.

use std::process::Command;

use serde_json::Value;

/// Every crate under `crates/`: its name, its layer, and whether a server may contain it.
/// A crate may depend only on lower layers.
const CRATES: &[(&str, u32, bool)] = &[
    ("ae-core", 1, true),
    ("ae-ecs", 2, true),
    ("ae-app", 3, true),
    ("ae-world", 4, true),
    ("ae-input", 4, true),
    ("ae-look", 5, true),
    ("ae-platform", 5, false),
    ("ae-render", 6, false),
    ("ae-scene", 6, true),
    ("ae-script", 7, true),
    ("ae-scene-client", 7, false),
    // Gems are layer 7.
    ("astra-engine", 8, true),
    ("astra-engine-client", 9, false),
    ("ae-cli", 10, false),
    ("ae-editor", 10, false),
];

/// The gems use the facades, as gems from outside do, so those cannot use them.
const GEM_LAYER: u32 = 7;
const FACADES: &[&str] = &["astra-engine", "astra-engine-client"];
/// What the editor part of a gem adds its panels to.
const EDITOR: &str = "ae-editor";

/// Beginnings of package names that have no place on a server: graphics, windows, audio,
/// the GUI and development tools.
const NOT_ON_A_SERVER: &[&str] = &[
    "wgpu",
    "naga",
    "metal",
    "ash",
    "winit",
    "raw-window-handle",
    "objc2-app-kit",
    "cpal",
    "kira",
    "rodio",
    "astra-core",
    "astra-platform",
    "astra-render",
    "ae-platform",
    "ae-render",
    "ae-scene-client",
    "ae-editor",
    // Patching code belongs only in development builds that ask for it.
    "dioxus",
    "subsecond",
];

fn cargo(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "cargo {args:?}: {error}");
    String::from_utf8(output.stdout).expect("cargo prints UTF-8")
}

struct Package {
    name: String,
    is_gem: bool,
    /// A game that shows how to use the engine.
    is_sample: bool,
    /// Ordinary and build dependencies inside this workspace. Tests may use any layer.
    uses: Vec<String>,
}

fn packages() -> Vec<Package> {
    let metadata = cargo(&["metadata", "--no-deps", "--format-version", "1"]);
    let metadata: Value = serde_json::from_str(&metadata).expect("cargo prints JSON");
    let text = |value: &Value| value.as_str().expect("a string").to_owned();
    let list = |value: &Value| value.as_array().expect("a list").clone();
    list(&metadata["packages"])
        .iter()
        .map(|package| (package, text(&package["manifest_path"]).replace('\\', "/")))
        .map(|(package, path)| Package {
            name: text(&package["name"]),
            is_gem: path.contains("/gems/"),
            is_sample: path.contains("/samples/"),
            uses: list(&package["dependencies"])
                .iter()
                .filter(|d| d["kind"] != "dev" && d["path"].is_string())
                .map(|d| text(&d["name"]))
                .collect(),
        })
        .collect()
}

#[test]
fn crates_only_depend_on_lower_layers() {
    let packages = packages();
    let mut wrong = Vec::new();
    let layer = |name: &str| CRATES.iter().find(|(n, ..)| *n == name).map(|c| c.1);
    for package in &packages {
        let name = &package.name;
        // Like a gem, a sample uses what games can use. Only samples use samples.
        let is_outside = package.is_gem || package.is_sample;
        let Some(own) = layer(name).or(is_outside.then_some(GEM_LAYER)) else {
            wrong.push(format!("{name} is not in the table"));
            continue;
        };
        for used in &package.uses {
            let used_is_gem = packages.iter().any(|p| p.is_gem && p.name == *used);
            let used_is_sample = packages.iter().any(|p| p.is_sample && p.name == *used);
            let allowed = if is_outside {
                FACADES.contains(&used.as_str())
                    || used == EDITOR && package.is_gem && name.ends_with("-editor")
                    || used_is_gem
                    || package.is_sample && used_is_sample
            } else {
                !used_is_gem && layer(used).is_some_and(|used| used < own)
            };
            if !allowed {
                wrong.push(format!("{name} must not depend on {used}"));
            }
        }
    }
    for (name, ..) in CRATES {
        if !packages.iter().any(|p| p.name == *name) {
            wrong.push(format!("{name} is in the table but does not exist"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Looks at everything a server crate pulls in, on every system.
#[test]
fn a_server_has_no_graphics_windows_or_audio() {
    let forbidden_in = |package: &str| -> Vec<String> {
        let edges = ["--edges", "normal,build", "--target", "all"];
        let tree = ["tree", "--package", package, "--prefix", "none"];
        cargo(&[tree.as_slice(), &edges].concat())
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| NOT_ON_A_SERVER.iter().any(|bad| name.starts_with(bad)))
            .map(str::to_owned)
            .collect()
    };
    let gems = packages()
        .into_iter()
        .filter(|p| p.is_gem || p.is_sample)
        .filter(|p| !p.name.ends_with("-client") && !p.name.ends_with("-editor"));
    let crates = CRATES.iter().filter(|c| c.2).map(|c| c.0.to_owned());
    for name in crates.chain(gems.map(|p| p.name)) {
        assert_eq!(forbidden_in(&name), Vec::<String>::new(), "{name}");
    }
    // The editor has all of these, which shows that the search can find them.
    assert!(!forbidden_in("ae-editor").is_empty());
}
