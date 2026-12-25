//! Saving a game and going on with it.

use std::path::{Path, PathBuf};

use ae_app::App;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_look::{Hidden, PointLight};
use ae_scene::{KeepInGames, LIGHT, Part, Place, SceneFile, SceneFileGem, Shown, show};
use ae_world::glam::{Quat, Vec3};

use crate::{
    AddScript, GameSaved, Me, Pattern, SavedGame, Saves, Script, States, choices, group, script,
    states,
};

choices! {
    enum Metal { Gold, Silver }
}
group! {
    struct Coin {
        worth: i32 = 1,
        of: Metal = Metal::Gold,
    }
}
states! {
    enum Mood { Calm, Angry { Shouts, Fights } }
}
script! {
    /// Has a bit of everything.
    struct Hero {
        /// It changes it by itself.
        life: f32 = 100.0,
        friend: crate::Target = crate::Target::NONE,
        #[saved]
        coins: Vec<Coin>,
        #[saved]
        way: Option<Vec3>,
        #[saved]
        mood: States<Mood>,
        // Not finite numbers cannot be in a file.
        #[saved]
        far: f32,
        forgets: u32,
        starts: Vec<bool>,
        heard: Vec<String>,
    }
}
impl crate::Stateful for Hero {
    type State = Mood;
    fn states(&mut self) -> &mut States<Mood> {
        &mut self.mood
    }
}
impl Script for Hero {
    fn start(&mut self, me: &mut Me) {
        self.starts.push(me.is_resumed());
        me.listen(|own: &mut Self, _, saved: &GameSaved| own.heard.push(saved.0.clone()));
        if !me.is_resumed() {
            me.spawn_pattern(&Pattern("rat.aobject".into()), Vec3::X);
        }
    }
    fn fixed_update(&mut self, me: &mut Me) {
        crate::Stateful::run_states(self, me);
    }
}
script! {
    /// Moves around.
    struct Rat {
        speed: f32 = 1.0,
        #[saved]
        eaten: u32,
    }
}
impl Script for Rat {}

#[derive(Resource, Default)]
struct Hole(i32);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ae-games-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn app(folder: &Path, saves: Saves) -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    app.insert_resource(saves).init_resource::<Hole>();
    app.keep_in_games(
        "holes",
        |world| world.resource::<Hole>().0.into(),
        |world, kept| world.resource_mut::<Hole>().0 = kept.as_i64().unwrap() as i32,
    );
    app.add_script::<Hero>().add_script::<Rat>();
    app.run_ticks(0).unwrap();
    show(app.world_mut(), &SceneFile::default(), folder);
    app
}

fn find(app: &mut App, name: &str) -> Entity {
    let any = app.world_mut().spawn_empty().id();
    let mut me = Me::of(app.world_mut(), any);
    me.find(name).unwrap_or_else(|| panic!("no {name}"))
}
fn me<'a>(app: &'a mut App, name: &str) -> Me<'a> {
    let entity = find(app, name);
    Me::of(app.world_mut(), entity)
}
fn names(app: &mut App) -> Vec<String> {
    let mut all = app.world_mut().query::<&Name>();
    let mut all: Vec<String> = all.iter(app.world()).map(ToString::to_string).collect();
    all.sort();
    all
}

fn write_project(folder: &Path) {
    let mut rat = SceneFile::default();
    let body = rat.add("Rat", None, vec![Part::new("Rat")]);
    let tail = rat.add("Tail", Some(body), vec![]);
    rat.get_mut(tail).unwrap().place = Place::at([0.0, 0.0, 1.0]);
    rat.write(folder.join("rat.aobject")).unwrap();
    let mut file = SceneFile::default();
    let camp = file.add("Camp", None, vec![]);
    let hero = file.add("Hero", None, vec![]);
    file.add("Hand", Some(hero), vec![]);
    let lamp = file.add("Lamp", Some(camp), vec![Part::new(LIGHT)]);
    file.add("Bulb", Some(lamp), vec![]);
    file.add("Tent", Some(camp), vec![Part::new(LIGHT)]);
    file.add("Crate", None, vec![]);
    file.get_mut(camp).unwrap().place = Place::at([2000.0, 0.0, 0.0]);
    file.get_mut(lamp).unwrap().place = Place::at([0.0, 3.0, 0.0]);
    let friend = ae_scene::Value::Object { object: lamp };
    file.get_mut(hero).unwrap().parts = vec![Part::new("Hero").with("friend", friend)];
    file.write(folder.join("camp.ascene")).unwrap();
}

