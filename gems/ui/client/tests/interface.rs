//! Builds interfaces from scenes, looks at their pictures and clicks on them.

use std::path::Path;

use ae_gem_ui_client::{
    BAR, BUTTON, FIELD, Field, Interface, PANEL, PICTURE, PLACE, SLIDER, SWITCH, Scrolled, Slider,
    TEXT, UiClientGem,
};
use astra_engine_client::platform::{Stride, Typed};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Screen};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SceneFile, SceneFileGem, Shown, Value, show,
};

const SIZE: [u32; 2] = [960, 540];

/// What the menu has been told: names, and values of sliders and switches.
#[derive(Resource, Default)]
struct Heard(Vec<(String, f32)>);

script! {
    /// Notes everything, and does what its buttons say.
    struct Menu {}
}
impl Script for Menu {
    fn on_click(&mut self, me: &mut Me, button: Entity) {
        let name = me.other(button).name().to_owned();
        me.world()
            .resource_mut::<Heard>()
            .0
            .push((name.clone(), -1.0));
        match name.as_str() {
            "Play" => me.other(button).write("Go on"),
            _ => me.hide(),
        }
    }
    fn on_change(&mut self, me: &mut Me, slider: Entity, value: f32) {
        assert_eq!(me.other(slider).value(), value);
        let name = me.other(slider).name().to_owned();
        me.world().resource_mut::<Heard>().0.push((name, value));
    }
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Tab) {
            let play = me.child("Play").unwrap();
            me.other(play).focus();
        }
    }
}

struct Game {
    app: App,
}

fn words(text: &str) -> Value {
    Value::Text(text.into())
}
fn at(side: &str) -> Part {
    Part::new(PLACE).with("at", words(side))
}
fn button(text: &str) -> Vec<Part> {
    let place = Part::new(PLACE).with("fills", words("The width"));
    vec![place, Part::new(BUTTON).with("text", words(text))]
}

fn scene(folder: &Path) -> SceneFile {
    let mut file = SceneFile::default();
    file.add("Camera", None, vec![Part::new(CAMERA)]);
    let menu = vec![at("Middle"), Part::new(PANEL), Part::new("Menu")];
    let menu = file.add("Menu", None, menu);
    let title = Part::new(TEXT).with("text", words("Çay molası"));
    let inside = [
        (
            "Title",
            vec![at("Top"), title.with("size", Value::Number(56.0))],
        ),
        ("Play", button("Play")),
        ("Quit", button("Quit")),
        (
            "Volume",
            vec![
                Part::new(PLACE).with("width", Value::Number(400.0)),
                Part::new(SLIDER),
            ],
        ),
        ("Music", vec![Part::new(PLACE), Part::new(SWITCH)]),
    ];
    for (name, parts) in inside {
        file.add(name, Some(menu), parts);
    }
    let bar = at("Top left").with("x", Value::Number(40.0));
    let bar = bar.with("y", Value::Number(40.0));
    file.add("Health", None, vec![bar, Part::new(BAR)]);
    let long = Part::new(TEXT).with(
        "text",
        words("A long story that does not fit into one line of this width"),
    );
    let place = at("Bottom right").with("width", Value::Number(360.0));
    file.add("Story", None, vec![place, long]);
    // Half of it is red, and the other half is not there.
    let image = image::RgbaImage::from_fn(4, 2, |x, _| {
        image::Rgba([255, 0, 0, if x < 2 { 255 } else { 0 }])
    });
    image.save(folder.join("half.png")).unwrap();
    let place = at("Bottom left").with("width", Value::Number(200.0));
    let place = place.with("height", Value::Number(100.0));
    let picture = Part::new(PICTURE).with("file", words("half.png"));
    file.add("Half", None, vec![place, picture]);
    let over = Part::new(PLACE).with("on", words("Over its object"));
    let bar = Part::new(BAR).with("value", Value::Number(100.0));
    let name = file.add("Name", None, vec![over, bar]);
    file.get_mut(name).unwrap().place = Place::at([5.0, 2.0, -10.0]);
    file
}

fn game() -> Game {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(UiClientGem)
        .add_script::<Menu>()
        .init_resource::<Heard>();
    let gpu = Gpu::headless().expect("a GPU, or a software one");
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(0).unwrap();
    let file = scene(folder);
    show(app.world_mut(), &file, folder);
    app.world_mut().run_schedule(Update);
    Game { app }
}

