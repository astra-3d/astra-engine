//! Saved games: the whole game as it is, to go on with it another time.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use ae_app::GameSpeed;
use ae_core::log;
use ae_ecs::entity::EntityHashMap;
use ae_ecs::prelude::*;
use ae_scene::{More, Opened, Part, PartKinds, Resumed, SceneFile, Session, Shown};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::message;
use crate::run::{AllKeep, Keeps, Live, Next, NextScene, Resting};
use crate::store::{Saves, replace};
use crate::{Me, SceneOpened, Script};

/// The newest form of the files. Those of later versions of the engine are left alone.
const VERSION: u32 = 1;

/// A game that was saved, for a list to choose from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGame {
    /// Under which name.
    pub name: String,
    /// What the game has said about it, such as "Chapter 3".
    pub about: String,
    /// The path of its scene.
    pub scene: String,
    /// When it was saved, in seconds since 1970. [`when`](Self::when) is easier to use.
    pub seconds: u64,
    version: u32,
}

impl SavedGame {
    /// When it was saved.
    pub fn when(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.seconds)
    }
}

/// Said to everybody when a game was saved, with its name. For a sign on the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSaved(pub String);

/// The second line of the file. The first is a [`SavedGame`], so a list is made without the rest.
#[derive(Serialize, Deserialize)]
struct Body {
    values: BTreeMap<String, Json>,
    session: Session,
}

#[derive(Resource, Default)]
pub(crate) struct Games {
    /// What belongs to the game that is played now.
    pub values: BTreeMap<String, Json>,
    /// A name and what is said about it.
    wish: Option<(String, String)>,
    writer: Option<JoinHandle<()>>,
    /// In place of files, if there is no folder for them.
    memory: BTreeMap<String, String>,
}

impl Games {
    fn wait(&mut self) {
        if let Some(writer) = self.writer.take() {
            _ = writer.join();
        }
    }
}

impl Drop for Games {
    fn drop(&mut self) {
        self.wait();
    }
}

fn folder(world: &World) -> Option<PathBuf> {
    let saves = world.get_resource::<Saves>()?.path()?;
    Some(saves.parent()?.join("games"))
}

/// The file of a game. Any name works on any system, and two names never have the same file.
fn file(world: &World, name: &str) -> Option<PathBuf> {
    use std::fmt::Write;
    let mut safe = String::new();
    for byte in name.bytes() {
        // No capitals, as some systems take them for the same.
        if byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b' ' | b'-') {
            safe.push(byte.into());
        } else {
            _ = write!(safe, "%{byte:02X}");
        }
    }
    Some(folder(world)?.join(format!("game {safe}.json")))
}

#[doc(hidden)]
pub fn keep<T: Serialize>(name: &str, value: &T, all: &mut More) {
    match serde_json::to_value(value) {
        Ok(value) => _ = all.insert(name.into(), value),
        Err(error) => log::error!(field = name, "this cannot be saved: {error}"),
    }
}

#[doc(hidden)]
pub fn bring_back<T: DeserializeOwned>(name: &str, value: &mut T, all: &More) {
    if let Some(saved) = all.get(name) {
        match T::deserialize(saved) {
            Ok(saved) => *value = saved,
            Err(error) => {
                log::warn!(
                    field = name,
                    "this has changed since the game was saved: {error}"
                );
            }
        }
    }
}

/// What a saved game knows about one script.
#[derive(Default, Serialize, Deserialize)]
struct Kept {
    /// Settings that the script has changed itself.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    set: BTreeMap<String, ae_scene::Value>,
    /// Fields with `#[saved]`.
    #[serde(default, skip_serializing_if = "More::is_empty")]
    own: More,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rests: bool,
}

/// How saved games reach a kind of script.
pub(crate) fn keeps<S: Script>() -> Keeps {
    Keeps {
        name: S::NAME,
        save: save_all::<S>,
        load: load_one::<S>,
    }
}

fn save_all<S: Script>(world: &mut World, all: &mut EntityHashMap<More>) {
    let mut found = world.query::<(Entity, &Live<S>)>();
    let world = &*world;
    let kind = world
        .get_resource::<PartKinds>()
        .and_then(|k| k.get(S::NAME));
    let mut now = Vec::new();
    for (entity, live) in found.query(world).iter() {
        let (Some(script), Some(kind)) = (&live.script, kind) else {
            continue;
        };
        let mut kept = Kept {
            rests: live.is_resting,
            ..Kept::default()
        };
        script.keep(&mut kept.own);
        now.clear();
        script.write(&mut now);
        let part = ae_scene::part(world, entity, S::NAME);
        let settings = part.map(|part| kind.read(part));
        for (key, value) in now.drain(..) {
            let is_set = settings.and_then(|s| s.value(key)).as_ref() == Some(&value);
            if !is_set && value.is_finite() {
                kept.set.insert(key.into(), value);
            }
        }
        if !kept.rests && kept.set.is_empty() && kept.own.is_empty() {
            continue;
        }
        if let Ok(kept) = serde_json::to_value(kept) {
            all.entry(entity).or_default().insert(S::NAME.into(), kept);
        }
    }
}

