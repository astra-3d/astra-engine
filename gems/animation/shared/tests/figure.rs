//! Characters with a graph do what it says.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use ae_gem_animation::{
    AnimationGem, Animator, Figure, Graph, GraphError, Motions, Play, Spot, seconds,
};
use astra_engine::prelude::*;

fn motions() -> Arc<Motions> {
    static FILE: OnceLock<Arc<Motions>> = OnceLock::new();
    let file = "../../../crates/ae-editor/examples/project/models/mannequin.glb";
    let read = || Motions::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    Arc::clone(FILE.get_or_init(|| Arc::new(read())))
}

/// Metres per second, in the world.
#[derive(Component)]
struct Way(Vec3);

fn walk(mut all: Query<(&mut Transform, &Way)>, time: Res<TickTime>) {
    for (mut transform, way) in &mut all {
        transform.translation += way.0 * time.delta.as_secs_f32();
    }
}

struct Stage {
    app: App,
    who: Entity,
}

impl Stage {
    fn new(graph: &str) -> Self {
        let plan = Graph::from_text(graph).unwrap().plan(motions()).unwrap();
        Self::with(Figure::new(plan))
    }

    fn with(figure: Figure) -> Self {
        let mut app = App::new();
        app.add_gem(AnimationGem)
            .add_systems(FixedUpdate, walk)
            .set_tick_rate(TickRate::new(60).unwrap());
        app.run_ticks(0).unwrap();
        let place = Transform::at(Vec3::ZERO);
        let animator = Animator::new(motions(), 0.0);
        let who = app
            .world_mut()
            .spawn((animator, figure, place, Way(Vec3::ZERO)));
        let who = who.id();
        Self { app, who }
    }

    fn figure(&mut self) -> Mut<'_, Figure> {
        self.app.world_mut().get_mut::<Figure>(self.who).unwrap()
    }

    fn go(&mut self, way: Vec3) {
        self.app.world_mut().entity_mut(self.who).insert(Way(way));
    }

    fn play(&mut self, seconds: f32) {
        let ticks = (seconds * 60.0).round() as u64;
        self.app.run_ticks(ticks).unwrap();
    }

    /// Each joint as seen from the one above.
    fn pose(&mut self) -> Vec<Spot> {
        self.figure().poses()[1].to_vec()
    }
}

/// The largest angle between the joints of two poses, in degrees.
fn apart(a: &[Spot], b: &[Spot]) -> f32 {
    let angles = a.iter().zip(b).map(|(a, b)| {
        let dot = a.rotation.dot(b.rotation).abs().min(1.0);
        (2.0 * dot.acos()).to_degrees()
    });
    angles.fold(0.0, f32::max)
}

const WALKER: &str = r#"{ "layers": [{ "states": [{ "name": "Go", "fits": true, "does":
    { "line": { "by": "speed", "motions": [[0, "Idle"], [1.05, "Walk"], [5.8, "Jog_Fwd"]] } }
}] }] }"#;

fn wave(joint: &str) -> Play<'_> {
    Play {
        motion: motions().find("Punch_Cross").unwrap(),
        joint,
        speed: 1.0,
        fade: 0.1,
        is_once: true,
        travels: false,
    }
}

