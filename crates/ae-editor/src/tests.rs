//! The whole window, used as people use it.

use crate::document::Document;
use crate::look::{fonts, theme};
use crate::stage::Running;
use crate::{Project, bars, window};
use astra::reactive::{Scope, untrack};
use astra::ui::{InputEvent, Ui};
use astra::{Key, Modifiers, NamedKey, Point, PointerButton, Size};
use astra_engine_client::prelude::*;
use astra_engine_client::render::Shows;
use astra_engine_client::scene::{AddPart, ObjectId, Part, PartKind, Value};
use astra_engine_client::script::Control;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Component)]
struct Fails;

fn game() -> App {
    let mut app = App::new();
    app.add_part(PartKind::new("fails", "Fails", "Fails.", &[], |_| Fails));
    app.add_script::<Counter>()
        .add_script::<Chest>()
        .add_script::<Careful>()
        .add_script::<Talker>();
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
        let document = Document::new(&Project::new(folder.path(), game), None, None);
        let mut ui = Ui::with_theme(fonts(), theme(), window::root(document, None));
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

static ENDED: AtomicBool = AtomicBool::new(false);
script! {
    /// Counts.
    pub struct Counter {
        /// Where it goes.
        way: Vec3 = Vec3::X,
        lives: i32 = 3,
        #[range(0.0..=5.0)]
        speed: f32 = 1.0,
        title: String = "One".into(),
        #[unit("m")]
        count: f32 = 0.0,
    }
}
impl Script for Counter {
    fn update(&mut self, me: &mut Me<'_>) {
        me.draw_line(Vec3::new(-1.0, 0.0, 0.0), Vec3::X, Hue::hex(0xFFFFFF), 0.0);
    }
    fn fixed_update(&mut self, me: &mut Me) {
        me.walk(self.way);
    }
    fn on_destroy(&mut self, _: &mut Me) {
        ENDED.store(true, Ordering::Relaxed);
    }
    fn on_sketch(&self, me: &Me<'_>) {
        if me.is_selected() {
            me.draw_line(
                me.position(),
                me.position() + self.way,
                Hue::hex(0xFFFFFF),
                0.0,
            );
        }
    }
}

#[test]
fn a_script_is_set_up_and_played() {
    with(|h| {
        let d = h.document;
        d.select(vec![h.id("Box")]);
        d.change(|s| {
            let id = s.objects().iter().find(|o| o.name == "Box").unwrap().id;
            s.get_mut(id).unwrap().parts.push(Part::new("Counter"));
        });
        h.frame();
        h.frame();
        for name in [
            "Way X", "Way Y", "Way Z", "Lives", "Speed", "Title", "Count",
        ] {
            h.find(name);
        }
        h.click(h.find("Lives"));
        d.set_part("way 1", "Counter", |p| {
            p.settings
                .insert("way".into(), Value::Vector([0.0, 2.0, 0.0]));
        });
        // The scene shows its lines while it is edited, as it is set, and nothing starts by that.
        let (eye, id) = (d.sight.eye.get_untracked(), h.id("Box"));
        let long = |selected: &[ObjectId]| {
            let lines = d.stage(|s| s.sketch_scene(eye, selected, 1.5));
            let long = lines.iter().map(|([a, b], _)| (b[1] - a[1]).abs());
            long.collect::<Vec<_>>()
        };
        assert!(long(&[]).is_empty());
        let [two] = long(&[id])[..] else {
            panic!("one line")
        };
        d.set_part("way 1", "Counter", |p| {
            p.settings
                .insert("way".into(), Value::Vector([0.0, 1.0, 0.0]));
        });
        let [one] = long(&[id])[..] else {
            panic!("one line")
        };
        assert!(two > one * 1.5, "{two} {one}");
        d.play();
        assert_eq!(d.running.get_untracked(), Running::Yes);
        for _ in 0..3 {
            d.advance(None);
        }
        // Only of the last frame.
        assert_eq!(d.stage(|s| s.sketch(1.5)).len(), 1);
        d.stop();
        assert!(ENDED.load(Ordering::Relaxed));
    });
}

choices! {
    enum Mood {
        Calm,
        VeryAngry,
    }
}
group! {
    struct Pair {
        first: f32 = 1.0,
        name: String = "a".into(),
    }
}
script! {
    /// Looks after its settings.
    struct Careful {
        least: i32 = 1,
        most: i32 = 2,
        mood: Mood = Mood::Calm,
        ways: Vec<Vec3> = vec![Vec3::X],
        pair: Pair = Pair::default(),
        other: Target = Target::NONE,
        times: u32,
    }
}
impl Script for Careful {
    fn on_edit(&mut self, object: &mut Edited<'_>) {
        assert!(self.least < 100, "far too much");
        self.times += 1;
        if self.least > self.most {
            self.most = self.least;
            self.mood = Mood::VeryAngry;
            self.ways.push(Vec3::Y);
            self.pair.first = 5.0;
            let was: Hue = object.setting("shape", "color").unwrap();
            assert_ne!(was, Hue::hex(0xFF0000));
            assert!(object.set("shape", "color", Hue::hex(0xFF0000)));
            assert!(!object.has("nothing") && !object.set("nothing", "color", 1.0));
            assert_eq!(object.name(), "Box");
        }
    }
}

#[test]
fn a_script_corrects_what_it_is_set_to() {
    with(|h| {
        let (d, id) = (h.document, h.id("Box"));
        d.select(vec![id]);
        d.change(|s| s.get_mut(id).unwrap().parts.push(Part::new("Careful")));
        let part = |kind: &str| d.now().get(id).unwrap().part(kind).unwrap().clone();
        // Nothing to correct, so nothing is written down.
        assert!(part("Careful").settings.is_empty());
        let before = d.now();
        let set = |least: f32| {
            d.set_part("least", "Careful", |p| {
                p.settings.insert("least".into(), Value::Number(least));
            });
        };
        set(7.0);
        let now = part("Careful").settings;
        assert_eq!(now["most"], Value::Number(7.0));
        assert_eq!(now["mood"], Value::Text("Very Angry".into()));
        let list = [Vec3::X, Vec3::Y].map(|v| Value::Vector(v.to_array()));
        assert_eq!(now["ways"], Value::List { list: list.into() });
        let Value::Group { group } = &now["pair"] else {
            panic!("a group")
        };
        assert_eq!(group["first"], Value::Number(5.0));
        assert_eq!(now.len(), 5, "only what is new: {now:?}");
        let red = Value::Vector([1.0, 0.0, 0.0]);
        assert_eq!(part("shape").settings["color"], red);
        // A script that fails takes nothing away.
        d.settle();
        set(200.0);
        assert_eq!(part("Careful").settings["least"], Value::Number(200.0));
        assert_eq!(part("Careful").settings["most"], Value::Number(7.0));
        // All of it is one step.
        d.undo();
        d.undo();
        assert_eq!(*d.now(), *before);
    });
}

script! {
    /// Says what it does.
    struct Talker {}
}
impl Script for Talker {
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        me.note("mood", "fine");
    }
}

