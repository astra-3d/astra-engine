//! What the pointer does in the scene.

use std::cell::RefCell;
use std::io::Result;

use ae_editor::astra::Color;
use ae_editor::astra::reactive::untrack;
use ae_editor::{Desk, Held, Touch, Writer, kit};
use ae_gem_terrain::{LAND, Land, ShownLand};
use ae_gem_vegetation::{Garden, Gardener, Onto, PlantKind, Surface, Taken};
use astra_engine_client::prelude::{Position, Sector, Vec3};
use astra_engine_client::scene::ObjectId;

use crate::{SIZES, Tool, Values, file_of, garden_of};

#[derive(Default)]
struct Strokes {
    gardener: Option<Gardener>,
    taken: Option<(Taken, Position)>,
    is_going: bool,
}

pub(crate) struct Planter {
    desk: Desk,
    values: Values,
    strokes: RefCell<Strokes>,
    writer: Writer<Garden>,
}

impl Planter {
    pub fn new(desk: Desk, values: Values) -> Self {
        let save = |garden: &Garden| {
            if garden.is_unsaved() {
                garden.save()
            } else {
                Ok(())
            }
        };
        Self {
            desk,
            values,
            strokes: RefCell::default(),
            writer: Writer::new(save),
        }
    }

    /// The land of the scene, and the object that it is.
    fn land(&self) -> (Option<ObjectId>, Option<Land>) {
        let desk = self.desk;
        let object = untrack(|| desk.find(|desk, id| desk.setting(id, LAND, "file").is_some()));
        let land = object.and_then(|object| {
            desk.in_scene(object, |world, _| {
                world.get_resource::<ShownLand>()?.land.clone()
            })?
        });
        (object, land)
    }

    /// Gets ready to work on the plants of the scene. False if there are none.
    fn is_ready(&self, strokes: &mut Strokes, land: Option<Land>) -> bool {
        let Some(garden) = garden_of(self.desk) else {
            return false;
        };
        let is_same = strokes.gardener.as_ref().is_some_and(|own| {
            let is_same_land = match (own.land(), &land) {
                (Some(a), Some(b)) => a.is_same(b),
                (None, None) => true,
                _ => false,
            };
            own.garden().is_same(&garden) && is_same_land
        });
        if !is_same {
            strokes.gardener = Some(Gardener::new(garden, land));
        }
        true
    }

    fn kinds(&self, garden: &Garden) -> Vec<PlantKind> {
        let held = self.values.held.get_untracked();
        let kinds = garden.kinds();
        let own = kinds.iter().filter(|kind| held.contains(&kind.id));
        own.cloned().collect()
    }

    /// Writes the plants, and lets the scene show them.
    pub fn save(&self, garden: &Garden) {
        self.writer.save(garden.clone());
        self.show();
    }

    fn show(&self) {
        if let Some((object, _)) = untrack(|| file_of(self.desk)) {
            self.desk.in_scene(object, |_, _| ());
        }
    }

    /// Takes a stroke back, or does it again.
    pub fn go(&self, is_back: bool) -> bool {
        let (_, land) = self.land();
        let mut strokes = self.strokes.borrow_mut();
        if !self.is_ready(&mut strokes, land) {
            return false;
        }
        let own = strokes.gardener.as_mut();
        let garden = own.and_then(|own| own.step(is_back).then(|| own.garden().clone()));
        if let Some(garden) = &garden {
            self.save(garden);
        }
        garden.is_some()
    }

