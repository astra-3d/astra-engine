//! What a panel puts into the pointer's hand while it is over the scene, such as a brush.

use crate::document::Document;
use crate::lens::Lens;
use crate::panel::Desk;
use crate::stage::Stage;
use astra::reactive::{batch, effect, untrack};
use astra::{Color, Point};
use astra_engine_client::prelude::{Entity, Vec3, World};
use astra_engine_client::scene::{ObjectId, Part, Value};
use std::rc::Rc;

/// Something that works on the scene where the pointer goes, in place of selecting. See
/// [`Desk::hold`].
pub trait Held {
    /// How large it is, in metres, and the colour of the ring that shows that. It is followed.
    fn mark(&self) -> (f32, Color);
    /// The part of its radius in which it has all its strength. 0 and 1 show no line for it.
    fn core(&self) -> f32 {
        0.0
    }
    /// Where a stroke has gone that is only done when it ends, such as a road, and how far to
    /// each side it reaches, in metres.
    fn trail(&self) -> Option<(Vec<Vec3>, f32)> {
        None
    }
    /// The pointer is pressed there, or goes on.
    fn touch(&self, touch: Touch);
    /// The pointer is released, so the stroke is over.
    fn rest(&self) {}
    /// It only touches ground that is not a mesh, such as land, and goes through things on it.
    fn is_for_ground(&self) -> bool {
        false
    }
    /// A stroke stays on the object where it began, and goes through others.
    fn stays(&self) -> bool {
        true
    }
    /// It goes on touching the place under the pointer while that is pressed and rests, as spray
    /// does. It is asked about 25 times in a second.
    fn goes_on(&self) -> bool {
        false
    }
    /// The keys `[` and `]` make it smaller and larger.
    fn resize(&self, _times: f32) {}
    /// Takes its last work back, or does it again. If there is none, the scene goes a step back.
    fn step(&self, _is_back: bool) -> bool {
        false
    }
}

/// Where something that is [`Held`] touches the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// What is there.
    pub object: ObjectId,
    /// The place in the scene.
    pub place: Vec3,
    /// It is the first one of a stroke.
    pub is_first: bool,
    /// The shift key is held, for the opposite of what it does.
    pub is_opposite: bool,
}

