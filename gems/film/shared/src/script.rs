//! What scenes and scripts can do with films.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property, Shown};

use crate::{Film, Reel};

/// The key of the part for films.
pub const FILM: &str = "film";

/// Scripts hear this when a film comes to one of its marks. Everybody does who
/// [listens](Me::listen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    /// The name of the mark.
    pub name: String,
    /// The object that plays the film.
    pub film: Entity,
}

/// Scripts hear this when a film has come to its end, or was [skipped](Filmed::skip_film), but not
/// if it was stopped. Everybody does who [listens](Me::listen).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilmEnded {
    /// The object that played it.
    pub film: Entity,
}

/// Films for [`Me`]. An object plays one film at a time.
pub trait Filmed {
    /// Plays a film of the project from its beginning: `me.play_film("films/intro.afilm")`. False
    /// if it cannot be read.
    fn play_film(&mut self, file: &str) -> bool;
    /// Plays the film of the part `Film` from its beginning. False if there is none.
    fn start_film(&mut self) -> bool;
    /// Ends the film where it is.
    fn stop_film(&mut self);
    /// Goes to the end of the film at once. All marks up to there are told, so that a game does
    /// not miss anything if the player does not want to see it.
    fn skip_film(&mut self);
    /// Lets the film stand still, or go on.
    fn pause_film(&mut self, waits: bool);
    /// At which second the film is. None if none is played.
    fn film_time(&self) -> Option<f32>;
    /// Goes to a second of the film.
    fn seek_film(&mut self, seconds: f32);
    /// Whether any film with cameras is played, so that a player should not be asked for
    /// anything.
    fn is_film_on(&mut self) -> bool;
}

/// Films that were read, by their file and when it was changed.
type Known = HashMap<(PathBuf, Option<SystemTime>), Option<Arc<Reel>>>;

#[derive(Resource, Default)]
pub(crate) struct Library(Known);

/// The file of the part.
#[derive(Component, Clone, Debug, PartialEq)]
struct Part(PathBuf);

fn read(world: &mut World, path: &Path) -> Option<Arc<Reel>> {
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let key = (path.to_owned(), changed);
    let known = world.get_resource_or_init::<Library>().into_inner();
    let read = || {
        let reel = Reel::read(path);
        let reel = reel.inspect_err(|error| log::error!(file = %path.display(), "{error}"));
        reel.ok().map(Arc::new)
    };
    known.0.entry(key).or_insert_with(read).clone()
}

fn play(world: &mut World, entity: Entity, path: &Path) -> bool {
    let Some(reel) = read(world, path) else {
        return false;
    };
    Film::end(world, entity);
    let Ok(mut entity) = world.get_entity_mut(entity) else {
        return false;
    };
    entity.insert(Film::new(reel));
    true
}

impl Filmed for Me<'_> {
    fn play_film(&mut self, file: &str) -> bool {
        let folder = self.resource::<Shown>().map(|s| s.folder().to_owned());
        let path = folder.unwrap_or_default().join(file);
        let entity = self.entity();
        play(self.world(), entity, &path)
    }

    fn start_film(&mut self) -> bool {
        let Some(Part(path)) = self.get::<Part>().cloned() else {
            return false;
        };
        let entity = self.entity();
        play(self.world(), entity, &path)
    }

    fn stop_film(&mut self) {
        let entity = self.entity();
        Film::end(self.world(), entity);
    }

    fn skip_film(&mut self) {
        if let Some(mut film) = self.get_mut::<Film>() {
            film.skip();
        }
    }

    fn pause_film(&mut self, waits: bool) {
        if let Some(mut film) = self.get_mut::<Film>() {
            film.run(!waits);
        }
    }

    fn film_time(&self) -> Option<f32> {
        self.get::<Film>().map(Film::time)
    }

    fn seek_film(&mut self, seconds: f32) {
        if let Some(mut film) = self.get_mut::<Film>() {
            film.seek(seconds);
        }
    }

    fn is_film_on(&mut self) -> bool {
        let world = self.world();
        let mut films = world.query::<&Film>();
        films.iter(world).any(|f| !f.reel().shots.is_empty())
    }
}

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "The film. Double click on it in the files to change it.",
        Holds::File(&[crate::REEL]),
    ),
    Property::new(
        "starts",
        "At once",
        "It begins with the game. Otherwise a script says when.",
        Holds::Switch(true),
    ),
];

pub(crate) fn add(app: &mut App) {
    app.init_resource::<Library>().add_part(PartKind::with(
        FILM,
        "Film",
        "Plays a film: cameras, characters, sounds and effects on one timeline.",
        PROPERTIES,
        |world, entity, set, folder| {
            let file = set.text("file");
            if file.is_empty() {
                Film::end(world, entity);
                world.entity_mut(entity).remove::<Part>();
                return;
            }
            let path = folder.join(file);
            let part = Part(path.clone());
            if world.get::<Part>(entity) == Some(&part) {
                return;
            }
            world.entity_mut(entity).insert(part);
            if set.switch("starts") {
                play(world, entity, &path);
            }
        },
        |world, entity| {
            Film::end(world, entity);
            world.entity_mut(entity).remove::<Part>();
        },
    ));
}