impl Game {
    fn picture(&mut self, name: &str) -> Picture {
        let picture = Picture::take(&mut self.app, SIZE);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        picture.save(path).unwrap();
        picture
    }
    fn entity(&self, name: &str) -> Entity {
        let shown = self.app.world().resource::<Shown>();
        let object = shown.file().objects().iter().find(|o| o.name == name);
        shown.entity(object.unwrap().id).unwrap()
    }
    fn frame(&mut self, feed: impl FnOnce(&mut Input)) {
        let world = self.app.world_mut();
        feed(&mut world.resource_mut::<Input>());
        world.run_schedule(Update);
        world.resource_mut::<Input>().end_frame();
    }
    fn click(&mut self, x: f32, y: f32) {
        self.frame(|input| {
            input.set_pointer(Some([x, y]));
            input.set_button(MouseButton::Left, true);
        });
        self.frame(|input| input.set_button(MouseButton::Left, false));
    }
    fn heard(&mut self) -> Vec<(String, f32)> {
        std::mem::take(&mut self.app.world_mut().resource_mut::<Heard>().0)
    }
    fn key(&mut self, key: KeyCode) {
        self.frame(|input| {
            input.set_key(key, true);
            input.set_key(key, false);
        });
        Picture::take(&mut self.app, SIZE);
    }
    fn covered(&self) -> bool {
        self.app.world().resource::<Input>().is_covered()
    }
}

fn near(a: [u8; 4], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 12)
}

#[test]
fn an_interface_is_drawn_and_can_be_used() {
    let mut game = game();
    let first = game.picture("menu.png");
    // A screen is 1080 points high, and this one has half as many pixels.
    assert!(
        near(first.at(30, 26), [77, 209, 107]),
        "{:?}",
        first.at(30, 26)
    );
    let [red, nothing] = [first.at(20, 510), first.at(80, 510)];
    assert!(
        near(red, [255, 0, 0]) && nothing[0] < 40,
        "{red:?} {nothing:?}"
    );
    // Over its place in the world: 5 m right, 2 m up and 10 m away.
    let camera = Camera::default();
    let up = 10.0 * (camera.fov_y / 2.0).tan();
    let [x, y] = [480.0 + 5.0 / up * 270.0, 270.0 - 2.0 / up * 270.0];
    let bar = first.at(x as u32, y as u32);
    assert!(near(bar, [77, 209, 107]), "{bar:?} at {x} {y}");

    // The middle of the screen is the menu, and beside it is the game.
    game.click(900.0, 270.0);
    assert!(!game.covered() && game.heard().is_empty());
    game.click(480.0, 250.0);
    assert!(game.covered());
    assert_eq!(game.heard(), [("Play".into(), -1.0)]);
    let second = game.picture("menu_after.png");
    assert_ne!(first, second, "the button says something else");

    // Letting go elsewhere is no click.
    game.frame(|input| input.set_button(MouseButton::Left, true));
    game.frame(|input| {
        input.set_pointer(Some([900.0, 270.0]));
        input.set_button(MouseButton::Left, false);
    });
    assert!(game.heard().is_empty());
}

#[test]
fn keys_go_through_a_menu() {
    let mut game = game();
    game.picture("keys.png");
    game.key(KeyCode::ArrowDown);
    game.key(KeyCode::Enter);
    assert!(game.heard().is_empty(), "nothing has the focus");
    game.key(KeyCode::Tab);
    game.key(KeyCode::ArrowDown);
    game.key(KeyCode::ArrowDown);
    game.picture("keys_slider.png");
    game.key(KeyCode::ArrowRight);
    assert_eq!(game.heard(), [("Volume".into(), 0.55)]);
    let slider = game.entity("Volume");
    let value = |game: &Game| game.app.world().get::<Slider>(slider).unwrap().value;
    assert_eq!(value(&game), 0.55);
    game.key(KeyCode::ArrowDown);
    game.key(KeyCode::Space);
    game.key(KeyCode::Space);
    assert_eq!(game.heard(), [("Music".into(), 1.0), ("Music".into(), 0.0)]);
    for _ in 0..2 {
        game.key(KeyCode::ArrowUp);
    }
    game.key(KeyCode::Enter);
    assert_eq!(game.heard(), [("Quit".into(), -1.0)]);
    // The menu has hidden itself, so nothing of it can be reached.
    game.key(KeyCode::Enter);
    game.click(480.0, 250.0);
    assert!(game.heard().is_empty() && !game.covered());
}

