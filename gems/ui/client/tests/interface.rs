//! Builds interfaces from scenes, looks at their pictures and clicks on them.

use std::path::Path;

use ae_gem_ui_client::{
    BAR, BUTTON, Interface, PANEL, PICTURE, PLACE, SLIDER, SWITCH, Slider, TEXT, UiClientGem,
};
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
