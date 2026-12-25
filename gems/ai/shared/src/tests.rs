//! Watchmen in a small world.

use ae_gem_navigation::NavigationGem;
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

use crate::*;

fn bare() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app
}

fn app() -> App {
    let mut app = bare();
    app.run_ticks(0).unwrap();
    app
}

fn block(app: &mut App, size: Vec3, place: Vec3) -> Entity {
    let form = Collider::new(Shape::Box(size));
    app.world_mut().spawn((form, Transform::at(place))).id()
}

/// Looks to -Z.
fn watchman(app: &mut App, place: Vec3) -> Entity {
    let one = (Character::default(), Side::new("Guards"), Senses::default());
    app.world_mut().spawn((one, Transform::at(place))).id()
}

fn thief(app: &mut App, place: Vec3) -> Entity {
    let one = (Character::default(), Side::new("Thieves"));
    app.world_mut().spawn((one, Transform::at(place))).id()
}

fn known(app: &App, own: Entity, who: Entity) -> Option<Known> {
    app.world().get::<Memory>(own).unwrap().of(who).copied()
}

fn put(app: &mut App, who: Entity, place: Vec3) {
    app.world_mut()
        .get_mut::<Transform>(who)
        .unwrap()
        .translation = place;
}

#[test]
fn one_sees_what_is_ahead_and_not_behind_walls() {
    let mut app = app();
    block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
    block(
        &mut app,
        Vec3::new(4.0, 3.0, 0.5),
        Vec3::new(6.0, 1.5, -6.0),
    );
    // Low enough to look over.
    block(
        &mut app,
        Vec3::new(4.0, 1.4, 0.5),
        Vec3::new(-6.0, 0.7, -6.0),
    );
    let own = watchman(&mut app, Vec3::Y);
    let friend = watchman(&mut app, Vec3::new(0.0, 1.0, -3.0));
    let ahead = thief(&mut app, Vec3::new(0.0, 1.0, -8.0));
    let behind = thief(&mut app, Vec3::new(0.0, 1.0, 8.0));
    let near = thief(&mut app, Vec3::new(0.0, 1.0, 1.3));
    let hidden = thief(&mut app, Vec3::new(8.0, 1.0, -8.0));
    let head = thief(&mut app, Vec3::new(-8.0, 1.0, -8.0));
    let far = thief(&mut app, Vec3::new(0.0, 1.0, -30.0));
    app.run_ticks(12).unwrap();
    let first = known(&app, own, ahead).unwrap();
    assert!(first.is_seen && !first.is_sure(), "{first:?}");
    app.run_ticks(60).unwrap();
    for who in [ahead, near, head] {
        let known = known(&app, own, who).unwrap();
        assert!(known.is_seen && known.is_sure(), "{known:?}");
    }
    for who in [friend, behind, hidden, far] {
        assert_eq!(known(&app, own, who), None);
    }
    // Then it steps behind the wall.
    put(&mut app, ahead, Vec3::new(6.0, 1.0, -8.0));
    app.run_ticks(60).unwrap();
    let last = known(&app, own, ahead).unwrap();
    assert!(
        !last.is_seen && last.is_sure() && last.age > 0.8,
        "{last:?}"
    );
    app.run_ticks(60 * 10).unwrap();
    assert_eq!(known(&app, own, ahead), None);
    // Whoever is gone is not remembered at all.
    app.world_mut().despawn(near);
    app.run_ticks(7).unwrap();
    assert_eq!(known(&app, own, near), None);
}

#[test]
fn a_noise_is_heard_through_walls_only_from_near() {
    let mut app = app();
    block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
    block(
        &mut app,
        Vec3::new(20.0, 3.0, 0.5),
        Vec3::new(0.0, 1.5, 3.0),
    );
    let own = watchman(&mut app, Vec3::Y);
    let stone = app.world_mut().spawn(Transform::default()).id();
    // Physics knows the wall after the first tick.
    app.run_ticks(1).unwrap();
    let noise = |app: &mut App, z: f32| {
        let place = Position::default() + Vec3::new(0.0, 1.0, z);
        let noise = Noise {
            who: stone,
            place,
            reach: 12.0,
        };
        app.world_mut().resource_mut::<Noises>().0.push(noise);
        app.run_ticks(2).unwrap();
        let known = known(app, own, stone);
        app.world_mut()
            .get_mut::<Memory>(own)
            .unwrap()
            .forget(stone);
        known
    };
    assert_eq!(noise(&mut app, 9.0), None);
    let heard = noise(&mut app, 5.0).unwrap();
    assert!(!heard.is_sure() && heard.how == How::Heard && !heard.is_seen);
    assert!(noise(&mut app, -9.0).is_some());
    assert_eq!(noise(&mut app, -13.0), None);
}

