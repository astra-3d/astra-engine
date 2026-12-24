//! Effects in scenes and for scripts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use astra_engine_client::prelude::*;
use astra_engine_client::scene::{AddPart, Holds, PartKind, Property, Shown};
use astra_engine_client::script::Late;

use crate::{
    Attachment, Controls, EffectId, Handle, Parameters, Playback, Space, Start, Value, VfxAsset,
    VfxAssets,
};

/// The key of the part for effects.
pub const EFFECT: &str = "effect";

/// More files than this are not looked at, nor folders that lie deeper.
const MOST: usize = 256;
const DEEP: usize = 6;

/// The effects of the project, by their paths in it, such as `effects/embers.avfx`. They are
/// found once, before the first picture.
#[derive(Resource, Debug, Default)]
pub struct EffectFiles(HashMap<String, EffectId>);

impl EffectFiles {
    /// The number of an effect.
    pub fn get(&self, path: &str) -> Option<EffectId> {
        self.0.get(path).copied()
    }
}

/// An effect at the place of an entity, which it follows. It ends with the component.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Burns)]
pub struct Effect {
    /// The path of its file in the project.
    pub file: String,
    /// It begins as soon as it is there, and not only when a script says so.
    pub starts: bool,
    /// How many seconds of it are over when it begins.
    pub from: f32,
    /// How large its particles are. 1 is as in the file.
    pub size: f32,
    /// How bright it is. 1 is as in the file.
    pub strength: f32,
    /// Its colour is multiplied with this, in linear red, green and blue.
    pub color: [f32; 3],
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            file: String::new(),
            starts: true,
            from: 0.0,
            size: 1.0,
            strength: 1.0,
            color: [1.0; 3],
        }
    }
}

/// The effect that an entity has now.
#[derive(Component, Clone, Debug, Default)]
pub(crate) struct Burns {
    handle: Option<Handle>,
    file: String,
    has_begun: bool,
}

/// Effects for [`Me`]. Paths are those of files in the project. Without the
/// [gem](crate::VfxViewGem), as on a server, nothing of this is seen.
pub trait Effective {
    /// Shows an effect once at the place of the object, where it stays, also if the object goes:
    /// `me.play_effect("effects/hit.avfx")`. One that never ends by itself needs the part
    /// `Effect`, or it goes on for ever. False if there is no such effect.
    fn play_effect(&mut self, file: &str) -> bool;
    /// Begins the part `Effect` of the object, or begins it again.
    fn start_effect(&mut self);
    /// Ends the part `Effect` of the object.
    fn stop_effect(&mut self);
}

impl Effective for Me<'_> {
    fn play_effect(&mut self, file: &str) -> bool {
        let at = self.place();
        let id = self.resource::<EffectFiles>().and_then(|f| f.get(file));
        let tick = self.resource::<TickTime>().map_or(0, |t| t.tick);
        let Some(id) = id else {
            return false;
        };
        let playback = self.world().get_resource_mut::<Playback>();
        playback.is_some_and(|mut p| p.spawn(Start { id, at, tick }, 1).is_some())
    }

    fn start_effect(&mut self) {
        self.stop_effect();
        if let Some(mut burns) = self.get_mut::<Burns>() {
            burns.has_begun = false;
        }
        if let Some(mut effect) = self.get_mut::<Effect>() {
            effect.starts = true;
        }
    }

    fn stop_effect(&mut self) {
        let old = self.get_mut::<Burns>().and_then(|mut burns| {
            burns.has_begun = true;
            burns.handle.take()
        });
        if let (Some(old), Some(mut playback)) = (old, self.world().get_resource_mut::<Playback>())
        {
            playback.cancel(old);
        }
    }
}

/// The files with effects in a folder.
fn files(folder: &Path) -> Vec<PathBuf> {
    let (mut found, mut open) = (Vec::new(), vec![(folder.to_owned(), 0)]);
    while let Some((folder, deep)) = open.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name());
            let name = name.to_string_lossy();
            // Links could lead round in a circle.
            let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
            if is_folder {
                if deep < DEEP && !name.starts_with('.') && name != "target" {
                    open.push((path, deep + 1));
                }
            } else if name.ends_with(".avfx") {
                found.push(path);
            }
        }
    }
    found.sort();
    if found.len() > MOST {
        log::warn!("only {MOST} of {} effects can be used", found.len());
        found.truncate(MOST);
    }
    found
}

/// Reads the effects of the project, if the game has not said which ones there are.
pub(crate) fn find(world: &mut World) {
    if world.contains_resource::<VfxAssets>() || world.contains_resource::<VfxAsset>() {
        return;
    }
    let folder = world.get_resource::<Shown>().map(|s| s.folder().to_owned());
    let Some(folder) = folder.filter(|f| !f.as_os_str().is_empty()) else {
        return;
    };
    let (mut assets, mut known) = (VfxAssets::default(), EffectFiles::default());
    for path in files(&folder) {
        let id = EffectId(known.0.len() as u32 + 1);
        match VfxAsset::load(id, &path).and_then(|asset| assets.add(asset)) {
            Ok(()) => {
                let inside = path.strip_prefix(&folder).unwrap_or(&path);
                let parts = inside.iter().map(|p| p.to_string_lossy());
                known.0.insert(parts.collect::<Vec<_>>().join("/"), id);
            }
            Err(error) => log::warn!(file = %path.display(), "{error}"),
        }
    }
    world.insert_resource(assets);
    world.insert_resource(known);
}

