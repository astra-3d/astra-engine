//! What a tick costs with thousands of monsters that each have a body and a script of their own,
//! as somebody would build them in the editor.

use std::path::Path;
use std::time::Instant;

use ae_gem_physics_client::{BODY, COLLIDER, Physical, PhysicalOne, PhysicsClientGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{Part, Place, SHAPE, SceneFile, SceneFileGem, Value, show};

script! {
    /// Runs to the middle.
    struct Chaser {}
}
impl Script for Chaser {
    fn fixed_update(&mut self, me: &mut Me<'_>) {
        let way = -me.position().with_y(0.0).normalize_or_zero() * 3.0;
        let now = me.velocity();
        me.set_velocity(way.with_y(now.y));
    }
}

script! {
    /// The same, all at once.
    struct Crowd {}
}
impl Script for Crowd {
    fn crowd_update(&mut self, me: &mut One<'_>) {
        let way = -me.position().with_y(0.0).normalize_or_zero() * 3.0;
        let now = PhysicalOne::velocity(me);
        PhysicalOne::set_velocity(me, way.with_y(now.y));
    }
}

fn main() {
    for (kind, count) in ["Chaser", "Crowd"]
        .into_iter()
        .flat_map(|kind| [1000_u16, 5000, 10_000].map(|count| (kind, count)))
    {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(PhysicsClientGem)
            .add_script::<Chaser>()
            .add_script::<Crowd>()
            .init_resource::<Input>()
            .set_tick_rate(TickRate::new(60).unwrap());
        app.time_gems(true);
        app.build().unwrap();
        let mut scene = SceneFile::default();
        let shape = |form: &str| Part::new(SHAPE).with("form", Value::Text(form.into()));
        let floor = scene.add("Floor", None, vec![shape("Plane"), Part::new(COLLIDER)]);
        scene.get_mut(floor).unwrap().place.scale = [500.0, 1.0, 500.0];
        for i in 0..count {
            let body = Part::new(BODY).with("upright", Value::Switch(true));
            let collider = Part::new(COLLIDER).with("friction", Value::Number(0.0));
            let parts = vec![shape("Capsule"), body, collider, Part::new(kind)];
            let id = scene.add("Monster", None, parts);
            let (sin, cos) = (f32::from(i) * 2.399_963).sin_cos();
            let far = 5.0 + f32::from(i).sqrt() * 0.8;
            scene.get_mut(id).unwrap().place = Place::at([cos * far, 1.0, sin * far]);
        }
        let start = Instant::now();
        show(app.world_mut(), &scene, Path::new(""));
        app.run_ticks(1).unwrap();
        let began = start.elapsed().as_secs_f64() * 1000.0;
        app.run_ticks(180).unwrap();
        let mut times: Vec<f64> = (0..120)
            .map(|_| {
                let start = Instant::now();
                app.run_ticks(1).unwrap();
                start.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{count} monsters with the script {kind}: {:.2} ms, 99 % below {:.2} ms, began in {began:.0} ms",
            times[60], times[118]
        );
    }
}