/// A tool, and the panel that it belongs to.
pub(crate) type InHand = Option<(&'static str, Rc<dyn Held>)>;

impl Desk {
    /// Gives the pointer something to do in the scene, or takes it away again. Another panel, a
    /// handle of the editor or the escape key take it away too.
    pub fn hold(self, held: Option<Rc<dyn Held>>) {
        let held = held.map(|held| (self.name, held));
        self.document.sight.held.set(held);
    }

    /// Whether this panel is a [`mode`](crate::Panel::mode) that is on. It is followed.
    pub fn is_on(self) -> bool {
        self.document.sight.mode.get() == Some(self.name)
    }

    /// Gives the pointer something whenever the mode of this panel is on.
    pub fn hold_while_on(self, held: Rc<dyn Held>) {
        effect(move || {
            let is_on = self.is_on();
            untrack(|| {
                if is_on {
                    self.hold(Some(Rc::clone(&held)));
                } else if self.holds() {
                    self.hold(None);
                }
            });
        });
    }

    /// Adds an object in the middle of the scene and selects it. That is a step to undo.
    pub fn add(self, name: &str, parts: Vec<Part>) -> Option<ObjectId> {
        self.document.add(name, parts, None, Some(Vec3::ZERO));
        self.document.selected().last().copied()
    }

    /// Lets the eye of the scene look at a place, from so many metres away.
    pub fn look_at(self, place: Vec3, distance: f32) {
        self.document.sight.eye.update(|eye| {
            eye.target = place;
            eye.distance = distance;
        });
    }

    /// What lies below a place: the object, the place on it, and where its surface looks. Things
    /// that are not objects of the scene, such as plants, are gone through. Of `land`, only the
    /// place is looked for, and it says that it looks up.
    pub fn below(self, from: Vec3, land: Option<ObjectId>) -> Option<(ObjectId, Vec3, Vec3)> {
        const BESIDE: f32 = 0.05;
        self.document.stage(|stage| {
            let mut at = |x: f32, z: f32| {
                let from = from + Vec3::new(x, 0.0, z);
                let (object, far) = stage.cast(from, Vec3::NEG_Y)?;
                Some((object, from - Vec3::Y * far))
            };
            let (object, place) = at(0.0, 0.0)?;
            if land == Some(object) {
                return Some((object, place, Vec3::Y));
            }
            let mut beside = |x, z| at(x, z).filter(|b| b.0 == object).map(|b| b.1 - place);
            let ways = beside(0.0, BESIDE).zip(beside(BESIDE, 0.0));
            let up = ways.map(|(a, b)| a.cross(b).normalize_or(Vec3::Y));
            Some((object, place, up.unwrap_or(Vec3::Y)))
        })
    }

    /// Whether the pointer has what this panel gave it. It is followed.
    pub fn holds(self) -> bool {
        let held = self.document.sight.held;
        held.with(|held| held.as_ref().is_some_and(|(name, _)| *name == self.name))
    }

    /// Asks or changes something in the scene as the editor shows it, with the entity of an
    /// object. It is shown at once, but nothing of it is saved. No signal may be set inside.
    pub fn in_scene<R>(
        self,
        object: ObjectId,
        ask: impl FnOnce(&mut World, Entity) -> R,
    ) -> Option<R> {
        let found = self.document.stage(|stage| stage.in_scene(object, ask));
        if found.is_some() {
            self.document.shown.update(|n| *n = n.wrapping_add(1));
        }
        found
    }

    /// Changes a setting of an object in the scene, which gets the part if it has none. That is
    /// a step to undo.
    pub fn set(self, object: ObjectId, part: &str, key: &str, value: Value) {
        let has = self.document.object(object);
        let has = has.is_some_and(|o| o.part(part).is_some());
        let pattern = self.document.pattern(object);
        self.document.change(|scene| {
            if !has {
                self.document.give(scene, object, Part::new(part));
            }
            let own = scene.get_mut(object);
            if let Some(part) = own.and_then(|o| o.own_part(part, pattern.as_ref())) {
                part.settings.insert(key.to_owned(), value);
            }
        });
    }
}

/// Where the pointer is on something: the place, and the way that its surface looks.
#[derive(Clone, Copy)]
pub struct Spot {
    pub object: ObjectId,
    pub place: Vec3,
    pub up: Vec3,
    /// It is on ground that is not a mesh, so a ring lies on that.
    is_ground: bool,
}

/// How what is held looks for the place that it touches.
fn aim_of(held: &dyn Held) -> fn(&mut Stage, Vec3, Vec3) -> Option<(ObjectId, f32)> {
    if held.is_for_ground() {
        Stage::cast_ground
    } else {
        Stage::cast
    }
}

impl Spot {
    pub fn find(document: Document, lens: Lens, p: Point) -> Option<Self> {
        let aim = aim_of(&*document.sight.held.get_untracked()?.1);
        let from = lens.eye.position();
        document.stage(|stage| {
            let mut at = |x: f32, y: f32| {
                let way = lens.ray(Point::new(p.x + x, p.y + y));
                let (object, far) = aim(stage, from, way)?;
                Some((object, from + way * far))
            };
            let (object, place) = at(0., 0.)?;
            // The surface is where three rays beside each other meet it.
            let mut beside = |x, y| at(x, y).filter(|b| b.0 == object).map(|b| b.1 - place);
            let up = beside(4., 0.)
                .zip(beside(0., -4.))
                .map(|(a, b)| a.cross(b).normalize_or_zero());
            let to_eye = (from - place).normalize_or_zero();
            let up = up.filter(|up| up.dot(to_eye) > 0.05).unwrap_or(to_eye);
            let ground = stage.ground(place);
            let is_ground =
                ground.is_some_and(|y| (y - place.y).abs() < 0.1 + from.distance(place) * 0.01);
            Some(Self {
                object,
                place,
                up,
                is_ground,
            })
        })
    }

    /// What shows a brush there: the line at its edge, the one inside of which it has all its
    /// strength, and two through its middle, which show the ground that it lies on.
    pub fn lines(&self, document: Document, lens: Lens, radius: f32, core: f32) -> Vec<Line> {
        const PIECES: u8 = 48;
        const ACROSS: u8 = 32;
        let side = self.up.any_orthonormal_vector();
        let other = self.up.cross(side);
        let from = lens.eye.position();
        document.stage(|stage| {
            // From a place on a circle of 1 m to one of the scene, and whether it is seen.
            let at = |[x, y]: [f32; 2]| {
                if !self.is_ground {
                    // A little above, so that it does not look as if it cuts the surface.
                    let way = self.up * 0.02 + side * x + other * y;
                    return (self.place + way * radius, true);
                }
                let at = self.place + Vec3::new(x, 0.0, y) * radius;
                let height = stage.ground(at).unwrap_or(at.y);
                let at = at.with_y(height + radius * 0.01);
                let far = from.distance(at);
                let hit = stage.cast_ground(from, (at - from) / far.max(1e-6));
                let is_seen = hit.is_none_or(|(_, hit)| hit > far * 0.995 - radius * 0.02);
                (at, is_seen)
            };
            let ring = |wide: f32| {
                (0..=PIECES).map(move |i| {
                    let turn = f32::from(i) / f32::from(PIECES) * std::f32::consts::TAU;
                    [turn.cos() * wide, turn.sin() * wide]
                })
            };
            let across = (0..=ACROSS).map(|i| f32::from(i) / f32::from(ACROSS) * 2.0 - 1.0);
            let mut places = vec![(1.0, ring(1.0).collect::<Vec<_>>())];
            if (0.05..0.95).contains(&core) {
                places.push((0.55, ring(core).collect()));
            }
            if self.is_ground {
                places.push((0.35, across.clone().map(|v| [v, 0.0]).collect()));
                places.push((0.35, across.map(|v| [0.0, v]).collect()));
            }
            let mut at = at;
            let line = |(strength, line): (f32, Vec<[f32; 2]>)| Line {
                strength,
                places: line.into_iter().map(&mut at).collect(),
            };
            places.into_iter().map(line).collect()
        })
    }
}

/// A line of the mark of a brush.
pub struct Line {
    /// How well it is seen, from 0 to 1.
    pub strength: f32,
    /// Where it goes, and whether nothing is in front of it there.
    pub places: Vec<(Vec3, bool)>,
}

/// A stroke that goes on.
pub struct Stroke {
    object: ObjectId,
    last: Point,
    place: Vec3,
}

impl Stroke {
    /// Begins one, if something is there.
    pub fn begin(document: Document, lens: Lens, p: Point, is_opposite: bool) -> Option<Self> {
        let (_, held) = document.sight.held.get_untracked()?;
        let spot = Spot::find(document, lens, p)?;
        let touch = Touch {
            object: spot.object,
            place: spot.place,
            is_first: true,
            is_opposite,
        };
        batch(|| held.touch(touch));
        Some(Self {
            object: spot.object,
            last: p,
            place: spot.place,
        })
    }

    /// Touches what is under the pointer once more.
    pub fn again(&mut self, document: Document, lens: Lens, is_opposite: bool) {
        let Some((_, held)) = document.sight.held.get_untracked() else {
            return;
        };
        let aim = aim_of(&*held);
        let (from, way) = (lens.eye.position(), lens.ray(self.last));
        let hit = document.stage(|stage| aim(stage, from, way));
        let Some((object, far)) = hit.filter(|(id, _)| !held.stays() || *id == self.object) else {
            return;
        };
        self.object = object;
        self.place = from + way * far;
        let touch = Touch {
            object: self.object,
            place: self.place,
            is_first: false,
            is_opposite,
        };
        batch(|| held.touch(touch));
    }

    /// Goes on to another place, and touches everything on the way there.
    pub fn go(&mut self, document: Document, lens: Lens, p: Point, is_opposite: bool) {
        const MOST: f32 = 48.;
        let Some((_, held)) = document.sight.held.get_untracked() else {
            return;
        };
        let aim = aim_of(&*held);
        let from = lens.eye.position();
        let own = self.object;
        let place = |at: Point| {
            let way = lens.ray(at);
            let hit = document.stage(|stage| aim(stage, from, way));
            hit.filter(|(id, _)| !held.stays() || *id == own)
                .map(|(id, far)| (id, from + way * far))
        };
        let gap = held.mark().0 * 0.25;
        let far = place(p).map(|(_, to)| to.distance(self.place));
        if far.is_some_and(|far| far < gap) {
            return;
        }
        // Somebody who comes back from beside the object begins again there.
        let steps = far.map_or(1., |far| (far / gap.max(1e-4)).floor().clamp(1., MOST));
        let start = self.last;
        batch(|| {
            for i in 1..=steps as u8 {
                let at = start + (p - start) * (f32::from(i) / steps);
                if let Some((object, place)) = place(at) {
                    (self.object, self.place) = (object, place);
                    held.touch(Touch {
                        object,
                        place,
                        is_first: false,
                        is_opposite,
                    });
                }
            }
        });
        self.last = p;
    }
}