#[test]
fn mistakes_in_a_graph_are_told() {
    let plan = |text: &str| Graph::from_text(text).and_then(|g| g.plan(motions()));
    let state =
        |does: &str| format!(r#"{{"layers":[{{"states":[{{"name":"A","does":{does}}}]}}]}}"#);
    let says = |text: &str| plan(text).unwrap_err().to_string();
    assert!(says(&state(r#"{"motion":"Fly"}"#)).contains("movement \"Fly\""));
    let line = r#"{"line":{"by":"mood","motions":[[0,"Idle"]]}}"#;
    assert!(says(&state(line)).contains("value \"mood\""));
    let none = r#"{"line":{"by":"speed","motions":[]}}"#;
    assert!(matches!(plan(&state(none)), Err(GraphError::Wrong(_))));
    assert!(matches!(plan("{}"), Err(GraphError::Wrong(_))));
    assert!(matches!(plan(r#"{"layer":[]}"#), Err(GraphError::Text(_))));
    let same = r#"{"values":[{"name":"speed"}],"layers":[{"states":[{"name":"A"}]}]}"#;
    assert!(matches!(plan(same), Err(GraphError::Wrong(_))));
    let joint = r#"{"layers":[{"joint":"Tail","states":[{"name":"A"}]}]}"#;
    assert!(says(joint).contains("joint \"Tail\""));
    // What is written can be read.
    let graph = Graph::from_text(WALKER).unwrap();
    assert_eq!(Graph::from_text(&graph.to_text()).unwrap(), graph);
}

#[test]
fn a_line_goes_from_standing_to_running_in_step() {
    let mut stage = Stage::new(WALKER);
    stage.play(0.5);
    let does = |stage: &mut Stage| {
        let (motion, _) = stage.figure().motion().unwrap();
        motions().all[motion].name.clone()
    };
    assert_eq!(does(&mut stage), "Idle_Loop");
    let mut before = stage.pose();
    let mut most = 0.0_f32;
    // It speeds up like somebody who runs off.
    for i in 0..120_u8 {
        stage.go(Vec3::NEG_Z * f32::from(i) / 120.0 * 5.8);
        stage.play(1.0 / 60.0);
        let now = stage.pose();
        most = most.max(apart(&before, &now));
        before = now;
    }
    // The shins of a runner turn by 27 degrees in a tick.
    assert!(most < 28.0, "{most}");
    stage.play(1.0);
    assert_eq!(does(&mut stage), "Jog_Fwd_Loop");
    // The feet are as fast as the ground.
    let (motion, from) = stage.figure().motion().unwrap();
    let length = motions().all[motion].length;
    stage.play(0.1);
    let (_, to) = stage.figure().motion().unwrap();
    let rate = (to - from).rem_euclid(1.0) / 0.1 * length;
    assert!((rate - 1.0).abs() < 0.05, "{rate}");
}

#[test]
fn a_plane_shows_each_movement_alone_at_its_place() {
    let graph = r#"{ "layers": [{ "states": [{ "name": "Go", "does": { "plane": {
        "by": ["ahead", "aside"], "motions": [
            [[0, 0], "Idle"], [[2, 0], "Walk"], [[-2, 0], "Crouch_Fwd"], [[0, 2], "Jog_Fwd"]
        ] } } }] }] }"#;
    let mut stage = Stage::new(graph);
    for (way, name) in [
        (Vec3::ZERO, "Idle"),
        (Vec3::NEG_Z * 2.0, "Walk"),
        (Vec3::Z * 2.0, "Crouch_Fwd"),
        (Vec3::X * 2.0, "Jog_Fwd"),
    ] {
        stage.go(way);
        stage.play(1.5);
        let motion = motions().find(name).unwrap();
        assert!(stage.figure().does(motion), "{name}");
        let (_, part) = stage.figure().motion().unwrap();
        let mut alone = Vec::new();
        motions().sample(motion, part, &mut alone);
        let far = apart(&stage.pose(), &alone);
        assert!(far < 2.0, "{name}: {far}");
    }
}

#[test]
fn ways_lead_to_other_states() {
    let graph = r#"{ "values": [{ "name": "armed" }, { "name": "hit" }],
        "layers": [{ "states": [
            { "name": "Stand", "does": { "motion": "Idle" } },
            { "name": "Guard", "does": { "motion": "Sword_Idle" } },
            { "name": "Hurt", "once": true, "does": { "motion": "Hit_Chest" } }
        ], "ways": [
            { "to": "Hurt", "when": [{ "fired": "hit" }], "fade": 0.05 },
            { "from": ["Hurt"], "to": "Guard", "after": 0.9 },
            { "from": ["Stand"], "to": "Guard", "when": [{ "on": "armed" }] },
            { "from": ["Guard"], "to": "Stand", "when": [{ "off": "armed" }], "fade": 0.3 }
        ] }] }"#;
    let mut stage = Stage::new(graph);
    stage.play(0.5);
    assert_eq!(stage.figure().state(0), Some("Stand"));
    assert!(!stage.figure().set("mood", 1.0));
    assert!(stage.figure().set("armed", 1.0));
    stage.play(0.1);
    assert_eq!(stage.figure().state(0), Some("Guard"));
    assert!(stage.figure().fire("hit"));
    stage.play(0.1);
    assert_eq!(stage.figure().state(0), Some("Hurt"));
    let length = motions().all[motions().find("Hit_Chest").unwrap()].length;
    stage.play(length);
    assert_eq!(stage.figure().state(0), Some("Guard"));
    // Nothing jumps on the way back.
    let before = stage.pose();
    stage.figure().set("armed", 0.0);
    stage.play(1.0 / 60.0);
    assert_eq!(stage.figure().state(0), Some("Stand"));
    let far = apart(&before, &stage.pose());
    assert!(far < 4.0, "{far}");
}