fn load_one<S: Script>(world: &mut World, entity: Entity, kept: &Json) {
    let kept = match Kept::deserialize(kept) {
        Ok(kept) => kept,
        Err(error) => {
            log::warn!(script = S::NAME, "a saved script cannot be read: {error}");
            return;
        }
    };
    let kinds = world.get_resource::<PartKinds>();
    let Some(kind) = kinds.and_then(|k| k.get(S::NAME)).cloned() else {
        return;
    };
    let Some(mut part) = ae_scene::part(world, entity, S::NAME).cloned() else {
        return;
    };
    part.settings.extend(kept.set);
    let Some(mut live) = world.get_mut::<Live<S>>(entity) else {
        return;
    };
    live.is_resting = kept.rests;
    if let Some(script) = &mut live.script {
        script.read(&kind.read(&part));
        script.bring_back(&kept.own);
    }
}

/// Under this name are the parts of an object that were turned off. No script has it.
const OFF: &str = "#off";

/// Saves the game if somebody has asked for it. No script runs now.
pub(crate) fn save(world: &mut World) {
    let Some((name, about)) = world.resource_mut::<Games>().wish.take() else {
        return;
    };
    let mut more = EntityHashMap::default();
    for keeps in world.resource::<AllKeep>().0.clone() {
        (keeps.save)(world, &mut more);
    }
    let mut resting = world.query::<(Entity, &Resting)>();
    for (entity, resting) in resting.iter(world).filter(|(_, r)| !r.0.is_empty()) {
        let own: &mut More = more.entry(entity).or_default();
        own.insert(OFF.into(), json!(resting.0));
    }
    let session = Session::of(world, more);
    let values = world.resource::<Games>().values.clone();
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let head = SavedGame {
        name: name.clone(),
        about,
        scene: world
            .get_resource::<Opened>()
            .map_or(String::new(), |o| o.0.clone()),
        seconds: now.map_or(0, |n| n.as_secs()),
        version: VERSION,
    };
    let text = move || -> serde_json::Result<String> {
        let body = serde_json::to_string(&Body { values, session })?;
        Ok(format!("{}\n{body}\n", serde_json::to_string(&head)?))
    };
    let path = file(world, &name);
    let mut games = world.resource_mut::<Games>();
    games.wait();
    match path {
        Some(path) => {
            games.writer = Some(std::thread::spawn(move || {
                let done = text().map_err(io::Error::from);
                if let Err(error) = done.and_then(|text| replace(&path, &text)) {
                    log::error!(file = %path.display(), "the game could not be saved: {error}");
                }
            }));
        }
        None => match text() {
            Ok(text) => _ = games.memory.insert(name.clone(), text),
            Err(error) => log::error!("the game could not be saved: {error}"),
        },
    }
    message::tell(world, None, GameSaved(name));
}

fn head(text: &str) -> Option<SavedGame> {
    let head: SavedGame = serde_json::from_str(text.lines().next()?).ok()?;
    (head.version == VERSION).then_some(head)
}

fn read(world: &mut World, name: &str) -> io::Result<(SavedGame, Body)> {
    let path = file(world, name);
    let mut games = world.resource_mut::<Games>();
    games.wait();
    let text = match path {
        Some(path) => fs::read_to_string(path)?,
        None => (games.memory.get(name).cloned()).ok_or(io::ErrorKind::NotFound)?,
    };
    let head = head(&text).ok_or_else(|| io::Error::other("it is of another version"))?;
    let body = text.lines().nth(1).unwrap_or_default();
    Ok((head, serde_json::from_str(body)?))
}

/// Goes on with a saved game. Nothing changes if it cannot be used.
pub(crate) fn load(world: &mut World, name: &str) {
    let read = read(world, name).and_then(|(head, body)| {
        let shown = world.get_resource_or_init::<Shown>();
        let file = if head.scene.is_empty() {
            shown.source().clone()
        } else {
            // Players pass saved games on, and none of them may open files of somebody else.
            let mut parts = Path::new(&head.scene).components();
            if !parts.all(|part| matches!(part, Component::Normal(_))) {
                return Err(io::Error::other("its scene is not in the game"));
            }
            let file = SceneFile::read(shown.folder().join(&head.scene));
            file.map_err(|error| io::Error::other(error.to_string()))?
        };
        Ok((head, body, file))
    });
    let (head, body, file) = match read {
        Ok(all) => all,
        Err(error) => {
            log::error!(game = name, "this game cannot be loaded: {error}");
            return;
        }
    };
    message::forget(world);
    world.insert_resource(GameSpeed::default());
    world.resource_mut::<Games>().values = body.values;
    let keeps = world.resource::<AllKeep>().0.clone();
    body.session.resume(world, &file, |world, entity, more| {
        for (name, kept) in more {
            if name == OFF {
                let off = Vec::<Part>::deserialize(&kept).unwrap_or_default();
                world.entity_mut(entity).insert(Resting(off));
            } else if let Some(keeps) = keeps.iter().find(|k| k.name == name) {
                (keeps.load)(world, entity, &kept);
            }
        }
    });
    world.insert_resource(Opened(head.scene.clone()));
    message::tell(world, None, SceneOpened(head.scene));
}