type New<'a> = (Entity, &'a Effect, &'a mut Burns, &'a Sector, &'a Transform);

type IsNew = Or<(Changed<Effect>, Added<Transform>)>;

fn begin(
    files: Option<Res<EffectFiles>>,
    time: Res<TickTime>,
    mut playback: ResMut<Playback>,
    mut all: Query<New<'_>, IsNew>,
) {
    for (entity, effect, mut burns, sector, transform) in &mut all {
        if burns.file != effect.file {
            burns.file.clone_from(&effect.file);
            burns.has_begun = false;
            if let Some(old) = burns.handle.take() {
                playback.cancel(old);
            }
        }
        if !burns.has_begun && effect.starts && !effect.file.is_empty() {
            burns.has_begun = true;
            let id = files.as_ref().and_then(|f| f.get(&effect.file));
            let Some(id) = id else {
                log::warn!(file = effect.file, "there is no such effect");
                continue;
            };
            let over = f64::from(effect.from.max(0.0)) / time.delta.as_secs_f64().max(1e-6);
            let at = Position::new(*sector, transform.translation);
            let tick = time.tick.saturating_sub(over as u64);
            burns.handle = playback.spawn(Start { id, at, tick }, 1);
        }
        let parameters = Parameters::new(&[
            (
                "colour",
                Value::Rgb(effect.color.map(|c| c.clamp(0.0, 16.0))),
            ),
            ("strength", Value::Number(effect.strength.clamp(0.0, 8.0))),
            ("size", Value::Number(effect.size.clamp(0.01, 16.0))),
        ]);
        if let (Some(handle), Some(parameters)) = (burns.handle, parameters) {
            let attachment = Some(Attachment {
                entity,
                offset: Vec3::ZERO,
                space: Space::World,
            });
            playback.configure(
                handle,
                Controls {
                    parameters,
                    attachment,
                },
            );
        }
    }
}

fn end(gone: On<Remove<Effect>>, mut all: Query<&mut Burns>, mut playback: ResMut<Playback>) {
    if let Ok(mut burns) = all.get_mut(gone.entity)
        && let Some(handle) = std::mem::take(&mut *burns).handle
    {
        playback.cancel(handle);
    }
}

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "An effect that was made with Astra VFX.",
        Holds::File(&["avfx"]),
    ),
    Property::new(
        "starts",
        "At once",
        "It begins with the game. Otherwise a script says when.",
        Holds::Switch(true),
    ),
    Property::number(
        "size",
        "Size",
        "How large its particles are. 1 is as in the file.",
        1.0,
        (0.01, 16.0),
        "",
    ),
    Property::number(
        "strength",
        "Brightness",
        "1 is as in the file.",
        1.0,
        (0.0, 8.0),
        "",
    ),
    Property::new(
        "color",
        "Colour",
        "The colours of the file are multiplied with it.",
        Holds::Color([1.0; 3]),
    ),
];

pub(crate) fn add(app: &mut App) {
    app.add_part(PartKind::new(
        EFFECT,
        "Effect",
        "Fire, sparks, smoke or lightning at its place.",
        PROPERTIES,
        |set| Effect {
            file: set.text("file").to_owned(),
            starts: set.switch("starts"),
            from: 0.0,
            size: set.number("size"),
            strength: set.number("strength"),
            color: astra_engine_client::scene::linear(set.color("color")),
        },
    ))
    .add_systems(Update, begin.after(Late));
    app.world_mut().add_observer(end);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_effect_begins_in_its_middle_and_ends_with_its_entity() {
        let mut app = App::new();
        app.add_gem(crate::VfxGem).add_systems(Update, begin);
        app.world_mut().add_observer(end);
        let mut files = EffectFiles::default();
        files.0.insert("effects/fire.avfx".into(), EffectId(1));
        app.insert_resource(files);
        app.run_ticks(60).unwrap();
        let effect = Effect {
            file: "effects/fire.avfx".into(),
            from: 0.5,
            ..Effect::default()
        };
        let place = (Sector::ORIGIN, Transform::at(Vec3::X));
        let entity = app.world_mut().spawn((effect, place)).id();
        app.world_mut().run_schedule(Update);
        let tick = app.world().resource::<TickTime>().tick;
        let half = (0.5 / app.world().resource::<TickTime>().delta.as_secs_f64()) as u64;
        let playback = app.world().resource::<Playback>();
        let starts: Vec<u64> = playback
            .requests()
            .map(|(_, start, _)| start.tick)
            .collect();
        assert_eq!(starts, [tick - half]);
        app.world_mut().despawn(entity);
        assert!(app.world().resource::<Playback>().is_empty());
    }
}
