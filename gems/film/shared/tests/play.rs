//! Films move objects of a scene.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ae_gem_animation::{ANIMATION, AnimationGem, Animator, How, Key, Keyed};
use ae_gem_film::*;
use astra_engine::look::Hidden;
use astra_engine::prelude::*;
use astra_engine::scene::{self, LIGHT, ObjectId, Part, Place, SHAPE, SceneFile, SceneFileGem};
use astra_engine::script::Waits;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/ae-editor/examples/project")
}

fn key<T: Keyed>(at: f32, to: T) -> Key<T> {
    Key {
        at,
        to,
        how: How::Even,
    }
}

script! {
    /// Remembers what it hears, and goes up.
    struct Hears {
        heard: Vec<String>,
    }
}

impl Script for Hears {
    fn start(&mut self, me: &mut Me) {
        me.listen(|s: &mut Self, _: &mut Me, cue: &Cue| s.heard.push(cue.name.clone()));
        me.listen(|s: &mut Self, _: &mut Me, _: &FilmEnded| s.heard.push("end".into()));
    }
    fn fixed_update(&mut self, me: &mut Me) {
        me.walk(Vec3::Y * 0.01);
        if self.heard.len() == 4 {
            me.set_scale(Vec3::splat(4.0));
        }
    }
}

struct Stage {
    app: App,
    ids: [ObjectId; 3],
}

impl Stage {
    fn new() -> Self {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(AnimationGem)
            .add_gem(FilmGem)
            .add_script::<Hears>()
            .set_tick_rate(TickRate::new(60).unwrap());
        let mut scene = SceneFile::default();
        let person = Part::new(SHAPE)
            .with("form", "Model".into())
            .with("model", "models/mannequin.glb".into());
        let person = scene.add("Guard", None, vec![person, Part::new(ANIMATION)]);
        let lamp = scene.add("Lamp", None, vec![Part::new(LIGHT), Part::new("Hears")]);
        scene.get_mut(lamp).unwrap().place = Place::at([5.0, 0.0, 0.0]);
        let ear = scene.add("Ear", None, vec![Part::new("Hears")]);
        app.run_ticks(0).unwrap();
        scene::show(app.world_mut(), &scene, &folder());
        app.run_ticks(1).unwrap();
        let ids = [person, lamp, ear];
        Self { app, ids }
    }

    fn entity(&self, i: usize) -> Entity {
        let shown = self.app.world().resource::<scene::Shown>();
        shown.entity(self.ids[i]).unwrap()
    }

    fn play(&mut self, reel: Reel) {
        let ear = self.entity(2);
        let film = Film::new(Arc::new(reel));
        self.app.world_mut().entity_mut(ear).insert(film);
    }

    fn film(&mut self) -> Option<Mut<'_, Film>> {
        let ear = self.entity(2);
        self.app.world_mut().get_mut::<Film>(ear)
    }

    fn at(&self, i: usize) -> Vec3 {
        let entity = self.entity(i);
        self.app
            .world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
    }

    fn does(&self) -> (String, f32) {
        let world = self.app.world();
        let animator = world.get::<Animator>(self.entity(0)).unwrap();
        let now = ae_gem_animation::seconds(world.resource::<TickTime>());
        let motion = &animator.motions().all[animator.motion()];
        (
            motion.name.clone(),
            animator.part(now) as f32 * motion.length,
        )
    }
}

fn reel(stage: &Stage) -> Reel {
    let mark = |at: f32, name: &str| Mark {
        at,
        name: name.into(),
    };
    let set = |part: &str, key: &str, keys: Vec<(f32, scene::Value)>| Setting {
        part: part.into(),
        key: key.into(),
        keys: keys
            .into_iter()
            .map(|(at, to)| Set {
                at,
                to,
                how: How::Even,
            })
            .collect(),
    };
    Reel {
        seconds: 2.0,
        goes_back: true,
        actors: vec![
            Actor {
                who: Who::new(stage.ids[0], "Guard"),
                place: vec![key(0.0, Vec3::ZERO), key(2.0, Vec3::X * 4.0)],
                takes: vec![Take {
                    at: 0.5,
                    long: 1.0,
                    motion: "Dance_Loop".into(),
                    repeats: true,
                    ..Take::default()
                }],
                ..Actor::default()
            },
            Actor {
                // Another number, as in a scene that was made again.
                who: Who::new(ObjectId(77), "Lamp"),
                waits: true,
                settings: vec![
                    set(
                        LIGHT,
                        "strength",
                        vec![(0.0, 2.0.into()), (2.0, 6.0.into())],
                    ),
                    set(
                        SEEN.0,
                        SEEN.1,
                        vec![(0.0, true.into()), (1.0, false.into())],
                    ),
                ],
                ..Actor::default()
            },
        ],
        marks: vec![mark(0.0, "begin"), mark(1.0, "middle"), mark(2.0, "last")],
        ..Reel::default()
    }
}

