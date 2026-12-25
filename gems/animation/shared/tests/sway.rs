//! Tails, ears and capes that swing by themselves.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ae_gem_animation::{AnimationGem, Animator, Breeze, Figure, Motions, Spot, Sway, seconds};
use astra_engine::prelude::*;

fn model(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = folder.join("../../../crates/ae-editor/examples/project/models");
    folder.join(name)
}

struct Stage {
    app: App,
    entity: Entity,
    motions: Arc<Motions>,
}

impl Stage {
    fn new(file: &str, motion: &str, sway: Option<Sway>) -> Self {
        let mut app = App::new();
        app.add_gem(AnimationGem);
        app.run_ticks(1).unwrap();
        let motions = Arc::new(Motions::read(model(file)).unwrap());
        let now = seconds(app.world().resource::<TickTime>());
        let mut animator = Animator::new(Arc::clone(&motions), now);
        animator.go_over(motions.find(motion).unwrap(), now, 1.0, 0.0);
        let mut figure = Figure::over(Arc::clone(&motions));
        if let Some(sway) = sway {
            assert!(figure.sway(&[sway]) > 0);
        } else {
            // Otherwise it would go back to the crowd.
            figure.look_at(Some(
                Position::new(Sector::default(), Vec3::NEG_Z * 100.0).into(),
            ));
        }
        let place = Transform::at(Vec3::ZERO);
        let entity = app.world_mut().spawn((animator, figure, place)).id();
        Self {
            app,
            entity,
            motions,
        }
    }
    fn tick(&mut self, change: impl FnOnce(&mut Transform)) {
        let world = self.app.world_mut();
        change(&mut world.get_mut::<Transform>(self.entity).unwrap());
        let tick = self.app.world().resource::<TickTime>().delta;
        self.app.advance(tick.max(Duration::from_millis(1)));
    }
    fn joint(&self, name: &str) -> Vec3 {
        let mut pose: Vec<Spot> = Vec::new();
        let figure = self.app.world().get::<Figure>(self.entity).unwrap();
        figure.pose(&mut pose);
        pose[self.motions.joint(name).unwrap()].translation
    }
}

#[test]
fn a_tail_stays_as_made_while_nothing_happens() {
    let mut own = Stage::new("fox.glb", "Idle", None);
    let mut swings = Stage::new("fox.glb", "Idle", Some(Sway::default()));
    for _ in 0..240 {
        own.tick(|_| {});
        swings.tick(|_| {});
        let far = own.joint("Tail8").distance(swings.joint("Tail8"));
        assert!(far < 0.15, "{far}");
    }
}

#[test]
fn a_tail_goes_after_the_body_and_comes_back() {
    let mut fox = Stage::new("fox.glb", "Idle", Some(Sway::default()));
    (0..60).for_each(|_| fox.tick(|_| {}));
    let still = fox.joint("Tail8");
    // It turns round to its left. The tail stays behind, which is to its right.
    let mut far = 0.0_f32;
    for _ in 0..12 {
        fox.tick(|t| t.rotation = Quat::from_rotation_y(0.12) * t.rotation);
        far = far.max((fox.joint("Tail8") - still).length());
    }
    assert!(far > 0.1, "{far}");
    // It swings over to the other side, and comes to rest.
    let mut sides = [0.0_f32; 2];
    for _ in 0..240 {
        fox.tick(|_| {});
        let aside = fox.joint("Tail8").x - still.x;
        sides = [sides[0].min(aside), sides[1].max(aside)];
    }
    assert!(sides[0] < -0.02 && sides[1] > 0.02, "{sides:?}");
    let end = fox.joint("Tail8").distance(still);
    assert!(end < 0.08, "{end}");
}

#[test]
fn it_is_the_same_far_from_the_middle_and_after_a_jump() {
    let mut fox = Stage::new("fox.glb", "Gallop", Some(Sway::default()));
    for i in 0..200 {
        // It runs, and is put somewhere else in between.
        fox.tick(|t| t.translation.z -= if i == 100 { 700.0 } else { 0.1 });
        let long = fox.joint("Tail7").distance(fox.joint("Tail8"));
        assert!(long.is_finite() && long < 0.2, "{long}");
        let tail = fox.joint("Tail1").distance(fox.joint("Tail8"));
        assert!(tail > 0.1, "{tail}");
    }
}

#[test]
fn a_cape_does_not_go_through_the_back() {
    let names = || Sway {
        joints: "Knight_Cape".into(),
        firm: 0.1,
        bends: 170.0,
        ..Sway::default()
    };
    let mut knight = Stage::new("knight.glb", "Idle", Some(names()));
    // How far back the lower end of the cape is, as a part of its length.
    let cape = |knight: &Stage, still: Quat| {
        let figure = knight.app.world().get::<Figure>(knight.entity).unwrap();
        let mut pose = Vec::new();
        figure.pose(&mut pose);
        let now = pose[knight.motions.joint("Knight_Cape").unwrap()].rotation;
        (now, (now * still.inverse() * Vec3::NEG_Y).z)
    };
    (0..60).for_each(|_| knight.tick(|_| {}));
    let (still, _) = cape(&knight, Quat::IDENTITY);
    // He walks backwards, so the air pushes the cape against his back.
    let mut low = 0.0_f32;
    for _ in 0..120 {
        knight.tick(|t| t.translation.z += 0.12);
        low = low.min(cape(&knight, still).1);
    }
    let mut high = 0.0_f32;
    for _ in 0..120 {
        knight.tick(|t| t.translation.z -= 0.12);
        high = high.max(cape(&knight, still).1);
    }
    assert!(high > 0.3, "it flies when he runs: {high}");
    assert!(low > -0.12, "{low}");
}

#[test]
fn wind_takes_a_tail_along() {
    let sway = Sway {
        air: 3.0,
        ..Sway::default()
    };
    let mut fox = Stage::new("fox.glb", "Idle", Some(sway));
    (0..60).for_each(|_| fox.tick(|_| {}));
    let still = fox.joint("Tail8");
    fox.app.world_mut().insert_resource(Breeze {
        way: Vec3::X * 12.0,
        gusts: 0.5,
    });
    (0..120).for_each(|_| fox.tick(|_| {}));
    let way = fox.joint("Tail8") - still;
    assert!(way.x > 0.08, "{way}");
}
