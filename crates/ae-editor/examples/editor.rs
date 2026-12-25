//! The editor of a small project with a gem and scripts of its own.
//!
//! ```sh
//! cargo run --release -p ae-editor --example editor
//! cargo run --release -p ae-editor --example editor -- FOLDER      # another project folder
//! cargo run --release -p ae-editor --example editor -- --frames 3  # exits by itself
//! cargo run --release -p ae-editor --example editor -- --screenshot editor.png \
//!     [--size 1600x940] [--scene FILE] [--select NAME] [--layout NAME] [--panel NAME]… [--click NAME]… [--ticks N]
//! ```

use std::path::PathBuf;

use ae_editor::{Project, Shown};
use ae_gem_ai::AiGem;
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_film_client::FilmClientGem;
use ae_gem_material_client::MaterialGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_strategic_camera_client::StrategicCameraGem;
use ae_gem_terrain::SolidLandGem;
use ae_gem_terrain_client::TerrainGem;
use ae_gem_ui_client::UiClientGem;
use ae_gem_vegetation::SolidPlantsGem;
use ae_gem_vegetation_client::VegetationGem;
use ae_gem_vfx_client::{VfxGem, VfxViewGem};
use astra_engine_client::prelude::*;

#[path = "project/scripts/mod.rs"]
mod scripts;

fn game(audio: AudioClientGem) -> App {
    let mut app = App::new();
    app.add_gem(StrategicCameraGem)
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(UiClientGem)
        .add_gem(AnimationClientGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .add_gem(FilmClientGem)
        .add_gem(MaterialGem)
        .add_gem(TerrainGem::default())
        .add_gem(SolidLandGem::default())
        .add_gem(VegetationGem::default())
        .add_gem(SolidPlantsGem::default())
        .add_gem(audio)
        .set_tick_rate(TickRate::new(60).expect("more than none"));
    scripts::add(&mut app);
    app
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut folder = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/project"));
    let (mut shown, mut picture, mut size) = (Shown::default(), None, [1600, 940]);
    let mut options = ae_editor::astra::app::AppOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--frames" => options.exit_after_frames = Some(value()?.parse()?),
            "--screenshot" => picture = Some(PathBuf::from(value()?)),
            "--scene" => shown.scene = Some(value()?.into()),
            "--select" => shown.selected = Some(value()?),
            "--layout" => shown.layout = Some(value()?),
            "--panel" => shown.panels.push(value()?),
            "--click" => shown.clicks.push(value()?),
            "--ticks" => shown.ticks = Some(value()?.parse()?),
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').ok_or("a size looks like 1600x940")?;
                size = [w.parse()?, h.parse()?];
            }
            _ if arg.starts_with("--") => return Err(format!("there is no option {arg}").into()),
            _ => folder = arg.into(),
        }
    }
    let town = folder.join("scenes/yard.ascene");
    let scene = shown.scene.take().or(town.is_file().then_some(town));
    // Nobody hears a picture.
    let audio = if picture.is_some() {
        AudioClientGem::silent()
    } else {
        AudioClientGem::default()
    };
    let project = Project::new(folder, move || game(audio))
        .scripts(ae_editor::source!())
        .panel(ae_gem_animation_editor::panel())
        .panel(ae_gem_ai_editor::panel())
        .panel(ae_gem_animation_editor::movement())
        .panel(ae_gem_film_editor::panel())
        .panel(ae_gem_material_editor::panel())
        .panel(ae_gem_terrain_editor::panel())
        .panel(ae_gem_vegetation_editor::panel())
        .panel(ae_gem_material_editor::paint());
    if let Some(path) = picture {
        shown.scene = scene;
        return ae_editor::screenshot(&project, &shown, &path, size);
    }
    let report = ae_editor::run(project, scene.as_deref(), options)?;
    println!("{} frames on {}", report.frames, report.adapter);
    Ok(())
}