#[test]
fn a_slider_follows_the_pointer_also_beside_it() {
    let mut game = game();
    game.picture("slider.png");
    let slider = game.entity("Volume");
    let value = |game: &Game| game.app.world().get::<Slider>(slider).unwrap().value;
    // It is found by trying, as its place depends on the letters above.
    let y = (250..450).step_by(4).find(|y| {
        game.click(420.0, *y as f32);
        value(&game) < 0.45
    });
    let y = y.expect("the slider is somewhere") as f32;
    game.heard();
    game.frame(|input| {
        input.set_pointer(Some([480.0, y]));
        input.set_button(MouseButton::Left, true);
    });
    assert!((value(&game) - 0.5).abs() < 0.02, "{}", value(&game));
    game.frame(|input| input.set_pointer(Some([900.0, 20.0])));
    assert_eq!(value(&game), 1.0);
    game.frame(|input| input.set_button(MouseButton::Left, false));
    game.frame(|input| input.set_pointer(Some([400.0, y])));
    assert_eq!(value(&game), 1.0, "it was let go");
}

#[test]
fn an_editor_can_leave_it_out() {
    let mut game = game();
    let with = game.picture("with.png");
    let world = game.app.world_mut();
    world.insert_resource(Screen {
        size: SIZE,
        has_overlay: false,
    });
    world.run_schedule(astra_engine_client::app::Render);
    let gpu = world.resource::<Gpu>().clone();
    let without = world.resource_scope(|world, mut graph: Mut<RenderGraph>| {
        Picture::draw(&mut graph, world, &gpu, SIZE)
    });
    assert_ne!(with, without);
    assert!(without.at(480, 270)[0] < 20);
}

script! {
    /// Notes what is written into its fields.
    struct Form {}
}
impl Script for Form {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::F1)
            && let Some(row) = me.child("Row 0")
        {
            me.other(row).focus();
        }
    }
    fn on_write(&mut self, me: &mut Me, field: Entity) {
        let text = me.other(field).written().to_owned();
        me.world().resource_mut::<Heard>().0.push((text, 0.0));
    }
    fn on_enter(&mut self, me: &mut Me, field: Entity) {
        let text = me.other(field).written().to_owned();
        me.world().resource_mut::<Heard>().0.push((text, 1.0));
    }
    fn on_click(&mut self, me: &mut Me, button: Entity) {
        let name = me.other(button).name().to_owned();
        me.world().resource_mut::<Heard>().0.push((name, -1.0));
    }
}

/// A form with two fields, and a list with fifty buttons beside it.
fn form() -> Game {
    let mut file = SceneFile::default();
    file.add("Camera", None, vec![Part::new(CAMERA)]);
    let place = at("Left").with("x", Value::Number(80.0));
    let panel = vec![place, Part::new(PANEL), Part::new("Form")];
    let panel = file.add("Form", None, panel);
    let place = || Part::new(PLACE).with("width", Value::Number(500.0));
    let field = || Part::new(FIELD).with("hint", words("Your name"));
    let first = field().with("most", Value::Number(12.0));
    file.add("Name", Some(panel), vec![place(), first]);
    file.add("Town", Some(panel), vec![place(), field()]);
    let place = at("Right").with("x", Value::Number(80.0));
    let place = place.with("width", Value::Number(500.0));
    let place = place.with("height", Value::Number(600.0));
    let list = Part::new(PANEL).with("scrolls", Value::Switch(true));
    let list = file.add("List", None, vec![place, list, Part::new("Form")]);
    for i in 0..50 {
        file.add(&format!("Row {i}"), Some(list), button(&format!("Row {i}")));
    }
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(UiClientGem)
        .add_script::<Form>()
        .init_resource::<Heard>();
    let gpu = Gpu::headless().expect("a GPU, or a software one");
    Picture::set_up(&mut app, &gpu);
    app.run_ticks(0).unwrap();
    show(app.world_mut(), &file, Path::new(""));
    app.world_mut().run_schedule(Update);
    Game { app }
}

impl Game {
    fn types(&mut self, typed: Typed) {
        self.frame(|input| input.add_typed(typed));
        Picture::take(&mut self.app, SIZE);
    }
    fn press(&mut self, key: KeyCode, shift: bool, stride: Stride) {
        self.types(Typed::Key { key, shift, stride });
    }
    fn input(&self) -> &Input {
        self.app.world().resource()
    }
    fn written(&self, name: &str) -> String {
        let field = self.app.world().get::<Field>(self.entity(name));
        field.unwrap().text.clone()
    }
}

