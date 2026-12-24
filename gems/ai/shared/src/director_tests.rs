//! How a director leads a game.

use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::SceneFileGem;

use crate::*;

script! {
    /// Lets the app have scripts.
    struct Nothing {}
}
impl Script for Nothing {}

fn app() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<Nothing>();
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    app
}

fn block(app: &mut App, size: [f32; 3], place: [f32; 3]) {
    let form = Collider::new(Shape::Box(size.into()));
    app.world_mut().spawn((form, Transform::at(place.into())));
}

fn director(app: &mut App) -> Entity {
    let mut director = Director::new("Monsters");
    (director.most, director.rise, director.rest) = (10, 10.0, 5.0);
    app.world_mut().spawn(director).id()
}

fn seconds(app: &mut App, seconds: f32) {
    app.run_ticks((seconds * 60.0) as u64).unwrap();
}

#[test]
fn tension_rises_and_a_rest_follows() {
    let mut app = app();
    let director = director(&mut app);
    let player = app.world_mut().spawn(Stress::default()).id();
    let now = |app: &App| app.world().get::<Director>(director).unwrap().clone();
    let press = |app: &mut App, by: f32| {
        let mut stress = app.world_mut().get_mut::<Stress>(player).unwrap();
        stress.add(by);
    };
    seconds(&mut app, 0.1);
    assert_eq!((now(&app).phase(), now(&app).room()), (Phase::Rise, 3));
    seconds(&mut app, 5.0);
    assert!((6..=7).contains(&now(&app).room()), "{}", now(&app).room());
    // Those that are there count.
    for _ in 0..4 {
        app.world_mut().spawn(Side::new("Monsters"));
    }
    seconds(&mut app, 5.0);
    assert_eq!((now(&app).wanted(), now(&app).room()), (10, 6));
    press(&mut app, 0.9);
    seconds(&mut app, 0.1);
    assert_eq!((now(&app).phase(), now(&app).room()), (Phase::Peak, 0));
    seconds(&mut app, 4.0);
    assert_eq!(now(&app).phase(), Phase::Rest);
    // It waits until they feel better, however long that takes.
    seconds(&mut app, 4.0);
    assert_eq!(now(&app).phase(), Phase::Rest);
    seconds(&mut app, 6.0);
    assert_eq!(now(&app).phase(), Phase::Rise);
    assert_eq!(now(&app).skill(), 1.0);
    // Too much at once makes it easier, and no trouble at all makes it harder.
    press(&mut app, 1.0);
    seconds(&mut app, 0.1);
    assert!(now(&app).skill() < 0.9);
    seconds(&mut app, 60.0);
    assert!(now(&app).skill() > 1.2, "{}", now(&app).skill());
}

#[test]
fn whoever_is_hunted_is_under_stress() {
    let mut app = app();
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    let at = |x: f32, z: f32| Transform::at(Vec3::new(x, 0.92, z));
    let player = (
        Character::default(),
        Side::new("Players"),
        Stress::default(),
    );
    let player = app.world_mut().spawn((player, at(0.0, 0.0))).id();
    let stress = |app: &App| app.world().get::<Stress>(player).unwrap().level();
    seconds(&mut app, 2.0);
    assert_eq!(stress(&app), 0.0);
    let hunter = |x: f32| (Side::new("Monsters"), Senses::default(), at(x, 6.0));
    let all: Vec<_> = [-1.0, 0.0, 1.0]
        .map(|x| app.world_mut().spawn(hunter(x)).id())
        .into();
    seconds(&mut app, 4.0);
    let high = stress(&app);
    assert!((0.2..0.8).contains(&high), "{high}");
    for one in all {
        app.world_mut().despawn(one);
    }
    seconds(&mut app, 10.0);
    assert!(stress(&app) < high - 0.3);
}

#[test]
fn a_hidden_place_is_behind_something() {
    let mut app = app();
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    let player = (Character::default(), Stress::default());
    let place = Transform::at(Vec3::new(0.0, 0.92, 0.0));
    app.world_mut().spawn((player, place));
    let lair = app.world_mut().spawn(Transform::default()).id();
    let find = |app: &mut App| Me::of(app.world_mut(), lair).hidden_place(6.0, 18.0);
    for _ in 0..60 {
        assert_eq!(find(&mut app), None, "nothing hides anybody");
        app.run_ticks(1).unwrap();
    }
    block(&mut app, [10.0, 3.0, 0.5], [0.0, 1.5, -7.0]);
    seconds(&mut app, 1.0);
    let mut all = Vec::new();
    for _ in 0..60 {
        all.extend(find(&mut app));
        app.run_ticks(1).unwrap();
    }
    assert!(all.len() > 40, "{}", all.len());
    let all: Vec<Vec3> = all.iter().map(|p| *p - Position::default()).collect();
    assert!(
        all.iter().all(|p| p.z < -7.2 && p.x.abs() < 15.0),
        "{all:?}"
    );
    let spread = all.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    assert!(spread > 1.0, "always the same place");
}
