//! Going from scene to scene.

use std::path::{Path, PathBuf};

use ae_app::App;
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_look::{Camera, PointLight};
use ae_scene::{Ahead, CAMERA, LIGHT, Part, PartKind, Place, SceneFile, SceneFileGem, Shown, show};
use ae_world::Transform;
use ae_world::glam::Vec3;

use crate::{AddScript, Me, Saves, SceneOpened, Script, Steps, Target, script};

script! {
    /// Goes from scene to scene and stays.
    struct Hero {
        /// What it carries.
        sword: Target = Target::NONE,
        seen: Vec<String>,
        starts: u32,
    }
}
impl Script for Hero {
    fn start(&mut self, me: &mut Me) {
        self.starts += 1;
        if me.keep() {
            me.listen(|own: &mut Self, me, opened: &SceneOpened| {
                assert_eq!(me.scene(), opened.0);
                own.seen.push(opened.0.clone());
            });
        }
    }
}

script! {
    /// Opens the next scene when it was read.
    struct Exit {}
}
impl Script for Exit {
    fn start(&mut self, me: &mut Me) {
        me.steps(|it: Steps<Self>| async move {
            assert!(!it.load_scene("none.ascene").await);
            assert!(it.load_scene("cave.ascene").await);
            it.act(|_, me| me.open_scene("cave.ascene")).await;
        });
    }
}

#[derive(Component)]
struct Heavy;
#[derive(Resource, Default)]
struct WasRead(u32);

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ae-scenes-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A cave with a lamp in a niche, and two heavy things.
fn cave() -> SceneFile {
    let mut file = SceneFile::default();
    let niche = file.add("Niche", None, vec![Part::new("heavy"), Part::new(CAMERA)]);
    let lamp = file.add("Lamp", Some(niche), vec![Part::new(LIGHT)]);
    file.add("Stone", None, vec![Part::new("heavy")]);
    file.get_mut(niche).unwrap().place = Place::at([5.0, 0.0, 0.0]);
    file.get_mut(lamp).unwrap().place = Place::at([0.0, 2.0, 0.0]);
    file
}

fn app(folder: &Path, file: &SceneFile) -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    app.insert_resource(Saves::nowhere());
    app.init_resource::<WasRead>();
    app.add_script::<Hero>().add_script::<Exit>();
    app.run_ticks(0).unwrap();
    let heavy = PartKind::new("heavy", "Heavy", "Takes long to read.", &[], |_| Heavy);
    let heavy = heavy.read_ahead(|_, _, _| {
        let read =
            || -> ae_scene::Arrive { Box::new(|world| world.resource_mut::<WasRead>().0 += 1) };
        let read = Box::new(read);
        let key = "heavy".into();
        Some(Ahead { key, read })
    });
    (app.world_mut().resource_mut::<ae_scene::PartKinds>()).add(heavy);
    show(app.world_mut(), file, folder);
    app
}

fn names(app: &mut App) -> Vec<String> {
    let mut all = app.world_mut().query::<&Name>();
    let mut all: Vec<String> = all.iter(app.world()).map(ToString::to_string).collect();
    all.sort();
    all
}

#[test]
fn a_scene_is_read_ahead_and_the_hero_goes_there() {
    let folder = folder("ahead");
    cave().write(folder.join("cave.ascene")).unwrap();
    let mut file = SceneFile::default();
    let camp = file.add("Camp", None, vec![Part::new("Exit")]);
    let hero = file.add("Hero", Some(camp), vec![Part::new("Hero")]);
    // The same number as something else in the cave.
    let sword = file.add("Sword", Some(hero), vec![Part::new(LIGHT)]);
    let set = file.get_mut(hero).unwrap();
    set.parts[0] = Part::new("Hero").with("sword", ae_scene::Value::Object { object: sword });
    file.write(folder.join("camp.ascene")).unwrap();
    let mut app = app(&folder, &file);
    let entity = |app: &App, id| app.world().resource::<Shown>().entity(id).unwrap();
    let (hero, sword) = (entity(&app, hero), entity(&app, sword));
    for _ in 0..2000 {
        app.run_ticks(1).unwrap();
        if Me::of(app.world_mut(), hero).scene() == "cave.ascene" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    app.run_ticks(2).unwrap();
    assert_eq!(names(&mut app), ["Hero", "Lamp", "Niche", "Stone", "Sword"]);
    assert_eq!(app.world().resource::<WasRead>().0, 1, "once for both");
    let mut me = Me::of(app.world_mut(), hero);
    let target = me.script::<Hero>().unwrap().sword;
    assert_eq!(me.target(target), Some(sword), "its own one");
    assert_eq!(me.scene_loaded("cave.ascene"), None);

    // Back where another hero begins.
    me.open_scene("camp.ascene");
    app.run_ticks(3).unwrap();
    assert_eq!(names(&mut app), ["Camp", "Hero", "Sword"]);
    let mut me = Me::of(app.world_mut(), hero);
    let own = me.script::<Hero>().unwrap();
    assert_eq!(
        (own.starts, &own.seen[..]),
        (1, &["cave.ascene".to_owned(), "camp.ascene".to_owned()][..])
    );
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_scene_is_added_and_taken_away() {
    let folder = folder("added");
    cave().write(folder.join("cave.ascene")).unwrap();
    let mut file = SceneFile::default();
    let camp = file.add("Camp", None, vec![]);
    let mut app = app(&folder, &file);
    let camp = app.world().resource::<Shown>().entity(camp).unwrap();
    let mut me = Me::of(app.world_mut(), camp);
    assert_eq!(me.add_scene("none.ascene", Vec3::ZERO), None);
    let first = me
        .add_scene("cave.ascene", Vec3::new(1000.0, 0.0, 0.0))
        .unwrap();
    me.add_scene("cave.ascene", Vec3::new(-1000.0, 0.0, 0.0))
        .unwrap();
    app.run_ticks(1).unwrap();
    let world = app.world_mut();
    let mut lamps = world.query_filtered::<Entity, With<PointLight>>();
    let lamps: Vec<Entity> = lamps.iter(world).collect();
    let mut at: Vec<Vec3> = lamps.iter().map(|e| Me::of(world, *e).position()).collect();
    at.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(
        at,
        [Vec3::new(-995.0, 2.0, 0.0), Vec3::new(1005.0, 2.0, 0.0)]
    );
    assert_eq!(
        world.query::<&Camera>().iter(world).count(),
        0,
        "it has its own"
    );
    // What is inside goes along there too.
    let niche = Me::of(world, lamps[0]).parent().unwrap();
    world.get_mut::<Transform>(niche).unwrap().translation.y = 7.0;
    app.run_ticks(1).unwrap();
    assert_eq!(Me::of(app.world_mut(), lamps[0]).position().y, 9.0);

    Me::of(app.world_mut(), first).destroy();
    app.run_ticks(1).unwrap();
    assert_eq!(
        names(&mut app),
        ["Camp", "Lamp", "Niche", "Stone", "cave.ascene"]
    );
    Me::of(app.world_mut(), camp).restart_scene();
    app.run_ticks(1).unwrap();
    assert_eq!(names(&mut app), ["Camp"]);
    std::fs::remove_dir_all(folder).unwrap();
}
