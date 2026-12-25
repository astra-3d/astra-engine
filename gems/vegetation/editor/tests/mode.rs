//! The mode, used as people use it.

use std::path::Path;

use ae_editor::{Project, Shown, screenshot};
use ae_gem_terrain_client::TerrainGem;
use ae_gem_vegetation_client::{CellId, Garden, Grower, VegetationGem};
use astra_engine_client::prelude::*;

const FERN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project/models/fern.glb"
);
const STROKE: &str = "drag:Scene view:60,20";

fn garden(folder: &Path, clicks: &[&str]) -> Garden {
    std::fs::create_dir_all(folder.join("models")).unwrap();
    std::fs::copy(FERN, folder.join("models/fern.glb")).unwrap();
    let app = || {
        let mut app = App::new();
        app.add_gem(TerrainGem::default())
            .add_gem(VegetationGem::default());
        app
    };
    let project = Project::new(folder, app)
        .panel(ae_gem_terrain_editor::panel())
        .panel(ae_gem_vegetation_editor::panel());
    let shown = Shown {
        panels: vec!["Terrain".into()],
        clicks: clicks.iter().map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    screenshot(&project, &shown, &folder.join("a.png"), [1600, 2000]).unwrap();
    if let Ok(path) = std::env::var("AE_TEST_PICTURE") {
        std::fs::copy(folder.join("a.png"), path).unwrap();
    }
    Garden::open(folder.join("plants/plants")).unwrap()
}

/// How many plants were painted around the middle.
fn count(garden: &Garden) -> usize {
    let mut grower = Grower::new(garden.clone(), None);
    let ids = (0..4).flat_map(|z| (0..4).map(move |x| CellId { size: 3, x, z }));
    let kinds = garden.kinds();
    ids.map(|id| grower.cell(&kinds[0], id).unwrap().len())
        .sum()
}

#[test]
fn plants_are_painted_and_taken_back() {
    if Gpu::for_test().is_none() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let begin = [
        "Make land",
        "wait:4",
        "Vegetation",
        "Add a kind of plant",
        "models/fern.glb",
        "wait:4",
    ];
    let own = garden(folder.path(), &[&begin[..], &[STROKE]].concat());
    assert_eq!(own.kinds()[0].name, "fern");
    let painted = count(&own);
    assert!(painted > 0);

    let folder = tempfile::tempdir().unwrap();
    let more = [STROKE, "Undo a stroke"];
    let own = garden(folder.path(), &[&begin[..], &more].concat());
    assert_eq!(count(&own), 0);

    // The stroke begins on a box that looks out of the land, and most of it is beside that.
    let folder = tempfile::tempdir().unwrap();
    let own = garden(
        folder.path(),
        &[&begin[..], &["On objects", STROKE]].concat(),
    );
    assert!(count(&own) > 0);
    let folder = tempfile::tempdir().unwrap();
    let own = garden(folder.path(), &[&begin[..], &["On land", STROKE]].concat());
    assert!(count(&own) < painted);

    let folder = tempfile::tempdir().unwrap();
    let more = ["Automatic", STROKE, "Take plants away", STROKE];
    let own = garden(folder.path(), &[&begin[..], &more].concat());
    assert!(own.kinds()[0].grows);
    assert!(count(&own) < painted);
}
