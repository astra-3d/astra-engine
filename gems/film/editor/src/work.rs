//! The film that is open, and everything that the parts of the panel share.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use ae_editor::astra::Color;
use ae_editor::astra::reactive::{Signal, batch, signal, untrack};
use ae_editor::timeline::{self, Act, Form, Item, Line, Sheet};
use ae_editor::{Desk, Eye, Opened, Preview, Saved, kit};
use ae_gem_animation::{How, set};
use ae_gem_film::{Actor, FilmCamera, Mark as Moment, Reel, SEEN, Spark, Take, Who};
use astra_engine_client::math::Quat;
use astra_engine_client::prelude::{Position, Vec3, World};
use astra_engine_client::scene::{Holds, ObjectId, PartKinds, SceneFile, Value};

use crate::edit::{self, Mark, Track};
use crate::tried;

/// Steps after which models are there, so that the preview can stand still.
const SETTLE: u32 = 30;
/// Steps after which effects are seen again, when time has jumped.
const WARM: u32 = 12;
/// How near one is to what one looks at, in metres, when a camera is looked through.
const NEAR: f32 = 5.0;

/// A film as the file of a panel.
#[derive(Clone, PartialEq, Default)]
pub struct Doc(pub Reel);

impl Saved for Doc {
    fn text(&self) -> String {
        self.0.to_text()
    }
    fn read(text: &str) -> Result<Self, String> {
        Reel::from_text(text).map(Self).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Move,
    Turn,
}

/// What the preview shows.
#[derive(Clone, Default)]
struct Done {
    scene: Option<Rc<SceneFile>>,
    film: Option<Rc<Doc>>,
    time: f32,
    plays: bool,
}

/// Where something is, how it is turned, and how large it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub turn: Quat,
    pub size: Vec3,
}

/// Copies are the same one.
#[derive(Clone, Copy)]
pub struct Work {
    pub open: Opened<Doc>,
    pub desk: Desk,
    pub preview: Signal<Preview>,
    pub sheet: Sheet,
    pub tool: Signal<Tool>,
    pub plays: Signal<bool>,
    pub trouble: Signal<Option<String>>,
    /// The scene as it is tried, with everything out of patterns.
    pub scene: Signal<Rc<SceneFile>>,
    done: Signal<Done>,
    settle: Signal<u32>,
    /// The film before something was dragged on the timeline, and what was chosen.
    grabbed: Signal<Option<(Rc<Doc>, BTreeSet<Mark>)>>,
    /// What was copied, and the film that it is from.
    copied: Signal<Option<(Rc<Doc>, BTreeSet<Mark>)>>,
}

impl Work {
    pub fn new(desk: Desk) -> Self {
        Self {
            open: Opened::new(desk),
            desk,
            preview: signal(tried::preview(desk)),
            sheet: Sheet::default(),
            tool: signal(Tool::Move),
            plays: signal(false),
            trouble: signal(None),
            scene: signal(Rc::default()),
            done: signal(Done::default()),
            settle: signal(SETTLE),
            grabbed: signal(None),
            copied: signal(None),
        }
    }

    /// Called when another file was opened.
    pub fn begin(self) {
        batch(|| {
            self.sheet.reset();
            self.plays.set(false);
            self.settle.set(SETTLE);
        });
        // Where one sees what the first camera does.
        let eye = untrack(|| {
            let first = self.open.with(|d| d.0.cameras.first().cloned());
            first.map(|camera| {
                let scene = self.desk.scene();
                let place = |who: &Who| {
                    let of = scene.in_world(who.object.filter(|id| scene.get(*id).is_some())?);
                    Some(Vec3::from(of.translation))
                };
                let follows = camera.follows.as_ref().and_then(place);
                let goal = camera.looks_at.as_ref().and_then(place);
                let (at, turn, _) = camera.pose(0.0, follows, goal);
                let mut eye = Eye::standing(at, turn, NEAR);
                eye.distance *= 2.0;
                eye.orbit(0.5, 0.2);
                eye
            })
        });
        let preview = self.preview.get_untracked();
        if let Some(eye) = eye {
            preview.set_eye(eye);
        } else {
            let scene = untrack(|| self.desk.scene());
            let camera = scene.objects().iter().find(|o| o.part("camera").is_some());
            if let Some(camera) = camera {
                let at = scene.in_world(camera.id).to_scale_rotation_translation();
                preview.set_eye(Eye::standing(at.2, at.1, NEAR));
            }
        }
    }

