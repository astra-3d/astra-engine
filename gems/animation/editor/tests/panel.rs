//! The panel in the window of the editor, clicked as a person would.

use std::path::Path;

use ae_editor::{Project, Shown, read_window};
use ae_gem_animation::{AnimationGem, Clip, Does, Graph, Test};
use astra_engine_client::prelude::*;

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);
const FILE: &str = "graphs/hero.agraph";
const CLIP: &str = "movements/wave.aclip";

fn project() -> (tempfile::TempDir, Project) {
    let folder = tempfile::tempdir().unwrap();
    for file in [FILE, CLIP, "models/mannequin.glb"] {
        let to = folder.path().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(Path::new(EXAMPLE).join(file), to).unwrap();
    }
    let app = || {
        let mut app = App::new();
        app.add_gem(AnimationGem);
        app
    };
    let project = Project::new(folder.path(), app)
        .panel(ae_gem_animation_editor::panel())
        .panel(ae_gem_animation_editor::movement());
    (folder, project)
}

/// What the window says, and the graph on the disk after it is closed.
fn clicked(clicks: &[&str]) -> (Vec<String>, Graph) {
    let (folder, project) = project();
    let open = ["Open a graph", FILE, "wait:2"].iter();
    let shown = Shown {
        panels: vec!["Animation".into()],
        clicks: open.chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    let said = read_window(&project, &shown).unwrap();
    (said, Graph::read(folder.path().join(FILE)).unwrap())
}

fn original() -> Graph {
    Graph::read(Path::new(EXAMPLE).join(FILE)).unwrap()
}

#[test]
fn a_graph_is_shown_and_not_written_without_a_change() {
    let (folder, project) = project();
    let shown = Shown {
        panels: vec!["Animation".into()],
        clicks: ["Open a graph", FILE, "wait:4"].map(String::from).into(),
        ..Shown::default()
    };
    let said = read_window(&project, &shown).unwrap();
    for wanted in [
        "Go",
        "Fly",
        "Every state",
        "Go to Jump",
        "Jump to Land",
        "Walk_Loop",
    ] {
        assert!(said.iter().any(|s| s == wanted), "{wanted} in {said:?}");
    }
    let read = |folder: &Path| std::fs::read_to_string(folder.join(FILE)).unwrap();
    assert_eq!(read(folder.path()), read(Path::new(EXAMPLE)));
}

#[test]
fn a_state_is_removed_with_its_ways_and_comes_back() {
    let (said, graph) = clicked(&["Fly", "Remove the state", "wait:3"]);
    assert!(!said.iter().any(|s| s == "Fly"));
    let layer = &graph.layers[0].machine;
    assert_eq!(layer.states.len(), 3);
    assert!(
        layer
            .ways
            .iter()
            .all(|w| w.to != "Fly" && !w.from.is_empty())
    );
    let undone = ["Fly", "Remove the state", "Undo in the graph", "wait:3"];
    let (said, graph) = clicked(&undone);
    assert!(said.iter().any(|s| s == "Fly"));
    assert_eq!(graph, original());
}

#[test]
fn an_arrow_shows_its_conditions() {
    let (said, graph) = clicked(&["Go to Jump", "wait:1", "Add a condition", "wait:3"]);
    let asked = said.iter().filter(|s| *s == "The value that is asked");
    assert_eq!(asked.count(), 2, "{said:?}");
    assert_eq!(graph.layers[0].machine.ways[0].when.len(), 2);
}

#[test]
fn a_new_graph_can_be_made() {
    let (folder, project) = project();
    let shown = Shown {
        panels: vec!["Animation".into()],
        clicks: [
            "Open a graph",
            "New graph",
            "wait:3",
            "Layers",
            "Add a layer",
            "wait:3",
        ]
        .map(String::from)
        .into(),
        ..Shown::default()
    };
    read_window(&project, &shown).unwrap();
    let graph = Graph::read(folder.path().join("graphs/character.agraph")).unwrap();
    assert_eq!(graph.layers.len(), 2);
    assert_eq!(graph.layers[1].machine.states[0].name, "Free");
}

#[test]
fn states_are_put_inside_of_another_one_and_seen_there() {
    let group = "Outline: Group";
    let clicks = [
        "Outline: Land",
        "What the state does",
        "States inside",
        "wait:1",
        "Go inside",
        "wait:3",
    ];
    let (said, graph) = clicked(&clicks);
    // Only what is inside is on the ground now, and the outline has all of it.
    assert!(said.iter().any(|s| s == "Back to Land"), "{said:?}");
    assert!(said.iter().any(|s| s == "Outline: First") && said.iter().any(|s| s == "First"));
    assert!(!said.iter().any(|s| s == "Fly") && !said.iter().any(|s| s == group));
    let Does::Inside(inner) = &graph.layers[0].machine.states[3].does else {
        panic!("it has states inside")
    };
    assert_eq!(inner.states[0].does, Does::Motion("Jump_Land".into()));
    // And back again.
    let back = [&clicks[..], &["Back to Whole body", "wait:2"]].concat();
    let (said, _) = clicked(&back);
    assert!(said.iter().any(|s| s == "Fly"));
}

#[test]
fn a_movement_gets_a_curve_and_a_moment_that_goes_on() {
    let clicks = [
        "Add to the movement here",
        "Moment that goes on",
        "wait:1",
        "Add to the movement here",
        "Curve of in_air",
        "wait:3",
    ];
    let (_, graph) = clicked(&clicks);
    let moment = graph.events.last().expect("a moment");
    assert!(moment.until.is_some_and(|until| until > moment.at));
    let curve = graph.curves.last().expect("a curve");
    assert_eq!((curve.value.as_str(), curve.keys[0].to), ("in_air", 1.0));
}

#[test]
fn a_way_asks_for_the_time() {
    let clicks = [
        "Fly to Land",
        "wait:1",
        "The value that is asked",
        "Seconds in the state",
        "wait:3",
    ];
    let (_, graph) = clicked(&clicks);
    let ways = &graph.layers[0].machine.ways;
    assert_eq!(ways[3].when, [Test::For(0.5)]);
}

/// What the window says, and the clip on the disk after it is closed.
fn moved(clicks: &[&str]) -> (Vec<String>, Clip) {
    let (folder, project) = project();
    let open = ["Open a movement", CLIP, "wait:2"].iter();
    let shown = Shown {
        panels: vec!["Movement".into()],
        clicks: open.chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    };
    let said = read_window(&project, &shown).unwrap();
    (said, Clip::read(folder.path().join(CLIP)).unwrap())
}

#[test]
fn keys_are_removed_and_come_back() {
    let original = Clip::read(Path::new(EXAMPLE).join(CLIP)).unwrap();
    let (said, clip) = moved(&["wait:2"]);
    for wanted in [
        "Hold right hand",
        "DEF-head at 0.50",
        "Hold left foot at 0.00",
    ] {
        assert!(said.iter().any(|s| s == wanted), "{wanted} in {said:?}");
    }
    assert_eq!(clip, original);
    let remove = ["DEF-head at 0.50", "Remove the keys", "wait:3"];
    let (_, clip) = moved(&remove);
    assert_eq!(clip.joints["DEF-head"].turns.len(), 3);
    let undone = [&remove[..], &["Undo in the movement", "wait:3"]].concat();
    assert_eq!(moved(&undone).1, original);
}

#[test]
fn a_hand_can_be_held_where_it_is() {
    let (_, clip) = moved(&["Hold left hand", "Put a key here", "wait:3"]);
    // It is where the movement below has it, so nothing changes.
    let hand = &clip.handles["left hand"];
    assert_eq!((hand.turns.len(), hand.places.len()), (1, 1));
    let place = hand.places[0].to;
    // The hips have not gone anywhere at the beginning.
    assert!(place.length() < 0.01, "{place}");
}

#[test]
fn hands_and_keys_are_dragged() {
    let (_, clip) = moved(&[
        "Move  ·  W",
        "Take left hand",
        "drag:Take left hand:60,-80",
        "wait:3",
    ]);
    let hand = &clip.handles["left hand"];
    let place = hand.places[0].to;
    assert!(place.y > 0.15 && place.length() < 1.0, "{place}");
    let (_, clip) = moved(&["drag:Hold left foot at 0.00:200,0", "wait:3"]);
    let foot = &clip.handles["left foot"].places;
    assert_eq!(foot.len(), 1);
    assert!((0.1..1.0).contains(&foot[0].at), "{}", foot[0].at);
    // One step takes the whole drag back.
    let back = [
        "drag:DEF-head at 0.50:50,0",
        "Undo in the movement",
        "wait:3",
    ];
    let original = Clip::read(Path::new(EXAMPLE).join(CLIP)).unwrap();
    assert_eq!(moved(&back).1, original);
}
