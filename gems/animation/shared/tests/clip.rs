//! Clips from the editor, and faces.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ae_gem_animation::{
    AnimationGem, Animator, Clip, ClipError, Face, Figure, Graph, How, Key, Motions, Moves, Play,
    Spot,
};
use astra_engine::prelude::*;

const TICK: f32 = 1.0 / 60.0;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../crates/ae-editor/examples/project")
}

fn model(name: &str) -> Motions {
    Motions::read(folder().join(format!("models/{name}.glb"))).unwrap()
}

fn key<T: ae_gem_animation::Keyed>(at: f32, to: T) -> Key<T> {
    Key {
        at,
        to,
        how: How::Soft,
    }
}

/// Bows and crouches with the feet where they are, and the right hand goes up.
fn bow() -> Clip {
    let moves = |places: &[Key<Vec3>], turns: &[Key<Quat>]| Moves {
        turns: turns.to_vec(),
        places: places.to_vec(),
    };
    let mut clip = Clip {
        model: "models/mannequin.glb".into(),
        seconds: 2.0,
        repeats: true,
        ..Clip::default()
    };
    let down = [
        key(0.0, Vec3::ZERO),
        key(1.0, Vec3::Y * -0.3),
        key(2.0, Vec3::ZERO),
    ];
    clip.joints.insert("hips".into(), moves(&down, &[]));
    for foot in ["left foot", "right foot"] {
        let still = [key(0.0, Vec3::ZERO)];
        clip.handles.insert(foot.into(), moves(&still, &[]));
    }
    let up = [key(0.0, Vec3::ZERO), key(1.0, Vec3::new(0.0, 0.5, -0.3))];
    clip.handles.insert("right hand".into(), moves(&up, &[]));
    clip
}

/// The places of joints of a movement at a part of it, seen from the model.
fn places(motions: &Motions, name: &str, part: f32) -> Vec<Vec3> {
    let mut spots: Vec<Spot> = Vec::new();
    motions.sample(motions.find(name).unwrap(), part, &mut spots);
    motions.stand(&mut spots);
    spots.iter().map(|s| s.translation).collect()
}

