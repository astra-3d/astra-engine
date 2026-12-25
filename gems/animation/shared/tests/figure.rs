//! Characters with a graph do what it says.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use ae_gem_animation::{
    Aim, AnimationGem, Animator, Figure, Graph, GraphError, Motions, Play, Spot, seconds,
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
        ..Play::default()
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
    // Nothing jumps on the way back. Limbs that still move would swing on.
    stage.play(0.5);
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

/// A jump with states of its own, and a junction where it ends.
const NESTED: &str = r#"{
    "values": [{ "name": "air" }, { "name": "hit" }, { "name": "tired" }, { "name": "guard", "first": 0.2 }],
    "layers": [{
        "states": [
            { "name": "Go", "does": { "motion": "Idle" } },
            { "name": "Air", "does": { "inside": {
                "states": [
                    { "name": "Start", "once": true, "speed": 4, "does": { "motion": "Jump_Start" } },
                    { "name": "Fly", "does": { "motion": "Jump" } },
                    { "name": "Land", "once": true, "does": { "motion": "Jump_Land" } }
                ],
                "ways": [
                    { "from": ["Start"], "to": "Fly", "after": 0.9 },
                    { "to": "Land", "when": [{ "off": "air" }], "fade": 0.05 }
                ]
            } } },
            { "name": "Ends", "does": "junction" },
            { "name": "Dance", "does": { "motion": "Dance" } },
            { "name": "Hurt", "once": true, "does": { "motion": "Hit_Chest" } }
        ],
        "ways": [
            { "from": ["Go"], "to": "Air", "when": [{ "on": "air" }] },
            { "from": ["Air"], "to": "Ends", "when": [{ "in": "Land" }, { "for": 0.5 }] },
            { "from": ["Ends"], "to": "Go", "when": [{ "on": "tired" }] },
            { "from": ["Ends"], "to": "Dance", "when": [{ "not": { "any": [{ "on": "tired" }, { "on": "air" }] } }] },
            { "to": "Hurt", "when": [{ "fired": "hit" }] }
        ]
    }]
}"#;

#[test]
fn states_have_states_inside_and_ways_go_through_junctions() {
    let mut stage = Stage::new(NESTED);
    let state = |stage: &mut Stage| stage.figure().state(0).unwrap().to_owned();
    stage.play(0.1);
    assert_eq!(state(&mut stage), "Go");
    stage.figure().set("air", 1.0);
    stage.play(0.05);
    assert_eq!(state(&mut stage), "Air/Start");
    stage.play(1.0);
    assert_eq!(state(&mut stage), "Air/Fly");
    assert!(stage.figure().is_in(0, "Air") && !stage.figure().is_in(0, "Ai"));
    stage.figure().set("air", 0.0);
    stage.play(0.1);
    assert_eq!(state(&mut stage), "Air/Land");
    // It has to stay there for a moment, and then the junction says where it goes.
    stage.play(0.3);
    assert_eq!(state(&mut stage), "Air/Land");
    stage.play(0.2);
    assert_eq!(state(&mut stage), "Dance");
    // A way from everywhere also begins inside of others.
    let mut stage = Stage::new(NESTED);
    stage.figure().set("air", 1.0);
    stage.play(0.1);
    stage.figure().fire("hit");
    stage.play(0.05);
    assert_eq!(state(&mut stage), "Hurt");
    // What is written can be read.
    let graph = Graph::from_text(NESTED).unwrap();
    assert_eq!(Graph::from_text(&graph.to_text()).unwrap(), graph);
}

#[test]
fn a_junction_that_leads_nowhere_is_no_way() {
    let text = NESTED.replace(r#"{ "in": "Land" }, { "for": 0.5 }"#, r#"{ "in": "Fly" }"#);
    let mut stage = Stage::new(&text);
    stage.figure().set("air", 1.0);
    stage.play(2.0);
    // Neither of its ways can be gone, so it stays where it is.
    assert_eq!(stage.figure().state(0), Some("Air/Fly"));
    // The ways of what is around are asked before those inside.
    stage.figure().set("tired", 1.0);
    stage.figure().set("air", 0.0);
    stage.play(0.05);
    assert_eq!(stage.figure().state(0), Some("Go"));
}

const BLOW: &str = r#"{
    "values": [{ "name": "guard", "first": 0.2 }, { "name": "next" }],
    "layers": [{
        "states": [
            { "name": "Blow", "once": true, "does": { "motion": "Punch_Cross" } },
            { "name": "Second", "does": { "motion": "Punch_Jab" } }
        ],
        "ways": [{ "from": ["Blow"], "to": "Second", "when": [{ "fired": "next" }, { "during": "hurts" }] }]
    }],
    "events": [{ "motion": "Punch_Cross", "at": 0.3, "until": 0.5, "name": "hurts" }],
    "curves": [{ "motion": "Punch_Cross", "value": "guard",
        "keys": [{ "at": 0, "to": 0, "how": "even" }, { "at": 1, "to": 1 }] }]
}"#;

