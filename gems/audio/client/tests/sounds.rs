//! Plays sounds without loudspeakers, and looks at which of them would be heard.

use std::path::Path;
use std::time::{Duration, Instant};

use ae_gem_audio_client::{Audible, AudioClientGem, Mix, SOUND, Sound, Volumes, count};
use astra_engine_client::app::{Resume, Suspend};
use astra_engine_client::prelude::*;
use astra_engine_client::render::SceneGem;
use astra_engine_client::scene::{
    CAMERA, Part, Place, SceneFile, SceneFileGem, Shown, Value, show,
};

/// Half a second of a tone.
fn write_tone(path: &Path) {
    let samples = 12_000_u32;
    let mut bytes = Vec::new();
    bytes.extend(b"RIFF");
    bytes.extend((36 + samples * 2).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    bytes.extend(16_u32.to_le_bytes());
    // Whole numbers, one channel.
    bytes.extend([1_u16, 1].iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend([24_000_u32, 48_000].iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend([2_u16, 16].iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend(b"data");
    bytes.extend((samples * 2).to_le_bytes());
    for i in 0..samples {
        let value = (i as f32 * 0.1).sin() * 8000.0;
        bytes.extend((value as i16).to_le_bytes());
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// What the script does in the next frame.
#[derive(Resource, Default)]
struct Orders(Vec<&'static str>);
#[derive(Resource, Default)]
struct Plays(bool);

script! {
    struct Player {}
}
impl Script for Player {
    fn update(&mut self, me: &mut Me) {
        for order in std::mem::take(&mut me.world().resource_mut::<Orders>().0) {
            match order {
                "once" => me.play_sound(Sound::new("tone.wav").everywhere()),
                "far" => me.play_sound(Sound::new("tone.wav").reach(5.0)),
                "nothing" => me.play_sound("there_is_no_such.wav"),
                "music" => me.play_music("tone.wav"),
                "no music" => me.stop_music(),
                "click" => {
                    me.play_sound(Sound::new("tone.wav").everywhere().mix(Mix::Interface));
                }
                "play" => me.play(),
                "stop" => me.stop(),
                "destroy" => me.destroy(),
                _ => unreachable!(),
            }
        }
        let plays = me.is_playing();
        me.world().resource_mut::<Plays>().0 = plays;
    }
}

struct Game(App);

impl Game {
    /// With a sound at a distance from the camera.
    fn new(far: f32, settings: &[(&str, Value)]) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tones-{far}"));
        write_tone(&folder.join("tone.wav"));
        let mut app = App::new();
        app.add_gem(SceneFileGem::default())
            .add_gem(SceneGem)
            .add_gem(AudioClientGem::silent())
            .add_script::<Player>()
            .init_resource::<Input>()
            .init_resource::<Orders>()
            .init_resource::<Plays>();
        app.run_ticks(0).unwrap();
        let mut file = SceneFile::default();
        file.add("Camera", None, vec![Part::new(CAMERA)]);
        let sound = Part::new(SOUND).with("file", Value::Text("tone.wav".into()));
        let sound = settings
            .iter()
            .fold(sound, |s, (key, value)| s.with(key, value.clone()));
        let radio = file.add("Radio", None, vec![sound, Part::new("Player")]);
        file.get_mut(radio).unwrap().place = Place::at([0.0, 0.0, -far]);
        show(app.world_mut(), &file, &folder);
        Self(app)
    }
    /// Until the file has been read.
    fn ready(mut self) -> Self {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            self.pass(0.0);
            if self.count()[1] > 0 {
                return self;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the sound was not read");
    }
    fn pass(&mut self, seconds: f32) {
        let world = self.0.world_mut();
        let real = Duration::from_secs_f32(seconds);
        let speed = *world.resource::<GameSpeed>();
        let mut time = world.resource_mut::<FrameTime>();
        (time.real, time.delta) = (real, speed.scale(real));
        world.run_schedule(Update);
    }
    fn order(&mut self, order: &'static str) {
        self.0.world_mut().resource_mut::<Orders>().0.push(order);
        self.pass(0.0);
        // And see what has come of it.
        self.pass(0.0);
    }
    fn count(&self) -> [usize; 2] {
        count(self.0.world())
    }
    fn plays(&self) -> bool {
        self.0.world().resource::<Plays>().0
    }
    fn set_place(&mut self, z: f32) {
        let shown = self.0.world().resource::<Shown>();
        let id = shown.file().objects()[1].id;
        let radio = shown.entity(id).unwrap();
        self.0
            .world_mut()
            .get_mut::<Transform>(radio)
            .unwrap()
            .translation
            .z = z;
    }
}

#[test]
fn a_loop_goes_on_until_it_is_stopped() {
    let mut game = Game::new(3.0, &[]).ready();
    for _ in 0..20 {
        game.pass(0.2);
    }
    assert_eq!(game.count(), [1, 1]);
    assert!(game.plays());
    game.order("stop");
    assert_eq!(game.count(), [0, 0]);
    assert!(!game.plays());
    game.order("play");
    game.order("play");
    assert_eq!(
        game.count(),
        [1, 1],
        "it begins again, and is not there twice"
    );
    game.order("destroy");
    assert_eq!(game.count(), [0, 0], "it ends with its object");
}

#[test]
fn what_is_played_once_ends() {
    let once = [("loops", Value::Switch(false))];
    let mut game = Game::new(3.5, &once).ready();
    assert!(game.plays());
    for _ in 0..12 {
        game.pass(0.1);
    }
    assert_eq!(game.count(), [0, 0]);
    game.pass(0.0);
    assert!(!game.plays());
    game.order("once");
    game.order("once");
    game.order("destroy");
    assert_eq!(game.count(), [2, 2], "these are heard to their end");
    for _ in 0..12 {
        game.pass(0.1);
    }
    assert_eq!(game.count(), [0, 0]);
}

#[test]
fn what_is_far_away_goes_on_unheard() {
    let mut game = Game::new(4.0, &[]).ready();
    game.set_place(-100.0);
    game.pass(0.1);
    assert_eq!(game.count(), [1, 0]);
    assert!(game.plays());
    game.set_place(-4.0);
    game.pass(0.1);
    assert_eq!(game.count(), [1, 1]);
    game.set_place(-8.0);
    game.order("far");
    assert_eq!(game.count(), [2, 1], "it has a shorter reach");
}

#[test]
fn only_the_loudest_are_heard() {
    let mut game = Game::new(5.0, &[]).ready();
    game.0.world_mut().resource_mut::<Volumes>().most = 4;
    for _ in 0..9 {
        game.order("once");
    }
    // They are louder than the one that is some metres away.
    assert_eq!(game.count(), [10, 4]);
}

#[test]
fn a_pause_holds_the_world_but_not_the_music() {
    let mut game = Game::new(6.0, &[]).ready();
    game.order("stop");
    game.order("music");
    game.order("music");
    assert_eq!(game.count(), [1, 1], "the same music goes on");
    game.order("once");
    game.order("click");
    game.0.world_mut().resource_mut::<GameSpeed>().0 = 0.0;
    for _ in 0..12 {
        game.pass(0.1);
    }
    assert_eq!(
        game.count()[0],
        2,
        "the click has ended, and the other one waits"
    );
    game.0.world_mut().run_schedule(Suspend);
    game.0.world_mut().resource_mut::<GameSpeed>().0 = 1.0;
    for _ in 0..12 {
        game.pass(0.1);
    }
    assert_eq!(game.count()[0], 2, "the editor holds everything");
    game.0.world_mut().run_schedule(Resume);
    for _ in 0..12 {
        game.pass(0.1);
    }
    assert_eq!(game.count()[0], 1);
    game.order("no music");
    assert_eq!(game.count()[0], 0);
}

#[test]
fn a_missing_file_is_no_trouble() {
    let mut game = Game::new(7.0, &[]).ready();
    game.order("nothing");
    let start = Instant::now();
    while game.count()[0] > 1 && start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(2));
        game.pass(0.0);
    }
    assert_eq!(game.count(), [1, 1]);
}
