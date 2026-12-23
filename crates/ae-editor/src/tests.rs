//! The whole window, used as people use it.

use crate::document::Document;
use crate::look::{fonts, theme};
use crate::stage::Running;
use crate::{Project, bars, window};
use astra::reactive::Scope;
use astra::ui::{InputEvent, Ui};
use astra::{Key, Modifiers, NamedKey, Point, PointerButton, Size};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{AddPart, ObjectId, Part, PartKind, Value};
use std::time::Duration;

#[derive(Component)]
struct Fails;

fn game() -> App {
    let mut app = App::new();
    app.add_part(PartKind::new("fails", "Fails", "Fails.", &[], |_| Fails));
    app.add_systems(FixedUpdate, |broken: Query<&Fails>| {
        assert!(broken.is_empty(), "this game is broken");
    });
    app
}

struct Hand {
    ui: Ui,
    document: Document,
    time: Duration,
}
impl Hand {
    fn frame(&mut self) {
        self.time += Duration::from_millis(100);
        self.ui.frame(self.time);
    }
    fn find(&self, name: &str) -> Point {
        let tree = self.ui.access_tree();
        let found = tree.nodes.iter().find(|n| n.label.as_deref() == Some(name));
        found
            .unwrap_or_else(|| panic!("there is no {name}"))
            .rect
            .center()
    }
    fn press(&mut self, at: Point, button: PointerButton, pressed: bool) {
        self.ui.handle_input(InputEvent::PointerMove(at));
        self.ui
            .handle_input(InputEvent::PointerButton { button, pressed });
        self.frame();
    }
    fn click(&mut self, at: Point) {
        self.drag(at, at);
    }
    fn drag(&mut self, from: Point, to: Point) {
        self.press(from, PointerButton::Primary, true);
        self.ui
            .handle_input(InputEvent::PointerMove(from.lerp_to(to)));
        self.press(to, PointerButton::Primary, false);
        // The next click is not a double click.
        self.time += Duration::from_secs(1);
        self.frame();
    }
    fn key(&mut self, key: Key, command: bool) {
        let held = Modifiers {
            logo: command && cfg!(target_os = "macos"),
            ctrl: command && !cfg!(target_os = "macos"),
            ..Modifiers::default()
        };
        self.ui.handle_input(InputEvent::Modifiers(held));
        for pressed in [true, false] {
            self.ui.handle_input(InputEvent::Key {
                key: key.clone(),
                pressed,
                repeat: false,
                text: None,
            });
        }
        self.ui
            .handle_input(InputEvent::Modifiers(Modifiers::default()));
        self.frame();
    }
    fn letter(&mut self, letter: &str, command: bool) {
        self.key(Key::Character(letter.into()), command);
    }
    fn id(&self, name: &str) -> ObjectId {
        let scene = self.document.now();
        let found = scene.objects().iter().find(|o| o.name == name);
        found.unwrap_or_else(|| panic!("there is no {name}")).id
    }
}
trait Between {
    fn lerp_to(self, to: Self) -> Self;
}
impl Between for Point {
    fn lerp_to(self, to: Self) -> Self {
        Point::new((self.x + to.x) / 2., (self.y + to.y) / 2.)
    }
}

/// Opens the first scene in a window that nobody sees.
fn with(test: impl FnOnce(&mut Hand)) {
    let folder = tempfile::tempdir().unwrap();
    // The engine has to go before the thread does.
    let scope = Scope::new();
    scope.run(|| {
        let document = Document::new(&Project::new(folder.path(), game), bars::first(), None);
        let mut ui = Ui::with_theme(fonts(), theme(), window::root(document));
        ui.set_size(Size::new(1500., 900.));
        let time = Duration::ZERO;
        let mut hand = Hand { ui, document, time };
        hand.frame();
        test(&mut hand);
    });
    scope.dispose();
}

#[test]
fn objects_are_selected_changed_and_brought_back() {
    with(|h| {
        let d = h.document;
        h.click(h.find("Box"));
        assert_eq!(d.selected(), [h.id("Box")]);
        h.letter("d", true);
        assert_eq!(d.selected(), [h.id("Box 2")]);
        h.key(Key::Named(NamedKey::Delete), false);
        assert_eq!(d.now().objects().len(), 4);
        h.letter("z", true);
        assert_eq!(d.now().objects().len(), 5);
        h.letter("z", true);
        assert!(d.now().objects().len() == 4 && d.can() == [false, true]);
    });
}

#[test]
fn an_object_is_dragged_into_another_one() {
    with(|h| {
        let (from, to) = (h.find("Box"), h.find("Floor"));
        let before = h.document.now().in_world(h.id("Box"));
        h.drag(from, to);
        let scene = h.document.now();
        assert_eq!(scene.get(h.id("Box")).unwrap().parent, Some(h.id("Floor")));
        assert!(scene.in_world(h.id("Box")).abs_diff_eq(before, 1e-4));
    });
}

