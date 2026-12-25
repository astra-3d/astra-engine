//! Movements that choose themselves, with a mannequin and walks that were recorded from a person.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ae_gem_animation::{
    AnimationGem, Animator, Does, Figure, Graph, Layer, Machine, Motions, Spot, State,
};
use astra_engine::prelude::*;

const TICK: f32 = 1.0 / 60.0;
const WALKS: [&str; 7] = [
    "walks:Stand",
    "walks:Walk",
    "walks:Run",
    "walks:Back",
    "walks:Side",
    "walks:Side_Run",
    "walks:Turns",
];

fn motions() -> Arc<Motions> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../crates/ae-editor/examples/project/models");
    let mut motions = Motions::read(folder.join("mannequin.glb")).unwrap();
    motions.borrow_file(&folder.join("walks.glb")).unwrap();
    Arc::new(motions)
}

fn chooses(names: &[&str]) -> Graph {
    let state = State {
        name: "Go".into(),
        does: Does::Choose {
            motions: names.iter().map(|n| (*n).to_owned()).collect(),
        },
        ..State::default()
    };
    let layer = Layer {
        machine: Machine {
            states: vec![state],
            ..Machine::default()
        },
        ..Layer::default()
    };
    Graph {
        layers: vec![layer],
        ..Graph::default()
    }
}

/// Somebody who goes by a wish, a little late as in a game.
struct Walker {
    app: App,
    entity: Entity,
    going: Vec3,
    facing: f32,
}

impl Walker {
    fn new(motions: &Arc<Motions>, names: &[&str]) -> Self {
        let mut app = App::new();
        app.add_gem(AnimationGem);
        app.set_tick_rate(TickRate::new(60).unwrap());
        app.run_ticks(0).unwrap();
        let plan = chooses(names).plan(Arc::clone(motions)).unwrap();
        let animator = Animator::new(Arc::clone(motions), 0.0);
        let entity = (
            Sector::ORIGIN,
            Transform::IDENTITY,
            animator,
            Figure::new(plan),
        );
        let entity = app.world_mut().spawn(entity).id();
        Self {
            app,
            entity,
            going: Vec3::ZERO,
            facing: 0.0,
        }
    }

    /// Goes on for one tick. With `turns` it looks to where it goes.
    fn go(&mut self, wish: Vec3, turns: bool) {
        self.going += (wish - self.going) * (1.0 - (-6.0 * TICK).exp());
        if turns && wish.length() > 0.1 {
            let pi = std::f32::consts::PI;
            let way = (f32::atan2(-wish.x, -wish.z) - self.facing + pi).rem_euclid(2.0 * pi) - pi;
            self.facing += way * (1.0 - (-7.0 * TICK).exp());
        }
        let (step, turn) = (self.going * TICK, Quat::from_rotation_y(self.facing));
        let mut entity = self.app.world_mut().entity_mut(self.entity);
        entity.get_mut::<Figure>().unwrap().want(Some(wish));
        let mut at = entity.get_mut::<Transform>().unwrap();
        at.translation += step;
        at.rotation = turn;
        self.app.frame(Duration::from_secs_f32(TICK));
    }

    fn figure(&self) -> &Figure {
        self.app.world().get::<Figure>(self.entity).unwrap()
    }

    /// Where the joints are in the world.
    fn joints(&self) -> Vec<Vec3> {
        let mut pose: Vec<Spot> = Vec::new();
        self.figure().pose(&mut pose);
        let at = self.app.world().get::<Transform>(self.entity).unwrap();
        pose.iter()
            .map(|s| at.translation + at.rotation * s.translation)
            .collect()
    }
}