#[test]
fn moments_go_on_for_a_while_and_movements_set_values() {
    let mut stage = Stage::new(BLOW);
    let (mut begins, mut ends) = (Vec::new(), Vec::new());
    for _ in 0..90 {
        stage.play(1.0 / 60.0);
        let figure = stage.figure();
        let part = figure.part(0).unwrap();
        assert_eq!(figure.is_during("hurts"), (0.3..0.5).contains(&part));
        assert!((figure.get("guard").unwrap() - part).abs() < 0.02);
        begins.extend((!figure.heard().is_empty()).then_some(part));
        ends.extend((!figure.ended().is_empty()).then_some(part));
    }
    assert_eq!((begins.len(), ends.len()), (1, 1));
    assert!((begins[0] - 0.3).abs() < 0.03 && (ends[0] - 0.5).abs() < 0.03);
    // A way asks for it, and what is left in the middle ends too.
    let mut stage = Stage::new(BLOW);
    stage.figure().fire("next");
    stage.play(0.05);
    assert_eq!(stage.figure().state(0), Some("Blow"));
    while !stage.figure().is_during("hurts") {
        stage.play(1.0 / 60.0);
    }
    stage.figure().fire("next");
    stage.play(1.0 / 60.0);
    assert_eq!(stage.figure().state(0), Some("Second"));
    assert_eq!(&*stage.figure().ended()[0], "hurts");
    // Nothing says anything about the value any more.
    stage.play(1.0);
    assert!((stage.figure().get("guard").unwrap() - 0.2).abs() < 1e-3);
}

