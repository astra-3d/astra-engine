//! The scene in which a film is tried.

use std::sync::Arc;

use ae_editor::{Desk, Preview};
use ae_gem_animation::Animator;
use ae_gem_film::{Film, Reel, Who};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{Part, Patterns, SceneFile};

/// Parts that would do something by themselves. Scripts are left out too.
const ALIVE: [&str; 9] = [
    "body",
    "character",
    "joint",
    "traveller",
    "side",
    "senses",
    "squad",
    "sound",
    ae_gem_film::FILM,
];

/// The film that is tried.
#[derive(Component)]
struct Tried;

pub fn preview(desk: Desk) -> Preview {
    let preview = Preview::new(desk, SceneFile::default(), |_| {});
    preview.walk();
    preview
}

/// Whether a part stays when nothing but the film moves anything.
fn is_calm(part: &Part) -> bool {
    // Only scripts have names like types.
    !part.kind.starts_with(char::is_uppercase) && !ALIVE.contains(&part.kind.as_str())
}

/// A scene in which only the film does something.
pub fn calm(desk: Desk, scene: &SceneFile) -> SceneFile {
    let mut scene = Patterns::default().fill(scene, &desk.folder()).file;
    let ids: Vec<_> = scene.objects().iter().map(|o| o.id).collect();
    for id in ids {
        if let Some(object) = scene.get_mut(id) {
            object.parts.retain(is_calm);
        }
    }
    scene
}

/// The film as it is tried: nothing stays as it was moved, and it does not begin again.
fn tried(reel: &Reel) -> Arc<Reel> {
    Arc::new(Reel {
        repeats: false,
        goes_back: true,
        ..reel.clone()
    })
}

fn film(world: &mut World) -> Option<Entity> {
    let mut all = world.query_filtered::<Entity, With<Tried>>();
    all.iter(world).next()
}

/// Ends the film, so that everything is again as the scene says.
pub fn end(world: &mut World) {
    if let Some(entity) = film(world) {
        Film::end(world, entity);
    }
}

/// Another version of the film, from the time where the old one was.
pub fn change(world: &mut World, reel: &Reel) {
    let entity = film(world).unwrap_or_else(|| world.spawn(Tried).id());
    let reel = tried(reel);
    if let Some(mut film) = world.get_mut::<Film>(entity) {
        film.change(reel);
        return;
    }
    let mut film = Film::new(reel);
    film.stay(true);
    film.run(false);
    world.entity_mut(entity).insert(film);
}

/// Lets it stand at a time, or go on from there.
pub fn seek(world: &mut World, time: f32, runs: bool) {
    if let Some(entity) = film(world)
        && let Some(mut film) = world.get_mut::<Film>(entity)
    {
        film.seek(time);
        film.run(runs);
    }
}

/// Where the film is, and whether it goes on. None if there is none.
pub fn now(world: &mut World) -> Option<(f32, bool)> {
    let entity = film(world)?;
    let film = world.get::<Film>(entity)?;
    Some((film.time(), film.runs()))
}

/// Whether the game can play films at all.
pub fn can_play(world: &World) -> bool {
    let kinds = world.get_resource::<astra_engine_client::scene::PartKinds>();
    kinds.is_some_and(|k| k.get(ae_gem_film::FILM).is_some())
}

fn find(world: &mut World, who: &Who) -> Option<Entity> {
    let from = film(world)?;
    who.find(world, from)
}

/// Where somebody is, how it is turned, and how large it is.
pub fn place(world: &mut World, who: &Who) -> Option<(Vec3, Quat, Vec3)> {
    let entity = find(world, who)?;
    let own = world.entity(entity);
    let at = own.get::<Transform>()?;
    let sector = own.get::<Sector>().copied().unwrap_or_default();
    let place = Position::new(sector, at.translation) - Position::default();
    Some((place, at.rotation, at.scale))
}

/// The movements of somebody with how long they take, and whether it has a face.
pub fn motions(world: &mut World, who: &Who) -> Option<(Vec<(String, f32)>, bool)> {
    let entity = find(world, who)?;
    let motions = world.get::<Animator>(entity)?.motions();
    let all = motions.all.iter().map(|m| (m.full_name(), m.length));
    Some((all.collect(), !motions.shapes.is_empty()))
}
