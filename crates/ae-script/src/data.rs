//! What is written in files of objects, without making the objects: the price of a sword in a shop.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

use ae_ecs::prelude::*;
use ae_scene::{PartKinds, Patterns, SceneFile, Shown};

use crate::{Me, Pattern, Script};

/// What was read, and the file that it came from.
type Read = (Arc<SceneFile>, Option<Arc<dyn Any + Send + Sync>>);

/// Scripts out of files of objects. One is read anew once its file was.
#[derive(Resource, Default)]
struct Data(HashMap<(TypeId, String), Read>);

fn data<S: Script>(world: &mut World, path: &str) -> Option<Arc<S>> {
    if path.is_empty() {
        return None;
    }
    let folder = world.get_resource::<Shown>()?.folder().to_path_buf();
    let file = world
        .get_resource_or_init::<Patterns>()
        .get(&folder, path)?;
    let key = (TypeId::of::<S>(), path.to_owned());
    if let Some((from, known)) = world.get_resource_or_init::<Data>().0.get(&key)
        && Arc::ptr_eq(from, &file)
    {
        return known.clone()?.downcast().ok();
    }
    let first = file.objects().iter().find(|o| o.parent.is_none());
    let part = first.and_then(|o| o.parts.iter().find(|p| p.kind == S::NAME));
    let kinds = world.get_resource::<PartKinds>();
    let found = kinds.zip(part).and_then(|(kinds, part)| {
        let mut script = S::default();
        script.read(&kinds.get(S::NAME)?.read(part));
        Some(Arc::new(script))
    });
    let any = found.clone().map(|s| s as Arc<dyn Any + Send + Sync>);
    world.resource_mut::<Data>().0.insert(key, (file, any));
    found
}

impl Me<'_> {
    /// The settings of a script in the file of an object, without making that object: what a sword
    /// costs, how strong the next monster is. Nothing if none was chosen, or if the object has no
    /// such script.
    ///
    /// The file is read once, and all who ask get the same. It is what is set in the editor;
    /// nobody has called `start`.
    ///
    /// ```
    /// use ae_script::{Me, Pattern, Script, script};
    ///
    /// script! {
    ///     /// Something to buy.
    ///     pub struct Item {
    ///         /// What it costs.
    ///         price: u32 = 10,
    ///     }
    /// }
    ///
    /// impl Script for Item {}
    ///
    /// fn sum(me: &mut Me, basket: &[Pattern]) -> u32 {
    ///     let items = basket.iter().filter_map(|item| me.data::<Item>(item));
    ///     items.map(|item| item.price).sum()
    /// }
    /// ```
    pub fn data<S: Script>(&mut self, of: &Pattern) -> Option<Arc<S>> {
        data(self.world(), &of.0)
    }
}
