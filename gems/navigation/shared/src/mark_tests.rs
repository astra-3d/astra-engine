use ae_gem_physics::{Body, Character, Collider, Footing, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};

use crate::{
    Area, Going, Habits, HabitsOne, How, NavigationGem, Passage, Paths, Traveller, Travels, Trip,
    Wanted, Way,
};

fn app() -> App {
    let mut app = App::new();
    app.add_gem(PhysicsGem).add_gem(NavigationGem);
    app.set_tick_rate(TickRate::new(60).unwrap());
    app
}

/// Objects with a script. The rest is given to them before the first tick.
fn scripted<S: Script>(app: &mut App, count: usize) -> Vec<Entity> {
    app.add_gem(SceneFileGem::default()).add_script::<S>();
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Somebody", None, vec![Part::new(S::NAME)]))
        .collect();
    show(app.world_mut(), &scene, std::path::Path::new(""));
    let shown = app.world().resource::<Shown>();
    ids.iter().map(|id| shown.entity(*id).unwrap()).collect()
}

fn become_block(app: &mut App, entity: Entity, size: [f32; 3], place: [f32; 3]) {
    let form = Collider::new(Shape::Box(size.into()));
    let place = Transform::at(place.into());
    let mut entity = app.world_mut().entity_mut(entity);
    entity.insert((form, place, Body::by_rules()));
}

fn block(app: &mut App, size: [f32; 3], place: [f32; 3]) -> Entity {
    let form = Collider::new(Shape::Box(size.into()));
    let place = Transform::at(place.into());
    app.world_mut().spawn((form, place)).id()
}

fn at(x: f32, y: f32, z: f32) -> Position {
    Position::default() + Vec3::new(x, y, z)
}

fn walker(app: &mut App, feet: [f32; 3], trip: Trip) -> Entity {
    let place = Transform::at(Vec3::from(feet) + Vec3::Y * 0.92);
    let walker = (Character::default(), trip, place);
    app.world_mut().spawn(walker).id()
}

fn feet(app: &App, entity: Entity) -> Vec3 {
    app.world().get::<Transform>(entity).unwrap().translation - Vec3::Y * 0.9
}

fn going(app: &App, entity: Entity) -> Going {
    app.world().get::<Way>(entity).unwrap().going()
}

fn mark(app: &mut App, place: [f32; 3], mark: impl Bundle) -> Entity {
    let place = Transform::at(place.into());
    app.world_mut().spawn((mark, place)).id()
}

/// Two floors with a gap of 3 m, the second one at another height.
fn gap(app: &mut App, y: f32) {
    block(app, [20.0, 1.0, 20.0], [-11.5, -0.5, 0.0]);
    block(app, [20.0, 1.0, 20.0], [11.5, y - 0.5, 0.0]);
}

/// The way that it took, until it was there.
fn arrive(app: &mut App, all: &[Entity], seconds: u32) -> Vec<Vec3> {
    let mut way = Vec::new();
    for _ in 0..seconds * 60 {
        way.push(feet(app, all[0]));
        if all.iter().all(|e| going(app, *e) == Going::There) {
            return way;
        }
        app.run_ticks(1).unwrap();
    }
    let left: Vec<_> = all
        .iter()
        .filter(|e| going(app, **e) != Going::There)
        .map(|e| (going(app, *e), feet(app, *e), app.world().get::<Way>(*e)))
        .collect();
    panic!("{} are not there: {:#?}", left.len(), left.first());
}

#[test]
fn it_jumps_over_a_gap_and_back() {
    for y in [0.0, 0.8, -1.5] {
        let mut app = app();
        gap(&mut app, y);
        let to = at(8.0, y, 2.0);
        let one = walker(&mut app, [-8.0, 0.0, 0.0], Trip::to(to, 4.0));
        app.run_ticks(60).unwrap();
        assert_eq!(going(&app, one), Going::NoWay);
        mark(
            &mut app,
            [-2.0, 0.0, 0.0],
            Passage::new(How::Jump, Vec3::new(4.0, y, 0.0)),
        );
        // It looks again after a second.
        let way = arrive(&mut app, &[one], 9);
        assert!(way.iter().all(|p| p.y > y.min(0.0) - 0.1));
        let back = Trip::to(at(-8.0, 0.0, 0.0), 4.0);
        app.world_mut().entity_mut(one).insert(back);
        app.run_ticks(2).unwrap();
        arrive(&mut app, &[one], 9);
        assert!(feet(&app, one).y.abs() < 0.1);
    }
}

