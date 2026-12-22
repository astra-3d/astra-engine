//! `ae new`: writes a project from the templates next to this crate's sources.

use std::fs;
use std::path::{Path, PathBuf};

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Where a file goes in the project, and its template.
const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", include_str!("../templates/Cargo.toml.tmpl")),
    ("README.md", include_str!("../templates/README.md.tmpl")),
    (".gitignore", include_str!("../templates/gitignore.tmpl")),
    (
        "shared/Cargo.toml",
        include_str!("../templates/shared/Cargo.toml.tmpl"),
    ),
    (
        "shared/src/lib.rs",
        include_str!("../templates/shared/src/lib.rs.tmpl"),
    ),
    (
        "server/Cargo.toml",
        include_str!("../templates/server/Cargo.toml.tmpl"),
    ),
    (
        "server/src/main.rs",
        include_str!("../templates/server/src/main.rs.tmpl"),
    ),
    (
        "client/Cargo.toml",
        include_str!("../templates/client/Cargo.toml.tmpl"),
    ),
    (
        "client/src/main.rs",
        include_str!("../templates/client/src/main.rs.tmpl"),
    ),
];

/// Creates the project `name` inside `parent` and returns its folder.
pub fn create(parent: &Path, name: &str, engine: Option<&Path>) -> Result<PathBuf, String> {
    check_name(name)?;
    let source = |folder: &str| match engine {
        None => Ok(format!("git = \"{REPOSITORY}\"")),
        Some(checkout) => local_package(checkout, folder),
    };
    let (server, client) = (
        source("crates/astra-engine")?,
        source("crates/astra-engine-client")?,
    );
    let (net, replication, status) = (
        source("gems/net/shared")?,
        source("gems/replication/shared")?,
        source("gems/status/shared")?,
    );
    let dir = parent.join(name);
    // Fails if the folder exists, so nothing is ever overwritten.
    fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (path, template) in FILES {
        let path = dir.join(path);
        let text = template
            .replace("{{name}}", name)
            .replace("{{ident}}", &name.replace('-', "_"))
            .replace("{{engine}}", &server)
            .replace("{{engine-client}}", &client)
            .replace("{{net}}", &net)
            .replace("{{replication}}", &replication)
            .replace("{{status}}", &status);
        let folder = path.parent().expect("every file is inside the project");
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&path, text))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(dir)
}

fn local_package(checkout: &Path, folder: &str) -> Result<String, String> {
    let path = checkout.join(folder);
    let path = std::path::absolute(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !path.join("Cargo.toml").is_file() {
        return Err(format!(
            "{} is not a checkout of Astra Engine",
            checkout.display()
        ));
    }
    // Forward slashes work on every system and need no escaping in TOML.
    let path = path
        .to_str()
        .ok_or("the path of the engine is not valid UTF-8")?
        .replace('\\', "/");
    if path.contains(['"', '\n']) {
        return Err("the path of the engine contains a quote or a line break".into());
    }
    Ok(format!("path = \"{path}\""))
}

/// Accepts names that work as a folder, a package and the start of a crate name.
fn check_name(name: &str) -> Result<(), String> {
    let shape = name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.ends_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if shape {
        Ok(())
    } else {
        Err(format!(
            "`{name}` does not work as a name: use lowercase letters, digits and hyphens, \
             starting with a letter"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_break_a_crate_are_refused() {
        for good in ["game", "my-game", "game2"] {
            assert_eq!(check_name(good), Ok(()), "{good}");
        }
        for bad in [
            "", "2game", "My-Game", "my game", "-game", "game-", "../game", "spiel_ä",
        ] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_existing_folder_is_left_alone() {
        let parent = tempfile::tempdir().unwrap();
        fs::create_dir(parent.path().join("game")).unwrap();
        assert!(create(parent.path(), "game", None).is_err());
        assert_eq!(fs::read_dir(parent.path().join("game")).unwrap().count(), 0);
    }

    #[test]
    fn every_placeholder_is_filled_in() {
        let parent = tempfile::tempdir().unwrap();
        let dir = create(parent.path(), "my-game", None).unwrap();
        for (path, _) in FILES {
            let text = fs::read_to_string(dir.join(path)).unwrap();
            assert!(!text.contains("{{"), "{path}:\n{text}");
        }
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        assert!(manifest.contains("git = \"https://github.com/astra-3d/astra-engine\""));
    }

    #[test]
    fn a_folder_that_is_not_the_engine_is_refused() {
        let parent = tempfile::tempdir().unwrap();
        let error = create(parent.path(), "game", Some(parent.path())).unwrap_err();
        assert!(error.contains("not a checkout"), "{error}");
        assert!(!parent.path().join("game").exists());
    }
}