#[test]
fn a_layer_counts_as_much_as_each_joint_says() {
    let graph = |shares: &str| {
        format!(
            r#"{{ "layers": [
                {{ "states": [{{ "name": "A", "does": {{ "motion": "A_TPose" }} }}] }},
                {{ "joint": "upper body", "shares": {shares},
                   "states": [{{ "name": "B", "does": {{ "motion": "Sword_Idle" }} }}] }}
            ] }}"#
        )
    };
    let pose = |shares: &str| {
        let mut stage = Stage::new(&graph(shares));
        stage.play(0.2);
        stage.pose()
    };
    let (whole, part) = (pose("[]"), pose(r#"[["left arm", 0], ["right arm", 0.5]]"#));
    let still = Stage::new(
        r#"{ "layers": [{ "states": [{ "name": "A", "does": { "motion": "A_TPose" } }] }] }"#,
    );
    let still = {
        let mut still = still;
        still.play(0.2);
        still.pose()
    };
    let at = |name: &str| motions().joint(name).unwrap();
    let turned =
        |a: &[Spot], b: &[Spot], joint: usize| a[joint].rotation.angle_between(b[joint].rotation);
    let (left, right, head) = (at("left forearm"), at("right forearm"), at("chest"));
    assert!(turned(&part, &still, left) < 1e-3);
    assert!(turned(&part, &whole, head) < 1e-3);
    let far = turned(&whole, &still, right);
    let near = turned(&part, &still, right);
    assert!(
        far > 0.3 && (near / far - 0.5).abs() < 0.05,
        "{near} of {far}"
    );
}

#[test]
fn a_mirror_changes_left_and_right() {
    let state = |more: &str| {
        let text = format!(
            r#"{{ "layers": [{{ "states": [{{ "name": "A", "once": true, {more}
            "does": {{ "motion": "Punch_Cross" }} }}] }}] }}"#
        );
        let mut stage = Stage::new(&text);
        stage.play(0.3);
        let mut pose = stage.pose();
        motions().stand(&mut pose);
        pose
    };
    let (own, other) = (state(""), state(r#""mirrored": true,"#));
    let at = |pose: &[Spot], name: &str| pose[motions().joint(name).unwrap()].translation;
    for (a, b) in [
        ("left hand", "right hand"),
        ("right hand", "left hand"),
        ("left foot", "right foot"),
        ("head", "head"),
        ("right forearm", "left forearm"),
        ("left toes", "right toes"),
    ] {
        let (is, wish) = (at(&other, a), at(&own, b) * Vec3::new(-1.0, 1.0, 1.0));
        assert!(is.distance(wish) < 0.02, "{a}: {is} and not {wish}");
    }
}

#[test]
fn limbs_swing_on_when_they_begin_something_else() {
    let text = BLOW.replace("Punch_Jab", "Idle");
    let text = text.replace(r#", { "during": "hurts" }"#, "");
    let hand = motions().joint("right hand").unwrap();
    let place = |stage: &mut Stage| {
        let mut pose = stage.pose();
        motions().stand(&mut pose);
        pose[hand].translation
    };
    let text = text.replace(r#""once": true"#, r#""once": true, "speed": 0.5"#);
    let mut stage = Stage::new(&text);
    stage.play(0.05);
    let mut places = vec![place(&mut stage)];
    let speed = |places: &[Vec3]| {
        let [.., a, b] = places else {
            return Vec3::ZERO;
        };
        *b - *a
    };
    // Until the fist is as fast as it gets.
    while speed(&places).length() < 0.04 {
        stage.play(1.0 / 60.0);
        places.push(place(&mut stage));
    }
    let before = speed(&places);
    stage.figure().fire("next");
    stage.play(1.0 / 60.0);
    places.push(place(&mut stage));
    let after = speed(&places);
    assert_eq!(stage.figure().state(0), Some("Second"));
    assert!(
        after.distance(before) < before.length() * 0.45,
        "{before} {after}"
    );
    // And it comes to where it has to be.
    stage.play(1.0);
    let mut still = Stage::new(&text.replace("Punch_Cross", "Idle"));
    still.play(1.0 / 60.0);
    assert!(place(&mut stage).distance(place(&mut still)) < 0.05);
}

#[test]
fn the_fighter_of_the_example_strikes_three_times() {
    let file = "../../../crates/ae-editor/examples/project/graphs/fighter.agraph";
    let text = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let text = std::fs::read_to_string(text).unwrap();
    let mut stage = Stage::new(&text);
    stage.play(0.2);
    let mut seen = Vec::new();
    let mut hurts = 0;
    for _ in 0..240 {
        if stage.figure().is_during("next") && seen.len() < 5 || seen.len() < 2 {
            stage.figure().fire("strike");
        }
        stage.play(1.0 / 60.0);
        let state = stage.figure().state(1).unwrap().to_owned();
        if seen.last() != Some(&state) {
            seen.push(state);
        }
        hurts += stage
            .figure()
            .heard()
            .iter()
            .filter(|h| &***h == "hurts")
            .count();
    }
    let all = [
        "Combo/Jab",
        "Combo/Cross",
        "Combo/Hook",
        "Combo/Jab",
        "Combo/Cross",
        "Free",
    ];
    assert_eq!((seen.as_slice(), hurts), (&all.map(String::from)[..], 5));
    // It lands and stands up from there.
    stage.figure().set("in_air", 1.0);
    stage.play(1.0);
    assert_eq!(stage.figure().state(0), Some("Air/Fly"));
    stage.figure().set("in_air", 0.0);
    stage.play(0.2);
    assert_eq!(stage.figure().state(0), Some("Air/Land"));
    stage.play(0.6);
    assert_eq!(stage.figure().state(0), Some("Go"));
}

#[test]
fn a_blow_bends_the_body_and_it_comes_back() {
    let mut own = Stage::new(WALKER);
    let mut hit = Stage::new(WALKER);
    own.play(0.5);
    hit.play(0.5);
    assert!(!hit.figure().hit("tail", Vec3::X));
    // From the front, which is to its back.
    assert!(hit.figure().hit("head", Vec3::Z * 8.0));
    let head = |stage: &mut Stage| {
        let mut pose = Vec::new();
        stage.figure().pose(&mut pose);
        let at = |name: &str| pose[motions().joint(name).unwrap()].translation;
        [at("head"), at("left foot")]
    };
    let (mut most, mut steps) = (0.0_f32, 0.0_f32);
    let mut last = head(&mut hit)[0];
    for _ in 0..60 {
        own.play(1.0 / 60.0);
        hit.play(1.0 / 60.0);
        let ([a, foot], [b, still]) = (head(&mut hit), head(&mut own));
        most = most.max((a - b).z);
        steps = steps.max(a.distance(last));
        last = a;
        assert!(foot.distance(still) < 1e-4, "the feet stay");
    }
    assert!((0.03..0.5).contains(&most), "{most}");
    // It is quick, but it does not jump.
    assert!(steps < 0.12, "{steps}");
    own.play(1.0);
    hit.play(1.0);
    let end = head(&mut hit)[0].distance(head(&mut own)[0]);
    assert!(end < 0.005, "{end}");
    // The place alone says which part it is: something at the left hand.
    let mut pose = Vec::new();
    hit.figure().pose(&mut pose);
    let hand = pose[motions().joint("left hand").unwrap()].translation;
    let place = Position::new(Sector::default(), hand);
    hit.figure().hit_at(place, Vec3::NEG_Z * 8.0);
    hit.play(0.05);
    own.play(0.05);
    let names = |joint: &str| motions().joint(joint).unwrap();
    let (a, b) = (hit.pose(), own.pose());
    let bent = |joint: usize| a[joint].rotation.angle_between(b[joint].rotation);
    assert!(bent(names("left forearm")) > 0.02);
    assert!(bent(names("right forearm")) < 1e-3);
}

#[test]
fn a_movement_is_done_in_sections_one_after_the_other() {
    let mut stage = Stage::new(WALKER);
    let find = |name: &str| motions().find(name).unwrap();
    let (draw, shoot) = (find("Sword_Attack"), find("Punch_Cross"));
    let part = |motion, section, is_once| Play {
        motion,
        joint: "upper body",
        fade: 0.1,
        is_once,
        section,
        ..Play::default()
    };
    assert!(!stage.figure().play_then(part(draw, [0.0, 1.0], true)));
    assert!(stage.figure().play(part(draw, [0.1, 0.3], true)));
    assert!(stage.figure().play_then(part(draw, [0.3, 0.4], false)));
    assert!(stage.figure().play_then(part(shoot, [0.2, 1.0], true)));
    let legs = Play {
        joint: "left leg",
        ..part(shoot, [0.0, 1.0], true)
    };
    assert!(!stage.figure().play_then(legs), "that is another part");
    stage.play(1.0 / 60.0);
    let now = stage.figure().motion().unwrap();
    assert!(now.0 == draw && now.1 > 0.1 && now.1 < 0.15, "{now:?}");
    // It holds as long as it is told to.
    for _ in 0..180 {
        stage.play(1.0 / 60.0);
        let (motion, part) = stage.figure().motion().unwrap();
        assert!(motion == draw && (0.1..=0.4).contains(&part), "{part}");
    }
    let (_, held) = stage.figure().motion().unwrap();
    assert!(held >= 0.3);
    stage.figure().go_on();
    stage.play(1.0 / 60.0);
    let now = stage.figure().motion().unwrap();
    assert!(now.0 == shoot && now.1 >= 0.2, "{now:?}");
    stage.play(2.0);
    assert_ne!(stage.figure().motion().unwrap().0, shoot);
}

#[test]
fn a_roll_arrives_where_it_should() {
    let motion = motions().find("Roll_RM").unwrap();
    for (goal, facing) in [
        (Vec3::new(1.5, 0.3, -2.0), Vec3::X),
        (Vec3::new(0.2, 0.0, -6.0), Vec3::NEG_Z),
        (Vec3::new(0.0, 0.0, -0.5), Vec3::Z),
    ] {
        let mut stage = Stage::new(WALKER);
        let aim = Aim {
            place: Position::new(Sector::default(), goal),
            facing: Some(facing),
            by: 0.7,
        };
        let play = Play {
            motion,
            is_once: true,
            aim: Some(aim),
            ..Play::default()
        };
        assert!(stage.figure().play(play));
        let mut last = Vec3::ZERO;
        let mut most = 0.0_f32;
        let place = |stage: &Stage| *stage.app.world().get::<Transform>(stage.who).unwrap();
        for _ in 0..200 {
            stage.play(1.0 / 60.0);
            let (way, turn) = (stage.figure().travel(), stage.figure().turned());
            let part = stage.figure().motion().unwrap().1;
            let mut now = place(&stage);
            now.translation += now.rotation * way;
            now.rotation *= Quat::from_rotation_y(turn);
            most = most.max(now.translation.distance(last));
            last = now.translation;
            stage.app.world_mut().entity_mut(stage.who).insert(now);
            if part >= 0.7 {
                break;
            }
        }
        let end = place(&stage);
        assert!(
            end.translation.distance(goal) < 0.02,
            "{} {goal}",
            end.translation
        );
        assert!((end.rotation * Vec3::NEG_Z).dot(facing) > 0.999);
        // No sudden step in between.
        assert!(most < 0.25, "{most}");
    }
}
