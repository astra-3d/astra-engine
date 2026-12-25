//! Things among trees and rocks.
#![cfg(feature = "physics")]

use ae_gem_physics::{Body, Character, Collider, PhysicsGem, Shape, Velocity, Walk};
use ae_gem_terrain::{Area, Land, Scale, SolidLandGem};
use ae_gem_vegetation::*;
use astra_engine::prelude::*;

/// Far away from the middle of the world.
const FIRST: Sector = Sector::new(500_000, -3);

fn tree() -> PlantKind {
    PlantKind {
        solid: 0.3,
        tall: 4.0,
        lean: 0.0,
        size: [1.0, 1.0],
        gap: 1.0,
        density: 5.0,
        ..PlantKind::default()
    }
}

fn app(folder: &std::path::Path, kind: PlantKind) -> (App, Garden, Land) {
    let area = Area {
        first: FIRST,
        size: [1, 1],
    };
    let scale = Scale::for_range(-20.0, 20.0);
    let land = Land::create(folder.join("land"), scale, area).unwrap();
    let garden = Garden::create(folder.join("plants"), vec![kind]).unwrap();
    let mut app = App::new();
    app.add_gem(PhysicsGem)
        .add_gem(SolidLandGem::new(land.clone()))
        .add_gem(SolidPlantsGem {
            garden: Some(garden.clone()),
        })
        .set_tick_rate(TickRate::new(60).unwrap());
    (app, garden, land)
}

fn place(app: &App, entity: Entity) -> Position {
    let sector = *app.world().get::<Sector>(entity).unwrap();
    let local = app.world().get::<Transform>(entity).unwrap().translation;
    Position::new(sector, local)
}

fn trunks(app: &mut App) -> Vec<Position> {
    let world = app.world_mut();
    let mut all = world.query_filtered::<(&Sector, &Transform), With<SolidPlant>>();
    let all = all.iter(world);
    all.map(|(sector, at)| Position::new(*sector, at.translation))
        .collect()
}

#[test]
fn a_person_goes_through_a_forest_but_not_through_trees() {
    let folder = tempfile::tempdir().unwrap();
    let grows = PlantKind {
        grows: true,
        ..tree()
    };
    let (mut app, garden, land) = app(folder.path(), grows);
    let form = Collider::new(Shape::Capsule {
        radius: 0.4,
        height: 1.8,
    });
    let mut grower = Grower::new(garden.clone(), Some(land));
    let free = |at: Position, grower: &mut Grower| {
        let cells = (-1..=1).flat_map(|z| (-1..=1).map(move |x| (x, z)));
        let near = cells.flat_map(|(x, z)| {
            let mut id = CellId::at(at, 0);
            (id.x, id.z) = (id.x + x, id.z + z);
            let all = grower.cell(&garden.kinds()[0], id).unwrap();
            let far = move |plant: Placed| {
                let tree = Position::new(id.sector(), plant.matrix.translation.into());
                (tree - at).with_y(0.0).length()
            };
            all.into_iter().map(far).collect::<Vec<_>>()
        });
        near.fold(f32::MAX, f32::min)
    };
    let mut start = Position::new(FIRST, Vec3::new(-200.0, 1.0, 3.0));
    while free(start, &mut grower) < 1.0 {
        start.local.z += 0.5;
    }
    let person = (Character::default(), form, start.sector);
    let person = (person, Transform::at(start.local));
    let person = app.world_mut().spawn(person).id();
    app.run_ticks(10).unwrap();
    app.world_mut().get_mut::<Walk>(person).unwrap().velocity = Vec3::new(6.0, 0.0, 1.0);
    let mut nearest = f32::MAX;
    for _ in 0..1200 {
        app.run_ticks(1).unwrap();
        nearest = nearest.min(free(place(&app, person), &mut grower));
    }
    // It touched trees, but never went into one.
    assert!((0.65..0.75).contains(&nearest), "{nearest}");
    let way = place(&app, person) - start;
    assert!(way.x > 20.0, "{way}");
    // Trees that it has left behind go away.
    let count = trunks(&mut app).len();
    assert!((20..900).contains(&count), "{count}");
}

#[test]
fn a_fast_ball_hits_a_painted_tree_until_that_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let (mut app, garden, land) = app(folder.path(), tree());
    let mut gardener = Gardener::new(garden.clone(), Some(land));
    let tree = Position::new(FIRST, Vec3::new(40.0, 0.0, 0.0));
    let kinds = garden.kinds();
    gardener.put_one(tree, &kinds[0], Onto::Land).unwrap();
    gardener.finish();
    let mut shoot = || {
        let velocity = Velocity {
            linear: Vec3::new(80.0, 2.0, 0.0),
            ..Velocity::default()
        };
        let ball = (Body::default(), Collider::new(Shape::Ball(0.4)), velocity);
        let ball = (ball, FIRST, Transform::at(Vec3::new(0.0, 1.5, 0.0)));
        let ball = app.world_mut().spawn(ball).id();
        app.run_ticks(60).unwrap();
        let far = place(&app, ball).local.x;
        app.world_mut().despawn(ball);
        (far, trunks(&mut app).len())
    };
    let (far, count) = shoot();
    assert!(far < 40.0 && count == 1, "{far} {count}");
    gardener.erase(tree, 2.0, &kinds, 1.0).unwrap();
    let (far, count) = shoot();
    assert!(far > 60.0 && count == 0, "{far} {count}");
    gardener.finish();
    gardener.step(true);
    let (far, count) = shoot();
    assert!(far < 40.0 && count == 1, "{far} {count}");
}