#[test]
fn feet_stay_on_the_ground_and_nothing_jumps() {
    let motions = motions();
    let mut walker = Walker::new(&motions, &WALKS);
    let build = &motions.build;
    let feet = [0, 1].map(|i| [build.legs[i].unwrap().end, build.toes[i].unwrap()]);
    let rest = walker.joints();
    let (ahead, right) = (Vec3::NEG_Z, Vec3::X);
    // What it wants to do, for how long, and what it has to be seen doing at last.
    let route: [(Vec3, bool, f32, &[&str]); 8] = [
        (Vec3::ZERO, true, 2.0, &["Stand", "Turns"]),
        (ahead, true, 4.0, &["Walk", "Turns"]),
        (ahead * 1.8, true, 4.0, &["Run", "Turns"]),
        (ahead * -1.8, true, 3.0, &["Run", "Turns"]),
        (right, true, 3.0, &["Walk", "Turns"]),
        (-right * 0.8, false, 4.0, &["Back", "Turns"]),
        (ahead * 0.7, false, 4.0, &["Side", "Turns"]),
        (Vec3::ZERO, false, 3.0, &["Stand", "Turns", "Back", "Side"]),
    ];
    for _ in 0..30 {
        walker.go(Vec3::ZERO, true);
    }
    // How fast feet may slide. The least change in a number, also that of another processor, leads
    // to other choices. In 24 runs with small changes the worst were 0, 0.15, 0.25, 0.43, 0.30,
    // 0.14, 0.13 and 0.07. Nobody can turn round while running as suddenly as in the fourth.
    let most = [0.05, 0.2, 0.33, 0.6, 0.4, 0.2, 0.2, 0.12];
    for (nth, (wish, turns, seconds, names)) in route.into_iter().enumerate() {
        let mut before = walker.joints();
        let mut old = Vec::new();
        let (mut slides, mut low, mut jump) = (0.0, 0, 0.0f32);
        for _ in 0..(seconds / TICK) as usize {
            walker.go(wish, turns);
            let joints = walker.joints();
            for foot in feet {
                // Heel and ball are both down, so nothing of the foot should move. A foot that
                // runs is so low for a moment before it stands.
                if foot.iter().all(|j| joints[*j].y < rest[*j].y + 0.015) {
                    let way = |j: usize| (joints[j] - before[j]).with_y(0.0).length();
                    slides += foot.map(way).into_iter().fold(f32::MAX, f32::min);
                    low += 1;
                }
            }
            let speeds: Vec<Vec3> = std::iter::zip(&joints, &before)
                .map(|(a, b)| (*a - *b) / TICK)
                .collect();
            for (a, b) in std::iter::zip(&speeds, &old) {
                jump = jump.max(a.distance(*b));
            }
            (before, old) = (joints, speeds);
        }
        let slides = slides / (low.max(1) as f32 * TICK);
        let (motion, _) = walker.figure().motion().unwrap();
        let name = &motions.all[motion].name;
        println!("{nth} {name}: feet slide {slides:.3} m/s, and speeds jump by {jump:.1} m/s");
        assert!(names.contains(&name.as_str()), "{nth} {name}");
        assert!(low > 0 && slides < most[nth], "{nth} {slides} {low}");
        // At most 7.7 in those runs. A foot that jumps has more than 15.
        assert!(jump < 10.0, "{nth} {jump}");
    }
}

/// Movements on the spot can be chosen too. The recorded person never ran as fast as this.
#[test]
fn who_is_fast_takes_the_movement_that_is_fast() {
    let motions = motions();
    let names = [&WALKS[..], &["Jog_Fwd", "Sprint"]].concat();
    let mut walker = Walker::new(&motions, &names);
    for (speed, name) in [(5.0, "Jog_Fwd_Loop"), (8.5, "Sprint_Loop"), (1.0, "Walk")] {
        for _ in 0..180 {
            walker.go(Vec3::NEG_Z * speed, true);
        }
        let (motion, _) = walker.figure().motion().unwrap();
        assert_eq!(motions.all[motion].name, name, "{speed}");
    }
}

#[test]
fn a_choice_needs_the_whole_body_and_its_movements() {
    let motions = motions();
    let mut graph = chooses(&["walks:Walk"]);
    graph.layers[0].joint = "upper body".into();
    assert!(graph.plan(Arc::clone(&motions)).is_err());
    assert!(chooses(&["Fly"]).plan(Arc::clone(&motions)).is_err());
    assert!(chooses(&[]).plan(Arc::clone(&motions)).is_err());
    let graph = chooses(&WALKS);
    assert_eq!(Graph::from_text(&graph.to_text()).unwrap(), graph);
}
