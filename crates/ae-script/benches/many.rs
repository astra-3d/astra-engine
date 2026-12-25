//! How long a tick and a frame take with thousands of scripts.
//!
//! ```sh
//! cargo bench -p ae-script --bench many
//! ```

use std::path::Path;
use std::time::Instant;

use ae_app::{App, Update};
use ae_ecs::name::Name;
use ae_ecs::prelude::*;
use ae_scene::{Part, Place, SceneFile, SceneFileGem, show};
use ae_script::{AddScript, Me, One, Script, Steps, Touching, script};
use ae_world::glam::{Quat, Vec3};

struct Nudge(f32);

script! {
    /// Has nothing to do.
    struct Idle {}
}
impl Script for Idle {}

script! {
    /// Walks in circles.
    struct Moves {
        speed: f32 = 90.0,
    }
}
impl Script for Moves {
    fn fixed_update(&mut self, me: &mut Me) {
        me.turn(Vec3::Y * self.speed * me.delta());
        me.walk_ahead(Vec3::NEG_Z * me.delta());
    }
}

script! {
    /// The same, all at once.
    struct Crowd {
        speed: f32 = 90.0,
    }
}
impl Script for Crowd {
    fn crowd_update(&mut self, me: &mut One) {
        let turn = Quat::from_rotation_y((self.speed * me.delta()).to_radians());
        me.set_rotation(turn * me.rotation());
        me.walk_ahead(Vec3::NEG_Z * me.delta());
    }
}

/// Keeps away from those that are near, and goes where they go.
fn flock(at: Vec3, way: Vec3, others: impl Fn(&mut dyn FnMut(Vec3))) -> Vec3 {
    let mut away = Vec3::ZERO;
    others(&mut |to| away -= to / to.length_squared().max(0.01));
    (way + away * 0.2 - at * 0.001)
        .with_y(0.0)
        .normalize_or(Vec3::X)
}

script! {
    /// A swarm in which each looks at those around it.
    struct Swarm {
        way: Vec3,
    }
}
impl Script for Swarm {
    fn crowd_update(&mut self, me: &mut One) {
        self.way = flock(me.position(), self.way, |add| {
            me.each_near(3.0, |_, to| add(to))
        });
        me.walk(self.way * me.delta());
        me.look_along(self.way);
    }
}

script! {
    /// Waits for a time that is far away.
    struct Waits {}
}
impl Script for Waits {
    fn start(&mut self, me: &mut Me) {
        me.after(1e6, |_: &mut Self, me| me.destroy());
    }
}

script! {
    /// Does a little ten times in a second.
    struct Rings {
        sum: f32,
    }
}
impl Script for Rings {
    fn start(&mut self, me: &mut Me) {
        let first = me.random();
        me.after(first * 0.1, |_: &mut Self, me| {
            me.every(0.1, |own: &mut Self, _| own.sum += 1.0);
        });
    }
}

script! {
    /// Does the same ten times in a second, with steps.
    struct Steps10 {
        sum: f32,
    }
}
impl Script for Steps10 {
    fn start(&mut self, me: &mut Me) {
        let first = me.random();
        me.steps(move |it: Steps<Self>| async move {
            it.wait(first * 0.1).await;
            loop {
                it.wait(0.1).await;
                it.act(|own, _| own.sum += 1.0).await;
            }
        });
    }
}

script! {
    /// Asks in each tick whether it can go on.
    struct Until {
        ready: bool,
    }
}
impl Script for Until {
    fn start(&mut self, me: &mut Me) {
        me.steps(|it: Steps<Self>| async move { it.until(|own, _| own.ready).await });
    }
}

script! {
    /// Has steps that wait for a time that is far away.
    struct Sleeps {}
}
impl Script for Sleeps {
    fn start(&mut self, me: &mut Me) {
        me.steps(|it: Steps<Self>| async move { it.wait(1e6).await });
    }
}

script! {
    /// Hears something in each tick.
    struct Hears {
        sum: f32,
    }
}
impl Script for Hears {
    fn start(&mut self, me: &mut Me) {
        me.listen(|own: &mut Self, _, nudge: &Nudge| own.sum += nudge.0);
    }
    fn fixed_update(&mut self, me: &mut Me) {
        let own = me.entity();
        me.send(own, Nudge(1.0));
    }
}

script! {
    /// Is told in each tick that it still touches something.
    struct Stays {
        count: u32,
    }
}
impl Script for Stays {
    fn on_collision_stay(&mut self, _: &mut Me, _: Entity) {
        self.count += 1;
    }
}

fn main() {
    // One of them with `cargo bench -p ae-script --bench many -- Moves`.
    let only: Vec<String> = std::env::args().skip(1).collect();
    for kind in [
        "Idle", "Waits", "Rings", "Moves", "Crowd", "Swarm", "Hears", "Stays", "Sleeps", "Steps10",
        "Until",
    ] {
        if only.iter().any(|o| !o.starts_with('-')) && !only.iter().any(|o| o == kind) {
            continue;
        }
        for count in [1_000_u16, 10_000, 50_000] {
            let mut app = App::new();
            app.add_gem(SceneFileGem::default());
            app.add_script::<Idle>()
                .add_script::<Moves>()
                .add_script::<Waits>()
                .add_script::<Rings>()
                .add_script::<Crowd>()
                .add_script::<Swarm>()
                .add_script::<Hears>()
                .add_script::<Stays>()
                .add_script::<Sleeps>()
                .add_script::<Steps10>()
                .add_script::<Until>();
            app.run_ticks(0).unwrap();
            let mut file = SceneFile::default();
            for i in 0..count {
                let id = file.add("One", None, vec![Part::new(kind)]);
                let place = Place::at([f32::from(i % 100) * 2.0, 0.0, f32::from(i / 100) * 2.0]);
                file.get_mut(id).unwrap().place = place;
            }
            show(app.world_mut(), &file, Path::new(""));
            if kind == "Stays" {
                // Each touches the next one.
                let mut all = app.world_mut().query_filtered::<Entity, With<Name>>();
                let all: Vec<Entity> = all.iter(app.world()).collect();
                let mut touching = Touching::default();
                for pair in all.as_chunks::<2>().0 {
                    touching.begin(*pair, *pair, false);
                }
                touching.go_on();
                app.insert_resource(touching);
            }
            app.run_ticks(20).unwrap();
            let median = |app: &mut App, step: fn(&mut App)| {
                let mut times: Vec<f64> = (0..200)
                    .map(|_| {
                        let start = Instant::now();
                        step(app);
                        start.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                times.sort_by(f64::total_cmp);
                times[100]
            };
            let tick = median(&mut app, |app| {
                app.run_ticks(1).unwrap();
            });
            let frame = median(&mut app, |app| app.world_mut().run_schedule(Update));
            println!("{count:>6} {kind:<7} tick {tick:.3} ms, frame {frame:.3} ms");
        }
    }
}