    /// Whether the preview shows something else than it should. It is followed.
    pub fn is_behind(self) -> bool {
        let (scene, film) = (self.desk.scene(), self.open.get());
        let (time, plays) = (self.sheet.time.get(), self.plays.get());
        self.done.with(|done| {
            !done.scene.as_ref().is_some_and(|s| Rc::ptr_eq(s, &scene))
                || !done.film.as_ref().is_some_and(|f| Rc::ptr_eq(f, &film))
                || done.time != time
                || done.plays != plays
        })
    }

    /// Whether everything of the scene is there. It is followed.
    pub fn is_ready(self) -> bool {
        self.settle.get() <= WARM
    }

    /// Shows what it should.
    pub fn sync(self) {
        let done = self.done.get();
        let now = Done {
            scene: Some(self.desk.scene()),
            film: Some(self.open.get()),
            time: self.sheet.time.get(),
            plays: self.plays.get(),
        };
        let same = |a: &Option<Rc<SceneFile>>, b: &Option<Rc<SceneFile>>| match (a, b) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        };
        let preview = self.preview.get();
        if !same(&done.scene, &now.scene) {
            let scene = tried::calm(self.desk, &self.desk.scene());
            // What the film has moved must not be taken for the place in the scene.
            preview.world(tried::end);
            preview.update(scene.clone());
            self.scene.set(Rc::new(scene));
            self.settle.set(SETTLE);
        }
        let (film, time, plays) = (self.open.get(), now.time, now.plays);
        let is_new = done.film.is_none_or(|old| !Rc::ptr_eq(&old, &film));
        preview.world(|world| {
            if is_new || tried::now(world).is_none() {
                tried::change(world, &film.0);
            }
            tried::seek(world, time, plays);
        });
        // Effects need a few pictures until they are as they would be at that time.
        let is_on = |s: &Spark| time >= s.at && time < s.at + s.long;
        if film.0.effects.iter().any(is_on) {
            self.settle.update(|left| *left = (*left).max(WARM));
        }
        self.done.set(now);
        if plays || self.settle.get() > 0 {
            preview.run(true);
            return;
        }
        preview.run(false);
        // What is seen lies between the last two ticks.
        for _ in 0..2 {
            preview.advance(Duration::from_millis(17));
        }
    }

    /// Called after each step of the preview, which goes on by itself only while the film plays
    /// and until everything is there.
    pub fn watch(self) {
        untrack(|| self.step());
    }

    fn step(self) {
        let preview = self.preview.get();
        let film = self.open.get();
        let (time, plays) = (self.sheet.time.get(), self.plays.get());
        let now = preview.world(|world| {
            let now = tried::now(world);
            if now.is_none() {
                tried::change(world, &film.0);
                tried::seek(world, time, plays);
            }
            (now, tried::can_play(world))
        });
        let Some((now, can_play)) = now else {
            self.trouble.set_if_changed(preview.trouble());
            return;
        };
        let trouble = "The game has no films yet: add the gem FilmClientGem to it";
        self.trouble
            .set_if_changed((!can_play).then(|| trouble.into()));
        let left = self.settle.get();
        self.settle.set_if_changed(left.saturating_sub(1));
        match now {
            // Until the preview was told so, it stands still for another reason than its end.
            Some((time, goes_on)) if plays && self.done.with(|d| d.plays) => {
                self.show_time(time);
                if !goes_on && film.0.repeats {
                    self.show_time(0.0);
                    preview.world(|world| tried::seek(world, 0.0, true));
                } else if !goes_on {
                    self.plays.set(false);
                }
            }
            _ if !plays && left <= 1 => preview.run(false),
            _ => {}
        }
    }

    /// A time that the preview shows already.
    fn show_time(self, time: f32) {
        batch(|| {
            self.done.update(|d| d.time = time);
            self.sheet.time.set(time);
        });
    }

    /// The line that is chosen. It is followed.
    pub fn track(self) -> Option<Track> {
        let track = self.sheet.line.get();
        let track = track.and_then(|id| Track::from_id(&id))?;
        self.open.with(|d| track.is_in(&d.0)).then_some(track)
    }

    pub fn choose(self, track: &Track) {
        self.sheet.line.set_if_changed(Some(track.id()));
    }

    /// Chooses a line and one thing on it.
    pub fn choose_one(self, track: &Track, id: u32) {
        batch(|| {
            self.choose(track);
            self.sheet.chosen.set(BTreeSet::from([(track.id(), id)]));
        });
    }

    pub fn seconds(self) -> f32 {
        self.open.with(|d| d.0.seconds)
    }

    /// Changes the film, see [`Opened::edit`].
    pub fn edit(self, key: &str, change: impl FnOnce(&mut Reel)) {
        self.open.edit(key, |doc| change(&mut doc.0));
    }

    /// Asks something of the scene as it is tried.
    pub fn ask<R>(self, ask: impl FnOnce(&mut World) -> Option<R>) -> Option<R> {
        self.preview.get_untracked().world(ask).flatten()
    }

    /// Where somebody is.
    fn place(self, who: Option<&Who>) -> Option<Vec3> {
        let who = who?;
        self.ask(|world| tried::place(world, who)).map(|p| p.0)
    }

    /// Where a camera or an actor is at the time that is shown.
    pub fn spot(self, track: &Track) -> Option<Spot> {
        let time = self.sheet.time.get();
        self.spot_at(track, time)
    }

    /// Where a camera is at a time, or an actor now.
    pub fn spot_at(self, track: &Track, time: f32) -> Option<Spot> {
        let film = self.open.get();
        match track {
            Track::Camera(i) => {
                let camera = FilmCamera {
                    shake: 0.0,
                    ..film.0.cameras.get(*i)?.clone()
                };
                let follows = self.place(camera.follows.as_ref());
                let goal = self.place(camera.looks_at.as_ref());
                let (at, turn, _) = camera.pose(time, follows, goal);
                let size = Vec3::ONE;
                Some(Spot { at, turn, size })
            }
            Track::Place(i) => {
                let who = film.0.actors.get(*i)?.who.clone();
                let spot = self.ask(|world| tried::place(world, &who));
                let (at, turn, size) = spot?;
                Some(Spot { at, turn, size })
            }
            _ => None,
        }
    }

    /// The movements of an actor with how long they are, and whether it has a face.
    pub fn motions(self, actor: usize) -> (Vec<(String, f32)>, bool) {
        let who = self
            .open
            .with(|d| d.0.actors.get(actor).map(|a| a.who.clone()));
        who.map(|who| self.motions_of(&who)).unwrap_or_default()
    }

    /// The same for anybody.
    pub fn motions_of(self, who: &Who) -> (Vec<(String, f32)>, bool) {
        self.ask(|world| tried::motions(world, who))
            .unwrap_or_default()
    }

    /// What a setting of an object is in the scene.
    pub fn value(self, object: ObjectId, part: &str, key: &str) -> Option<Value> {
        if (part, key) == SEEN {
            return Some(Value::Switch(true));
        }
        let scene = self.scene.get_untracked();
        let own = scene.get(object)?.part(part)?.settings.get(key).cloned();
        own.or_else(|| self.holds(part, key).map(|h| h.default_value()))
    }

    /// What a setting can be.
    pub fn holds(self, part: &str, key: &str) -> Option<Holds> {
        if (part, key) == SEEN {
            return Some(Holds::Switch(true));
        }
        self.ask(|world| {
            let kinds = world.get_resource::<PartKinds>()?;
            Some(kinds.get(part)?.property(key)?.holds)
        })
    }

    /// Moves or turns a camera or an actor at the time that is shown. None leaves what there is.
    pub fn put(self, track: &Track, at: Option<Vec3>, turn: Option<Quat>, size: Option<Vec3>) {
        let time = self.sheet.time.get_untracked();
        self.put_at(track, time, (at, turn, size));
    }

    fn put_at(
        self,
        track: &Track,
        time: f32,
        (at, turn, size): (Option<Vec3>, Option<Quat>, Option<Vec3>),
    ) {
        let follows = untrack(|| match track {
            Track::Camera(i) => {
                let camera = self.open.with(|d| d.0.cameras.get(*i).cloned());
                camera.and_then(|c| self.place(c.follows.as_ref()))
            }
            _ => None,
        });
        self.edit(&format!("put {}", track.id()), |reel| {
            let (places, turns) = match track {
                Track::Camera(i) => match reel.cameras.get_mut(*i) {
                    Some(camera) => (&mut camera.place, &mut camera.turn),
                    None => return,
                },
                Track::Place(i) => match reel.actors.get_mut(*i) {
                    Some(actor) => {
                        if let Some(size) = size {
                            set(&mut actor.size, time, size);
                        }
                        (&mut actor.place, &mut actor.turn)
                    }
                    None => return,
                },
                _ => return,
            };
            if let Some(at) = at {
                set(places, time, at - follows.unwrap_or_default());
            }
            if let Some(turn) = turn {
                edit::set_turn(turns, time, turn);
            }
        });
    }

    /// Puts the camera where one looks from.
    pub fn camera_here(self, i: usize) {
        let (_, sector, at) = untrack(|| self.preview.get().eye()).camera();
        let place = Position::new(sector, at.translation) - Position::default();
        self.put(&Track::Camera(i), Some(place), Some(at.rotation), None);
    }

    /// A new camera where one looks from, that is seen from now on.
    pub fn add_camera(self) {
        self.open.hold(true);
        let time = self.sheet.time.get_untracked();
        self.edit("", |reel| {
            let name = edit::camera_name(reel);
            reel.cameras.push(FilmCamera {
                name: name.clone(),
                ..FilmCamera::default()
            });
            edit::cut(reel, time, name);
        });
        let i = untrack(|| self.open.with(|d| d.0.cameras.len())) - 1;
        self.camera_here(i);
        self.open.hold(false);
        self.sheet.chosen.set(BTreeSet::new());
        self.choose(&Track::Camera(i));
    }

    /// The number of an object among the actors. It becomes one if it is not.
    pub fn actor(self, object: ObjectId) -> Option<usize> {
        let who = self.who(object)?;
        let find = |reel: &Reel| reel.actors.iter().position(|a| a.who == who);
        let known = untrack(|| self.open.with(|d| find(&d.0)));
        if known.is_some() {
            return known;
        }
        let actor = Actor {
            who: who.clone(),
            ..Actor::default()
        };
        self.edit("", |reel| reel.actors.push(actor));
        untrack(|| self.open.with(|d| find(&d.0)))
    }

    pub fn who(self, object: ObjectId) -> Option<Who> {
        let scene = self.scene.get_untracked();
        let name = scene.get(object).map(|o| o.name.clone());
        // It may be new.
        let name = name.or_else(|| Some(self.desk.scene().get(object)?.name.clone()));
        name.map(|name| Who::new(object, name))
    }

    /// Something new on a line: a key as it is now, or another block.
    pub fn add_at(self, track: &Track, time: f32) {
        self.sheet.time.set_if_changed(time);
        let film = self.open.get();
        let reel = &film.0;
        let mut new = None;
        match track {
            Track::Camera(_) | Track::Place(_) => {
                let spot = self.spot_at(track, time);
                let Some(spot) = spot else { return };
                let is_large = track
                    .actor()
                    .is_some_and(|i| !reel.actors[i].size.is_empty());
                let size = is_large.then_some(spot.size);
                self.open.hold(true);
                self.put_at(track, time, (Some(spot.at), Some(spot.turn), size));
                self.open.hold(false);
                new = Some(edit::mark(time));
            }
            Track::Setting(i, j) => {
                let value = reel.actors[*i].settings[*j].at(time);
                if let Some(value) = value {
                    self.edit("", |reel| {
                        edit::set_value(&mut reel.actors[*i].settings[*j].keys, time, value);
                    });
                    new = Some(edit::mark(time));
                }
            }
            Track::Shots => {
                let camera = reel.cameras.first().map(|c| c.name.clone());
                self.edit("", |reel| {
                    new = Some(edit::cut(reel, time, camera.unwrap_or_default()));
                });
            }
            Track::Body(i) | Track::Face(i) => {
                let (all, _) = self.motions(*i);
                let Some((name, long)) = all.into_iter().next() else {
                    self.desk.tell("It has no movements");
                    return;
                };
                self.add_take(*i, matches!(track, Track::Face(_)), (name, long));
                return;
            }
            Track::Sounds(file) => self.edit("", |reel| {
                let old = reel.sounds.iter().find(|s| s.file == *file).cloned();
                if let Some(mut noise) = old {
                    (noise.at, noise.long) = (time, edit::room(reel, time, noise.long));
                    reel.sounds.push(noise);
                    new = u32::try_from(reel.sounds.len() - 1).ok();
                }
            }),
            Track::Effects(file) => self.edit("", |reel| {
                let old = reel.effects.iter().find(|s| s.file == *file).cloned();
                if let Some(mut spark) = old {
                    (spark.at, spark.long) = (time, edit::room(reel, time, spark.long));
                    reel.effects.push(spark);
                    new = u32::try_from(reel.effects.len() - 1).ok();
                }
            }),
            Track::Marks => self.edit("", |reel| {
                reel.marks.push(Moment {
                    at: time,
                    name: format!("mark {}", reel.marks.len() + 1),
                });
                new = u32::try_from(reel.marks.len() - 1).ok();
            }),
        }
        if let Some(new) = new {
            self.choose_one(track, new);
        }
    }

    /// A movement from now on.
    pub fn add_take(self, actor: usize, is_face: bool, (motion, long): (String, f32)) {
        let time = self.sheet.time.get_untracked();
        let mut new = 0;
        // Movements that go round go on for a while.
        let repeats = motion.to_ascii_lowercase().ends_with("loop");
        self.edit("", |reel| {
            let take = Take {
                at: time,
                long: edit::room(reel, time, if repeats { long.max(3.0) } else { long }),
                motion,
                repeats,
                ..Take::default()
            };
            let Some(actor) = reel.actors.get_mut(actor) else {
                return;
            };
            let takes = if is_face {
                &mut actor.faces
            } else {
                &mut actor.takes
            };
            takes.push(take);
            new = u32::try_from(takes.len() - 1).unwrap_or(0);
        });
        let track = if is_face {
            Track::Face(actor)
        } else {
            Track::Body(actor)
        };
        self.choose_one(&track, new);
    }

    /// Makes a new film.
    pub fn create(self) {
        self.open
            .create("films", "film", ae_gem_film::REEL, &Doc::default());
    }

    /// The lines of the timeline.
    pub fn lines(self) -> Vec<Line> {
        let scene = self.scene.get();
        let has = |who: &Who, part: &str| {
            let object = who.object.and_then(|id| scene.get(id));
            object.is_some_and(|o| o.part(part).is_some())
        };
        self.open.with(|doc| {
            let reel = &doc.0;
            let can_move = |i: usize| has(&reel.actors[i].who, ae_gem_animation::ANIMATION);
            let tracks = edit::tracks(reel, can_move);
            tracks.iter().map(|t| line(reel, t)).collect()
        })
    }

    /// The keys and blocks that are chosen.
    pub fn chosen(self) -> BTreeSet<Mark> {
        let own = |(id, at): &timeline::Mark| Some((Track::from_id(id)?, *at));
        self.sheet
            .chosen
            .with(|all| all.iter().filter_map(own).collect())
    }

    fn set_chosen(self, marks: BTreeSet<Mark>) {
        let marks = marks.into_iter().map(|(t, id)| (t.id(), id));
        self.sheet.chosen.set(marks.collect());
    }

    /// Takes away a line with everything about it.
    pub fn forget(self, track: &Track) {
        batch(|| {
            self.sheet.chosen.set(BTreeSet::new());
            self.sheet.line.set(None);
            self.edit("", |reel| edit::forget(reel, track));
        });
    }

    pub fn act(self, act: Act) {
        match act {
            Act::Seek(time) => {
                self.plays.set_if_changed(false);
                self.sheet.time.set_if_changed(time);
            }
            Act::Grab => {
                self.grabbed.set(Some((self.open.get(), self.chosen())));
                self.open.hold(true);
            }
            Act::Shift(by) => {
                let Some((from, chosen)) = self.grabbed.get_untracked() else {
                    return;
                };
                let mut reel = from.0.clone();
                let chosen = edit::shift(&mut reel, &chosen, by);
                self.edit("", |own| *own = reel);
                self.set_chosen(chosen);
            }
            Act::Stretch((id, i), is_start, to) => {
                let Some((from, _)) = self.grabbed.get_untracked() else {
                    return;
                };
                let Some(track) = Track::from_id(&id) else {
                    return;
                };
                let mut reel = from.0.clone();
                edit::stretch(&mut reel, &(track, i), is_start, to);
                self.edit("", |own| *own = reel);
            }
            Act::Drop => {
                self.grabbed.set(None);
                self.open.hold(false);
            }
            Act::Remove => {
                let chosen = self.chosen();
                self.set_chosen(BTreeSet::new());
                self.edit("", |reel| edit::remove(reel, &chosen));
            }
            Act::Copy => {
                let chosen = self.chosen();
                if !chosen.is_empty() {
                    self.copied.set(Some((self.open.get(), chosen)));
                }
            }
            Act::Paste => {
                let Some((from, marks)) = self.copied.get_untracked() else {
                    return;
                };
                let time = self.sheet.time.get_untracked();
                let mut new = BTreeSet::new();
                self.edit("", |reel| new = edit::paste(reel, &from.0, &marks, time));
                self.set_chosen(new);
            }
            Act::Add(id, time) => {
                if let Some(track) = Track::from_id(&id) {
                    self.add_at(&track, time);
                }
            }
            Act::Play => {
                let plays = !self.plays.get_untracked();
                let is_over = self.sheet.time.get_untracked() >= untrack(|| self.seconds()) - 0.02;
                if plays && is_over {
                    self.sheet.time.set(0.0);
                }
                self.plays.set(plays);
            }
        }
    }
}