#[test]
fn a_game_goes_on_where_it_was_saved() {
    let folder = folder("on");
    write_project(&folder);
    let saves = || Saves::at(folder.join("save.json"));
    let mut first = app(&folder, saves());
    let any = first.world_mut().spawn_empty().id();
    let mut own = Me::of(first.world_mut(), any);
    own.remember("chapter", &7_u8);
    own.new_game("camp.ascene");
    first.run_ticks(2).unwrap();
    let hero = find(&mut first, "Hero");
    let (hand, lamp, rat) = (
        find(&mut first, "Hand"),
        find(&mut first, "Lamp"),
        find(&mut first, "Rat"),
    );

    let mut own = Me::of(first.world_mut(), hero);
    assert_eq!(own.remembered::<u8>("chapter"), None, "a new game");
    own.remember("chapter", &2_u8);
    own.set_position(Vec3::new(-3000.5, 1.0, 2.0));
    let script = own.script::<Hero>().unwrap();
    script.life = 55.5;
    script.coins = vec![
        Coin {
            worth: 5,
            of: Metal::Silver,
        },
        Coin::default(),
    ];
    script.way = Some(Vec3::new(1.0, 2.0, 3.0));
    script.far = f32::INFINITY;
    script.forgets = 9;
    script.mood.go(Mood::Fights);
    // The lamp goes into the hand, and then the hand turns.
    let mut other = own.other(lamp);
    other.set("light", "strength", 9.0);
    other.set_position(Vec3::new(-3000.0, 2.0, 2.0));
    assert!(other.set_parent(Some(hand)));
    own.other(hand).set_rotation(Quat::from_rotation_y(1.0));
    own.other(hand).hide();
    let mut other = own.other(rat);
    other.script::<Rat>().unwrap().eaten = 3;
    other.add_tag("fat");
    other.set_running::<Rat>(false);
    let new = own.create("New", Vec3::new(0.0, 5.0, 0.0));
    own.other(new).add_part("light");
    let tent = own.find("Tent").unwrap();
    own.other(tent).turn_off("light");
    let gone = own.find("Crate").unwrap();
    own.other(gone).destroy();
    first.world_mut().resource_mut::<Hole>().0 = -4;
    first.run_ticks(3).unwrap();
    let before = names(&mut first);
    let there = me(&mut first, "Bulb").position();
    let mut own = me(&mut first, "Hero");
    own.save_game("Slot 1/ä", "In the camp");
    first.run_ticks(2).unwrap();
    assert_eq!(
        me(&mut first, "Hero").script::<Hero>().unwrap().heard,
        ["Slot 1/ä"]
    );
    // What happens after that is not in it.
    me(&mut first, "Hero").destroy();
    first.run_ticks(1).unwrap();
    drop(first);

    let mut again = app(&folder, saves());
    let any = again.world_mut().spawn_empty().id();
    let mut own = Me::of(again.world_mut(), any);
    let all = own.saved_games();
    let texts = |g: &SavedGame| [g.name.clone(), g.about.clone(), g.scene.clone()];
    assert_eq!(
        all.iter().map(texts).collect::<Vec<_>>(),
        [["Slot 1/ä", "In the camp", "camp.ascene"]]
    );
    assert!(all[0].when().elapsed().unwrap().as_secs() < 60);
    own.load_game("Slot 1/ä");
    again.run_ticks(3).unwrap();
    assert_eq!(names(&mut again), before);
    assert_eq!(again.world().resource::<Hole>().0, -4);
    let lamp = find(&mut again, "Lamp");
    let hand = find(&mut again, "Hand");
    let mut own = me(&mut again, "Hero");
    assert_eq!(own.scene(), "camp.ascene");
    assert_eq!(own.remembered::<u8>("chapter"), Some(2));
    assert_eq!(own.position(), Vec3::new(-3000.5, 1.0, 2.0));
    let script = own.script::<Hero>().unwrap();
    assert_eq!((script.life, script.forgets), (55.5, 0));
    assert_eq!(
        script
            .coins
            .iter()
            .map(|c| (c.worth, c.of))
            .collect::<Vec<_>>(),
        [(5, Metal::Silver), (1, Metal::Gold)]
    );
    assert_eq!(
        (script.way, script.far),
        (Some(Vec3::new(1.0, 2.0, 3.0)), 0.0)
    );
    assert!(script.mood.is_in(Mood::Angry) && script.mood.now() == Mood::Fights);
    assert_eq!(script.mood.before(), Some(Mood::Calm));
    assert_eq!(script.starts, [true]);
    let friend = script.friend;
    assert_eq!(own.target(friend), Some(lamp));
    let other = own.other(lamp);
    assert_eq!(other.parent(), Some(hand));
    assert!(other.is_hidden());
    assert_eq!(other.setting::<f32>("light", "strength"), Some(9.0));
    assert!(me(&mut again, "Bulb").position().distance(there) < 1e-2);
    let mut rat = me(&mut again, "Rat");
    assert!(rat.has_tag("fat") && !rat.is_running::<Rat>() && rat.is_resumed());
    assert_eq!(rat.script::<Rat>().unwrap().eaten, 3);
    assert_eq!(rat.children().len(), 1);
    assert!(me(&mut again, "New").get::<PointLight>().is_some());
    // A light that was turned off can be turned on again.
    let mut tent = me(&mut again, "Tent");
    assert!(tent.get::<PointLight>().is_none() && tent.get::<Hidden>().is_none());
    tent.turn_on("light");
    again.run_ticks(1).unwrap();
    assert!(me(&mut again, "Tent").get::<PointLight>().is_some());

    // It can be saved over again, and what cannot be used changes nothing.
    let mut own = me(&mut again, "Hero");
    own.save_game("Slot 1/ä", "Later");
    again.run_ticks(1).unwrap();
    let mut own = me(&mut again, "Hero");
    assert_eq!(own.saved_games().len(), 1);
    own.load_game("Nothing");
    again.run_ticks(2).unwrap();
    assert_eq!(names(&mut again), before);
    let mut own = me(&mut again, "Hero");
    assert!(own.delete_game("Slot 1/ä") && !own.delete_game("Slot 1/ä"));
    assert!(own.saved_games().is_empty());
    drop(again);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn what_is_kept_and_what_was_added_is_in_a_saved_game() {
    let folder = folder("kept");
    write_project(&folder);
    let mut app = app(&folder, Saves::nowhere());
    let any = app.world_mut().spawn_empty().id();
    Me::of(app.world_mut(), any).open_scene("camp.ascene");
    app.run_ticks(2).unwrap();
    let mut own = me(&mut app, "Hero");
    assert!(own.keep());
    own.open_scene("camp.ascene");
    app.run_ticks(2).unwrap();
    let count = |app: &mut App, name| names(app).iter().filter(|n| *n == name).count();
    assert_eq!(count(&mut app, "Hero"), 2);
    let entity = app
        .world()
        .resource::<Shown>()
        .entity(ae_scene::ObjectId(2))
        .unwrap();
    Me::of(app.world_mut(), entity).destroy();
    let any = Me::of(app.world_mut(), any).entity();
    let mut own = Me::of(app.world_mut(), any);
    let cave = own
        .add_scene("camp.ascene", Vec3::new(0.0, 50.0, 0.0))
        .unwrap();
    own.other(cave).script::<Hero>();
    app.run_ticks(1).unwrap();
    let before = names(&mut app);
    Me::of(app.world_mut(), any).save_game("a", "");
    app.run_ticks(1).unwrap();
    Me::of(app.world_mut(), any).load_game("a");
    app.run_ticks(2).unwrap();
    assert_eq!(names(&mut app), before);
    let kept = |app: &mut App| {
        let mut kept = app
            .world_mut()
            .query_filtered::<&Name, With<ae_scene::Kept>>();
        kept.iter(app.world())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&mut app), ["Hero"]);
    // The added scene still goes as a whole.
    let lamps = count(&mut app, "Lamp");
    me(&mut app, "camp.ascene").destroy();
    app.run_ticks(1).unwrap();
    assert_eq!(count(&mut app, "Lamp"), lamps - 1);
    Me::of(app.world_mut(), any).new_game("camp.ascene");
    app.run_ticks(1).unwrap();
    assert!(kept(&mut app).is_empty());
    assert_eq!(count(&mut app, "Hero"), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_saved_game_cannot_open_a_scene_of_somebody_else() {
    let folder = folder("outside");
    write_project(&folder);
    let mut app = app(&folder.join("inside"), Saves::nowhere());
    std::fs::create_dir_all(folder.join("inside")).unwrap();
    std::fs::copy(
        folder.join("camp.ascene"),
        folder.join("inside/camp.ascene"),
    )
    .unwrap();
    let any = app.world_mut().spawn_empty().id();
    for (scene, is_open) in [
        ("camp.ascene".to_owned(), true),
        ("../camp.ascene".to_owned(), false),
        (folder.join("camp.ascene").display().to_string(), false),
    ] {
        app.world_mut().insert_resource(ae_scene::Opened(scene));
        Me::of(app.world_mut(), any).save_game("a", "");
        app.run_ticks(1).unwrap();
        app.world_mut().insert_resource(ae_scene::Opened::default());
        Me::of(app.world_mut(), any).load_game("a");
        app.run_ticks(1).unwrap();
        let opened = !Me::of(app.world_mut(), any).scene().is_empty();
        assert_eq!(opened, is_open);
    }
    std::fs::remove_dir_all(folder).unwrap();
}