    fn work(&self, touch: Touch, strokes: &mut Strokes, land: Option<ObjectId>) -> Result<()> {
        let Strokes {
            gardener, taken, ..
        } = strokes;
        let Some(gardener) = gardener else {
            return Ok(());
        };
        let kinds = self.kinds(gardener.garden());
        let at = Position::new(Sector::ORIGIN, touch.place);
        let radius = self.values.radius.get_untracked() as f32;
        let strength = self.values.strength.get_untracked() as f32 / 100.0;
        let on_land = self.values.on_land.get_untracked();
        let on_objects = self.values.on_objects.get_untracked();
        // Every plant stands on what is at its own place, as a brush can lie on land and rocks.
        let mut below = |at: Position| {
            let far = (at - Position::new(Sector::ORIGIN, Vec3::ZERO)).with_y(0.0);
            let from = far + Vec3::Y * (touch.place.y + radius.max(2.0));
            let (object, place, up) = self.desk.below(from, land)?;
            if land == Some(object) {
                return on_land.then_some(Surface::Land);
            }
            on_objects.then_some(Surface::Other { y: place.y, up })
        };
        // Without objects nobody has to look what is in the way.
        let onto = if on_objects {
            Onto::Any(&mut below)
        } else {
            Onto::Land
        };
        let tool = self.values.tool.get_untracked();
        match tool {
            Tool::Paint | Tool::One if touch.is_opposite => {
                gardener.erase(at, radius, &kinds, strength)
            }
            Tool::Paint => {
                // The first touch shows at once that something happens.
                let part = strength * strength * 0.5;
                gardener.paint(at, radius, &kinds, part.max(0.01), onto)
            }
            Tool::One if touch.is_first => match kinds.first() {
                Some(kind) => gardener.put_one(at, kind, onto),
                None => Ok(()),
            },
            Tool::One => Ok(()),
            Tool::Erase => gardener.erase(at, radius, &kinds, strength),
            Tool::Change => gardener.change(at, radius, &kinds),
            Tool::Grow => gardener.let_grow(at, radius, &kinds),
            Tool::Move => {
                if touch.is_first {
                    *taken = gardener.take(at, radius)?.map(|taken| (taken, at));
                } else if let Some((own, last)) = taken {
                    // It is put down in between, so that people see it.
                    if gardener.take(*last, 0.05)?.is_none() {
                        return Ok(());
                    }
                    *last = at;
                    return gardener.put_back(*own, at, onto);
                }
                match taken {
                    Some((own, _)) => gardener.put_back(*own, at, onto),
                    None => Ok(()),
                }
            }
        }
    }
}

impl Held for Planter {
    fn mark(&self) -> (f32, Color) {
        let color = match self.values.tool.get() {
            Tool::Paint | Tool::One | Tool::Grow => kit::hex(0x009B_C46A),
            Tool::Erase => Color::WHITE,
            Tool::Change | Tool::Move => kit::EDGE,
        };
        (self.values.radius.get() as f32, color)
    }

    fn touch(&self, touch: Touch) {
        if touch.is_first
            && let Some(error) = self.writer.trouble()
        {
            self.desk
                .tell(format!("The plants could not be saved: {error}"));
        }
        let (object, land) = self.land();
        let object = object.filter(|_| land.is_some());
        let mut strokes = self.strokes.borrow_mut();
        if !self.is_ready(&mut strokes, land) {
            if touch.is_first {
                self.desk.tell("Add a kind of plant first");
            }
            return;
        }
        if untrack(|| self.values.held.with(Vec::is_empty)) {
            if touch.is_first {
                self.desk.tell("The brush holds no plant");
            }
            return;
        }
        strokes.is_going = true;
        if let Err(error) = self.work(touch, &mut strokes, object) {
            self.desk
                .tell(format!("The plants could not be read: {error}"));
        }
        drop(strokes);
        self.show();
    }

    fn stays(&self) -> bool {
        false
    }

    fn goes_on(&self) -> bool {
        matches!(self.values.tool.get_untracked(), Tool::Paint | Tool::Erase)
    }

    fn rest(&self) {
        let mut strokes = self.strokes.borrow_mut();
        strokes.taken = None;
        if !std::mem::take(&mut strokes.is_going) {
            return;
        }
        let own = strokes.gardener.as_mut();
        let garden = own.and_then(|own| own.finish().then(|| own.garden().clone()));
        if let Some(garden) = garden {
            self.save(&garden);
        }
    }

    fn resize(&self, times: f32) {
        let size = self.values.radius.get_untracked() * f64::from(times);
        self.values.radius.set(size.clamp(SIZES[0], SIZES[1]));
    }

    fn step(&self, is_back: bool) -> bool {
        self.go(is_back)
    }
}
