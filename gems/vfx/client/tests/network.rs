//! Compare continuous playback and a real replicated late join on the same GPU.
#![cfg(feature = "network")]
use ae_gem_net::{Conditions, PlayerId, Rehearsal};
use ae_gem_replication::{Player, ReplicationGem, ReplicationSet, Viewpoint};
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const ID: EffectId = EffectId(1);
const SIZE: [u32; 2] = [384, 216];

fn app() -> App {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(WorldGem)
        .add_gem(ReplicationGem)
        .add_gem(VfxGem);
    assert!(network::install(
        &mut app,
        &[network::Rule {
            id: ID,
            ticks: 600,
            priority: 1,
            lightning: false
        }]
    ));
    app
}

fn viewer(gpu: &Gpu, network: &mut Rehearsal, id: u64) -> App {
    let mut client = app();
    let dust = include_bytes!("../examples/assets/dust.avfx");
    client
        .add_gem(SceneGem)
        .add_gem(VfxViewGem)
        .insert_resource(VfxAsset::from_bytes(ID, dust).unwrap())
        .insert_resource(network.connect(PlayerId(id)));
    Picture::set_up(&mut client, gpu);
    client.world_mut().spawn((
        Camera::default(),
        Sector::ORIGIN,
        Transform::at(Vec3::Z * 6.),
    ));
    client
}

fn frame(client: &mut App) -> Picture {
    client.run_ticks(1).unwrap();
    client.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
    Picture::take(client, SIZE)
}

fn sample(client: &App) -> (u64, u32) {
    let pool = client.world().resource::<Playback>();
    let (handle, _, _) = pool.requests().next().unwrap();
    pool.server_sample(handle).unwrap()
}

#[test]
fn late_join_matches_continuous_play_after_the_live_interval_is_ready() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut link, server_link) = Rehearsal::new(Conditions::default());
    let mut server = app();
    let welcome = |players: Query<Entity, Added<Player>>, mut commands: Commands| {
        for player in &players {
            commands.entity(player).insert(Viewpoint {
                position: Position::default(),
                radius: 50.,
            });
        }
    };
    server
        .insert_resource(server_link)
        .add_systems(FixedUpdate, welcome.after(ReplicationSet::Receive));
    let mut first = viewer(&gpu, &mut link, 1);
    server.run_ticks(1).unwrap();
    network::start(
        server.world_mut(),
        None,
        ID,
        Position::default(),
        42,
        Parameters::default(),
    )
    .unwrap();
    for _ in 0..76 {
        server.run_ticks(1).unwrap();
        link.step();
        frame(&mut first);
    }
    let mut late = viewer(&gpu, &mut link, 2);
    let mut hidden = false;
    let mut compared = 0;
    for _ in 0..18 {
        server.run_ticks(1).unwrap();
        link.step();
        let reference = frame(&mut first);
        let actual = frame(&mut late);
        let stats = late.world().resource::<VfxStats>();
        if stats.warming > 0 {
            hidden = true;
            assert_eq!(stats.groups, 0);
        } else if stats.visible > 0 {
            assert_eq!(sample(&first), sample(&late));
            assert_eq!(sample(&late).1, 42);
            assert!(reference.pixels.iter().filter(|p| p[0] > 8).count() > 20);
            assert!(
                reference == actual,
                "late frame differs at {:?}",
                sample(&late)
            );
            compared += 1;
        }
    }
    assert!(hidden);
    assert!(compared >= 6, "only {compared} equal frames");
}