#[test]
fn an_arm_strikes_while_the_legs_walk() {
    let mut stage = Stage::new(WALKER);
    let mut other = Stage::new(WALKER);
    for stage in [&mut stage, &mut other] {
        stage.go(Vec3::NEG_Z * 1.05);
        stage.play(1.0);
    }
    let arm = motions().below("DEF-upper_arm.R").unwrap();
    assert!(arm.len() > 10 && arm.len() < 25, "{arm:?}");
    assert!(stage.figure().play(wave("DEF-upper_arm.R")));
    assert!(!stage.figure().play(wave("Tail")));
    for stage in [&mut stage, &mut other] {
        stage.play(0.4);
    }
    let (a, b) = (stage.pose(), other.pose());
    assert!(apart(&a[arm.clone()], &b[arm.clone()]) > 20.0);
    assert!(apart(&a[..arm.start], &b[..arm.start]) < 0.1);
    assert!(apart(&a[arm.end..], &b[arm.end..]) < 0.1);
    // It ends by itself, and without a jump.
    let mut before = stage.pose();
    let mut most = 0.0_f32;
    for _ in 0..90 {
        stage.play(1.0 / 60.0);
        let now = stage.pose();
        most = most.max(apart(&before[arm.clone()], &now[arm.clone()]));
        before = now;
    }
    other.play(1.5);
    assert!(apart(&before, &other.pose()) < 0.1);
    assert!(most < 25.0, "{most}");
}

#[test]
fn added_movements_only_change_what_differs() {
    let graph = |much: &str| {
        format!(
            r#"{{ "layers": [
            {{ "states": [{{ "name": "Stand", "does": {{ "motion": "Pistol_Idle" }} }}] }},
            {{ "joint": "DEF-spine.001", "added_to": "Pistol_Aim_Neutral", "much": {much},
               "states": [{{ "name": "Up", "does": {{ "motion": "Pistol_Aim_Up" }} }}] }}
        ] }}"#
        )
    };
    let pose = |much: &str| {
        let mut stage = Stage::new(&graph(much));
        stage.play(0.5);
        stage.pose()
    };
    let (none, half, whole) = (pose("0"), pose("0.5"), pose("1"));
    let (some, all) = (apart(&none, &half), apart(&none, &whole));
    assert!(all > 10.0 && (some / all - 0.5).abs() < 0.1, "{some} {all}");
    let spine = motions().below("DEF-spine.001").unwrap();
    assert!(apart(&none[..spine.start], &whole[..spine.start]) < 0.1);
}

#[test]
fn moments_are_told_once_each_time() {
    let graph = r#"{ "layers": [{ "states": [{ "name": "Walk", "does": { "motion": "Walk" } }] }],
        "events": [{ "motion": "Walk", "at": 0, "name": "left" },
                   { "motion": "Walk", "at": 0.5, "name": "right" }] }"#;
    let mut stage = Stage::new(graph);
    let length = motions().all[motions().find("Walk").unwrap()].length;
    let mut heard = Vec::new();
    for _ in 0..(length * 3.0 * 60.0) as u32 - 2 {
        stage.play(1.0 / 60.0);
        heard.extend(stage.figure().heard().iter().map(|h| h.to_string()));
    }
    assert_eq!(heard, ["left", "right", "left", "right", "left", "right"]);
}

#[test]
fn a_roll_carries_its_character() {
    let mut stage = Stage::with(Figure::over(motions()));
    let motion = motions().find("Roll_RM").unwrap();
    let root = motions().all[motion].root.expect("it goes somewhere");
    assert_eq!(motions().all[motions().find("Walk").unwrap()].root, None);
    stage.figure().play(Play {
        motion,
        joint: "",
        travels: true,
        ..wave("")
    });
    let mut way = Vec3::ZERO;
    let mut farthest = 0.0_f32;
    for _ in 0..180 {
        stage.play(1.0 / 60.0);
        if stage.app.world().get::<Figure>(stage.who).is_none() {
            break;
        }
        way += stage.figure().travel();
        let mut spots = Vec::new();
        stage.figure().pose(&mut spots);
        farthest = farthest.max(spots[root].translation.with_y(0.0).length());
    }
    // It looks along -Z, and the shape stays with its entity.
    assert!(way.z < -1.0 && way.x.abs() < 0.2 && way.y == 0.0, "{way}");
    assert!(farthest < 0.05, "{farthest}");
    // It has nothing left to do, and is one of the crowd again.
    assert!(stage.app.world().get::<Figure>(stage.who).is_none());
}

