//! Squads and good places. Each test runs once with single scripts and once with a crowd.

use ae_gem_navigation::{NavigationGem, Travels};
use ae_gem_physics::{Character, Collider, Look, Physics, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};

use crate::*;

script! {
    /// Does what a test wants.
    pub struct Soldier {
        crowd: bool,
        order: String,
        who: Option<Entity>,
        place: Vec3,
        does: String,
        may: bool,
        places: Vec<Vec3>,
    }
}

macro_rules! obey {
    ($self:ident, $me:ident) => {
        if let Some(who) = $self.who {
            let does = match $self.order.as_str() {
                "attack" => {
                    $self.may = $me.may_attack(who, 2);
                    Does::Busy
                }
                "surround" => $me.surround(who, 3.0, 4.0),
                "cover" => $me.take_cover(who, 4.0),
                "over" => $me.fight_from_cover(who, 3.0, 14.0, 4.0, $self.may),
                "dodge" => $me.dodge(5.0),
                "shot" => $me.take_shot(who, 4.0, 12.0, 4.0),
                "wedge" => $me.follow(who, Formation::Wedge, 1.5, 3.0),
                "column" => $me.follow(who, Formation::Column, 1.5, 3.0),
                "search" => $me.search(Position::default() + $self.place, 12.0, 5.0),
                _ => Does::Busy,
            };
            $self.does = format!("{does:?}");
        }
    };
}

impl Script for Soldier {
    fn fixed_update(&mut self, me: &mut Me) {
        if !self.crowd {
            obey!(self, me);
        }
    }

    fn crowd_update(&mut self, me: &mut One) {
        if self.crowd {
            obey!(self, me);
        }
    }
}

struct Game {
    app: App,
    all: Vec<Entity>,
    foe: Entity,
}

impl Game {
    /// A field with soldiers, and somebody else at a place.
    fn new(crowd: bool, order: &str, from: &[[f32; 2]], foe: [f32; 2]) -> Self {
        let mut app = App::new();
        app.add_gem(PhysicsGem)
            .add_gem(NavigationGem)
            .add_gem(AiGem)
            .add_gem(SceneFileGem::default())
            .add_script::<Soldier>();
        app.set_tick_rate(TickRate::new(60).unwrap());
        app.run_ticks(0).unwrap();
        let mut scene = SceneFile::default();
        let ids: Vec<_> = from
            .iter()
            .map(|_| scene.add("Soldier", None, vec![Part::new("Soldier")]))
            .collect();
        show(app.world_mut(), &scene, std::path::Path::new(""));
        let shown = app.world().resource::<Shown>();
        let all: Vec<_> = ids.iter().map(|id| shown.entity(*id).unwrap()).collect();
        let at = |[x, z]: [f32; 2]| Transform::at(Vec3::new(x, 0.92, z));
        let foe = (Character::default(), Side::new("Red"), at(foe));
        let foe = app.world_mut().spawn(foe).id();
        for (one, from) in all.iter().zip(from) {
            let body = (Character::default(), Side::new("Blue"), Squad::new("Blue"));
            app.world_mut().entity_mut(*one).insert((body, at(*from)));
            let mut me = Me::of(app.world_mut(), *one);
            let soldier = me.script::<Soldier>().unwrap();
            (soldier.crowd, soldier.order) = (crowd, order.into());
            soldier.who = Some(foe);
        }
        let mut game = Self { app, all, foe };
        game.block([100.0, 1.0, 100.0], [0.0, -0.5, 0.0]);
        game
    }

    fn block(&mut self, size: [f32; 3], place: [f32; 3]) {
        let form = Collider::new(Shape::Box(size.into()));
        let place = Transform::at(place.into());
        self.app.world_mut().spawn((form, place));
    }

    fn run(&mut self, seconds: f32) {
        self.app.run_ticks((seconds * 60.0) as u64).unwrap();
    }

    fn at(&self, who: Entity) -> Vec3 {
        let place = self.app.world().get::<Transform>(who).unwrap();
        place.translation.with_y(0.0)
    }

    fn soldier<T>(&mut self, i: usize, get: impl Fn(&Soldier) -> T) -> T {
        let mut me = Me::of(self.app.world_mut(), self.all[i]);
        get(me.script::<Soldier>().unwrap())
    }