fn with_clip(mut motions: Motions, clip: &Clip) -> Result<Motions, ClipError> {
    let folder = std::env::temp_dir().join(format!("ae-clip-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("models")).unwrap();
    for name in ["mannequin", "head"] {
        let to = folder.join(format!("models/{name}.glb"));
        if !to.exists() {
            std::fs::copy(self::folder().join(format!("models/{name}.glb")), &to).unwrap();
        }
    }
    let thread = std::thread::current();
    let file = format!("{}.aclip", thread.name().unwrap_or("clip"));
    std::fs::write(folder.join(&file), clip.to_text()).unwrap();
    motions.add_file(&folder, &file).map(|()| motions)
}

#[test]
fn feet_that_are_held_stay_while_the_body_goes_down() {
    let name = "feet_that_are_held_stay_while_the_body_goes_down";
    let clip = bow();
    assert_eq!(Clip::from_text(&clip.to_text()).unwrap(), clip);
    // The model that it was made for, and a short one with other joints.
    for body in ["mannequin", "knight"] {
        let motions = with_clip(model(body), &clip).unwrap();
        let build = &motions.build;
        let [start, down] = [0.0, 0.5].map(|part| places(&motions, name, part));
        let hips = build.hips.unwrap();
        let sinks = start[hips].y - down[hips].y;
        assert!(sinks > 0.08, "{body} {sinks}");
        for leg in build.legs {
            let foot = leg.unwrap().end;
            let way = start[foot].distance(down[foot]);
            assert!(way < 0.01, "{body}: a foot goes {way} m");
        }
        let hands = build.arms.map(|a| a.unwrap().end);
        assert!(down[hands[1]].y > start[hands[1]].y + 0.1, "{body}");
        assert!(down[hands[0]].y < start[hands[0]].y - 0.05, "{body}");
    }
}

#[test]
fn a_clip_changes_another_movement() {
    let motions = model("mannequin");
    let mut clip = Clip {
        over: "Walk".into(),
        ..Clip::default()
    };
    clip.seconds = motions.all[motions.find("Walk").unwrap()].length;
    let turn = Quat::from_rotation_y(0.6);
    let moves = Moves {
        turns: vec![key(0.0, turn)],
        ..Moves::default()
    };
    clip.joints.insert("head".into(), moves);
    let motions = with_clip(motions, &clip).unwrap();
    let new = motions.find("a_clip_changes_another_movement").unwrap();
    let walk = motions.find("Walk").unwrap();
    let head = motions.joint("head").unwrap();
    for part in [0.0, 0.3, 0.7, 1.0] {
        for joint in 0..motions.joints.len() {
            let (a, b) = (
                motions.spot(walk, joint, part),
                motions.spot(new, joint, part),
            );
            let gap = a.rotation.angle_between(b.rotation);
            let should = if joint == head { 0.6 } else { 0.0 };
            assert!((gap - should).abs() < 0.03, "{part} {joint} {gap}");
        }
    }
    // It walks, so it goes on like a walk.
    let speeds = [walk, new].map(|m| motions.all[m].ground_speed);
    assert!((speeds[0] - speeds[1]).abs() < 0.05, "{speeds:?}");
    for wrong in ["Fly", "models/none.glb"] {
        clip.over = wrong.into();
        assert!(with_clip(motions.clone(), &clip).is_err());
    }
}

/// Smiles for a second.
fn smile() -> Clip {
    let mut clip = Clip {
        model: "models/head.glb".into(),
        ..Clip::default()
    };
    let keys = vec![key(0.0, 0.0), key(0.5, 1.0), key(1.0, 0.0)];
    clip.shapes.insert("mouthSmile".into(), keys);
    clip
}

fn face(app: &App, entity: Entity, name: &str) -> f32 {
    let face = app.world().get::<Face>(entity).unwrap();
    face.get(name).unwrap()
}

fn go(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / TICK).round() as usize {
        app.frame(Duration::from_secs_f32(TICK));
    }
}

fn awake(motions: Motions, figure: impl FnOnce(&Arc<Motions>) -> Option<Figure>) -> (App, Entity) {
    let mut app = App::new();
    app.add_gem(AnimationGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    app.run_ticks(0).unwrap();
    let motions = Arc::new(motions);
    let (figure, face) = (figure(&motions), Face::new(Arc::clone(&motions)));
    let animator = Animator::new(motions, 0.0);
    let entity = (Sector::ORIGIN, Transform::IDENTITY, animator, face);
    let entity = app.world_mut().spawn(entity).id();
    if let Some(figure) = figure {
        app.world_mut().entity_mut(entity).insert(figure);
    }
    (app, entity)
}

#[test]
fn a_face_does_what_movements_and_scripts_say() {
    let motions = with_clip(model("head"), &smile()).unwrap();
    assert_eq!(motions.shape("mouthsmile").len(), 2);
    assert_eq!(
        motions.shape("mouthSmileLeft"),
        motions.shape("mouthSmile_L")
    );
    assert!(motions.shape("eye").is_empty());
    let (mut app, entity) = awake(motions, |_| None);
    go(&mut app, 0.5);
    let smiles = face(&app, entity, "mouthSmile_L");
    assert!(smiles > 0.95, "{smiles}");
    let set = |app: &mut App, name: &str, value: f32| {
        let mut face = app.world_mut().get_mut::<Face>(entity).unwrap();
        assert!(face.set(name, value, 0.2));
    };
    set(&mut app, "mouthSmile", -0.5);
    set(&mut app, "jawOpen", 0.6);
    go(&mut app, 0.1);
    let half = face(&app, entity, "jawOpen");
    assert!((0.2..0.4).contains(&half), "{half}");
    go(&mut app, 0.9);
    assert_eq!(face(&app, entity, "mouthSmile_R"), -0.5);
    assert!((face(&app, entity, "jawOpen") - 0.6).abs() < 1e-5);
    app.world_mut()
        .get_mut::<Face>(entity)
        .unwrap()
        .free("", 0.1);
    go(&mut app, 1.0);
    assert!(face(&app, entity, "mouthSmile_L") > 0.9);
    assert_eq!(face(&app, entity, "jawOpen"), 0.0);
}

#[test]
fn a_layer_for_the_face_leaves_the_body_alone() {
    let mut motions = with_clip(model("mannequin"), &bow()).unwrap();
    // The mannequin has no face, so it gets the names of one.
    motions.shapes = model("head").shapes;
    let mut motions = with_clip(motions, &smile()).unwrap();
    let last = motions.all.len() - 1;
    assert!(!motions.all[last].shapes.is_empty());
    let text = r#"{"layers":[
        {"states":[{"name":"Stand","does":{"motion":"Idle"}}]},
        {"joint":"face","states":[{"name":"Calm"},{"name":"Glad","does":{"motion":"Smile"},"once":true}],
         "ways":[{"to":"Glad","when":[{"fired":"joke"}],"fade":0.1}]}],
        "values":[{"name":"joke"}]}"#;
    motions.all[last].name = "Smile".into();
    let graph = Graph::from_text(text).unwrap();
    let (mut app, entity) = awake(motions, |m| {
        Some(Figure::new(graph.plan(Arc::clone(m)).unwrap()))
    });
    go(&mut app, 0.3);
    assert_eq!(face(&app, entity, "mouthSmile_L"), 0.0);
    let pose = |app: &App| app.world().get::<Figure>(entity).unwrap().poses()[1].to_vec();
    let before = pose(&app);
    let mut figure = app.world_mut().get_mut::<Figure>(entity).unwrap();
    assert!(figure.fire("joke"));
    go(&mut app, 0.5);
    assert!(face(&app, entity, "mouthSmile_L") > 0.9);
    let after = pose(&app);
    let turned = std::iter::zip(&before, &after)
        .map(|(a, b)| a.rotation.angle_between(b.rotation))
        .fold(0.0, f32::max);
    assert!(turned < 0.2, "it only stands: {turned}");
    // Also over a graph, by its place.
    go(&mut app, 1.0);
    assert_eq!(face(&app, entity, "mouthSmile_L"), 0.0);
    let play = Play {
        motion: last,
        joint: "face",
        speed: 1.0,
        fade: 0.1,
        is_once: true,
        travels: false,
        ..Play::default()
    };
    let mut figure = app.world_mut().get_mut::<Figure>(entity).unwrap();
    assert!(figure.play(play));
    go(&mut app, 0.5);
    assert!(face(&app, entity, "mouthSmile_L") > 0.9);
}
