//! The panel in the window of the editor, clicked as a person would.

use std::path::Path;

use ae_editor::{Project, Shown, read_window};
use ae_gem_material_client::{Contents, Graph, MaterialGem, Value};
use astra_engine_client::prelude::*;

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);
const GRAPH: &str = "materials/old-metal.amaterial";
const HOLES: &str = "Nothing is drawn where the opacity is below 0.5";
const LOOK: &str = "materials/copper.amaterial";
const LAYERS: &str = "materials/puddles.amaterial";
const PAINTED: &str = "materials/painted-cobbles.amaterial";
const PART: &str = "nodes/where-snow-lies.amaterial";
const CODE: &str = "nodes/raindrops.wgsl";

/// What the window says, and the file on the disk after it is closed.
fn clicked(file: &str, clicks: &[&str]) -> (Vec<String>, Contents, String) {
    let folder = tempfile::tempdir().unwrap();
    for file in [
        GRAPH,
        LOOK,
        LAYERS,
        PART,
        CODE,
        PAINTED,
        "materials/moss.amaterial",
        "materials/snow.amaterial",
        "materials/cobbles.amaterial",
    ] {
        let to = folder.path().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(Path::new(EXAMPLE).join(file), to).unwrap();
    }
    let app = || {
        let mut app = App::new();
        app.add_gem(MaterialGem);
        app
    };
    let project = Project::new(folder.path(), app).panel(ae_gem_material_editor::panel());
    let open = ["Open a material", file, "wait:2"];
    let shown = Shown {
        panels: vec!["Material".into()],
        clicks: open.iter().chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    let said = read_window(&project, &shown).unwrap();
    let text = std::fs::read_to_string(folder.path().join(file)).unwrap();
    (said, Contents::from_json(&text).unwrap(), text)
}

fn original(file: &str) -> String {
    std::fs::read_to_string(Path::new(EXAMPLE).join(file)).unwrap()
}

fn graph(contents: Contents) -> Graph {
    match contents {
        Contents::Graph(graph) => graph,
        Contents::Look(_) => panic!("it has no nodes"),
    }
}

fn has(said: &[String], wanted: &str) {
    assert!(said.iter().any(|s| s == wanted), "{wanted} in {said:?}");
}

#[test]
fn a_graph_is_shown_and_not_written_without_a_change() {
    let (said, _, text) = clicked(GRAPH, &["wait:4"]);
    for wanted in ["Metal", "Rust", "How old", "Surface"] {
        has(&said, wanted);
    }
    assert_eq!(text, original(GRAPH));
}

#[test]
fn nodes_are_added_and_taken_back() {
    let add = ["Add a node", "Three numbers", "wait:2"];
    let (said, contents, _) = clicked(GRAPH, &add);
    let count = graph(Contents::from_json(&original(GRAPH)).unwrap())
        .nodes
        .len();
    assert_eq!(graph(contents).nodes.len(), count + 1);
    // The new one is chosen, so its values are beside it.
    has(&said, "Value Z");
    let (_, contents, _) = clicked(
        GRAPH,
        &[&add[..], &["Undo in the material", "wait:2"]].concat(),
    );
    assert_eq!(graph(contents).nodes.len(), count);
    let (_, contents, _) = clicked(GRAPH, &[&add[..], &["Remove it", "wait:2"]].concat());
    assert_eq!(graph(contents).nodes.len(), count);
}

#[test]
fn a_file_with_other_values_shows_those_and_keeps_its_nodes() {
    let (said, _, _) = clicked(LOOK, &["wait:2"]);
    has(&said, "Made from");
    has(&said, "Metal");
    let (_, contents, _) = clicked(LOOK, &["Add a note", "wait:2"]);
    assert_eq!(contents, Contents::from_json(&original(LOOK)).unwrap());
    let back = "As it is in the other file";
    let (_, contents, _) = clicked(LOOK, &[back, "wait:2"]);
    let Contents::Look(look) = contents else {
        panic!("it has nodes")
    };
    assert_eq!(look.values.len(), 2);
}

#[test]
fn a_surface_gets_holes_with_a_click() {
    let (said, contents, _) = clicked(GRAPH, &["Surface", "wait:2", HOLES, "wait:2"]);
    has(&said, "It is seen from behind as well");
    let graph = graph(contents);
    let surface = graph.nodes.iter().find(|n| n.kind == "surface").unwrap();
    assert_eq!(surface.values.get("holes"), Some(&"yes".into()));
}

#[test]
fn other_files_are_nodes_with_values_of_their_own() {
    let (said, _, text) = clicked(LAYERS, &["Raindrops", "wait:2"]);
    for wanted in [
        "cobbles",
        "Raindrops",
        "By height",
        "Strength",
        "Open this file",
    ] {
        has(&said, wanted);
    }
    assert_eq!(text, original(LAYERS));

    let add = [
        "Add a node",
        "type:where-snow",
        "wait:2",
        "where-snow-lies",
        "wait:2",
    ];
    let (said, contents, _) = clicked(LAYERS, &add);
    has(&said, "Size of patches");
    let graph = graph(contents);
    let new = graph.nodes.last().unwrap();
    assert_eq!(new.kind, "part");
    assert_eq!(new.values.get("file"), Some(&PART.into()));
}

#[test]
fn paint_gets_names_beside_its_card() {
    let name = [
        "Paint",
        "wait:2",
        "Name of \"Second\"",
        "type:Moss",
        "wait:3",
    ];
    let (_, contents, _) = clicked(PAINTED, &name);
    let graph = graph(contents);
    let paint = graph.nodes.iter().find(|n| n.kind == "paint").unwrap();
    let Some(Value::Text(name)) = paint.values.get("second") else {
        panic!("it has no name")
    };
    assert!(name.contains("Moss"));
}

#[test]
fn nodes_become_a_file_and_are_put_in_order() {
    let clicks = [
        "Rust",
        "wait:2",
        "Make a file of the chosen nodes",
        "wait:3",
        "Put the nodes in order",
        "In columns, along the wires",
        "wait:2",
        "Find a node of this graph",
        "type:how old",
        "wait:2",
        "How old",
        "wait:2",
        "Preview only the chosen node",
        "wait:3",
    ];
    let (_, contents, _) = clicked(GRAPH, &clicks);
    let graph = graph(contents);
    // What a material sets stays in it, and nothing else was chosen.
    assert!(graph.nodes.iter().all(|n| n.kind != "part"));
    let surface = graph.nodes.iter().find(|n| n.kind == "surface").unwrap();
    let is_left = |n: &ae_gem_material_client::Node| n.at[0] <= surface.at[0];
    assert!(graph.nodes.iter().all(is_left));

    let clicks = [
        "Raindrops",
        "wait:2",
        "Make a file of the chosen nodes",
        "wait:3",
    ];
    let (said, contents, _) = clicked(LAYERS, &clicks);
    has(&said, "Open this file");
    let file = "nodes/part.amaterial";
    let is_part = |n: &ae_gem_material_client::Node| n.values.get("file") == Some(&file.into());
    let Contents::Graph(graph) = contents else {
        panic!("it has no nodes")
    };
    assert!(graph.nodes.iter().any(is_part));
}