    fn sees(&self, from: Entity, to: Entity) -> bool {
        let up = Vec3::Y * 1.6;
        let (from, to) = (self.at(from) + up, self.at(to) + up);
        let look = Look {
            only_still: true,
            ..Look::default()
        };
        let physics = self.app.world().resource::<Physics>();
        let hit = physics.ray(
            Position::default() + from,
            to - from,
            (to - from).length(),
            &look,
        );
        hit.is_none()
    }

    fn all_do(&mut self, does: &str) {
        for i in 0..self.all.len() {
            let at = self.at(self.all[i]);
            assert_eq!(self.soldier(i, |s| s.does.clone()), does, "{i} at {at}");
        }
    }
}

#[test]
fn a_squad_shares_what_one_of_them_sees() {
    // The second one is behind a wall, the third one too far away to hear it.
    let from = [[0.0, 8.0], [10.0, 8.0], [0.0, 48.0]];
    let mut game = Game::new(false, "", &from, [0.0, 0.0]);
    game.block([0.4, 4.0, 30.0], [5.0, 2.0, 0.0]);
    for one in game.all.clone() {
        game.app
            .world_mut()
            .entity_mut(one)
            .insert(Senses::default());
    }
    let mut squad = game.app.world_mut().get_mut::<Squad>(game.all[2]).unwrap();
    squad.voice = 20.0;
    game.run(3.0);
    let foe = game.foe;
    let how = |game: &mut Game, i: usize| {
        let me = Me::of(game.app.world_mut(), game.all[i]);
        me.known(foe)
            .filter(Known::is_sure)
            .map(|k| (k.how, k.is_seen))
    };
    assert_eq!(how(&mut game, 0), Some((How::Seen, true)));
    assert_eq!(how(&mut game, 1), Some((How::Told, false)));
    assert_eq!(how(&mut game, 2), None);
    let me = Me::of(game.app.world_mut(), game.all[0]);
    assert_eq!(me.mates().len(), 2);
}

#[test]
fn they_take_turns_to_attack() {
    for crowd in [false, true] {
        let from: Vec<_> = (0..6_u8).map(|i| [f32::from(i) * 2.0, 5.0]).collect();
        let mut game = Game::new(crowd, "attack", &from, [0.0, 0.0]);
        let mut had = [false; 6];
        let mut busy = 0;
        for tick in 0..60 * 12 {
            game.app.run_ticks(1).unwrap();
            let may: Vec<_> = (0..6).map(|i| game.soldier(i, |s| s.may)).collect();
            let count = may.iter().filter(|may| **may).count();
            assert!(count <= 2, "{count} in tick {tick}");
            busy += usize::from(count == 2);
            for (had, may) in had.iter_mut().zip(may) {
                *had |= may;
            }
        }
        assert_eq!(had, [true; 6]);
        assert!(busy > 60 * 11, "{busy}");
    }
}

#[test]
fn they_surround_somebody_evenly() {
    for crowd in [false, true] {
        let from: Vec<_> = (0..6_u8)
            .map(|i| [f32::from(i) * 1.2 - 3.0, 10.0])
            .collect();
        let mut game = Game::new(crowd, "surround", &from, [0.0, 0.0]);
        game.run(8.0);
        game.all_do("Done");
        let middle = game.at(game.foe);
        let ways: Vec<Vec3> = game.all.iter().map(|e| game.at(*e) - middle).collect();
        let mut angles: Vec<f32> = ways.iter().map(|w| w.x.atan2(w.z).to_degrees()).collect();
        angles.sort_by(f32::total_cmp);
        for pair in angles.windows(2) {
            assert!((pair[1] - pair[0] - 60.0).abs() < 14.0, "{angles:?}");
        }
        assert!(ways.iter().all(|w| (w.length() - 3.0).abs() < 0.6));
    }
}

