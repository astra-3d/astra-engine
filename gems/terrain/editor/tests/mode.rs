//! The mode, used in the window of the editor as a person would. It needs a GPU.

use std::path::Path;

use ae_editor::{Project, Shown, screenshot};
use ae_gem_terrain::{LAYERS, Land, Page, PageId};
use ae_gem_terrain_client::TerrainGem;
use astra_engine_client::prelude::*;

const STROKE: &str = "drag:Scene view:-40,10";

/// Uses the mode in a new project and returns the land in it.
fn use_mode(folder: &Path, clicks: &[&str]) -> Land {
    let app = || {
        let mut app = App::new();
        app.add_gem(TerrainGem::default());
        app
    };
    let project = Project::new(folder, app).panel(ae_gem_terrain_editor::panel());
    let clicks = ["Make land", "wait:4"].iter().chain(clicks);
    let shown = Shown {
        panels: vec!["Terrain".into()],
        clicks: clicks.map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    screenshot(&project, &shown, &folder.join("a.png"), [1600, 1000]).unwrap();
    Land::open(folder.join("land/land")).unwrap()
}

/// The four finest pages around the middle.
fn middle(land: &Land) -> Vec<Page> {
    let ids = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
        .map(|(x, z)| PageId::at(Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z)), 0));
    ids.map(|id| land.read(id).unwrap()).into()
}

/// The highest place less the lowest one, in metres.
fn relief(land: &Land) -> f32 {
    let pages = middle(land);
    let low = pages.iter().map(|p| p.range[0]).min().unwrap();
    let high = pages.iter().map(|p| p.range[1]).max().unwrap();
    f32::from(high - low) * land.scale().step
}

fn test(clicks: &[&str], check: impl Fn(&Land)) {
    if Gpu::for_test().is_some() {
        let folder = tempfile::tempdir().unwrap();
        check(&use_mode(folder.path(), clicks));
    }
}

#[test]
fn land_is_made_and_strokes_reach_the_files() {
    test(&[STROKE], |land| {
        assert_eq!(land.sectors(), 64);
        assert!(relief(land) > 0.3, "{}", relief(land));
    });
}

#[test]
fn strokes_can_be_taken_back() {
    test(&[STROKE, "Undo a stroke"], |land| {
        assert_eq!(relief(land), 0.0);
    });
}

#[test]
fn layers_are_painted_and_the_ground_stays() {
    test(&["Paint a layer", "sand", STROKE], |land| {
        assert_eq!(relief(land), 0.0);
        let sand = LAYERS.iter().position(|l| *l == "sand").unwrap();
        let pages = middle(land);
        let most = pages.iter().flat_map(|p| &p.weights[0]).map(|w| w[sand]);
        assert!(most.max().unwrap() > 20);
    });
}

#[test]
fn holes_are_made() {
    test(&["Make a hole", STROKE], |land| {
        let pages = middle(land);
        assert!(
            pages
                .iter()
                .any(|p| (0..p.normals.len()).any(|i| p.is_hole(i)))
        );
    });
}
