//! The editor of a small project with two gems and a part of its own.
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
use ae_gem_strategic_camera_client::StrategicCameraGem;
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{AddPart, PartKind, Property};

/// Turns around the upright axis.
#[derive(Component)]
struct Spin(f32);

const SPIN: &[Property] = &[Property::number(
    "speed",
    "Speed",
    "How far it turns in a second.",
    90.0,
    (-3600.0, 3600.0),
    "°",
)];

struct SpinGem;

impl Gem for SpinGem {
    fn info(&self) -> GemInfo {
        GemInfo {
            name: "example-spin",
            version: "0.1.0",
        }
    }

    fn build(&self, app: &mut App) {
        app.add_part(PartKind::new(
            "spin",
            "Spin",
            "Turns around the upright axis while the game runs.",
            SPIN,
            |set| (Spin(set.number("speed").to_radians()), Smooth::default()),
        ))
        .add_systems(FixedUpdate, spin)
        .add_systems(Startup, || log::info!("the game has started"));
    }
}

fn spin(time: Res<TickTime>, mut things: Query<(&Spin, &mut Transform)>) {
    for (Spin(speed), mut transform) in &mut things {
        let turn = Quat::from_rotation_y(speed * time.delta.as_secs_f32());
        transform.rotation = (turn * transform.rotation).normalize();
    }
}

fn game() -> App {
    let mut app = App::new();
    app.add_gem(StrategicCameraGem).add_gem(SpinGem);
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
    let project = Project::new(folder, game);
    if let Some(path) = picture {
        shown.scene = scene;
        return ae_editor::screenshot(&project, &shown, &path, size);
    }
    let report = ae_editor::run(project, scene.as_deref(), options)?;
    println!("{} frames on {}", report.frames, report.adapter);
    Ok(())
}
