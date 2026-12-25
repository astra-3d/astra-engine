//! The panel in the window of the editor, clicked as a person would.

use std::path::Path;

use ae_editor::{Project, Shown, read_window};
use ae_gem_ai::AiGem;
use ae_gem_ai::mind::{Behaviour, Set, Test};
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine_client::prelude::*;

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);
const FILE: &str = "behaviours/watchman.abehaviour";

fn project() -> (tempfile::TempDir, Project) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(folder.path().join("behaviours")).unwrap();
    std::fs::copy(Path::new(EXAMPLE).join(FILE), folder.path().join(FILE)).unwrap();
    let app = || {
        let mut app = App::new();
        app.add_gem(PhysicsGem)
            .add_gem(NavigationGem)
            .add_gem(AiGem);
        app
    };
    let project = Project::new(folder.path(), app).panel(ae_gem_ai_editor::panel());
    (folder, project)
}

fn shown(clicks: &[&str]) -> Shown {
    let open = ["Open a behaviour", FILE, "wait:2"].iter();
    Shown {
        panels: vec!["Behaviour".into()],
        clicks: open.chain(clicks).map(|c| (*c).to_owned()).collect(),
        ..Shown::default()
    }
}

/// What the window says, and the behaviour on the disk after it is closed.
fn clicked(clicks: &[&str]) -> (Vec<String>, Behaviour) {
    let (folder, project) = project();
    let said = read_window(&project, &shown(clicks)).unwrap();
    (said, Behaviour::read(folder.path().join(FILE)).unwrap())
}

fn original() -> Behaviour {
    Behaviour::read(Path::new(EXAMPLE).join(FILE)).unwrap()
}

#[test]
fn a_behaviour_is_shown_and_not_written_without_a_change() {
    let (folder, project) = project();
    let said = read_window(&project, &shown(&["wait:4"])).unwrap();
    for wanted in [
        "Rounds",
        "Alarm",
        "Hunts",
        "Every state",
        "Hunts to Catches",
        "Rounds to Alarm",
    ] {
        assert!(said.iter().any(|s| s == wanted), "{wanted} in {said:?}");
    }
    let read = |folder: &Path| std::fs::read_to_string(folder.join(FILE)).unwrap();
    assert_eq!(read(folder.path()), read(Path::new(EXAMPLE)));
}

#[test]
fn a_box_is_removed_with_what_is_in_it_and_comes_back() {
    let (said, it) = clicked(&["Alarm", "Remove the state", "wait:3"]);
    assert!(!said.iter().any(|s| s == "Hunts"));
    assert_eq!(it.states.len(), 2);
    let undone = [
        "Alarm",
        "Remove the state",
        "Undo in the behaviour",
        "wait:3",
    ];
    let (said, it) = clicked(&undone);
    assert!(said.iter().any(|s| s == "Hunts"));
    assert_eq!(it, original());
}

#[test]
fn a_task_is_added_to_a_state() {
    let (_, it) = clicked(&[
        "Rounds",
        "wait:1",
        "Add a task",
        "type:wait",
        "wait:1",
        "wait",
        "wait:3",
    ]);
    let does = &it.state("Rounds").unwrap().does;
    assert_eq!(does.len(), 2);
    assert_eq!(does[1].what, "wait");
    assert_eq!(does[0].set["route"], Set::Text("route".into()));
}

#[test]
fn an_arrow_shows_its_conditions() {
    let clicks = ["Hunts to Catches", "wait:1", "Add a condition", "wait:3"];
    let (said, it) = clicked(&clicks);
    let asked = said.iter().filter(|s| *s == "The value that is asked");
    assert_eq!(asked.count(), 3, "{said:?}");
    let way = it.ways.iter().find(|w| w.to == "Catches").unwrap();
    assert!(matches!(way.when[2], Test::Above(..)));
}

#[test]
fn a_value_is_added_and_a_new_file_is_made() {
    let (folder, project) = project();
    let clicks = [
        "Add a value",
        "wait:3",
        "Open a behaviour",
        "New behaviour",
        "wait:3",
    ];
    let said = read_window(&project, &shown(&clicks)).unwrap();
    assert!(said.iter().any(|s| s == "Wait to Wander"), "{said:?}");
    let read = |file: &str| Behaviour::read(folder.path().join(file)).unwrap();
    assert_eq!(read(FILE).values.len(), original().values.len() + 1);
    assert_eq!(read("behaviours/behaviour.abehaviour").states.len(), 2);
}
