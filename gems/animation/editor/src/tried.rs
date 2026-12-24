//! The small world in which a graph is tried.

use std::io::Read;
use std::path::Path;

use ae_editor::{Desk, Preview};
use ae_gem_animation::{ANIMATION, Figure};
use astra_engine_client::look::Smooth;
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{ObjectId, Part, Place, SceneFile, Shown, Value};

/// From here it goes back to the middle. The lines on the ground repeat every two metres, so
/// nobody sees it.
const FAR: f32 = 12.0;
/// How far the lines reach.
const LINES: f32 = 36.0;

/// Moves the character that is shown.
#[derive(Resource, Default)]
struct Drive {
    speed: f32,
    turn: f32,
    /// The character has been seen by the panel.
    is_known: bool,
}

/// The preview, still without a character.
pub fn preview(desk: Desk) -> Preview {
    Preview::new(desk, scene(None, &[], None), |app| {
        app.world_mut().init_resource::<Drive>();
        app.add_systems(FixedUpdate, go);
    })
}

/// A character that does nothing by itself.
pub fn still(model: Option<&str>) -> SceneFile {
    let parts = model.map(|model| vec![shape(model), Part::new(ANIMATION)]);
    around(parts)
}

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn shape(model: &str) -> Part {
    Part::new("shape")
        .with("form", text("Model"))
        .with("model", text(model))
}

/// A character that does what a graph says.
pub fn scene(model: Option<&str>, more: &[String], graph: Option<&str>) -> SceneFile {
    around(model.zip(graph).map(|(model, graph)| {
        let moves = Part::new(ANIMATION)
            .with("does", text("What a graph says"))
            .with("graph", text(graph))
            .with(
                "more",
                Value::List {
                    list: more.iter().map(|file| text(file)).collect(),
                },
            );
        vec![shape(model), moves]
    }))
}

/// A character on a ground with lines.
fn around(character: Option<Vec<Part>>) -> SceneFile {
    let mut scene = SceneFile::default();
    // The first one, so that `character` finds it.
    if let Some(parts) = character {
        scene.add(NAME, None, parts);
    }
    let sun = Part::new("sun")
        .with("strength", Value::Number(1.1))
        .with("sky", Value::Vector([0.45, 0.52, 0.62]));
    let sun = scene.add("Sun", None, vec![sun]);
    put(
        &mut scene,
        sun,
        Place {
            rotation: [-46.0, 150.0, 0.0],
            ..Place::default()
        },
    );
    let look = |form: &str, color: [f32; 3]| {
        Part::new("shape")
            .with("form", Value::Text(form.into()))
            .with("color", Value::Vector(color))
            .with("roughness", Value::Number(0.95))
    };
    let ground = vec![look("Plane", [0.2, 0.24, 0.26]), Part::new("collider")];
    let ground = scene.add("Ground", None, ground);
    let wide = 2.0 * LINES;
    // Its edge is too far away to be seen.
    let ground_wide = 600.0;
    put(
        &mut scene,
        ground,
        Place {
            scale: [ground_wide, 1.0, ground_wide],
            ..Place::default()
        },
    );
    let count = LINES as i32 / 2;
    for i in -count..=count {
        let at = (i * 2) as f32;
        for (position, scale) in [
            ([at, 0.0, 0.0], [0.03, 0.004, wide]),
            ([0.0, 0.0, at], [wide, 0.004, 0.03]),
        ] {
            let line = scene.add("Line", None, vec![look("Box", [0.32, 0.37, 0.4])]);
            put(
                &mut scene,
                line,
                Place {
                    position,
                    scale,
                    ..Place::default()
                },
            );
        }
    }
    scene
}

const NAME: &str = "Character";

fn put(scene: &mut SceneFile, id: ObjectId, place: Place) {
    if let Some(object) = scene.get_mut(id) {
        object.place = place;
    }
}

/// The character of the preview.
pub fn character(world: &World) -> Option<Entity> {
    let shown = world.get_resource::<Shown>()?;
    let first = shown.file().objects().first()?;
    shown.entity(first.id).filter(|_| first.name == NAME)
}

/// True once for each new world, when its character is awake.
pub fn is_new(world: &mut World) -> bool {
    let is_awake = character(world).is_some_and(|c| world.get::<Figure>(c).is_some());
    let has_model = character(world).is_some();
    let mut drive = world.resource_mut::<Drive>();
    // A graph with a mistake wakes nobody, but the next change may.
    let is_new = (is_awake || has_model) && !drive.is_known;
    drive.is_known |= is_new;
    is_new
}

/// Says how fast the character goes and turns, and where it is seen.
pub fn drive(world: &mut World, [speed, turn]: [f64; 2]) -> Option<Vec3> {
    let mut drive = world.resource_mut::<Drive>();
    (drive.speed, drive.turn) = (speed as f32, turn as f32);
    let entity = character(world)?;
    let fraction = world.resource::<FrameTime>().fraction;
    let now = *world.get::<Transform>(entity)?;
    let seen = match world.get::<Smooth>(entity) {
        Some(smooth) => smooth.seen((Sector::ORIGIN, now), fraction).1,
        None => now,
    };
    Some(seen.translation + Vec3::Y * 0.95)
}

fn go(world: &mut World) {
    let Some(entity) = character(world) else {
        return;
    };
    let tick = world.resource::<TickTime>().delta.as_secs_f32();
    let drive = world.resource::<Drive>();
    let (speed, turn) = (drive.speed, drive.turn.to_radians());
    if world.get::<Smooth>(entity).is_none() {
        world.entity_mut(entity).insert(Smooth::default());
    }
    if speed == 0.0 && turn == 0.0 {
        return;
    }
    let Some(mut at) = world.get_mut::<Transform>(entity) else {
        return;
    };
    at.rotation = (Quat::from_rotation_y(turn * tick) * at.rotation).normalize();
    let ahead = at.rotation * Vec3::NEG_Z;
    at.translation += ahead * speed * tick;
    let far = at.translation;
    let back = Vec3::new(whole(far.x), 0.0, whole(far.z));
    if back != Vec3::ZERO {
        at.translation -= back;
        world.entity_mut(entity).insert(Smooth::default());
    }
}

/// How far to go back, if it is too far away.
fn whole(at: f32) -> f32 {
    if at.abs() > FAR {
        FAR * at.signum()
    } else {
        0.0
    }
}

/// Whether a model has a skeleton or shapes of a face, as far as its description says. The rest of
/// the file is not read, as it can be large.
pub fn can_move(path: &Path) -> bool {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(path)?;
        let mut text = Vec::new();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
        {
            // Magic, version and length, then the length and kind of the description.
            let mut head = [0; 20];
            file.read_exact(&mut head)?;
            let length = u32::from_le_bytes([head[12], head[13], head[14], head[15]]);
            file.take(length.into()).read_to_end(&mut text)?;
        } else {
            file.read_to_end(&mut text)?;
        }
        Ok(text)
    };
    let has = |text: &[u8], key: &str| text.windows(key.len()).any(|w| w == key.as_bytes());
    read().is_ok_and(|text| has(&text, "\"skins\"") || has(&text, "\"targets\""))
}
