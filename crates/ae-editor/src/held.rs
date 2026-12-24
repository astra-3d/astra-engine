//! What a panel puts into the pointer's hand while it is over the scene, such as a brush.

use crate::document::Document;
use crate::lens::Lens;
use crate::panel::Desk;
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
    /// The pointer is pressed there, or goes on. A stroke stays on the object where it began.
    fn touch(&self, touch: Touch);
    /// The pointer is released, so the stroke is over.
    fn rest(&self) {}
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
}

impl Spot {
    pub fn find(document: Document, lens: Lens, p: Point) -> Option<Self> {
        let from = lens.eye.position();
        document.stage(|stage| {
            let mut at = |x: f32, y: f32| {
                let way = lens.ray(Point::new(p.x + x, p.y + y));
                let (object, far) = stage.cast(from, way)?;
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
            Some(Self { object, place, up })
        })
    }

    /// A ring around it.
    pub fn ring(&self, radius: f32) -> Vec<Vec3> {
        const PIECES: u8 = 48;
        let side = self.up.any_orthonormal_vector();
        let other = self.up.cross(side);
        let at = |i: u8| {
            let turn = f32::from(i) / f32::from(PIECES) * std::f32::consts::TAU;
            // A little above, so that it does not look as if it cuts the ground.
            self.place + self.up * radius * 0.02 + (side * turn.cos() + other * turn.sin()) * radius
        };
        (0..=PIECES).map(at).collect()
    }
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

    /// Goes on to another place, and touches everything on the way there.
    pub fn go(&mut self, document: Document, lens: Lens, p: Point, is_opposite: bool) {
        const MOST: f32 = 48.;
        let Some((_, held)) = document.sight.held.get_untracked() else {
            return;
        };
        let from = lens.eye.position();
        let place = |at: Point| {
            let way = lens.ray(at);
            let hit = document.stage(|stage| stage.cast(from, way));
            hit.filter(|(id, _)| *id == self.object)
                .map(|(_, far)| from + way * far)
        };
        let gap = held.mark().0 * 0.25;
        let far = place(p).map(|to| to.distance(self.place));
        if far.is_some_and(|far| far < gap) {
            return;
        }
        // Somebody who comes back from beside the object begins again there.
        let steps = far.map_or(1., |far| (far / gap.max(1e-4)).floor().clamp(1., MOST));
        let start = self.last;
        batch(|| {
            for i in 1..=steps as u8 {
                let at = start + (p - start) * (f32::from(i) / steps);
                if let Some(place) = place(at) {
                    self.place = place;
                    held.touch(Touch {
                        object: self.object,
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