#[test]
fn who_is_clicked_in_the_game_says_what_it_thinks() {
    with(|h| {
        let d = h.document;
        let id = h.id("Box");
        d.select(vec![]);
        d.change(|s| s.get_mut(id).unwrap().parts.push(Part::new("Talker")));
        h.frame();
        d.play();
        for _ in 0..3 {
            d.advance(None);
        }
        assert_eq!(d.stage(|s| s.thoughts()), None);
        d.select(vec![id]);
        for _ in 0..3 {
            d.advance(None);
        }
        let fine = vec![("mood".to_owned(), "fine".to_owned())];
        assert_eq!(
            d.stage(|s| s.thoughts()),
            Some(("Box".into(), fine.clone()))
        );
        d.select(vec![]);
        // Somewhere in the picture is the box, and the click finds it.
        let all = (-9..=9).flat_map(|x| (-9..=9).map(move |y| [x as f32, y as f32]));
        let mut all = all.map(|at| at.map(|v| v / 10.0));
        assert!(all.any(|at| d.stage(|s| s.pick(at, 1.5)) == Some(id)));
        d.select(vec![id]);
        for _ in 0..3 {
            d.advance(None);
        }
        assert_eq!(d.stage(|s| s.thoughts()).unwrap().1, fine);
        d.stop();
        assert_eq!(d.stage(|s| s.thoughts()), None);
    });
}

#[test]
fn the_next_editor_looks_like_the_one_before() {
    with(|h| {
        let d = h.document;
        d.select(vec![h.id("Box")]);
        h.letter("d", true);
        h.letter("d", true);
        h.letter("z", true);
        d.sight.grid.set(false);
        let state = crate::relay::State::of(d, None, true);
        let text = serde_json::to_string(&state).unwrap();
        let state: crate::relay::State = serde_json::from_str(&text).unwrap();
        assert!(state.plays && state.place().is_none());
        let folder = tempfile::tempdir().unwrap();
        let next = Document::new(&Project::new(folder.path(), game), state.scene(), None);
        state.restore(next);
        assert_eq!(next.now(), d.now());
        assert_eq!(next.selected(), d.selected());
        assert_eq!(next.can(), [true, true]);
        assert!(!next.sight.grid.get_untracked());
        assert!(untrack(|| next.is_changed()));
        next.undo();
        assert!(!untrack(|| next.is_changed()));
    });
}

