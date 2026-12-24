//! Cameras, sounds and effects.

use std::collections::HashMap;
use std::sync::Arc;

use ae_gem_film::{Film, Reel, Seen, Who};
use astra_engine_client::prelude::*;

/// What is there because of films.
#[derive(Resource, Default)]
pub(crate) struct Shows {
    films: HashMap<Entity, Show>,
    next: u32,
    /// The camera that is somewhere else, and one that was made because there was none.
    camera: Option<Entity>,
    own: Option<Entity>,
}

/// What is there because of one film.
struct Show {
    reel: Arc<Reel>,
    jumped: u32,
    /// When it began, for no other one.
    number: u32,
    sounds: Vec<Option<Entity>>,
    effects: Vec<Option<Entity>>,
}

fn clear(world: &mut World, all: &mut [Option<Entity>]) {
    for entity in all.iter_mut().filter_map(Option::take) {
        _ = world.try_despawn(entity);
    }
}

/// Where somebody is seen in this frame, in metres from the middle of the world.
fn place(world: &World, entity: Entity, fraction: f32) -> Option<(Vec3, Quat)> {
    let own = world.get_entity(entity).ok()?;
    let now = (*own.get::<Sector>()?, *own.get::<Transform>()?);
    let seen = own
        .get::<Smooth>()
        .map_or(now, |smooth| smooth.seen(now, fraction));
    let at = Position::new(seen.0, seen.1.translation) - Position::default();
    Some((at, seen.1.rotation))
}

/// The film whose cameras are seen: its number, its entity, what is in it, its time, and the camera.
type Best = (u32, Entity, Arc<Reel>, f32, Seen);

/// Everything that is asked about one film in a frame.
struct Now<'a> {
    film: Entity,
    reel: &'a Reel,
    time: f32,
    fraction: f32,
}

impl Now<'_> {
    fn place(&self, world: &mut World, who: Option<&Who>) -> Option<Vec3> {
        let entity = who?.find(world, self.film)?;
        place(world, entity, self.fraction).map(|(at, _)| at)
    }

    /// How a camera sees. None is that of the game.
    fn view(&self, world: &mut World, camera: Option<usize>, game: Elsewhere) -> Elsewhere {
        let Some(camera) = camera.map(|i| &self.reel.cameras[i]) else {
            return game;
        };
        let follows = self.place(world, camera.follows.as_ref());
        let goal = self.place(world, camera.looks_at.as_ref());
        let (at, turn, angle) = camera.pose(self.time, follows, goal);
        let at = Position::new(Sector::ORIGIN, at);
        Elsewhere {
            camera: Camera {
                fov_y: angle.to_radians(),
                ..game.camera
            },
            sector: at.sector,
            transform: Transform {
                rotation: turn,
                ..Transform::at(at.local)
            },
        }
    }
}

fn mix(from: Elsewhere, to: Elsewhere, part: f32) -> Elsewhere {
    let start = from.transform.translation + from.sector.way_from(to.sector);
    let at = start.lerp(to.transform.translation, part);
    let at = Position::new(to.sector, at);
    let turn = from.transform.rotation.slerp(to.transform.rotation, part);
    let angle = from.camera.fov_y + (to.camera.fov_y - from.camera.fov_y) * part;
    Elsewhere {
        camera: Camera {
            fov_y: angle,
            ..to.camera
        },
        sector: at.sector,
        transform: Transform {
            rotation: turn,
            ..Transform::at(at.local)
        },
    }
}

