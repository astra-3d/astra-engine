//! The part of a scene that lets bright things glow.

use ae_gem_material_client::{Glow, MaterialGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Gpu, Look, Picture, SceneGem};

#[test]
fn the_largest_glow_counts_until_it_is_gone() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(MaterialGem);
    Picture::set_up(&mut app, &gpu);
    let mut now = |change: &mut dyn FnMut(&mut World)| {
        change(app.world_mut());
        Picture::take(&mut app, [16, 16]);
        app.world().resource::<Look>().glow
    };
    // A game can set it without the part.
    let own = |world: &mut World| world.resource_mut::<Look>().glow = 0.3;
    assert_eq!(now(&mut { own }), 0.3);
    let mut all = Vec::new();
    let glow = now(&mut |world| all = [0.05, 0.1].map(|v| world.spawn(Glow(v)).id()).into());
    assert_eq!(glow, 0.1);
    let mut last = all.pop();
    let glow = now(&mut |world| _ = last.take().map(|id| world.despawn(id)));
    assert_eq!(glow, 0.05);
    let mut first = all.pop();
    let glow = now(&mut |world| _ = first.take().map(|id| world.despawn(id)));
    assert_eq!(glow, 0.0);
}