#[test]
fn a_handle_moves_along_its_axis_only() {
    with(|h| {
        let id = h.id("Box");
        h.document.select(vec![id]);
        h.frame();
        let area = h.document.sight.area.get_untracked();
        let eye = h.document.sight.eye.get_untracked();
        let at = |p: Vec3| {
            let [x, y] = eye.project(p, area.width() / area.height()).unwrap();
            let c = area.center();
            Point::new(c.x + x * area.width() / 2., c.y - y * area.height() / 2.)
        };
        let from = at(Vec3::new(0., 0.5, 0.));
        let end = at(Vec3::new(0., 1.5, 0.));
        let way = (end - from) * (60. / (end - from).y.abs());
        h.drag(from + way, from + way * 2.);
        let [x, y, z] = h.document.now().get(id).unwrap().place.position;
        assert!(x == 0. && z == 0. && y > 0.6, "{x} {y} {z}");
        // All of it is one step.
        h.document.undo();
        assert_eq!(h.document.can(), [false, true]);
    });
}

#[test]
fn a_field_and_the_scene_follow_each_other() {
    with(|h| {
        let id = h.id("Box");
        h.document.select(vec![id]);
        // The panel is made in one frame and has its place in the next one.
        h.frame();
        h.frame();
        let value = |h: &Hand| {
            let tree = h.ui.access_tree();
            let mut all = tree.nodes.iter();
            let node = all.find(|n| n.label.as_deref() == Some("Position X"));
            node.unwrap().value.clone().unwrap()
        };
        assert!(value(h).starts_with("0.00"), "{}", value(h));
        h.document.set_place("test", |p| p.position[0] = 2.5);
        h.frame();
        h.frame();
        assert!(value(h).starts_with("2.50"), "{}", value(h));
        // What was shown is not a change of its own.
        h.document.undo();
        assert_eq!(h.document.can(), [false, true]);
    });
}

#[test]
fn a_game_runs_and_leaves_the_scene_alone() {
    with(|h| {
        let before = h.document.now();
        h.letter("p", true);
        assert_eq!(h.document.running.get_untracked(), Running::Yes);
        for _ in 0..5 {
            h.frame();
        }
        assert!(h.document.frames.get_untracked() >= 3);
        h.letter("p", true);
        assert_eq!(h.document.running.get_untracked(), Running::No);
        assert_eq!(h.document.now(), before);
    });
}

#[test]
fn a_broken_game_does_not_take_the_editor_with_it() {
    with(|h| {
        h.document.add("Trap", vec![Part::new("fails")], None, None);
        h.document.play();
        for _ in 0..5 {
            h.frame();
        }
        assert_eq!(h.document.running.get_untracked(), Running::No);
        let said = crate::log::lines(|l| l.text.contains("this game is broken"));
        assert!(!said.is_empty());
        // Everything else goes on.
        h.click(h.find("Floor"));
        assert_eq!(h.document.selected(), [h.id("Floor")]);
    });
}

#[test]
fn every_menu_and_every_part_can_be_shown() {
    with(|h| {
        bars::open_all(h.document);
        for part in ["shape", "light", "sun", "camera", "fails", "unknown"] {
            let part = Part::new(part).with("shines", Value::Text("In a cone".into()));
            h.document.add("Thing", vec![part], None, None);
            h.frame();
            h.frame();
        }
        let tree = h.ui.access_tree();
        for node in tree
            .nodes
            .iter()
            .filter(|n| n.role == astra::ui::Role::Button)
        {
            assert!(node.label.is_some(), "{node:?}");
        }
    });
}

#[test]
fn folders_open_and_files_are_listed_both_ways() {
    with(|h| {
        let files = h.document.files.get_untracked();
        std::fs::create_dir(files.folder.join("models")).unwrap();
        std::fs::write(files.folder.join("models/ship.glb"), "").unwrap();
        files.look();
        h.document.files_round.set(files.round());
        h.frame();
        h.frame();
        let count = |h: &Hand, name: &str| {
            let tree = h.ui.access_tree();
            let all = tree.nodes.iter();
            all.filter(|n| n.label.as_deref() == Some(name)).count()
        };
        // Only the folder is seen, in the tree and among the tiles.
        assert_eq!((count(h, "models"), count(h, "ship.glb")), (2, 0));
        h.click(h.find("models"));
        assert_eq!((count(h, "models"), count(h, "ship.glb")), (1, 2));
        h.click(h.find("As a list"));
        assert!(h.document.layout.files.get_untracked().rows);
        assert_eq!(count(h, "ship.glb"), 2);
        // The same row closes it again.
        h.click(h.find("models"));
        assert_eq!(count(h, "ship.glb"), 1);
        h.click(h.find("As tiles"));
        h.click(h.find("Size of the tiles"));
        assert!(h.document.layout.files.get_untracked().zoom > 1.2);
    });
}