/// Goes over to the camera of a film, or back to that of the game.
fn shoot(world: &mut World, shows: &mut Shows, seen: Option<(Now<'_>, Seen)>) {
    let mut cameras = world.query_filtered::<Entity, With<Camera>>();
    let first = cameras.iter(world).next();
    if let Some(old) = shows
        .camera
        .take_if(|c| seen.is_none() || first != Some(*c))
        && let Ok(mut old) = world.get_entity_mut(old)
    {
        old.remove::<Elsewhere>();
    }
    let Some((now, seen)) = seen else {
        if let Some(own) = shows.own.take() {
            _ = world.try_despawn(own);
        }
        return;
    };
    let entity = first.unwrap_or_else(|| {
        let camera = world.spawn((Camera::default(), Sector::ORIGIN, Transform::IDENTITY));
        *shows.own.insert(camera.id())
    });
    let own = world.entity(entity);
    let sector = own.get::<Sector>().copied().unwrap_or_default();
    let transform = own.get::<Transform>().copied().unwrap_or_default();
    let smooth = own.get::<Smooth>();
    let (sector, transform) = smooth.map_or((sector, transform), |smooth| {
        smooth.seen((sector, transform), now.fraction)
    });
    let game = Elsewhere {
        camera: own.get::<Camera>().copied().unwrap_or_default(),
        sector,
        transform,
    };
    let mut view = now.view(world, seen.now, game);
    if let Some(before) = seen.before {
        view = mix(now.view(world, before, game), view, seen.part);
    }
    world.entity_mut(entity).insert(view);
    shows.camera = Some(entity);
}

/// Brings what is seen and heard in step with the time of all films.
pub(crate) fn show(world: &mut World, films: &mut QueryState<(Entity, &Film)>) {
    world.resource_scope(|world, mut shows: Mut<Shows>| {
        let shows = &mut *shows;
        if shows.films.is_empty() && films.iter(world).next().is_none() {
            return;
        }
        shows.films.retain(|entity, show| {
            let stays = world.get::<Film>(*entity).is_some();
            if !stays {
                clear(world, &mut show.sounds);
                clear(world, &mut show.effects);
            }
            stays
        });
        let fraction = world.resource::<FrameTime>().fraction;
        let tick = world.resource::<TickTime>().delta.as_secs_f32();
        let all = films.iter(world);
        let all = all.map(|(entity, film)| {
            let (reel, time) = (Arc::clone(film.reel()), film.seen(fraction, tick));
            (entity, reel, time, film.jumped(), film.runs())
        });
        let mut best: Option<Best> = None;
        for (film, reel, time, jumped, runs) in all.collect::<Vec<_>>() {
            let show = shows.films.entry(film).or_insert_with(|| {
                shows.next += 1;
                Show {
                    reel: Arc::clone(&reel),
                    jumped,
                    number: shows.next,
                    sounds: Vec::new(),
                    effects: Vec::new(),
                }
            });
            let is_other = !Arc::ptr_eq(&show.reel, &reel) || show.jumped != jumped;
            if is_other {
                clear(world, &mut show.effects);
            }
            // What stands still is not heard.
            if is_other || !runs {
                clear(world, &mut show.sounds);
            }
            show.reel = Arc::clone(&reel);
            show.jumped = jumped;
            show.sounds.resize(reel.sounds.len(), None);
            show.effects.resize(reel.effects.len(), None);
            #[cfg(any(feature = "audio", feature = "vfx"))]
            let now = Now {
                film,
                reel: &reel,
                time,
                fraction,
            };
            #[cfg(feature = "audio")]
            if runs {
                things::sounds(world, &now, &mut show.sounds);
            }
            #[cfg(feature = "vfx")]
            things::effects(world, &now, &mut show.effects);
            let number = show.number;
            if let Some(seen) = reel.seen(time)
                && best.as_ref().is_none_or(|(n, ..)| *n < number)
            {
                best = Some((number, film, Arc::clone(&reel), time, seen));
            }
        }
        let seen = best.as_ref().map(|(_, film, reel, time, seen)| {
            let now = Now {
                film: *film,
                reel,
                time: *time,
                fraction,
            };
            (now, *seen)
        });
        shoot(world, shows, seen);
    });
}

#[cfg(any(feature = "audio", feature = "vfx"))]
mod things {
    use super::Now;
    use astra_engine_client::prelude::*;

    /// Lets something be there while it is its time, at its place.
    fn keep(
        world: &mut World,
        entity: &mut Option<Entity>,
        is_on: bool,
        at: Vec3,
        make: impl FnOnce(&mut World) -> Entity,
    ) {
        if !is_on {
            if let Some(old) = entity.take() {
                _ = world.try_despawn(old);
            }
            return;
        }
        let entity = *entity.get_or_insert_with(|| make(world));
        let at = Position::new(Sector::ORIGIN, at);
        let new = (at.sector, Transform::at(at.local));
        // Whoever ended it early does not get it back.
        if let Ok(mut own) = world.get_entity_mut(entity)
            && (own.get::<Transform>() != Some(&new.1) || own.get::<Sector>() != Some(&new.0))
        {
            own.insert(new);
        }
    }

    #[cfg(feature = "audio")]
    pub(super) fn sounds(world: &mut World, now: &Now<'_>, all: &mut [Option<Entity>]) {
        use ae_gem_audio_client::{Mix, Speaker};
        for (entity, sound) in all.iter_mut().zip(&now.reel.sounds) {
            let since = now.time - sound.at;
            let is_on = since >= 0.0 && since < sound.long && !sound.file.is_empty();
            let at = now.place(world, sound.from.as_ref()).unwrap_or_default();
            keep(world, entity, is_on, at, |world| {
                let shown = world.get_resource::<astra_engine_client::scene::Shown>();
                let folder = shown.map(|s| s.folder().to_owned()).unwrap_or_default();
                let speaker = Speaker {
                    file: Some(folder.join(&sound.file).into()),
                    volume: sound.volume,
                    speed: 1.0,
                    is_loop: false,
                    starts: true,
                    from: since,
                    mix: Mix::Effects,
                    range: sound.from.is_some().then_some([3.0, 60.0]),
                };
                world.spawn(speaker).id()
            });
        }
    }

    #[cfg(feature = "vfx")]
    pub(super) fn effects(world: &mut World, now: &Now<'_>, all: &mut [Option<Entity>]) {
        use ae_gem_vfx_client::Effect;
        for (entity, effect) in all.iter_mut().zip(&now.reel.effects) {
            let since = now.time - effect.at;
            let is_on = since >= 0.0 && since < effect.long && !effect.file.is_empty();
            let on = effect.on.as_ref();
            let on = on.and_then(|who| who.find(world, now.film));
            let on = on.and_then(|on| super::place(world, on, now.fraction));
            let (at, turn) = on.unwrap_or_default();
            let at = at + turn * Vec3::from(effect.place);
            keep(world, entity, is_on, at, |world| {
                let effect = Effect {
                    file: effect.file.clone(),
                    from: since,
                    size: effect.size,
                    ..Effect::default()
                };
                world.spawn(effect).id()
            });
        }
    }
}
