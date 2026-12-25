//! Pictures of a scene of the example project under a real sky, one after the other while the
//! camera goes sideways.
//!
//! ```sh
//! cargo run --release -p ae-gem-material-client --example gallery -- gallery 15 6
//! ```
//!
//! The first word is how the files begin, then come the hour of the day (without one there is no
//! sky), how many pictures there are, and the scene.

use ae_gem_atmosphere_client::{AtmosphereGem, sun_direction};
use ae_gem_material_client::{MaterialGem, Materials, Wears};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Gpu, Picture, SceneGem, WaitsForKinds};
use astra_engine_client::scene::{SceneFile, SceneFileGem, show};

const PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../crates/ae-editor/examples/project"
);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let start = args.next().unwrap_or("gallery".into());
    let hour: Option<f32> = args.next().and_then(|hour| hour.parse().ok());
    let count: u16 = args.next().map_or(Ok(1), |count| count.parse())?;
    let scene = args.next().unwrap_or("scenes/gallery.ascene".into());
    let gpu = Gpu::headless()?;
    let mut app = App::new();
    app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
    if hour.is_some() {
        app.add_gem(AtmosphereGem);
    }
    app.add_gem(MaterialGem);
    Picture::set_up(&mut app, &gpu);
    app.insert_resource(WaitsForKinds);
    app.run_ticks(0)?;
    let scene = SceneFile::read(format!("{PROJECT}/{scene}"))?;
    show(app.world_mut(), &scene, PROJECT.as_ref());
    app.run_ticks(1)?;
    let world = app.world_mut();
    if let Some(hour) = hour {
        world.resource_mut::<Sun>().direction = sun_direction(hour, 45.0, 10.0);
    }
    let mut cameras = world.query_filtered::<(Entity, &Transform), With<Camera>>();
    let (camera, first) = cameras.single(world).map(|(id, place)| (id, *place))?;
    for i in 0..count {
        let aside = f32::from(i) * 0.05;
        let eye = first.translation + first.rotation * Vec3::X * aside;
        let place = Transform {
            translation: eye,
            ..first
        };
        app.world_mut().entity_mut(camera).insert(place);
        let file = format!("{start}-{i}.png");
        Picture::take(&mut app, [1600, 900]).save(&file)?;
        println!("{file}");
        let materials = app.world().resource::<Materials>();
        for wears in app
            .world()
            .try_query::<&Wears>()
            .iter_mut()
            .flat_map(|q| q.iter(app.world()))
        {
            if let Some(mistake) = materials.mistake(&wears.file) {
                return Err(format!("{}: {mistake}", wears.file).into());
            }
        }
    }
    Ok(())
}