#[test]
fn without_layers_it_does_what_its_animator_says() {
    let mut stage = Stage::with(Figure::over(motions()));
    // Without the gem for physics there is no ground, but it stays a figure for that.
    assert!(stage.figure().set_feet(true));
    stage.play(0.7);
    let now = seconds(stage.app.world().resource::<TickTime>());
    let animator = stage.app.world().get::<Animator>(stage.who).unwrap();
    let mut should = Vec::new();
    motions().sample(animator.motion(), animator.part(now) as f32, &mut should);
    let far = apart(&stage.pose(), &should);
    assert!(far < 0.1, "{far}");
    // Nobody works for somebody who is not watched, but everything goes on.
    let old = stage.pose();
    stage.figure().set_watched(false);
    stage.figure().play(wave(""));
    stage.play(0.3);
    assert_eq!(stage.pose(), old);
    assert!(stage.figure().motion().unwrap().1 > 0.1);
}

#[test]
fn a_trunk_keeps_its_direction_and_an_arm_follows() {
    let mut stage = Stage::new(WALKER);
    stage.go(Vec3::NEG_Z * 5.8);
    stage.play(1.0);
    let motion = motions().find("Sword_Idle").unwrap();
    stage.figure().play(Play {
        motion,
        is_once: false,
        ..wave("DEF-spine.001")
    });
    stage.play(0.5);
    let (_, part) = stage.figure().motion().unwrap();
    let mut alone = Vec::new();
    motions().sample(motion, part, &mut alone);
    motions().stand(&mut alone);
    let mut pose = Vec::new();
    stage.figure().pose(&mut pose);
    let trunk = motions().below("DEF-spine.001").unwrap();
    let far = apart(&pose[trunk.clone()], &alone[trunk.clone()]);
    assert!(far < 0.5, "{far}");
    assert!(apart(&pose[..trunk.start], &alone[..trunk.start]) > 10.0);
}

#[test]
fn a_changed_graph_goes_on_where_it_was() {
    let text = |speed: f32, more: &str| {
        format!(
            r#"{{ "values": [{{ "name": "armed" }}], "layers": [{{ "states": [
            {{ "name": "Rest", "does": {{ "motion": "Idle" }} }}{more},
            {{ "name": "Go", "speed": {speed}, "does": {{ "motion": "Walk" }} }}],
            "ways": [{{ "from": ["Rest"], "to": "Go", "when": [{{ "on": "armed" }}] }}] }}] }}"#
        )
    };
    let plan = |text: &str| {
        let graph = Graph::from_text(text).unwrap();
        // What an editor writes is the same graph.
        assert_eq!(Graph::from_text(&graph.to_text()).unwrap(), graph);
        graph.plan(motions()).unwrap()
    };
    let mut stage = Stage::with(Figure::new(plan(&text(1.0, ""))));
    stage.figure().set("armed", 1.0);
    stage.play(0.5);
    let before = stage.figure().poses()[1].to_vec();
    let part = stage.figure().part(0).unwrap();
    let more = r#", { "name": "New", "does": { "motion": "Dance" } }"#;
    stage.figure().change(plan(&text(2.0, more)));
    assert_eq!(stage.figure().state(0), Some("Go"));
    assert_eq!(stage.figure().get("armed"), Some(1.0));
    stage.play(1.0 / 60.0);
    let figure = stage.figure();
    let after = figure.part(0).unwrap();
    assert!(after > part && after < part + 0.1, "{part} {after}");
    for (a, b) in figure.poses()[1].iter().zip(&before) {
        assert!(a.rotation.angle_between(b.rotation) < 0.2);
    }
}

#[test]
fn who_is_far_away_does_the_same_with_fewer_poses() {
    let poses = |pace: u8| {
        let mut stage = Stage::new(WALKER);
        stage.figure().set_pace(pace);
        stage.play(0.5);
        stage.go(Vec3::NEG_Z * 1.4);
        stage.play(0.4);
        stage.figure().play(wave("DEF-upper_arm.R"));
        let (mut all, mut new) = (Vec::new(), 0);
        for _ in 0..24 {
            stage.app.run_ticks(1).unwrap();
            let [gone, apart] = stage.figure().between();
            assert!(gone < pace && apart == pace, "{gone} {apart}");
            new += u32::from(gone == 0);
            all.push((gone, stage.pose()));
        }
        assert_eq!(new, 24 / u32::from(pace));
        all
    };
    for (one, four) in poses(1).iter().zip(poses(4)) {
        if four.0 == 0 {
            // Soft changes have gone just as far.
            let far = apart(&one.1, &four.1);
            assert!(far < 4.0, "{far}");
        }
    }
}