impl Track {
    /// Its picture and colour.
    pub fn look(&self) -> (kit::Icon, Color) {
        use kit::icons;
        match self {
            Self::Shots => (icons::SCENE, kit::EDGE),
            Self::Camera(_) => (icons::CAMERA, kit::hex(0x4DB2FF)),
            Self::Place(_) => (icons::MOVE, kit::hex(0xFFD166)),
            Self::Body(_) => (icons::PERSON, kit::hex(0xFFD166)),
            Self::Face(_) => (icons::PERSON, kit::hex(0xF58FB8)),
            Self::Setting(..) => (icons::SLIDERS, kit::hex(0xB49CF5)),
            Self::Sounds(_) => (icons::SOUND, kit::hex(0xF58FB8)),
            Self::Effects(_) => (icons::EFFECT, kit::hex(0xFF9466)),
            Self::Marks => (icons::MARK, kit::CARE),
        }
    }

    /// What a person reads.
    pub fn title(&self, reel: &Reel) -> String {
        let actor = |i: &usize| reel.actors.get(*i).map_or("", |a| a.who.name.as_str());
        match self {
            Self::Shots => "Shots".into(),
            Self::Camera(i) => reel.cameras.get(*i).map_or("", |c| &c.name).into(),
            Self::Place(i) => actor(i).into(),
            Self::Body(i) => format!("{} moves", actor(i)),
            Self::Face(i) => format!("{}: face", actor(i)),
            Self::Setting(i, j) => {
                let set = reel.actors.get(*i).and_then(|a| a.settings.get(*j));
                let what = set.map_or("", |s| match (s.part.as_str(), s.key.as_str()) {
                    SEEN => "seen",
                    (_, key) => key,
                });
                format!("{}: {what}", actor(i))
            }
            Self::Sounds(file) | Self::Effects(file) => edit::short(file).into(),
            Self::Marks => "Marks".into(),
        }
    }
}

fn line(reel: &Reel, track: &Track) -> Line {
    let (icon, ink) = track.look();
    let items = edit::pieces(reel, track).into_iter().map(|piece| Item {
        id: piece.id,
        at: piece.at,
        long: piece.long.unwrap_or(0.0),
        name: piece.name,
        ink,
        form: match (track, piece.how) {
            (Track::Marks, _) | (_, How::Even) => Form::Diamond,
            (_, How::Soft) => Form::Ball,
            (_, How::Hold) => Form::Square,
        },
    });
    Line {
        id: track.id(),
        name: track.title(reel),
        icon: Some((icon, ink)),
        items: items.collect(),
    }
}
