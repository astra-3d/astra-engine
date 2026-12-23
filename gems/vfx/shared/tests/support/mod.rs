use ae_gem_net::{Conditions, PlayerId, Rehearsal};
use ae_gem_replication::{Player, ReplicationGem, ReplicationSet, Viewpoint};
use ae_gem_vfx::{
    network::{self, Rule},
    *,
};
use astra_engine::prelude::*;

pub const ID: EffectId = EffectId(17);
pub const RULE: Rule = Rule {
    id: ID,
    ticks: 3600,
    priority: 42,
    lightning: true,
};

pub fn origin() -> Position {
    Position::new(Sector::new(1_000_000, -1_000_000), Vec3::X * 511.)
}

fn welcome(players: Query<Entity, Added<Player>>, mut commands: Commands) {
    for p in &players {
        commands.entity(p).insert(Viewpoint {
            position: origin(),
            radius: 100.,
        });
    }
}

fn app(enabled: bool) -> App {
    let mut app = App::new();
    app.add_gem(WorldGem).add_gem(ReplicationGem);
    if enabled {
        app.add_gem(VfxGem);
        assert!(network::install(
            &mut app,
            &[
                RULE,
                Rule {
                    id: EffectId(19),
                    priority: 43,
                    ..RULE
                },
                Rule {
                    id: EffectId(18),
                    ticks: 6,
                    ..RULE
                }
            ]
        ));
    }
    app
}

pub struct Game {
    pub server: App,
    pub client: App,
    pub link: Rehearsal,
}

impl Game {
    pub fn new(enabled: bool) -> Self {
        let (link, server_link) = Rehearsal::new(Conditions::default());
        let mut server = app(enabled);
        server
            .insert_resource(server_link)
            .add_systems(FixedUpdate, welcome.after(ReplicationSet::Receive));
        server.run_ticks(1).unwrap();
        Self {
            server,
            link,
            client: app(enabled),
        }
    }

    pub fn join(&mut self) {
        self.client.insert_resource(self.link.connect(PlayerId(9)));
    }

    pub fn step(&mut self) {
        self.server.run_ticks(1).unwrap();
        self.link.step();
        self.client.run_ticks(1).unwrap();
    }
}