#[test]
fn a_name_can_be_written() {
    let mut game = form();
    let empty = game.picture("form.png");
    // The upper one of the two.
    game.click(120.0, 250.0);
    assert!(game.input().is_typing());
    for text in ["Ç", "a", "y"] {
        game.types(Typed::Text(text.into()));
    }
    let own = ["Ç", "Ça", "Çay"].map(|t| (t.to_owned(), 0.0));
    assert_eq!(game.heard(), own);
    // Keys are not for the game meanwhile.
    game.frame(|input| {
        input.set_key(KeyCode::KeyW, true);
        assert!(!input.key(KeyCode::KeyW));
    });
    game.press(KeyCode::Backspace, false, Stride::Letter);
    game.types(Typed::Text(" bahçesi ve daha fazlası".into()));
    assert_eq!(game.written("Name"), "Ça bahçesi v", "twelve letters");
    game.press(KeyCode::ArrowLeft, true, Stride::Word);
    let full = game.picture("form_written.png");
    assert_ne!(empty, full);
    game.types(Typed::Shortcut('z', false));
    assert_eq!(game.written("Name"), "Ça");
    // Letters that are not final are seen, but nobody hears about them.
    game.heard();
    game.types(Typed::Composing("に".into(), Some(3)));
    assert!(game.heard().is_empty() && game.written("Name") == "Ça");
    game.types(Typed::Text("日".into()));
    assert_eq!(game.written("Name"), "Ça日");
    game.heard();
    game.press(KeyCode::Tab, false, Stride::Letter);
    game.types(Typed::Text("Rize".into()));
    assert_eq!(game.written("Town"), "Rize");
    game.press(KeyCode::Enter, false, Stride::Letter);
    let heard = [("Rize".to_owned(), 0.0), ("Rize".to_owned(), 1.0)];
    assert_eq!(game.heard(), heard);
    assert!(!game.input().is_typing());
    game.types(Typed::Text("nobody".into()));
    assert_eq!(game.written("Town"), "Rize");
}

#[test]
fn a_long_list_scrolls() {
    let mut game = form();
    let first = game.picture("list.png");
    let list = game.entity("List");
    let by = |game: &Game| game.app.world().get::<Scrolled>(list).unwrap().by;
    let click = |game: &mut Game| {
        // One of the two is not between two rows.
        let mut heard = vec![];
        for y in [250.0, 260.0] {
            if heard.is_empty() {
                game.click(760.0, y);
                heard = game.heard();
            }
        }
        let row = heard[0].0.strip_prefix("Row ").unwrap();
        row.parse::<i32>().unwrap()
    };
    let before = click(&mut game);
    game.frame(|input| input.add_scroll([0.0, -10.0]));
    assert_eq!(game.input().scroll(), [0.0; 2]);
    let second = game.picture("list_scrolled.png");
    assert_ne!(first, second);
    assert_eq!(by(&game), 600.0);
    let after = click(&mut game);
    assert!(after > before + 5, "{before} {after}");
    // Below the list is nothing to click on, although rows would be there.
    game.click(760.0, 450.0);
    assert!(game.heard().is_empty());
    // With the thumb to the end, also beside it.
    let x = 960.0 - 40.0 - 4.0;
    let thumb = (125..420).step_by(4).find(|y| {
        game.frame(|input| {
            input.set_pointer(Some([x, *y as f32]));
            input.set_button(MouseButton::Left, true);
        });
        game.frame(|input| input.set_pointer(Some([700.0, 530.0])));
        game.frame(|input| input.set_button(MouseButton::Left, false));
        Picture::take(&mut game.app, SIZE);
        by(&game) > 1000.0
    });
    assert!(thumb.is_some());
    assert!(click(&mut game) > 40);
    game.heard();
    // The keys bring what they choose into sight.
    game.key(KeyCode::F1);
    // It is chosen after the interface was asked in that frame.
    game.frame(|_| {});
    game.picture("list_focus.png");
    assert_eq!(by(&game), 0.0);
    for _ in 0..9 {
        game.key(KeyCode::ArrowDown);
    }
    assert!(by(&game) > 100.0);
    game.key(KeyCode::Enter);
    assert_eq!(game.heard(), [("Row 9".to_owned(), -1.0)]);
}