impl Me<'_> {
    /// Saves the whole game under a name, once all scripts have run: the scene, which objects are
    /// gone, where the others are, those that were made, their parts, and of each script all
    /// settings and the fields with `#[saved]`. `about` is for the list of
    /// [`saved_games`](Self::saved_games), such as "Chapter 3".
    ///
    /// ```
    /// use ae_script::{Me, Script, script};
    ///
    /// script! {
    ///     /// Gives its gold once.
    ///     pub struct Chest {
    ///         /// How much is in it.
    ///         gold: u32 = 10,
    ///         #[saved]
    ///         is_open: bool,
    ///     }
    /// }
    ///
    /// impl Script for Chest {
    ///     fn on_mouse_click(&mut self, me: &mut Me) {
    ///         if !self.is_open {
    ///             self.is_open = true;
    ///             me.save_game("Slot 1", "The chest is open");
    ///         }
    ///     }
    /// }
    /// ```
    ///
    /// The file is written in the background and replaced as a whole. Everybody who listens to
    /// [`GameSaved`] is told.
    pub fn save_game(&mut self, name: &str, about: &str) {
        let wish = (name.to_owned(), about.to_owned());
        self.world().resource_mut::<Games>().wish = Some(wish);
    }

    /// Goes on with a saved game, once all scripts have run. All scripts begin anew, with the
    /// values that were saved: [`is_resumed`](Self::is_resumed) tells their `start` about it.
    /// If the game cannot be used, the console explains it, and nothing else happens.
    pub fn load_game(&mut self, name: &str) {
        self.world().resource_mut::<NextScene>().0 = Some(Next::Saved(name.into()));
    }

    /// All games that were saved, the newest first. It looks at the disk, so do it when a menu
    /// opens and not in every frame.
    pub fn saved_games(&mut self) -> Vec<SavedGame> {
        let folder = folder(self.peek());
        let mut games = self.world().resource_mut::<Games>();
        games.wait();
        let mut all: Vec<SavedGame> = match folder {
            Some(folder) => (fs::read_dir(folder).into_iter().flatten().flatten())
                .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
                .filter_map(|entry| {
                    let mut line = String::new();
                    let file = fs::File::open(entry.path()).ok()?;
                    io::BufRead::read_line(&mut io::BufReader::new(file), &mut line).ok()?;
                    head(&line)
                })
                .collect(),
            None => games.memory.values().filter_map(|t| head(t)).collect(),
        };
        all.sort_by(|a, b| (b.seconds, &a.name).cmp(&(a.seconds, &b.name)));
        all
    }

    /// Deletes a saved game for good. False if there is none.
    pub fn delete_game(&mut self, name: &str) -> bool {
        let path = file(self.peek(), name);
        let mut games = self.world().resource_mut::<Games>();
        games.wait();
        match path {
            Some(path) => fs::remove_file(path).is_ok(),
            None => games.memory.remove(name).is_some(),
        }
    }

    /// Begins a new game with a scene: nothing is [remembered](Self::remembered) any more, and
    /// what was [kept](Self::keep) goes too.
    pub fn new_game(&mut self, scene: &str) {
        self.world().resource_mut::<NextScene>().0 = Some(Next::Anew(scene.into()));
    }

    /// Whether the object was there already when the game was saved that goes on now. Then it has
    /// what it needs, and its `start` must not give it once more:
    ///
    /// ```
    /// # fn start(me: &mut ae_script::Me) {
    /// if !me.is_resumed() {
    ///     me.spawn("Guard", me.position());
    /// }
    /// # }
    /// ```
    pub fn is_resumed(&self) -> bool {
        self.get::<Resumed>().is_some()
    }

    /// Remembers a value in all scenes of this game, such as the chapter or what was said to whom.
    /// It is in [saved games](Self::save_game). For what belongs to the player and not to one
    /// game, such as how loud it is, use [`save`](Self::save).
    pub fn remember<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) {
        match serde_json::to_value(value) {
            Ok(value) => {
                let mut games = self.world().resource_mut::<Games>();
                games.values.insert(key.into(), value);
            }
            Err(error) => log::error!(key, "this cannot be remembered: {error}"),
        }
    }

    /// What this game [remembers](Self::remember) under a name. Nothing if there is none, or if
    /// it is something else than what is asked for.
    pub fn remembered<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        T::deserialize(self.resource::<Games>()?.values.get(key)?).ok()
    }
}