#[test]
fn who_sneaks_is_seen_later_and_speed_is_known() {
    let mut app = app();
    block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
    let own = watchman(&mut app, Vec3::Y);
    let sneaks = thief(&mut app, Vec3::new(0.0, 1.0, -8.0));
    app.world_mut().get_mut::<Side>(sneaks).unwrap().visible = 0.3;
    app.run_ticks(120).unwrap();
    assert_eq!(known(&app, own, sneaks), None);
    for i in 0..120_u8 {
        put(&mut app, sneaks, Vec3::new(f32::from(i) / 60.0, 1.0, -4.0));
        app.run_ticks(1).unwrap();
    }
    let known = known(&app, own, sneaks).unwrap();
    assert!((known.speed - Vec3::X).length() < 0.1, "{known:?}");
}

#[derive(Resource, Default)]
struct Told(Vec<String>);

script! {
    /// Writes down whom it notices.
    struct Writes {}
}
impl Script for Writes {
    fn start(&mut self, me: &mut Me<'_>) {
        me.listen(|_: &mut Self, me, noticed: &Noticed| {
            assert!(me.sees(noticed.0));
            me.world().resource_mut::<Told>().0.push("noticed".into());
        });
        me.listen(|_: &mut Self, me, _: &Forgotten| {
            assert!(me.foe().is_none());
            me.world().resource_mut::<Told>().0.push("forgotten".into());
        });
    }
}

#[test]
fn scripts_are_told_in_scenes() {
    use astra_engine::scene::{Part, Place, SHAPE, SceneFile, SceneFileGem, Shown, Value, show};
    let mut app = bare();
    app.add_gem(SceneFileGem::default())
        .add_script::<Writes>()
        .init_resource::<Told>();
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let text = |t: &str| Value::Text(t.into());
    let side = |t: &str| Part::new(SIDE).with("name", text(t));
    let parts = vec![Part::new(SENSES), side("Guards"), Part::new("Writes")];
    scene.add("Guard", None, parts);
    let thief = scene.add("Thief", None, vec![Part::new(SHAPE), side("Thieves")]);
    scene.get_mut(thief).unwrap().place = Place::at([0.0, 0.0, -5.0]);
    show(app.world_mut(), &scene, std::path::Path::new(""));
    app.run_ticks(90).unwrap();
    let told = |app: &App| app.world().resource::<Told>().0.join(" ");
    assert_eq!(told(&app), "noticed");
    let thief = app.world().resource::<Shown>().entity(thief).unwrap();
    app.world_mut().despawn(thief);
    app.run_ticks(10).unwrap();
    assert_eq!(told(&app), "noticed forgotten");
}

#[test]
fn it_goes_for_whoever_made_it_angry() {
    let mut app = app();
    block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
    let own = watchman(&mut app, Vec3::Y);
    let near = thief(&mut app, Vec3::new(1.0, 1.0, -5.0));
    let far = thief(&mut app, Vec3::new(-1.0, 1.0, -10.0));
    app.run_ticks(90).unwrap();
    let foe = |app: &mut App| Me::of(app.world_mut(), own).foe().map(|foe| foe.who);
    assert_eq!(foe(&mut app), Some(near));
    Me::of(app.world_mut(), own).provoke(far, 3.0);
    assert_eq!(foe(&mut app), Some(far));
    app.run_ticks(600).unwrap();
    let anger = Me::of(app.world_mut(), own).anger_at(far);
    assert!((anger - 1.5).abs() < 0.05, "{anger}");
    app.run_ticks(600).unwrap();
    assert_eq!(foe(&mut app), Some(near));
}

#[test]
fn sides_can_live_in_peace() {
    let mut app = app();
    block(&mut app, Vec3::new(80.0, 1.0, 80.0), Vec3::Y * -0.5);
    let peace = ("Thieves".into(), "Guards".into(), Relation::Peace);
    let rules = app.world_mut().spawn(Relations(vec![peace])).id();
    let own = watchman(&mut app, Vec3::Y);
    let one = thief(&mut app, Vec3::new(1.0, 1.0, -5.0));
    let two = thief(&mut app, Vec3::new(-1.0, 1.0, -5.0));
    app.run_ticks(90).unwrap();
    assert_eq!(app.world().get::<Memory>(own).unwrap().all(), []);
    // Only against the one that did something, until it is forgiven.
    Me::of(app.world_mut(), own).provoke(two, 1.0);
    app.run_ticks(60).unwrap();
    assert!(known(&app, own, two).unwrap().is_sure());
    assert_eq!(known(&app, own, one), None);
    Me::of(app.world_mut(), own).provoke(two, -1.0);
    app.run_ticks(10).unwrap();
    assert_eq!(known(&app, own, two), None);
    // War begins, and then they are friends.
    Me::of(app.world_mut(), own).set_relation("Guards", "Thieves", Relation::Enemies);
    app.run_ticks(60).unwrap();
    assert_eq!(app.world().get::<Memory>(own).unwrap().all().len(), 2);
    Me::of(app.world_mut(), own).set_relation("Guards", "Thieves", Relation::Friends);
    Me::of(app.world_mut(), own).provoke(two, 9.0);
    app.run_ticks(10).unwrap();
    assert_eq!(app.world().get::<Memory>(own).unwrap().all(), []);
    // Without the rules, everything is as it was at first.
    app.world_mut().despawn(rules);
    app.run_ticks(60).unwrap();
    assert_eq!(app.world().get::<Memory>(own).unwrap().all().len(), 2);
}