#[test]
fn they_hide_behind_different_things() {
    for crowd in [false, true] {
        let from = [[4.0, 1.0], [4.0, 0.0], [4.0, -1.0]];
        let mut game = Game::new(crowd, "cover", &from, [-4.0, 0.0]);
        game.block([1.0, 2.5, 3.0], [8.0, 1.25, 0.0]);
        game.block([1.0, 2.5, 3.0], [6.0, 1.25, 7.0]);
        game.run(6.0);
        game.all_do("Done");
        for (i, one) in game.all.iter().enumerate() {
            assert!(!game.sees(game.foe, *one), "{i} at {}", game.at(*one));
            for other in &game.all[..i] {
                assert!(game.at(*one).distance(game.at(*other)) > 1.0);
            }
        }
        // The enemy goes round to where they are hidden.
        let mut place = game.app.world_mut().get_mut::<Transform>(game.foe).unwrap();
        place.translation = Vec3::new(16.0, 0.92, 2.0);
        game.run(6.0);
        for one in &game.all {
            assert!(!game.sees(game.foe, *one), "{}", game.at(*one));
        }
    }
}

#[test]
fn without_cover_it_says_so() {
    let mut game = Game::new(false, "cover", &[[4.0, 0.0]], [-4.0, 0.0]);
    game.run(2.0);
    game.all_do("Failed");
}

#[test]
fn they_find_places_to_shoot_from() {
    for crowd in [false, true] {
        let from = [[8.0, 0.0], [8.0, 1.0], [30.0, 0.0]];
        let mut game = Game::new(crowd, "shot", &from, [0.0, 0.0]);
        game.block([0.5, 3.0, 8.0], [4.0, 1.5, 0.0]);
        game.run(3.0);
        for (i, one) in game.all[..2].iter().enumerate() {
            let far = game.at(*one).length();
            assert!(game.sees(*one, game.foe), "{i} at {}", game.at(*one));
            assert!((3.0..13.5).contains(&far), "{far}");
        }
    }
}

#[test]
fn a_wedge_follows_its_leader_round_a_wall() {
    for (crowd, order) in [(false, "wedge"), (true, "wedge"), (true, "column")] {
        let from = [[1.0, 13.0], [-1.0, 13.0], [2.0, 14.0], [-2.0, 14.0]];
        let mut game = Game::new(crowd, order, &from, [0.0, 10.0]);
        game.block([12.0, 3.0, 0.5], [0.0, 1.5, 0.0]);
        let foe = game.foe;
        Me::of(game.app.world_mut(), foe).go_to(Vec3::new(0.0, 0.0, -20.0), 3.0);
        game.run(18.0);
        let leader = game.at(foe);
        assert!((leader.z + 20.0).abs() < 0.5, "{leader}");
        game.all_do("Done");
        let mut all: Vec<f32> = (game.all.iter())
            .map(|one| (game.at(*one) - leader).length())
            .collect();
        all.sort_by(f32::total_cmp);
        for (i, far) in all.into_iter().enumerate() {
            let row = if order == "wedge" { i / 2 + 1 } else { i + 1 } as f32;
            let right = if order == "wedge" { 2.12 } else { 1.5 } * row;
            assert!((far - right).abs() < 0.8, "{order} {i}: {far}, not {right}");
        }
    }
}

#[test]
fn they_search_in_different_places() {
    for crowd in [false, true] {
        let mut game = Game::new(crowd, "search", &[[0.0, 12.0], [2.0, 12.0]], [40.0, 40.0]);
        for x in [-5.0, 0.0, 5.0] {
            game.block([2.0, 3.0, 2.0], [x, 1.5, -3.0]);
        }
        let mut trail = Vec::new();
        for _ in 0..80 {
            game.run(0.5);
            trail.push(game.all.iter().map(|e| game.at(*e)).collect::<Vec<_>>());
        }
        game.all_do("Done");
        for i in 0..2 {
            let mut squares: Vec<_> = (trail.iter())
                .map(|t| (t[i] / 3.0).round().as_ivec3().to_array())
                .collect();
            squares.sort_unstable();
            squares.dedup();
            assert!(squares.len() >= 6, "{}", squares.len());
        }
    }
}

