//! What a tick costs with thousands in squads of eight who fight among houses: they share what
//! they see, take turns, hide, look for places to shoot from, surround and follow.

use std::time::Instant;

use ae_gem_ai::{AiGem, AwareOne, Formation, Senses, Side, Squad, TacticsOne};
use ae_gem_navigation::{NavigationGem, Trip};
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};

script! {
    /// Fights in a squad.
    pub struct Fighter {
        does: u32,
        leader: Option<Entity>,
        foe: Option<Entity>,
    }
}

impl Script for Fighter {
    fn crowd_update(&mut self, me: &mut One) {
        let foe = me.foe().map(|foe| foe.who).or(self.foe);
        let Some(foe) = foe else { return };
        match self.does {
            0 if me.may_attack(foe, 3) => _ = me.take_shot(foe, 4.0, 18.0, 4.0),
            0 => _ = me.take_cover(foe, 4.5),
            1 => _ = me.surround(foe, 6.0, 4.0),
            _ => {
                if let Some(leader) = self.leader {
                    _ = me.follow(leader, Formation::Wedge, 1.5, 3.0);
                }
            }
        }
    }
}

fn run(name: &str, count: usize, does: u32) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<Fighter>();
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Fighter", None, vec![Part::new("Fighter")]))
        .collect();
    show(app.world_mut(), &scene, std::path::Path::new(""));
    let shown = app.world().resource::<Shown>();
    let all: Vec<Entity> = ids.iter().map(|id| shown.entity(*id).unwrap()).collect();
    let mut put = |size: Vec3, place: Vec3| {
        let form = Collider::new(Shape::Box(size));
        app.world_mut().spawn((form, Transform::at(place)));
    };
    put(Vec3::new(600.0, 1.0, 600.0), Vec3::Y * -0.5);
    let squads = count / 8;
    let side = (squads as f32).sqrt().ceil() as usize;
    // Each squad has a square of 15 m with a house and some crates, and somebody to fight.
    let mut squares = Vec::new();
    for i in 0..squads {
        let half = side as f32 / 2.0;
        let square = Vec3::new((i % side) as f32 - half, 0.0, (i / side) as f32 - half) * 15.0;
        put(Vec3::new(5.0, 3.0, 4.0), square + Vec3::new(0.0, 1.5, 0.0));
        put(Vec3::new(1.5, 2.2, 1.5), square + Vec3::new(5.0, 1.1, 5.0));
        put(Vec3::new(1.5, 2.2, 1.5), square + Vec3::new(-5.0, 1.1, 5.0));
        squares.push(square);
    }
    for (i, square) in squares.iter().enumerate() {
        let place = |x: f32, z: f32| Transform::at(*square + Vec3::new(x, 0.92, z));
        let to = Position::default() + *square + Vec3::new(5.0, 0.0, -5.0);
        let foe = (Character::default(), Side::new("Red"), place(-5.0, -5.0));
        let foe = app.world_mut().spawn((foe, Trip::to(to, 1.0))).id();
        for (j, one) in all[i * 8..i * 8 + 8].iter().enumerate() {
            let body = (
                Character::default(),
                Side::new("Blue"),
                Squad::new(&i.to_string()),
                Senses::default(),
                place(j as f32 * 1.2 - 4.2, 3.6),
            );
            app.world_mut().entity_mut(*one).insert(body);
            let mut me = Me::of(app.world_mut(), *one);
            let fighter = me.script::<Fighter>().unwrap();
            (fighter.does, fighter.foe, fighter.leader) = (does, Some(foe), Some(foe));
        }
    }
    let mut times = Vec::new();
    for tick in 0..600_u32 {
        let start = Instant::now();
        app.run_ticks(1).unwrap();
        if tick >= 240 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{count} {name}: whole tick with physics {:.2} ms, 99 % below {:.2}",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
    );
}

fn main() {
    for count in [1000, 10_000] {
        run("shoot and hide", count, 0);
        run("surround", count, 1);
        run("walk in formation", count, 2);
    }
}
