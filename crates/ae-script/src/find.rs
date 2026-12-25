//! How scripts find other objects, and what they do with them.

use ae_ecs::prelude::*;
use ae_scene::{Part, TAGS, Tagged, Tags, Value};
use ae_world::{Position, Sector, Transform};

use crate::run::{Live, call_only};
use crate::{Me, One, Script, bearer};

fn tagged<'w>(world: &'w World, tag: &'w str) -> impl Iterator<Item = Entity> + 'w {
    world
        .get_resource::<Tagged>()
        .into_iter()
        .flat_map(|t| t.all(tag))
}

fn has_tag(world: &World, entity: Entity, tag: &str) -> bool {
    world.get::<Tags>(entity).is_some_and(|t| t.has(tag))
}

/// How far away an entity is.
fn far(world: &World, entity: Entity, from: Position) -> Option<f32> {
    let place = Position {
        sector: *world.get::<Sector>(entity)?,
        local: world.get::<Transform>(entity)?.translation,
    };
    Some((place - from).length())
}

fn nearest(world: &World, own: Entity, from: Position, tag: &str, reach: f32) -> Option<Entity> {
    let others = tagged(world, tag).filter(|e| *e != own);
    let far = others.filter_map(|e| Some((e, far(world, e, from)?)));
    let near = far.filter(|(_, far)| *far <= reach);
    near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(e, _)| e)
}

impl Me<'_> {
    // ---- Tags ------------------------------------------------------------------------

    /// Whether it has a word in its part **Tags**, as in `me.other(hit).has_tag("enemy")`.
    pub fn has_tag(&self, tag: &str) -> bool {
        has_tag(self.peek(), self.entity(), tag)
    }

    /// All objects with a word in their part **Tags**. It does not look at any others, so it is
    /// quick.
    pub fn tagged(&self, tag: &str) -> Vec<Entity> {
        tagged(self.peek(), tag).collect()
    }

    /// The nearest other object with a word, up to a distance.
    pub fn nearest_tagged(&self, tag: &str, reach: f32) -> Option<Entity> {
        nearest(self.peek(), self.entity(), self.place(), tag, reach)
    }

    /// Gives it one more word, while the game runs.
    pub fn add_tag(&mut self, tag: &str) {
        if !self.has_tag(tag) {
            let now = self.get::<Tags>().cloned().unwrap_or_default();
            self.set_tags(Tags::new(now.iter().chain([tag])));
        }
    }

    /// Takes a word away.
    pub fn remove_tag(&mut self, tag: &str) {
        if let Some(now) = self.get::<Tags>().filter(|t| t.has(tag)) {
            let left = Tags::new(now.iter().filter(|t| *t != tag));
            self.set_tags(left);
        }
    }

    /// Through the part, so that saved games have it.
    fn set_tags(&mut self, tags: Tags) {
        let list = tags.iter().map(Value::from).collect();
        self.add_part(TAGS);
        self.set(TAGS, "tags", Value::List { list });
    }

    // ---- Scripts of others -----------------------------------------------------------

    /// Who has a kind of script: the object itself, or the nearest one that it is inside of. A
    /// shot meets the shield of a knight, and `me.other(shield).bearer::<Knight>()` is the
    /// knight.
    pub fn bearer<S: Script>(&self) -> Option<Entity> {
        bearer::<S>(self.peek(), self.entity())
    }

    /// All objects with a kind of script inside of it, however deep, and itself if it has one.
    pub fn all_inside<S: Script>(&self) -> Vec<Entity> {
        let mut all = ae_scene::with_inside(self.peek(), self.entity());
        all.retain(|e| self.peek().get::<Live<S>>(*e).is_some());
        all
    }

    /// All other objects with a kind of script up to a distance, the nearest first. It looks at
    /// all of them, as [`nearest`](Self::nearest).
    pub fn all_near<S: Script>(&mut self, reach: f32) -> Vec<Entity> {
        let (own, from) = (self.entity(), self.place());
        let all = self.all::<S>().into_iter().filter(|e| *e != own);
        let far = all.filter_map(|e| Some((far(self.peek(), e, from)?, e)));
        let mut near: Vec<(f32, Entity)> = far.filter(|(far, _)| *far <= reach).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.into_iter().map(|(_, e)| e).collect()
    }

    /// Lets a script of the object do something now, and gives back what that gives. Nothing if it
    /// has no such script, or if that script is in the middle of something, as the one that asks
    /// is.
    ///
    /// ```
    /// # use ae_ecs::prelude::Entity;
    /// # use ae_script::{Me, Script, script};
    /// script! {
    ///     /// Can be opened.
    ///     pub struct Lock {
    ///         key: String = "gold".into(),
    ///     }
    /// }
    ///
    /// impl Script for Lock {}
    ///
    /// impl Lock {
    ///     fn open(&mut self, me: &mut Me, key: &str) -> bool {
    ///         let fits = key == self.key;
    ///         if fits {
    ///             me.destroy();
    ///         }
    ///         fits
    ///     }
    /// }
    ///
    /// fn try_key(me: &mut Me, door: Entity) -> bool {
    ///     let mut door = me.other(door);
    ///     door.ask(|lock: &mut Lock, me| lock.open(me, "gold")) == Some(true)
    /// }
    /// ```
    ///
    /// [`send`](Self::send) is for those who need not know which script it is. To only look at a
    /// field, there is [`script`](Self::script).
    pub fn ask<S: Script, R>(&mut self, ask: impl FnOnce(&mut S, &mut Me<'_>) -> R) -> Option<R> {
        let (entity, is_tick) = (self.entity(), self.is_tick());
        let mut answer = None;
        call_only::<S>(self.world(), entity, is_tick, "ask", |script, me| {
            answer = Some(ask(script, me));
        });
        answer
    }

    // ---- New objects and parts -------------------------------------------------------

    /// Puts a new object with nothing on it into the world. [`add`](Self::add) and
    /// [`add_part`](Self::add_part) give it what it needs. For something with many parts, make
    /// it in the editor and use [`spawn_pattern`](Self::spawn_pattern).
    pub fn create(&mut self, name: &str, position: ae_world::glam::Vec3) -> Entity {
        let at = Position::new(Sector::ORIGIN, position);
        ae_scene::create(self.world(), name, (at.sector, Transform::at(at.local)))
    }

    /// Puts a script on the object, with its usual settings. False if it has one already.
    /// [`script`](Self::script) then reaches its fields, before it starts.
    pub fn add<S: Script>(&mut self) -> bool {
        self.add_part(S::NAME)
    }

    /// Gives the object a part with its usual settings, such as `"light"`, for
    /// [`set`](Self::set). False if it has one already.
    pub fn add_part(&mut self, part: &str) -> bool {
        let entity = self.entity();
        if !self.is_there() || ae_scene::part(self.peek(), entity, part).is_some() {
            return false;
        }
        ae_scene::add_part(self.world(), entity, Part::new(part));
        true
    }
}

impl One<'_> {
    /// Whether another object has a word in its part **Tags**.
    pub fn has_tag(&self, other: Entity, tag: &str) -> bool {
        has_tag(self.peek(), other, tag)
    }

    /// The nearest other object with a word, up to a distance.
    pub fn nearest_tagged(&self, tag: &str, reach: f32) -> Option<Entity> {
        nearest(self.peek(), self.entity(), self.place(), tag, reach)
    }
}