#[test]
fn whoever_is_watched_tells_what_they_know() {
    use astra_engine::script::{Notes, Sketch};
    let from = [[0.0, 8.0], [2.0, 8.0], [-2.0, 8.0]];
    let mut game = Game::new(false, "attack", &from, [0.0, 0.0]);
    let world = game.app.world_mut();
    world.init_resource::<Notes>();
    world.init_resource::<Sketch>();
    for one in &game.all {
        world.entity_mut(*one).insert(Senses::default());
    }
    game.run(2.0);
    let world = game.app.world();
    assert!(world.resource::<Notes>().of(game.all[0]).is_empty());
    assert!(world.resource::<Sketch>().lines().is_empty());
    let watched = game.all[0];
    let mut notes = game.app.world_mut().resource_mut::<Notes>();
    notes.watch(vec![watched]);
    game.run(0.1);
    let world = game.app.world();
    let said = world.resource::<Notes>().of(watched);
    let of = |name: &str| &said.iter().find(|(own, _)| own == name).unwrap().1;
    assert_eq!(of("notices"), "sees somebody, 8 m");
    assert_eq!(of("squad"), "Blue, 2 others");
    assert!(["attacks somebody", "waits for its turn"].contains(&of("role").as_str()));
    assert!(!world.resource::<Sketch>().lines().is_empty());
    assert!(world.resource::<Notes>().of(game.all[1]).is_empty());
}

#[test]
fn it_crouches_behind_low_cover_and_rises_to_shoot() {
    use ae_gem_physics::Footing;
    for (crowd, order) in [
        (false, "cover"),
        (true, "cover"),
        (false, "over"),
        (true, "over"),
    ] {
        let mut game = Game::new(crowd, order, &[[0.0, 9.0]], [0.0, 0.0]);
        game.block([4.0, 1.2, 0.6], [0.0, 0.6, 6.0]);
        game.run(4.0);
        let one = game.all[0];
        game.all_do("Done");
        let low = |game: &Game| game.app.world().get::<Footing>(one).unwrap().low();
        assert!(low(&game) > 0.6, "{order} {crowd}: {}", game.at(one));
        // A wall that is high enough is as good, and nobody crouches there.
        if order == "cover" {
            let mut game = Game::new(crowd, order, &[[0.0, 9.0]], [0.0, 0.0]);
            game.block([4.0, 2.5, 0.6], [0.0, 1.25, 6.0]);
            game.run(4.0);
            game.all_do("Done");
            assert_eq!(low(&game), 0.0);
            continue;
        }
        let mut me = Me::of(game.app.world_mut(), one);
        me.script::<Soldier>().unwrap().may = true;
        game.run(0.3);
        assert_eq!(low(&game), 0.0);
        assert!(game.sees(one, game.foe));
    }
}

#[test]
fn who_sees_a_danger_runs_from_it_or_behind_something() {
    for (crowd, has_wall) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut game = Game::new(crowd, "dodge", &[[0.0, 2.0], [1.5, -2.0]], [30.0, 30.0]);
        if has_wall {
            game.block([4.0, 2.5, 0.5], [0.0, 1.25, 4.0]);
        }
        for one in game.all.clone() {
            let mut one = game.app.world_mut().entity_mut(one);
            one.insert(Senses::default());
        }
        game.run(1.0);
        let before = game.at(game.all[0]);
        assert!((before - Vec3::new(0.0, 0.0, 2.0)).length() < 0.1);
        let bomb = Transform::at(Vec3::new(0.0, 0.1, 0.0));
        let bomb = (Danger::lasting(6.0, 2.5), bomb);
        let bomb = game.app.world_mut().spawn(bomb).id();
        game.run(2.2);
        for (i, one) in game.all.clone().iter().enumerate() {
            let far = game.at(*one).length();
            let is_behind = has_wall && i == 0;
            assert!(is_behind || far > 5.9, "{i} {crowd} {has_wall}: {far}");
            if is_behind {
                assert!(game.at(*one).z > 4.3 && far < 7.0, "{}", game.at(*one));
            }
            let me = Me::of(game.app.world_mut(), *one);
            assert_eq!(me.danger().unwrap().who, bomb);
        }
        // Then it is over.
        game.run(0.6);
        assert!(game.app.world().get::<Danger>(bomb).is_none());
        let me = Me::of(game.app.world_mut(), game.all[0]);
        assert!(me.danger().is_none());
        game.all_do("Done");
    }
}