#[test]
fn a_film_moves_everybody_and_puts_them_back() {
    let mut stage = Stage::new();
    let lamp = stage.entity(1);
    let strength = |stage: &Stage| {
        let light = stage.app.world().get::<PointLight>(lamp);
        light.unwrap().strength
    };
    let (own, high) = (strength(&stage), stage.at(1).y);
    stage.play(reel(&stage));
    // The first tick shows its beginning, and 61 more go on for a little more than a second.
    stage.app.run_ticks(62).unwrap();
    assert!((stage.at(0).x - 2.033).abs() < 0.01, "{}", stage.at(0));
    assert!((strength(&stage) - 4.033).abs() < 0.05);
    let world = stage.app.world();
    assert!(world.get::<Hidden>(lamp).is_some() && world.get::<Waits>(lamp).is_some());
    // Its script goes up in every tick, but it waits. The one tick was before that.
    assert!((stage.at(1).y - high).abs() < 0.015);
    let (motion, seconds) = stage.does();
    assert_eq!(motion, "Dance_Loop");
    assert!((seconds - 0.517).abs() < 0.02, "{seconds}");
    stage.app.run_ticks(30).unwrap();
    assert_ne!(stage.does().0, "Dance_Loop");
    stage.app.run_ticks(31).unwrap();
    assert!(stage.film().is_none());
    assert!(stage.at(0).length() < 1e-6);
    assert_eq!(strength(&stage), own);
    let world = stage.app.world();
    assert!(world.get::<Hidden>(lamp).is_none() && world.get::<Waits>(lamp).is_none());
    // Three marks and the end were heard once.
    stage.app.run_ticks(2).unwrap();
    let ear = stage.entity(2);
    let ear = stage.app.world().get::<Transform>(ear).unwrap();
    assert_eq!(ear.scale, Vec3::splat(4.0));
}

#[test]
fn any_moment_is_the_same_however_one_comes_there() {
    let mut there = Stage::new();
    there.play(reel(&there));
    there.app.run_ticks(73).unwrap();
    let mut back = Stage::new();
    back.play(reel(&back));
    back.app.run_ticks(100).unwrap();
    let mut film = back.film().unwrap();
    film.run(false);
    film.seek(1.2);
    back.app.run_ticks(5).unwrap();
    assert!(there.at(0).distance(back.at(0)) < 1e-4);
    let (a, b) = (there.does(), back.does());
    assert_eq!(a.0, b.0);
    assert!((a.1 - b.1).abs() < 0.005, "{a:?} {b:?}");
}

#[test]
fn skipping_tells_all_marks_and_a_change_goes_on() {
    let mut stage = Stage::new();
    stage.play(Reel {
        repeats: true,
        goes_back: false,
        ..reel(&stage)
    });
    stage.app.run_ticks(10).unwrap();
    // Without the guard, he is where he was.
    let mut less = reel(&stage);
    less.actors.remove(0);
    let time = stage.film().unwrap().time();
    stage.film().unwrap().change(Arc::new(less));
    stage.app.run_ticks(1).unwrap();
    assert!(stage.at(0).length() < 1e-6);
    assert!((stage.film().unwrap().time() - time).abs() < 1e-5);
    stage.film().unwrap().skip();
    stage.app.run_ticks(3).unwrap();
    assert!(stage.film().is_none());
    let ear = stage.entity(2);
    let ear = stage.app.world().get::<Transform>(ear).unwrap();
    assert_eq!(ear.scale, Vec3::splat(4.0));
}
