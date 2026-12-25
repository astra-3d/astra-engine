//! Draws movements as a strip of pictures over time, to judge how they look:
//!
//! ```sh
//! cargo run --release -p ae-gem-animation-client --example strip -- fox-turn strip.png
//! ```

use std::path::Path;
use std::time::Duration;

use ae_gem_animation_client::{ANIMATION, Aim, AnimationClientGem, Animator, Figure, Play, SWINGS};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SHAPE, SUN, SceneFile, SceneFileGem, Value, show,
};

/// The size of one picture, and how many are beside and below each other.
const SIZE: [u32; 2] = [400, 300];
const MANY: [u32; 2] = [4, 4];

/// What is shown: a model with its parts, and what happens to it.
struct Show {
    model: &'static str,
    parts: Vec<Part>,
    /// How many ticks are between two pictures, and how many go by before the first one.
    each: u32,
    before: u32,
    /// Where the camera is, seen from the middle of the model, and how high that is.
    eye: Vec3,
    high: f32,
    /// The camera does not go along.
    stays: bool,
    /// Called before each tick, with the seconds since the first picture.
    act: fn(&mut World, Entity, f32),
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn one(motion: &str) -> Part {
    Part::new(ANIMATION)
        .with("does", text("One movement"))
        .with("motion", text(motion))
}

fn graph(file: &str) -> Part {
    Part::new(ANIMATION)
        .with("does", text("What a graph says"))
        .with("graph", text(file))
}

fn struck(world: &mut World, entity: Entity, joint: &str, kick: Vec3) {
    if world.get::<Figure>(entity).is_none() {
        let motions = world.get::<Animator>(entity).unwrap().motions().clone();
        world.entity_mut(entity).insert(Figure::over(motions));
    }
    let mut figure = world.get_mut::<Figure>(entity).unwrap();
    assert!(figure.hit(joint, kick));
}

fn change(world: &mut World, entity: Entity, change: impl FnOnce(&mut Transform)) {
    if let Some(mut transform) = world.get_mut::<Transform>(entity) {
        change(&mut transform);
    }
}

fn number(value: f32) -> Value {
    Value::Number(value)
}

fn find(name: &str) -> Option<Show> {
    let fox = |motion: &str, act| Show {
        model: "models/fox.glb",
        parts: vec![one(motion), Part::new(SWINGS)],
        each: 4,
        before: 60,
        eye: Vec3::new(1.1, 0.6, 1.3),
        high: 0.3,
        stays: false,
        act,
    };
    let person = |motion: &str, act| Show {
        model: "models/mannequin.glb",
        parts: vec![one(motion)],
        eye: Vec3::new(2.3, 0.5, -1.6),
        high: 1.0,
        ..fox("", act)
    };
    Some(match name {
        "fox-idle" => fox("Idle", |_, _, _| {}),
        "fox-turn" => fox("Idle", |world, entity, time| {
            if (0.0..0.4).contains(&time) {
                let turn = Quat::from_rotation_y(0.1);
                change(world, entity, |t| t.rotation = turn * t.rotation);
            }
        }),
        "fox-run" => fox("Gallop", |world, entity, time| {
            // It stops at once in the middle.
            let speed = if time < 0.5 { 0.09 } else { 0.0 };
            change(world, entity, |t| t.translation.z -= speed);
        }),
        "cape" => Show {
            model: "models/knight.glb",
            parts: vec![
                one("Running_A"),
                Part::new(SWINGS)
                    .with("joints", text("Knight_Cape"))
                    .with("firm", number(0.15)),
            ],
            eye: Vec3::new(3.2, 1.0, 1.6),
            high: 1.0,
            ..fox("", |world, entity, time| {
                let speed = if time < 0.5 { 0.08 } else { 0.0 };
                change(world, entity, |t| t.translation.z -= speed);
            })
        },
        "hit" => person("Idle", |world, entity, time| {
            // First the head from the front, then the left shoulder, then the belly.
            let blows = [
                (0.0, "head", Vec3::Z * 9.0),
                (0.4, "left arm", Vec3::new(0.0, 0.0, 9.0)),
                (0.8, "chest", Vec3::X * 9.0),
            ];
            for (at, joint, kick) in blows {
                if (time - at).abs() < 0.001 {
                    struck(world, entity, joint, kick);
                }
            }
        }),
        "fox-hit" => fox("Walk", |world, entity, time| {
            if (time - 0.1).abs() < 0.001 {
                struck(world, entity, "Head", Vec3::X * 9.0);
            }
        }),
        "arrive" => Show {
            eye: Vec3::new(5.0, 2.0, 1.0),
            stays: true,
            parts: vec![graph("graphs/fighter.agraph")],
            ..person("", |world, entity, time| {
                let now = *world.get::<Transform>(entity).unwrap();
                let goal = Vec3::new(0.0, 0.0, -3.0);
                let Some(mut figure) = world.get_mut::<Figure>(entity) else {
                    return;
                };
                if time == 0.0 {
                    let motion = figure.plan().motions().find("Sword_Attack_RM").unwrap();
                    figure.play(Play {
                        motion,
                        is_once: true,
                        aim: Some(Aim {
                            place: Position::new(Sector::default(), goal),
                            facing: None,
                            by: 0.4,
                        }),
                        ..Play::default()
                    });
                }
                let way = now.rotation * figure.travel();
                change(world, entity, |t| t.translation += way);
            })
        },
        "combo" => Show {
            parts: vec![graph("graphs/fighter.agraph")],
            each: 5,
            ..person("", |world, entity, time| {
                let Some(mut figure) = world.get_mut::<Figure>(entity) else {
                    return;
                };
                if time == 0.0 || (time > 0.0 && time < 0.9 && figure.is_during("next")) {
                    figure.fire("strike");
                }
            })
        },
        _ => return None,
    })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (name, path) = (args.next(), args.next());
    let found = name.as_deref().and_then(find);
    let Some((found, path)) = found.zip(path) else {
        eprintln!("say what to show, and where to write the picture");
        std::process::exit(1);
    };
    let gpu = Gpu::headless().expect("a GPU");
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(AnimationClientGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    Picture::set_up(&mut app, &gpu);
    let mut scene = SceneFile::default();
    let sun = scene.add("Sun", None, vec![Part::new(SUN)]);
    scene.get_mut(sun).unwrap().place = Place {
        rotation: [-46.0, 40.0, 0.0],
        ..Place::at([0.0, 5.0, 0.0])
    };
    let ground = Part::new(SHAPE).with("form", text("Plane"));
    let ground = scene.add("Ground", None, vec![ground]);
    scene.get_mut(ground).unwrap().place = Place {
        scale: [200.0, 1.0, 200.0],
        ..Place::at([0.0, 0.0, 0.0])
    };
    scene.add("Camera", None, vec![Part::new(CAMERA)]);
    let shape = Part::new(SHAPE)
        .with("form", text("Model"))
        .with("model", text(found.model));
    let mut parts = vec![shape];
    parts.extend(found.parts);
    scene.add("One", None, parts);
    app.run_ticks(0).unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = folder.join("../../../crates/ae-editor/examples/project");
    show(app.world_mut(), &scene, &folder);
    let mut named = app.world_mut().query::<(Entity, &Name)>();
    let of = |name: &str| {
        let mut all = named.iter(app.world());
        all.find(|(_, n)| n.as_str() == name).unwrap().0
    };
    let [camera, one] = ["Camera", "One"].map(of);
    let [wide, high] = SIZE;
    let mut whole = Picture {
        size: [wide * MANY[0], high * MANY[1]],
        pixels: vec![[0; 4]; (wide * high * MANY[0] * MANY[1]) as usize],
    };
    let mut ticks = 0_i64 - i64::from(found.before);
    for cell in 0..MANY[0] * MANY[1] {
        while ticks < i64::from(cell * found.each) {
            (found.act)(app.world_mut(), one, ticks as f32 / 60.0);
            app.advance(Duration::from_secs_f64(1.0 / 60.0));
            ticks += 1;
        }
        // It goes along, and does not turn.
        let now = app.world().get::<Transform>(one).unwrap().translation;
        let now = if found.stays { Vec3::ZERO } else { now };
        let at = now + Vec3::Y * found.high;
        change(app.world_mut(), camera, |t| {
            t.translation = at + found.eye;
            t.rotation = Transform::at(t.translation).looking_at(at).rotation;
        });
        app.advance(Duration::ZERO);
        let picture = Picture::take(&mut app, SIZE);
        let (left, top) = (cell % MANY[0] * wide, cell / MANY[0] * high);
        for y in 0..high {
            let to = ((top + y) * whole.size[0] + left) as usize;
            let from = (y * wide) as usize;
            let row = &picture.pixels[from..from + wide as usize];
            whole.pixels[to..to + wide as usize].copy_from_slice(row);
        }
    }
    whole.save(path).unwrap();
}
