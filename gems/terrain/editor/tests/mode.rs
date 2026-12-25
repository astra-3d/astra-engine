//! The mode, used in the window of the editor as a person would. It needs a GPU.

use std::path::Path;

use ae_editor::{Project, Shown, screenshot};
use ae_gem_terrain::*;
use ae_gem_terrain_client::TerrainGem;
use astra_engine_client::prelude::*;

const STROKE: &str = "drag:Scene view:-40,10";

/// Uses the mode in a new project and returns the land in it.
fn use_mode(folder: &Path, clicks: &[&str]) -> Land {
    let clicks = [&["Make land", "wait:4"], clicks].concat();
    click(folder, &clicks)
}

fn click(folder: &Path, clicks: &[&str]) -> Land {
    let app = || {
        let mut app = App::new();
        app.add_gem(TerrainGem::default());
        app
    };
    let project = Project::new(folder, app).panel(ae_gem_terrain_editor::panel());
    let shown = Shown {
        panels: vec!["Terrain".into()],
        clicks: clicks.iter().map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    screenshot(&project, &shown, &folder.join("a.png"), [1600, 1800]).unwrap();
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

#[test]
fn heights_come_from_a_picture() {
    if Gpu::for_test().is_none() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let made = Land::create(
        folder.path().join("before"),
        Scale::for_range(0.0, 512.0),
        Area {
            first: Sector::ORIGIN,
            size: [1, 1],
        },
    );
    let made = made.unwrap();
    let mut sculptor = Sculptor::new(made.clone());
    let at = Position::new(Sector::ORIGIN, Vec3::ZERO);
    let brush = LandBrush {
        radius: 300.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    sculptor.touch(at, &brush, Tool::Raise(200.0)).unwrap();
    let hill = folder.path().join("hill.png");
    made.export(Picture::Heights, 0, hill).unwrap();
    std::fs::remove_dir_all(folder.path().join("before")).unwrap();
    // Threads work while the window is drawn.
    let clicks = [
        "Choose heights",
        "hill.png",
        "wait:30",
        "Import",
        "wait:150",
    ];
    let land = click(folder.path(), &clicks);
    assert_eq!(land.sectors(), 1);
    assert!(relief(&land) > 50.0, "{}", relief(&land));
}

#[test]
fn roads_and_stamps_come_from_strokes() {
    let painted = |land: &Land, layer: &str| {
        let own = LAYERS.iter().position(|l| *l == layer).unwrap();
        let pages = middle(land);
        let all = pages.iter().flat_map(|p| &p.weights[own / 4]);
        all.map(|w| w[own % 4]).max().unwrap()
    };
    test(&["Road", STROKE], |land| {
        // Level ground stays level, but one sees the road.
        assert_eq!(relief(land), 0.0);
        assert!(painted(land, "roads") > 200);
    });
    test(&["River bed", STROKE], |land| {
        assert!((relief(land) - 3.0).abs() < 0.3, "{}", relief(land));
        assert!(painted(land, "water") > 200);
    });
    if Gpu::for_test().is_none() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    // A picture with a white half.
    let half: Vec<u8> = (0..4096_u16)
        .flat_map(|i| if i % 64 < 32 { [0, 0] } else { [255, 255] })
        .collect();
    std::fs::write(folder.path().join("half.r16"), half).unwrap();
    let clicks = [
        "Stamp  ·  ⇧ presses in",
        "Take it from a picture",
        "half.r16",
        STROKE,
    ];
    let land = use_mode(folder.path(), &clicks);
    assert!((relief(&land) - 8.0).abs() < 0.5, "{}", relief(&land));
}

#[test]
fn land_gets_larger_and_smaller() {
    test(&["West", "South", "Take a square away", STROKE], |land| {
        // A stroke takes only the square where it begins.
        assert_eq!(land.sectors(), 9 * 9 - 1);
    });
    test(&["East", "Undo a stroke"], |land| {
        assert_eq!(land.sectors(), 64);
    });
}
