//! Show embers, --lit for dust under a lamp, or a path to a live .avfx file.

use ae_gem_atmosphere_client::AtmosphereGem;
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;

const ID: EffectId = EffectId(1);
const SECTOR: Sector = Sector::new(1_000_000, -1_000_000);

fn show(mut commands: Commands, mut playback: ResMut<Playback>) {
    commands.spawn((
        Camera::default(),
        SECTOR,
        Transform::at(Vec3::new(0., 0.8, 7.)),
    ));
    playback.play(Start {
        id: ID,
        at: Position::new(SECTOR, Vec3::ZERO),
        tick: 0,
    });
}

fn main() -> std::io::Result<AppExit> {
    let mut app = App::new();
    app.add_gem(ClientGem::default());
    let asset = match std::env::args_os().nth(1) {
        Some(arg) if arg == "--lit" => {
            let mut lights = VfxLights::default();
            let at = Position::new(SECTOR, Vec3::new(-0.25, 0.1, 0.));
            assert!(lights.add(at, 0.6, [1., 4., 12.]));
            app.add_gem(AtmosphereGem).insert_resource(lights);
            VfxAsset::from_bytes(ID, include_bytes!("assets/dust.avfx"))?.lit()
        }
        Some(path) => VfxAsset::load(ID, path)?,
        None => VfxAsset::from_bytes(ID, include_bytes!("assets/embers.avfx"))?,
    };
    Ok(app
        .insert_resource(asset)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .add_systems(Startup, show)
        .run())
}
