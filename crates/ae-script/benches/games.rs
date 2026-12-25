//! How long the game stands still when it is saved and loaded.
//!
//! ```sh
//! cargo bench -p ae-script --bench games
//! ```

use std::time::Instant;

use ae_app::App;
use ae_scene::{LIGHT, Part, Place, SceneFile, SceneFileGem, show};
use ae_script::{AddScript, Me, Saves, Script, script};

script! {
    /// Changes in each tick.
    struct Beast {
        life: f32 = 100.0,
        #[saved]
        kills: u32,
    }
}
impl Script for Beast {
    fn fixed_update(&mut self, me: &mut Me) {
        self.life -= 0.5;
        self.kills += 1;
        me.walk(me.right() * me.delta());
    }
}

fn main() {
    let folder = std::env::temp_dir().join(format!("astra-games-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (still, moving) in [(1_000_u16, 1_000_u16), (10_000, 10_000), (50_000, 1_000)] {
        let mut app = App::new();
        app.add_gem(SceneFileGem::default());
        app.insert_resource(Saves::at(folder.join("save.json")));
        app.add_script::<Beast>();
        app.run_ticks(0).unwrap();
        let mut file = SceneFile::default();
        let mut objects = Vec::new();
        for i in 0..u32::from(still) + u32::from(moving) {
            let is_still = i < u32::from(still);
            let part = Part::new(if is_still { LIGHT } else { "Beast" });
            objects.push(file.add("One", None, vec![part]));
        }
        for (i, id) in objects.iter().enumerate() {
            // From the front, as looking for a number goes through all of them.
            if i < 1_000 {
                file.get_mut(*id).unwrap().place = Place::at([i as f32, 0.0, 0.0]);
            }
        }
        file.write(folder.join("one.ascene")).unwrap();
        show(app.world_mut(), &SceneFile::default(), &folder);
        let any = app.world_mut().spawn_empty().id();
        Me::of(app.world_mut(), any).open_scene("one.ascene");
        app.run_ticks(5).unwrap();
        let time = |app: &mut App, act: fn(&mut Me)| {
            let mut times: Vec<f64> = (0..10)
                .map(|_| {
                    let start = Instant::now();
                    app.run_ticks(1).unwrap();
                    let usual = start.elapsed();
                    // The one before is on the disk after this.
                    Me::of(app.world_mut(), any).saved_games();
                    act(&mut Me::of(app.world_mut(), any));
                    let start = Instant::now();
                    app.run_ticks(1).unwrap();
                    (start.elapsed().saturating_sub(usual)).as_secs_f64() * 1e3
                })
                .collect();
            times.sort_by(f64::total_cmp);
            times[5]
        };
        let save = time(&mut app, |me| me.save_game("one", ""));
        let load = time(&mut app, |me| me.load_game("one"));
        println!(
            "{still:>6} as in the scene, {moving:>6} changed: save {save:.1} ms, load {load:.1} ms"
        );
    }
    let size = std::fs::metadata(folder.join("games/game one.json")).map_or(0, |m| m.len());
    println!("the last file has {} KB", size / 1024);
    _ = std::fs::remove_dir_all(folder);
}
