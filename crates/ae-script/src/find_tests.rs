//! Finding others, and doing something with them.

use std::path::Path;

use ae_app::App;
use ae_ecs::prelude::*;
use ae_look::PointLight;
use ae_scene::{Part, Place, SceneFile, SceneFileGem, Shown, TAGS, Value, show};
use ae_world::glam::Vec3;

use crate::{AddScript, Me, One, Saves, Script, script};

script! {
    /// Can be hurt.
    struct Life {
        points: f32 = 10.0,
        starts: u32,
    }
}
impl Life {
    fn hurt(&mut self, me: &mut Me, by: f32) -> f32 {
        self.points -= by;
        if self.points <= 0.0 {
            me.destroy();
        }
        self.points
    }
}
impl Script for Life {
    fn start(&mut self, _: &mut Me) {
        self.starts += 1;
    }
}

script! {
    /// Hurts whom it hits.
    struct Hits {
        left: Vec<Option<f32>>,
        near: Option<Entity>,
    }
}
impl Script for Hits {
    fn fixed_update(&mut self, me: &mut Me) {
        let Some(shield) = me.nearest_tagged("shield", 100.0) else {
            return;
        };
        let whom = me.other(shield).bearer::<Life>().unwrap();
        let left = me.other(whom).ask(|life: &mut Life, me| life.hurt(me, 6.0));
        assert!(me.other(whom).is_there(), "not in the middle of this");
        self.left.push(left);
        assert_eq!(me.ask(|_: &mut Self, _| ()), None, "it is busy");
    }
    fn crowd_update(&mut self, me: &mut One) {
        self.near = me.nearest_tagged("enemy", 100.0);
        assert!(self.near.is_none_or(|e| me.has_tag(e, "enemy")));
    }
}

fn tags(words: &[&str]) -> Part {
    let list = words.iter().map(|w| Value::Text((*w).into())).collect();
    Part::new(TAGS).with("tags", Value::List { list })
}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    app.insert_resource(Saves::nowhere());
    app.add_script::<Life>().add_script::<Hits>();
    app.run_ticks(0).unwrap();
    app
}

#[test]
fn others_are_found_by_words_and_scripts() {
    let mut app = app();
    let mut file = SceneFile::default();
    let hero = file.add("Hero", None, vec![Part::new("Hits"), tags(&["enemy"])]);
    let knight = file.add(
        "Knight",
        None,
        vec![Part::new("Life"), tags(&["enemy", ""])],
    );
    let shield = file.add("Shield", Some(knight), vec![tags(&["shield", "enemy"])]);
    let far = file.add(
        "Far",
        None,
        vec![Part::new("Life"), tags(&["enemy", "enemy"])],
    );
    file.get_mut(knight).unwrap().place = Place::at([5.0, 0.0, 0.0]);
    file.get_mut(far).unwrap().place = Place::at([3000.0, 0.0, 0.0]);
    show(app.world_mut(), &file, Path::new(""));
    let entity = |app: &App, id| app.world().resource::<Shown>().entity(id).unwrap();
    let [hero, knight, shield, far] = [hero, knight, shield, far].map(|id| entity(&app, id));
    let mut me = Me::of(app.world_mut(), hero);
    assert_eq!(me.tagged("enemy"), [hero, knight, shield, far]);
    assert!(me.tagged("").is_empty() && me.tagged("other").is_empty());
    assert_eq!(me.all_near::<Life>(1e4), [knight, far]);
    assert_eq!(me.all_near::<Life>(10.0), [knight]);
    assert_eq!(me.other(knight).all_inside::<Life>(), [knight]);
    let mut other = me.other(far);
    other.remove_tag("enemy");
    other.add_tag("friend");
    assert!(other.has_tag("friend") && !other.has_tag("enemy"));
    assert_eq!(me.tagged("friend"), [far]);

    app.run_ticks(3).unwrap();
    let mut me = Me::of(app.world_mut(), hero);
    // Two hits, and then the knight is gone with its shield and all words.
    let hits = me.script::<Hits>().unwrap();
    assert_eq!(hits.left, [Some(4.0), Some(-2.0)]);
    assert_eq!(hits.near, None);
    assert_eq!(me.tagged("enemy"), [hero]);
}

#[test]
fn a_script_makes_objects_from_nothing() {
    let mut app = app();
    let mut file = SceneFile::default();
    file.add("Hero", None, vec![]);
    show(app.world_mut(), &file, Path::new(""));
    let any = app.world_mut().spawn_empty().id();
    let mut me = Me::of(app.world_mut(), any);
    let new = me.create("New", Vec3::new(1500.0, 1.0, 0.0));
    let mut other = me.other(new);
    assert!(other.add::<Life>() && !other.add::<Life>());
    other.script::<Life>().unwrap().points = 3.0;
    assert!(other.add_part("light") && other.set("light", "strength", 7.0));
    assert_eq!((other.name(), other.position().x), ("New", 1500.0));
    app.run_ticks(2).unwrap();
    let mut other = Me::of(app.world_mut(), new);
    let life = other.script::<Life>().unwrap();
    assert_eq!((life.points, life.starts), (3.0, 1));
    assert_eq!(other.get::<PointLight>().unwrap().strength, 7.0);
    // It goes with the scene.
    ae_scene::open(app.world_mut(), &file);
    assert!(app.world().get_entity(new).is_err());
}
