//! The panel in the window of the editor, clicked as a person would.

use std::path::Path;

use ae_editor::{Project, Shown, read_window};
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_film::Reel;
use ae_gem_film_client::FilmClientGem;
use astra_engine_client::prelude::*;

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);
const FILE: &str = "films/traveller.afilm";
const SCENE: &str = "scenes/film.ascene";

/// What the window says, and the film on the disk after it is closed.
fn clicked(clicks: &[&str]) -> (Vec<String>, Reel) {
    let folder = tempfile::tempdir().unwrap();
    for file in [
        FILE,
        SCENE,
        "models/mannequin.glb",
        "models/knight.glb",
        "models/boulder.glb",
        "movements/wave.aclip",
        "sounds/coin.wav",
    ] {
        let to = folder.path().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(Path::new(EXAMPLE).join(file), to).unwrap();
    }
    let app = || {
        let mut app = App::new();
        app.add_gem(AnimationClientGem)
            .add_gem(AudioClientGem::silent())
            .add_gem(FilmClientGem);
        app
    };
    let project = Project::new(folder.path(), app).panel(ae_gem_film_editor::panel());
    let open = ["Open a film", FILE, "wait:4"].iter();
    let shown = Shown {
        scene: Some(folder.path().join(SCENE)),
        panels: vec!["Film".into()],
        clicks: open.chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    let said = read_window(&project, &shown).unwrap();
    (said, Reel::read(folder.path().join(FILE)).unwrap())
}

fn original() -> Reel {
    Reel::read(Path::new(EXAMPLE).join(FILE)).unwrap()
}

#[test]
fn a_film_is_shown_and_not_written_without_a_change() {
    let (said, reel) = clicked(&["wait:3"]);
    for wanted in [
        "Shots",
        "Wide at 0.00",
        "Traveller moves",
        "Walk_Loop at 0.40",
        "Title: opacity",
        "Take Beside",
    ] {
        assert!(said.iter().any(|s| s == wanted), "{wanted} in {said:?}");
    }
    assert_eq!(reel, original());
}

#[test]
fn a_camera_is_added_where_one_looks_from_and_undone() {
    let add = ["Add to the film", "Camera, as you look now", "wait:3"];
    let (said, reel) = clicked(&add);
    assert_eq!(reel.cameras.len(), 5);
    let new = &reel.cameras[4];
    assert_eq!((new.place.len(), new.turn.len()), (1, 1));
    assert!(reel.shots.iter().any(|s| s.camera == new.name));
    assert!(said.contains(&new.name), "{said:?}");
    let undo = [&add[..2], &["Undo in the film", "wait:3"]].concat();
    assert_eq!(clicked(&undo).1, original());
}

#[test]
fn blocks_and_lines_are_removed() {
    let (_, reel) = clicked(&["wave at 7.40", "Remove it", "wait:3"]);
    assert_eq!(reel.actors[0].takes.len(), 2);
    let (_, reel) = clicked(&["Beside", "Take it out of the film", "wait:3"]);
    assert_eq!((reel.cameras.len(), reel.shots.len()), (3, 4));
}

#[test]
fn a_camera_is_pulled_to_another_place() {
    let start = original().cameras[3].place[0].to;
    let (_, reel) = clicked(&["Both", "wait:1", "drag:Take Both:40,-30", "wait:3"]);
    // It got a key at the time that is shown.
    let place = &reel.cameras[3].place;
    assert_eq!((place.len(), place[0].at), (3, 0.0));
    assert!(place[0].to.distance(start) > 0.05, "{place:?}");
}

#[test]
fn it_plays() {
    let (said, reel) = clicked(&["Play or pause the film", "wait:12"]);
    assert!(!said.iter().any(|s| s.starts_with("Take ")), "{said:?}");
    assert_eq!(reel, original());
}