#[test]
fn it_drops_down_but_not_up() {
    let mut app = app();
    gap(&mut app, 0.0);
    block(&mut app, [6.0, 1.0, 20.0], [-5.0, -4.5, 0.0]);
    block(&mut app, [30.0, 1.0, 20.0], [0.0, -4.5, 30.0]);
    block(&mut app, [30.0, 1.0, 40.0], [0.0, -4.5, 10.0]);
    let drop = Passage::new(How::Drop, Vec3::new(1.5, -4.0, 0.0));
    mark(&mut app, [-1.8, 0.0, 0.0], drop);
    let down = walker(
        &mut app,
        [-8.0, 0.0, 0.0],
        Trip::to(at(0.0, -4.0, 3.0), 4.0),
    );
    let up = walker(
        &mut app,
        [0.0, -4.0, -3.0],
        Trip::to(at(-8.0, 0.0, 0.0), 4.0),
    );
    arrive(&mut app, &[down], 8);
    assert!((feet(&app, down).y + 4.0).abs() < 0.1);
    assert_eq!(going(&app, up), Going::NoWay);
}

/// A roof of 4 m with a ladder at its side.
fn roof(app: &mut App) -> Entity {
    block(app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    block(app, [10.0, 4.0, 10.0], [5.0, 2.0, 0.0]);
    let ladder = Passage::new(How::Climb, Vec3::new(1.2, 4.0, 0.0));
    mark(app, [-0.45, 0.0, 0.0], ladder)
}

#[test]
fn it_climbs_a_ladder_up_and_down() {
    let mut app = app();
    let ladder = roof(&mut app);
    let one = walker(&mut app, [-6.0, 0.0, 3.0], Trip::to(at(6.0, 4.0, 0.0), 4.0));
    let mut seen = false;
    for _ in 0..60 * 4 {
        app.run_ticks(1).unwrap();
        let way = app.world().get::<Way>(one).unwrap();
        seen |= way.crossing() == Some((How::Climb, ladder));
    }
    assert!(seen);
    arrive(&mut app, &[one], 8);
    assert!((feet(&app, one).y - 4.0).abs() < 0.1);
    let back = Trip::to(at(-6.0, 0.0, -3.0), 4.0);
    app.world_mut().entity_mut(one).insert(back);
    app.run_ticks(2).unwrap();
    let way = arrive(&mut app, &[one], 12);
    // It does not fall.
    let fastest = way.windows(2).map(|w| w[0].y - w[1].y).fold(0.0, f32::max);
    assert!(fastest < 0.06, "{fastest}");
}

#[test]
fn twenty_share_a_ladder_in_both_ways() {
    let mut app = app();
    roof(&mut app);
    let mut all = Vec::new();
    for i in 0..10_u8 {
        let i = f32::from(i);
        let up = Trip::to(at(7.0, 4.0, 0.0), 4.0);
        all.push(walker(&mut app, [-8.0, 0.0, i - 5.0], up));
        let down = Trip::to(at(-12.0, 0.0, 0.0), 4.0);
        all.push(walker(&mut app, [8.0, 4.0, i * 0.8 - 4.0], down));
    }
    arrive(&mut app, &all, 90);
}

#[test]
fn some_cannot_climb_and_a_closed_passage_is_not_taken() {
    let mut app = app();
    let ladder = roof(&mut app);
    let to = Trip::to(at(6.0, 4.0, 0.0), 4.0);
    let dog = walker(&mut app, [-6.0, 0.0, 3.0], to);
    let skills = Traveller {
        climbs: false,
        ..Traveller::default()
    };
    app.world_mut().entity_mut(dog).insert(skills);
    app.run_ticks(180).unwrap();
    assert_eq!(going(&app, dog), Going::NoWay);
    let mut passage = app.world_mut().get_mut::<Passage>(ladder).unwrap();
    passage.is_open = false;
    let cat = walker(&mut app, [-6.0, 0.0, -3.0], to);
    app.run_ticks(180).unwrap();
    assert_eq!(going(&app, cat), Going::NoWay);
    let mut passage = app.world_mut().get_mut::<Passage>(ladder).unwrap();
    passage.is_open = true;
    arrive(&mut app, &[cat], 10);
}

script! {
    /// Opens for whoever wants to get through.
    pub struct Gate {
        asked: u32,
    }
}

impl Script for Gate {
    fn start(&mut self, me: &mut Me) {
        me.listen(|gate: &mut Self, me, _: &Wanted| {
            gate.asked += 1;
            me.set_position(me.position().with_y(10.0));
        });
    }
}

script! {
    /// Goes where somebody waits.
    pub struct Elevator {
        to: f32,
    }
}

impl Script for Elevator {
    fn start(&mut self, me: &mut Me) {
        self.to = me.position().y;
        me.listen(|lift: &mut Self, _, wanted: &Wanted| {
            lift.to = (wanted.place - Position::default()).y - 0.1;
        });
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let place = me.position().with_y(self.to);
        let step = 2.0 * me.delta();
        me.move_towards(place, step);
    }
}

#[test]
fn a_door_opens_for_whoever_comes() {
    let mut app = app();
    let door = scripted::<Gate>(&mut app, 1)[0];
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    block(&mut app, [0.3, 3.0, 30.0], [0.0, 1.5, 16.0]);
    block(&mut app, [0.3, 3.0, 30.0], [0.0, 1.5, -16.0]);
    become_block(&mut app, door, [0.2, 2.5, 2.0], [0.0, 1.25, 0.0]);
    let passage = Passage {
        object: Some(door),
        ..Passage::new(How::Door, Vec3::X * 2.4)
    };
    mark(&mut app, [-1.2, 0.0, 0.0], passage);
    let one = walker(&mut app, [-6.0, 0.0, 4.0], Trip::to(at(6.0, 0.0, 4.0), 4.0));
    arrive(&mut app, &[one], 8);
    assert!(feet(&app, one).x > 5.0);
}

#[test]
fn a_lift_takes_several_up_and_others_down() {
    let mut app = app();
    let lift = scripted::<Elevator>(&mut app, 1)[0];
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    block(&mut app, [10.0, 0.4, 10.0], [8.1, 4.8, 0.0]);
    become_block(&mut app, lift, [3.0, 0.2, 3.0], [1.5, 0.1, 0.0]);
    let passage = Passage {
        object: Some(lift),
        ..Passage::new(How::Lift, Vec3::new(5.0, 5.0, 0.0))
    };
    mark(&mut app, [-0.8, 0.0, 0.0], passage);
    let mut all = Vec::new();
    for i in 0..3_u8 {
        let z = f32::from(i) * 1.5 - 1.5;
        let up = Trip::to(at(10.0, 5.0, 0.0), 3.0);
        all.push(walker(&mut app, [-6.0, 0.0, z], up));
        let down = Trip::to(at(-10.0, 0.0, 0.0), 3.0);
        all.push(walker(&mut app, [10.0, 5.0, z], down));
    }
    arrive(&mut app, &all, 60);
    for (i, one) in all.iter().enumerate() {
        let y = if i % 2 == 0 { 5.0 } else { 0.0 };
        assert!((feet(&app, *one).y - y).abs() < 0.2, "{i}");
    }
}

#[test]
fn it_goes_around_mud_but_not_too_far() {
    // The mud is 12 m wide, and the way around it is longer than the one through it.
    for (cost, is_careful, goes_in) in [(5.0, true, false), (1.1, true, true), (5.0, false, true)] {
        let mut app = app();
        block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
        let mud = Area::slow(Vec3::new(6.0, 2.0, 12.0), cost);
        mark(&mut app, [0.0, 0.0, 0.0], mud);
        let one = walker(&mut app, [-7.0, 0.0, 0.0], Trip::to(at(7.0, 0.0, 0.0), 4.0));
        let skills = Traveller {
            is_careful,
            ..Traveller::default()
        };
        app.world_mut().entity_mut(one).insert(skills);
        let way = arrive(&mut app, &[one], 10);
        let is_in = |p: &Vec3| p.x.abs() < 2.7 && p.z.abs() < 5.7;
        assert_eq!(way.iter().any(is_in), goes_in, "{cost} {is_careful}");
    }
}

#[test]
fn nobody_goes_into_a_closed_area_and_whoever_is_in_it_leaves() {
    let mut app = app();
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    let fire = mark(
        &mut app,
        [0.0, 0.0, 0.0],
        Area::closed(Vec3::new(8.0, 2.0, 60.0)),
    );
    let out = walker(&mut app, [-9.0, 0.0, 0.0], Trip::to(at(9.0, 0.0, 0.0), 4.0));
    let inside = walker(&mut app, [1.0, 0.0, 5.0], Trip::to(at(12.0, 0.0, 5.0), 4.0));
    arrive(&mut app, &[inside], 8);
    assert_eq!(going(&app, out), Going::NoWay);
    app.world_mut().entity_mut(fire).despawn();
    arrive(&mut app, &[out], 8);
}

script! {
    /// Walks its rounds.
    pub struct Guard {
        rounds: Vec<Vec3>,
    }
}

impl Script for Guard {
    fn fixed_update(&mut self, me: &mut Me) {
        let rounds = self.rounds.clone();
        me.patrol(&rounds, 5.0, 0.2);
    }
}

#[test]
fn a_patrol_begins_near_and_goes_round() {
    let mut app = app();
    let one = scripted::<Guard>(&mut app, 1)[0];
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    let place = Transform::at(Vec3::new(9.0, 0.95, 1.0));
    let mut guard = app.world_mut().entity_mut(one);
    guard.insert((Character::default(), place));
    let rounds = [[-8.0, 0.0], [8.0, 0.0], [0.0, 8.0]].map(|[x, z]| Vec3::new(x, 0.0, z));
    let mut me = Me::of(app.world_mut(), one);
    me.script::<Guard>().unwrap().rounds = rounds.to_vec();
    let mut seen = Vec::new();
    for _ in 0..60 * 14 {
        app.run_ticks(1).unwrap();
        let near = rounds
            .iter()
            .position(|r| r.distance(feet(&app, one)) < 0.5);
        if let Some(i) = near.filter(|i| seen.last() != Some(i)) {
            seen.push(i);
        }
    }
    assert_eq!(seen[..5], [1, 2, 0, 1, 2]);
}

script! {
    /// One of a crowd that runs from somebody, or stays at a distance.
    pub struct Shy {
        from: Option<Entity>,
        shoots: bool,
        home: Option<Vec3>,
    }
}

impl Script for Shy {
    fn crowd_update(&mut self, me: &mut One) {
        if let Some(home) = self.home {
            me.wander(home, 6.0, 3.0);
        } else if let Some(from) = self.from {
            if self.shoots {
                me.keep_distance(from, 6.0, 10.0, 5.0);
            } else {
                me.flee(from, 14.0, 5.0);
            }
        }
    }
}

fn shy(app: &mut App, one: Entity, feet: [f32; 2], set: impl FnOnce(&mut Shy)) {
    let place = Transform::at(Vec3::new(feet[0], 0.95, feet[1]));
    let mut entity = app.world_mut().entity_mut(one);
    entity.insert((Character::default(), place));
    let mut me = Me::of(app.world_mut(), one);
    set(me.script::<Shy>().unwrap());
}

#[test]
fn it_flees_out_of_a_room_and_keeps_its_distance() {
    let mut app = app();
    let all = scripted::<Shy>(&mut app, 3);
    block(&mut app, [80.0, 1.0, 80.0], [0.0, -0.5, 0.0]);
    // A room that is open to the side of the other one. In its corners it would be caught.
    block(&mut app, [0.4, 3.0, 8.0], [-6.0, 1.5, 0.0]);
    block(&mut app, [6.0, 3.0, 0.4], [-3.0, 1.5, 4.0]);
    block(&mut app, [6.0, 3.0, 0.4], [-3.0, 1.5, -4.0]);
    let hunter = Transform::at(Vec3::new(1.5, 0.95, 2.8));
    let hunter = app.world_mut().spawn((Character::default(), hunter)).id();
    for (one, feet) in all.iter().zip([[-1.0, -2.0], [3.0, 4.0], [25.0, 5.0]]) {
        shy(&mut app, *one, feet, |shy| {
            shy.from = Some(hunter);
            shy.shoots = *one != all[0];
        });
    }
    let [runs, near, far] = all[..] else { panic!() };
    app.run_ticks(60 * 8).unwrap();
    let way = |app: &App, one| feet(app, one).distance(feet(app, hunter));
    assert!(way(&app, runs) > 13.5, "{}", feet(&app, runs));
    for one in [near, far] {
        let now = way(&app, one);
        assert!((5.8..10.2).contains(&now), "{now}");
        let speed = app.world().get::<Footing>(one).unwrap().speed();
        assert!(speed.length() < 0.1, "{speed}");
    }
}

#[test]
fn it_wanders_near_its_home() {
    let mut app = app();
    let one = scripted::<Shy>(&mut app, 1)[0];
    block(&mut app, [80.0, 1.0, 80.0], [0.0, -0.5, 0.0]);
    let home = Some(Vec3::new(5.0, 0.0, 5.0));
    shy(&mut app, one, [5.0, 5.0], |shy| shy.home = home);
    let (mut furthest, mut walked) = (0.0_f32, 0.0);
    let mut last = feet(&app, one);
    for _ in 0..60 * 20 {
        app.run_ticks(1).unwrap();
        let now = feet(&app, one);
        walked += now.distance(last);
        furthest = furthest.max((now - Vec3::new(5.0, 0.0, 5.0)).with_y(0.0).length());
        last = now;
    }
    assert!(furthest < 6.6 && walked > 12.0, "{furthest} {walked}");
}

#[test]
fn what_is_around_ends_at_walls() {
    let mut app = app();
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    block(&mut app, [0.4, 3.0, 60.0], [2.0, 1.5, 0.0]);
    let one = walker(&mut app, [0.0; 3], Trip::to(at(0.0, 0.0, 0.0), 1.0));
    let mut found = None;
    for _ in 0..60 {
        app.run_ticks(1).unwrap();
        let world = app.world();
        found = world.resource::<Paths>().around(world, one, 6.0);
        if found.is_some() {
            break;
        }
    }
    let found = found.unwrap();
    assert!(found.len() > 250, "{}", found.len());
    let is_right = |p: Position| (p - Position::default()).x < 1.6;
    assert!(found.iter().all(|n| is_right(n.place) && n.walk <= 6.0));
    assert!(found.is_sorted_by(|a, b| a.walk <= b.walk));
    let mut me = Me::of(app.world_mut(), one);
    me.stop_going();
    assert!(!me.has_arrived());
}

#[test]
fn whoever_is_watched_shows_the_way() {
    use astra_engine::script::{Notes, Sketch};
    let mut app = app();
    app.init_resource::<Notes>().init_resource::<Sketch>();
    gap(&mut app, 0.0);
    // A wall, so that the way is not straight.
    block(&mut app, [0.5, 3.0, 12.0], [-6.0, 1.5, 0.0]);
    let jump = Passage::new(How::Jump, Vec3::new(4.0, 0.0, 0.0));
    mark(&mut app, [-2.0, 0.0, 0.0], jump);
    let goal = at(8.0, 0.0, 2.0);
    let one = walker(&mut app, [-9.0, 0.0, 0.0], Trip::to(goal, 4.0));
    app.world_mut().resource_mut::<Notes>().watch(vec![one]);
    app.run_ticks(60).unwrap();
    let route = app.world().resource::<Paths>().route(app.world(), one);
    let route = route.unwrap();
    assert!((*route.last().unwrap() - goal).length() < 0.1);
    let flat = |p: &Position| (*p - Position::default()).with_y(0.0);
    let all: Vec<_> = route.iter().map(flat).collect();
    // Round the end of the wall, and over the gap where the mark is.
    assert!(all.iter().any(|p| p.x < -4.0 && p.z.abs() > 6.0), "{all:?}");
    let mut steps = all.windows(2);
    assert!(steps.any(|s| s[0].x < -1.5 && s[1].x > 1.5), "{all:?}");
    assert!(!app.world().resource::<Sketch>().lines().is_empty());
    let mut said = Vec::new();
    for _ in 0..60 * 10 {
        app.run_ticks(1).unwrap();
        said.extend(app.world().resource::<Notes>().of(one));
    }
    let has = |text: &str| said.iter().any(|(n, t)| n == "goes" && t.starts_with(text));
    assert!(has("to a place, ") && has("jumps") && has("is there"));
}

fn nimble() -> Traveller {
    Traveller {
        far: 3.5,
        high: 1.2,
        deep: 4.5,
        ..Traveller::default()
    }
}

#[test]
fn it_finds_jumps_and_drops_by_itself() {
    // Over a gap, also where two tiles meet, and far from the middle of the world.
    for (x, y) in [(0.0, 0.0), (5.3, 0.5), (0.0, -0.8), (-7.6, 0.0)] {
        let mut app = app();
        block(&mut app, [20.0, 1.0, 20.0], [x - 11.2, -0.5, 0.0]);
        block(&mut app, [20.0, 1.0, 20.0], [x + 11.2, y - 0.5, 0.0]);
        let to = Trip::to(at(x + 8.0, y, 2.0), 4.0);
        let one = walker(&mut app, [x - 8.0, 0.0, 0.0], to);
        let other = walker(&mut app, [x - 8.0, 0.0, 3.0], to);
        app.world_mut().entity_mut(one).insert(nimble());
        let way = arrive(&mut app, &[one], 12);
        assert!(way.iter().all(|p| p.y > y.min(0.0) - 0.1), "it fell");
        // Nobody else does so.
        assert_eq!(going(&app, other), Going::NoWay);
        let back = Trip::to(at(x - 8.0, 0.0, 0.0), 4.0);
        app.world_mut().entity_mut(one).insert(back);
        app.run_ticks(2).unwrap();
        arrive(&mut app, &[one], 12);
        assert!(feet(&app, one).y.abs() < 0.1);
    }
}

#[test]
fn it_jumps_down_and_over_low_walls_but_not_too_far() {
    let mut app = app();
    block(&mut app, [60.0, 1.0, 60.0], [0.0, -0.5, 0.0]);
    // A roof of 4 m and one of 6 m, a low wall from one end to the other, and a high one.
    block(&mut app, [6.0, 4.0, 6.0], [-10.0, 2.0, -15.0]);
    block(&mut app, [6.0, 6.0, 6.0], [10.0, 3.0, -15.0]);
    block(&mut app, [60.0, 1.0, 0.4], [0.0, 0.5, 0.0]);
    block(&mut app, [60.0, 2.5, 0.4], [0.0, 1.25, 10.0]);
    let go = |app: &mut App, from: [f32; 3], to: [f32; 3]| {
        let one = walker(app, from, Trip::to(at(to[0], to[1], to[2]), 4.0));
        app.world_mut().entity_mut(one).insert(nimble());
        one
    };
    let down = go(&mut app, [-10.0, 4.0, -15.0], [-10.0, 0.0, -5.0]);
    let over = go(&mut app, [3.0, 0.0, -4.0], [3.0, 0.0, 4.0]);
    let deep = go(&mut app, [10.0, 6.0, -15.0], [10.0, 0.0, -5.0]);
    let up = go(&mut app, [-20.0, 0.0, -10.0], [-10.0, 4.0, -15.0]);
    let high = go(&mut app, [8.0, 0.0, 5.0], [8.0, 0.0, 14.0]);
    arrive(&mut app, &[down, over], 15);
    for one in [deep, up, high] {
        assert_eq!(going(&app, one), Going::NoWay);
    }
    // A step of the right height leads up in two jumps.
    let step = [[2.0, 1.1, 2.0], [-14.2, 0.55, -15.0]];
    block(&mut app, step[0], step[1]);
    block(&mut app, [2.0, 2.2, 2.0], [-14.2, 1.1, -13.0]);
    block(&mut app, [2.0, 3.1, 2.0], [-14.2, 1.55, -11.0]);
    let up = go(&mut app, [-20.0, 0.0, -10.0], [-14.2, 3.1, -11.0]);
    let way = arrive(&mut app, &[up], 15);
    assert!(way.iter().any(|p| p.y > 2.0));
}