#[test]
fn the_program_for_code_is_remembered() {
    with(|h| {
        let d = h.document;
        let folder = tempfile::tempdir().unwrap();
        let keep = || Rc::new(crate::files::Keeper::new(folder.path().into()).unwrap().0);
        d.keep(keep());
        let mine = crate::code::Program::at("/opt/mine".into());
        d.write_code_with(Some(mine.clone()));
        d.program.set(None);
        d.keep(keep());
        assert_eq!(d.program.get_untracked(), Some(mine));
        d.write_code_with(None);
        d.keep(keep());
        assert_eq!(d.program.get_untracked(), None);
    });
}

#[test]
fn an_editor_goes_on_when_the_next_one_does_not_start() {
    with(|h| {
        let d = h.document;
        let folder = tempfile::tempdir().unwrap();
        let source = crate::Source {
            cargo: "cargo",
            folder: "/nowhere",
            package: "game",
            program: "game",
            file: "src/main.rs",
            is_release: false,
        };
        // Old enough that nothing is built.
        d.build_with(crate::build::Builder::start(folder.path(), source));
        let (tell, orders) = std::sync::mpsc::channel();
        let is_over = astra::reactive::signal(true);
        let relay = window::Relay {
            orders,
            is_over,
            since: 0,
        };
        let mut ui = Ui::with_theme(fonts(), theme(), window::root(d, Some(relay)));
        ui.set_size(Size::new(1500., 900.));
        tell.send(crate::relay::Order::GoOn("It fell over.".into()))
            .unwrap();
        let start = std::time::Instant::now();
        while is_over.get_untracked() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(50));
            ui.frame(start.elapsed());
        }
        assert!(!is_over.get_untracked());
        let lines = crate::log::lines(|l| l.text.contains("It fell over."));
        assert_eq!(lines.len(), 1);
    });
}

#[test]
fn parts_bring_along_what_goes_with_them() {
    use ae_gem_physics::{BODY, COLLIDER, PhysicsGem};
    let folder = tempfile::tempdir().unwrap();
    let scope = Scope::new();
    scope.run(|| {
        let game = || {
            let mut app = App::new();
            app.add_gem(PhysicsGem);
            app
        };
        let d = Document::new(&Project::new(folder.path(), game), None, None);
        let keys = |d: Document| -> Vec<String> {
            let object = d.object(d.active().unwrap()).unwrap();
            object.parts.iter().map(|p| p.kind.clone()).collect()
        };
        // The first scene has them too.
        let scene = d.now();
        let floor = scene.objects().iter().find(|o| o.name == "Floor").unwrap();
        assert!(floor.part(COLLIDER).is_some());
        d.add("Crate", vec![Part::new("shape")], None, None);
        assert_eq!(keys(d), ["shape", COLLIDER]);
        let load = d.active().unwrap();
        d.change(|s| d.give(s, load, Part::new(BODY)));
        assert_eq!(keys(d), ["shape", COLLIDER, BODY]);
        let lines = d.stage(|s| s.outlines(load));
        assert!(
            lines
                .iter()
                .any(|(key, l)| *key == COLLIDER && l.len() == 6)
        );
        // Something inside of it has one already.
        d.add("Cart", vec![], None, None);
        let cart = d.active().unwrap();
        d.add("Wheel", vec![Part::new("shape")], Some(cart), None);
        d.change(|s| d.give(s, cart, Part::new(BODY)));
        d.select(vec![cart]);
        assert_eq!(keys(d), [BODY]);
        // It falls once it runs.
        d.start();
        for _ in 0..5 {
            d.advance(None);
        }
        assert_eq!(d.note(), None);
    });
    scope.dispose();
}

#[test]
fn an_object_gets_a_file_and_copies_follow_it() {
    with(|h| {
        let d = h.document;
        let folder = d.files.get_untracked().folder.clone();
        let form = |id| {
            let object = untrack(|| d.object(id)).unwrap();
            object.part("shape").unwrap().settings.get("form").cloned()
        };
        let first = h.id("Box");
        let before = form(first);
        d.select(vec![first]);
        d.make_pattern();
        h.frame();
        let file = folder.join("objects/Box.aobject");
        assert!(file.exists() && d.now().get(first).unwrap().parts.is_empty());
        assert_eq!(form(first), before);
        let count = d.now().objects().len();
        d.add_file("objects/Box.aobject", None);
        h.frame();
        let second = d.selected()[0];
        // What is set at one is only its own.
        let ball = Value::Text("Ball".into());
        d.set_part("form", "shape", |p| {
            p.settings.insert("form".into(), ball.clone());
        });
        assert_eq!((form(first), form(second)), (before, Some(ball)));

        let mut pattern = astra_engine_client::scene::SceneFile::read(&file).unwrap();
        let id = pattern.objects()[0].id;
        let cone = Value::Text("Cone".into());
        let parts = &mut pattern.get_mut(id).unwrap().parts;
        parts[0].settings.insert("form".into(), cone.clone());
        pattern.write(&file).unwrap();
        d.refresh_files();
        h.frame();
        assert_eq!(form(first), Some(cone));
        assert_eq!(form(second), Some(Value::Text("Ball".into())));

        d.unlink();
        assert!(d.now().get(second).unwrap().pattern.is_none());
        d.undo();
        d.undo();
        // Adding it was one step.
        d.undo();
        assert_eq!(d.now().objects().len(), count);
    });
}

