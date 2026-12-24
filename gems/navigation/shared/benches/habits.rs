//! What a tick costs with thousands who wander, flee and patrol in a town, each deciding for
//! itself, with ladders and mud between the houses.

use std::time::Instant;

use ae_gem_navigation::{Area, HabitsOne, How, NavigationGem, Passage, Paths, Traveller};
use ae_gem_physics::{Character, Collider, Footing, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};

script! {
    /// Does one thing all the time.
    pub struct Citizen {
        does: u32,
        home: Vec3,
        from: Option<Entity>,
    }
}

impl Script for Citizen {
    fn crowd_update(&mut self, me: &mut One) {
        let home = self.home;
        match (self.does, self.from) {
            (1, Some(from)) => _ = me.flee(from, 200.0, 4.0),
            (2, Some(from)) => _ = me.keep_distance(from, 8.0, 14.0, 4.0),
            (3, _) => {
                let rounds = [
                    home,
                    home + Vec3::X * 16.0,
                    home + Vec3::new(16.0, 0.0, 16.0),
                ];
                me.patrol(&rounds, 3.0, 0.5);
            }
            _ => me.wander(home, 12.0, 2.0),
        }
    }
}

fn town(app: &mut App) {
    let mut put = |size: Vec3, place: Vec3| {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    };
    put(Vec3::new(400.0, 1.0, 400.0), Vec3::Y * -0.5);
    let middle = |i: u16| Vec3::new(f32::from(i % 20) - 9.5, 0.0, f32::from(i / 20) - 9.5) * 16.0;
    for i in 0..400 {
        put(Vec3::new(10.0, 4.0, 10.0), middle(i) + Vec3::Y * 2.0);
    }
    for i in 0..400 {
        let side = middle(i) + Vec3::X * -5.45;
        let ladder = Passage::new(How::Climb, Vec3::new(1.2, 4.0, 0.0));
        app.world_mut().spawn((ladder, Transform::at(side)));
        if i % 4 == 0 {
            let mud = Area::slow(Vec3::new(5.0, 2.0, 5.0), 4.0);
            let place = Transform::at(middle(i) + Vec3::new(8.0, 0.0, 8.0));
            app.world_mut().spawn((mud, place));
        }
    }
}

fn run(name: &str, count: usize, does: u32, finds_jumps: bool) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(SceneFileGem::default())
        .add_script::<Citizen>();
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Citizen", None, vec![Part::new("Citizen")]))
        .collect();
    show(app.world_mut(), &scene, std::path::Path::new(""));
    let shown = app.world().resource::<Shown>();
    let all: Vec<Entity> = ids.iter().map(|id| shown.entity(*id).unwrap()).collect();
    town(&mut app);
    let threat = Transform::at(Vec3::new(0.0, 0.95, 0.0));
    let threat = app.world_mut().spawn((Character::default(), threat)).id();
    for (i, one) in all.iter().enumerate() {
        // In the streets, 20 of them between the houses each way.
        let street = (i % 20) as f32 - 10.0;
        let along = (i / 20) as f32 * 310.0 / (count / 20) as f32 - 155.0;
        let home = Vec3::new(street * 16.0 + (i % 3) as f32 - 1.0, 0.0, along);
        let place = Transform::at(home + Vec3::Y * 0.95);
        app.world_mut()
            .entity_mut(*one)
            .insert((Character::default(), place));
        if finds_jumps {
            let nimble = Traveller {
                far: 3.0,
                deep: 4.5,
                ..Traveller::default()
            };
            app.world_mut().entity_mut(*one).insert(nimble);
        }
        let mut me = Me::of(app.world_mut(), *one);
        let citizen = me.script::<Citizen>().unwrap();
        (citizen.does, citizen.home, citizen.from) = (does, home, Some(threat));
    }
    let (mut times, mut begins) = (Vec::new(), Vec::new());
    for tick in 0..480_u32 {
        let start = Instant::now();
        app.run_ticks(1).unwrap();
        let some = if tick < 180 { &mut begins } else { &mut times };
        some.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let feet = all.iter().filter_map(|e| app.world().get::<Footing>(*e));
    let walk = feet.filter(|f| f.speed().length() > 0.5).count();
    println!(
        "{count} {name}: whole tick with physics {:.2} ms, 99 % below {:.2}; {walk} walk. \
         In the first 3 s, with {} tiles measured, {:.0} ms in all",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
        app.world().resource::<Paths>().tiles(),
        begins.iter().sum::<f64>(),
    );
}

fn main() {
    for count in [1000, 10_000] {
        run("wander", count, 0, false);
        run("flee", count, 1, false);
        run("keep a distance", count, 2, false);
        run("patrol", count, 3, false);
        run("patrol and find jumps", count, 3, true);
    }
}
