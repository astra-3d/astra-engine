//! The brush, used in the window of the editor as a person would. It needs a GPU.

use std::path::Path;

use ae_editor::{Project, Shown, screenshot};
use ae_gem_material_client::{MaterialGem, Paint};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::SceneFile;

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);

/// Two boxes, one on the other, in the middle of the view, with a file of paint or without the part.
fn scene(paint: Option<&str>) -> String {
    let part = paint.map(|file| {
        format!(r#", {{"kind": "paint", "settings": {{"file": "{file}", "cell": 0.1}}}}"#)
    });
    let one = |id: u32, y: i32| {
        format!(
            r#"{{"id": {id}, "name": "Big Box", "place": {{"position": [0, {y}, 0], "rotation": [0, 0, 0],
            "scale": [8, 8, 8]}}, "parts": [{{"kind": "shape", "settings": {{"form": "Box"}}}}{}]}}"#,
            part.as_deref().unwrap_or("")
        )
    };
    let example = Path::new(EXAMPLE).join("scenes/painted.ascene");
    let mut file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(example).unwrap()).unwrap();
    file["objects"] = serde_json::from_str(&format!("[{}, {}]", one(1, 0), one(2, -8))).unwrap();
    SceneFile::from_text(&file.to_string()).unwrap();
    file.to_string()
}

fn use_brush(folder: &Path, scene: &str, clicks: &[&str]) {
    std::fs::write(folder.join("a.ascene"), scene).unwrap();
    let app = || {
        let mut app = App::new();
        app.add_gem(MaterialGem);
        app
    };
    let project = Project::new(folder, app).panel(ae_gem_material_editor::paint());
    let take = ["Paint in the scene"];
    let shown = Shown {
        scene: Some(folder.join("a.ascene")),
        panels: vec!["Paint".into()],
        clicks: take.iter().chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    screenshot(&project, &shown, &folder.join("a.png"), [1600, 1000]).unwrap();
}

fn read(folder: &Path, file: &str) -> Paint {
    Paint::from_bytes(&std::fs::read(folder.join("paint").join(file)).unwrap()).unwrap()
}

const STROKE: &str = "drag:Scene view:-40,30";

/// The file after these clicks, in a project of its own.
fn painted(clicks: &[&str]) -> Paint {
    let folder = tempfile::tempdir().unwrap();
    use_brush(folder.path(), &scene(None), clicks);
    read(folder.path(), "big-box.apaint")
}

// The pointer goes elsewhere in between, as the name of the button lies over it for a while.
const UNDO_BOTH: [&str; 5] = [STROKE, STROKE, "Undo a stroke", "Strength", "Undo a stroke"];

#[test]
fn strokes_can_be_taken_back() {
    if Gpu::for_test().is_some() {
        assert!(painted(&UNDO_BOTH).is_empty());
    }
}

#[test]
fn strokes_can_be_done_again() {
    if Gpu::for_test().is_some() {
        let [one, again] = std::thread::scope(|threads| {
            let one = threads.spawn(|| painted(&[STROKE]));
            let again = threads.spawn(|| painted(&[&UNDO_BOTH[..], &["Redo a stroke"]].concat()));
            [one, again].map(|made| made.join().unwrap())
        });
        assert!(!one.is_empty() && again.is_same(&one));
    }
}

#[test]
fn paint_that_is_there_is_never_lost() {
    if Gpu::for_test().is_none() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    std::fs::create_dir(folder.join("paint")).unwrap();
    let mut old = Paint::new(0.1);
    let far = [Vec3::new(-4.0, -4.0, -4.0), Vec3::new(4.0, -4.0, -4.0)];
    let corner = Vec3::new(-4.0, 4.0, -4.0);
    old.dab(corner, &Default::default(), &[[far[0], far[1], corner]]);
    let before = old.at(corner + 0.01);
    assert!(before[0] > 0.9);
    std::fs::write(folder.join("paint/own.apaint"), old.to_bytes()).unwrap();
    // Two things have this file, so whoever is painted gets a copy.
    use_brush(folder, &scene(Some("paint/own.apaint")), &[STROKE]);
    assert!(read(folder, "own.apaint").is_same(&old));
    let copy = read(folder, "big-box.apaint");
    assert_eq!(copy.at(corner + 0.01), before);
    assert!(copy.size() > old.size());

    // What cannot be read stays as it is.
    std::fs::write(folder.join("paint/own.apaint"), "damaged").unwrap();
    use_brush(folder, &scene(Some("paint/own.apaint")), &[STROKE]);
    let bytes = std::fs::read(folder.join("paint/own.apaint")).unwrap();
    assert_eq!(bytes, b"damaged");
}
