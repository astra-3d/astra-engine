//! What a tick costs with thousands of complete guards: they patrol, sense, decide with a plan,
//! take turns, hide, shoot and search among houses, in squads of eight.

use std::time::Instant;

use ae_gem_ai::plan_one::*;
use ae_gem_ai::{AiGem, AwareOne, Does, Senses, Side, Squad, TacticsOne};
use ae_gem_navigation::{HabitsOne, NavigationGem, Trip};
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;
use astra_engine::scene::{Part, SceneFile, SceneFileGem, Shown, show};

script! {
    /// A guard with all that a guard can do.
    pub struct Guard {
        rounds: Vec<Vec3>,
        may: bool,
        is_fighting: bool,
        mind: Mind<Guard>,
    }
}

fn near_foe(me: &One) -> Option<Entity> {
    let foe = me.foe().filter(|foe| foe.is_seen || foe.age < 2.0);
    foe.map(|foe| foe.who)
}

impl ThinksOne for Guard {
    fn plan() -> Plan<Self> {
        first([
            all([
                when(|_, me: &mut One| near_foe(me).is_some()),
                best([
                    option(
                        "shoot",
                        |own: &mut Self, _| if own.may { 0.9 } else { 0.3 },
                        run("shoots", |_, me: &mut One| {
                            near_foe(me).map_or(Does::Failed, |foe| {
                                me.take_shot(foe, 4.0, 18.0, 4.0);
                                Does::Busy
                            })
                        }),
                    ),
                    option(
                        "hide",
                        |_, _| 0.6,
                        run("hides", |_, me: &mut One| {
                            near_foe(me).map_or(Does::Failed, |foe| {
                                me.take_cover(foe, 4.5);
                                Does::Busy
                            })
                        }),
                    ),
                ]),
            ]),
            all([
                when(|_, me: &mut One| me.foe().is_some()),
                run("searches", |_, me: &mut One| {
                    let Some(foe) = me.foe() else {
                        return Does::Failed;
                    };
                    me.search(foe.place, 8.0, 3.0)
                }),
            ]),
            run("patrols", |own: &mut Self, me: &mut One| {
                me.patrol(&own.rounds, 1.5, 1.0);
                Does::Busy
            }),
        ])
    }

    fn mind(&mut self) -> &mut Mind<Self> {
        &mut self.mind
    }
}

impl Script for Guard {
    fn crowd_update(&mut self, me: &mut One) {
        let foe = near_foe(me);
        self.is_fighting = foe.is_some();
        self.may = foe.is_some_and(|foe| me.may_attack(foe, 3));
        self.think(me);
    }
}

fn measure(count: usize) {
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(SceneFileGem::default())
        .add_script::<Guard>();
    app.set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let mut scene = SceneFile::default();
    let ids: Vec<_> = (0..count)
        .map(|_| scene.add("Guard", None, vec![Part::new("Guard")]))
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
        app.world_mut().spawn((foe, Trip::to(to, 1.0)));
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
            let corners = [[-4.0, 3.6], [4.0, 3.6], [4.0, -3.6], [-4.0, -3.6]];
            me.script::<Guard>().unwrap().rounds =
                corners.map(|[x, z]| *square + Vec3::new(x, 0.0, z)).into();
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
    let fighting = (all.iter())
        .filter(|one| {
            let mut me = Me::of(app.world_mut(), **one);
            me.script::<Guard>().unwrap().is_fighting
        })
        .count();
    println!(
        "{count} guards, {fighting} of them fight: whole tick with physics {:.2} ms, 99 % below {:.2}",
        times[times.len() / 2],
        times[times.len() * 99 / 100],
    );
}

fn main() {
    for count in [1000, 5000, 10_000] {
        measure(count);
    }
}
