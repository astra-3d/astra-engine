//! A gold cloud moves with its source. Blue sparks stay where they were born.
//! Both cross a sector boundary. The bolt follows the moving blue source.
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::Smooth;

const SECTOR: Sector = Sector::new(1_000_000, -1_000_000);
const DUST: EffectId = EffectId(1);
const ARC: EffectId = EffectId(2);

#[derive(Component)]
struct Source;

#[derive(Resource)]
struct Beam(Handle);

fn centre() -> Position {
    let next = Sector::new(SECTOR.x + 1, SECTOR.z);
    Position::new(SECTOR, next.way_from(SECTOR) * 0.5)
}

fn show(mut commands: Commands, mut playback: ResMut<Playback>) {
    let at = centre();
    let eye = at + Vec3::Z * 8.;
    commands.spawn((Camera::default(), eye.sector, Transform::at(eye.local)));
    let entity = commands
        .spawn((
            Source,
            at.sector,
            Transform::at(at.local),
            Smooth::default(),
        ))
        .id();
    for (space, y, rgb) in [
        (Space::Local, 1., [1., 0.65, 0.22]),
        (Space::World, -1., [0.1, 0.65, 3.]),
    ] {
        let h = playback
            .spawn(
                Start {
                    id: DUST,
                    at,
                    tick: 0,
                },
                1,
            )
            .unwrap();
        let parameters =
            Parameters::new(&[("colour", Value::Rgb(rgb)), ("size", Value::Number(1.8))]).unwrap();
        let attachment = Some(Attachment {
            entity,
            offset: Vec3::Y * y,
            space,
        });
        assert!(playback.configure(
            h,
            Controls {
                parameters,
                attachment
            }
        ));
    }
    let beam = playback
        .spawn(
            Start {
                id: ARC,
                at,
                tick: 0,
            },
            1,
        )
        .unwrap();
    commands.insert_resource(Beam(beam));
}

fn move_source(
    time: Res<TickTime>,
    mut sources: Query<(&mut Sector, &mut Transform), With<Source>>,
    beam: Res<Beam>,
    mut playback: ResMut<Playback>,
) {
    let t = (time.tick % 600) as f32 * std::f32::consts::TAU / 600.;
    let at = centre() + Vec3::X * (3. * (t * 2.).sin());
    for (mut sector, mut pose) in &mut sources {
        *sector = at.sector;
        pose.translation = at.local;
    }
    let parameters = Parameters::new(&[
        ("target", Value::Point(at + Vec3::NEG_Y)),
        ("strength", Value::Number(0.5 + 0.3 * (t * 4.).cos())),
    ])
    .unwrap();
    playback.configure(
        beam.0,
        Controls {
            parameters,
            attachment: None,
        },
    );
}

fn main() -> std::io::Result<AppExit> {
    let mut assets = VfxAssets::default();
    assets.add(VfxAsset::from_bytes(
        DUST,
        include_bytes!("assets/dust.avfx"),
    )?)?;
    assets.add(VfxAsset::from_bytes(
        ARC,
        include_bytes!("assets/arc.avfx"),
    )?)?;
    Ok(App::new()
        .set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(ClientGem::default())
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(assets)
        .add_systems(Startup, show)
        .add_systems(FixedUpdate, move_source)
        .run())
}