#[test]
fn controls_are_changed_in_their_panel() {
    with(|h| {
        let d = h.document;
        d.layout.show(crate::dock::Pane::Controls);
        h.frame();
        h.find("Jump");
        h.click(h.find("Space"));
        h.click(h.find("Remove"));
        let folder = d.files.get_untracked().folder.clone();
        let read = || crate::controls::read(&folder).unwrap();
        let jump = |all: &[Control]| all.iter().find(|c| c.name == "Jump").unwrap().by.len();
        assert_eq!(jump(&read()), 1);
        // From outside, such as by another program.
        std::fs::write(folder.join("controls.json"), "{").unwrap();
        d.refresh_files();
        assert!(untrack(|| d.controls.get()).is_err());
        d.change_controls(Vec::clear);
        let text = std::fs::read_to_string(folder.join("controls.json")).unwrap();
        assert_eq!(text, "{", "a file that cannot be read is not overwritten");
    });
}

group! {
    /// Something to find.
    struct Loot {
        /// How often.
        chance: f32 = 0.5,
        /// Where it lies.
        places: Vec<Vec3> = vec![],
    }
}
script! {
    /// Has many things.
    struct Chest {
        /// What is in it.
        loot: Vec<Loot> = vec![],
    }
}
impl Script for Chest {}

#[test]
fn lists_are_set_in_the_inspector() {
    with(|h| {
        let d = h.document;
        d.add("Chest", vec![Part::new("Chest")], None, None);
        h.frame();
        // The panel follows the selection in the next one.
        h.frame();
        let id = d.selected()[0];
        let loot = || match d.now().get(id).unwrap().parts[0].settings.get("loot") {
            Some(Value::List { list }) => list.clone(),
            other => panic!("{other:?}"),
        };
        h.click(h.find("Add one"));
        h.click(h.find("Add one"));
        assert_eq!(loot().len(), 2);
        // The first one is that of the list, the second that of the places in the first item.
        let tree = h.ui.access_tree();
        let adds = tree.nodes.iter();
        let adds = adds
            .filter(|n| n.role == astra::ui::Role::Button && n.label.as_deref() == Some("Add one"));
        let adds: Vec<Point> = adds.map(|n| n.rect.center()).collect();
        assert_eq!(adds.len(), 3);
        h.click(adds[1]);
        h.frame();
        let places = |value: &Value| match value {
            Value::Group { group } => match &group["places"] {
                Value::List { list } => list.len(),
                _ => panic!(),
            },
            _ => panic!(),
        };
        assert_eq!(loot().iter().map(places).collect::<Vec<_>>(), [1, 0]);
        d.undo();
        d.undo();
        assert_eq!(loot().len(), 1);
    });
}

#[test]
fn the_picture_can_show_how_it_is_drawn() {
    with(|h| {
        let sight = h.document.sight;
        h.click(h.find("What the picture shows"));
        h.click(h.find("Cells"));
        assert_eq!(sight.shows.get_untracked(), Shows::Cells);
        h.click(h.find("What the picture shows"));
        h.click(h.find("Statistics"));
        assert!(sight.numbers.get_untracked());
        // Nothing here adapts, so nothing is drawn again and again.
        assert!(!h.document.refine());

        let state = crate::relay::State::of(h.document, None, false);
        let folder = tempfile::tempdir().unwrap();
        let next = Document::new(&Project::new(folder.path(), game), state.scene(), None);
        state.restore(next);
        assert_eq!(next.sight.shows.get_untracked(), Shows::Cells);
        assert!(next.sight.numbers.get_untracked());
    });
}

#[test]
fn a_hidden_scene_is_not_drawn_forever() {
    if Gpu::for_test().is_none() {
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project");
    let picture = tempfile::tempdir().unwrap();
    let shown = crate::Shown {
        scene: Some(folder.join("scenes/rocks.ascene")),
        // The scene was seen, and is behind the game then, before it was done.
        clicks: ["Game"].map(String::from).into(),
        ..Default::default()
    };
    let project = Project::new(folder, game);
    let file = picture.path().join("editor.png");
    crate::screenshot(&project, &shown, &file, [900, 600]).unwrap();
    assert!(file.exists());
}
