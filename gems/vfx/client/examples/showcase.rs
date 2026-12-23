//! Run with --stress to start with 1,000 effects or --tour for a window check.
//! --pictures DIR saves all seven modes off screen at the same fixed age.
mod arena;
mod panel;
use ae_gem_vfx_client::*;
use astra_engine_client::{
    prelude::*,
    render::{Picture, SceneGem, SceneStartup},
};
use std::time::{Duration, Instant};

const DUST: EffectId = EffectId(301);
const EMBERS: EffectId = EffectId(302);
const ARC: EffectId = EffectId(303);
const NAMES: [&str; 7] = [
    "EMPTY", "DUST", "TRAILS", "ARC", "BATTLE", "BURST", "STRESS",
];

#[derive(Resource)]
struct Demo {
    mode: usize,
    start: u64,
    tour: bool,
    previous: Option<Instant>,
    times: [f32; 120],
    samples: usize,
    summary: [f32; 3],
}

impl Demo {
    // This clock only measures the window. Motion always uses TickTime.
    fn sample(&mut self) {
        let now = Instant::now();
        let Some(last) = self.previous.replace(now) else {
            return;
        };
        self.times[self.samples % 120] = (now - last).as_secs_f32() * 1000.;
        self.samples += 1;
        if self.samples.is_multiple_of(15) {
            let mut sorted = self.times;
            let n = self.samples.min(120);
            sorted[..n].sort_unstable_by(f32::total_cmp);
            self.summary = [
                sorted[(n - 1) / 2],
                sorted[(n * 99).div_ceil(100) - 1],
                sorted[n - 1],
            ];
        }
    }

    fn select(&mut self, mode: usize, now: u64, pool: &mut Playback, limit: &mut VfxBudget) {
        loop {
            let next = pool.requests().next().map(|r| r.0);
            let Some(h) = next else {
                break;
            };
            pool.cancel(h);
        }
        self.samples = 0;
        self.summary = [0.; 3];
        self.mode = mode;
        self.start = now;
        *limit = arena::budget(mode == 5);
        if matches!(mode, 4 | 5) {
            arena::start(pool, mode == 5, now);
            return;
        }
        let mut emit = |id, at, delay, tint, size| {
            let handle = pool
                .spawn(
                    Start {
                        id,
                        at: Position::new(Sector::ORIGIN, at),
                        tick: now + delay,
                    },
                    1,
                )
                .unwrap();
            let parameters =
                Parameters::new(&[("colour", Value::Rgb(tint)), ("size", Value::Number(size))])
                    .unwrap();
            assert!(pool.configure(
                handle,
                Controls {
                    parameters,
                    attachment: None
                }
            ));
        };
        match mode {
            1 => {
                for i in 0..12 {
                    let angle = i as f32 * std::f32::consts::TAU / 12.;
                    let at = Vec3::new(angle.sin(), 1.2 + 0.52 * (2. * angle).sin(), angle.cos());
                    emit(DUST, at, i * 2, [0.25, 0.8, 1.6], 1.3);
                }
            }
            2 => emit(EMBERS, Vec3::Y * 0.45, 0, [1., 0.84, 0.65], 1.),
            3 => {
                emit(ARC, Vec3::Y * 0.52, 0, [1.3, 1.7, 2.], 1.45);
                for p in [Vec3::new(-1.8, 2.02, 0.), Vec3::new(1.8, 0.52, 0.)] {
                    emit(DUST, p, 0, [0.05, 0.55, 3.], 1.1);
                }
            }
            6 => {
                for i in 0..1000 {
                    let x = (i % 40) as f32 - 19.5;
                    let z = (i / 40) as f32 - 12.;
                    let noise = (i as u32).wrapping_mul(2_654_435_761);
                    let y = 0.5 + ((noise ^ (noise >> 11)) % 257) as f32 * 0.012;
                    let id = if i % 73 == 0 {
                        ARC
                    } else if i % 59 == 0 {
                        EMBERS
                    } else {
                        DUST
                    };
                    let tint = if x < 0. {
                        [0.08, 0.52, 1.8]
                    } else {
                        [1., 0.74, 0.45]
                    };
                    emit(id, Vec3::new(x * 0.64, y, z * 0.81), i % 23, tint, 1.);
                }
            }
            _ => {}
        }
    }

    fn eye(&self, now: u64) -> Transform {
        let phase = (now - self.start) as f32 * 0.010;
        match self.mode {
            4 | 6 => arena::camera(false, phase),
            5 => arena::camera(true, phase),
            _ => {
                let angle = phase.sin() * 0.23;
                let d = if self.mode == 2 { 7.6 } else { 6.3 };
                Transform::at(Vec3::new(d * angle.sin(), 2.34, d * angle.cos()))
                    .looking_at(Vec3::Y * if self.mode == 2 { 1.72 } else { 1.25 })
            }
        }
    }
}

fn update(
    input: Res<Input>,
    time: Res<TickTime>,
    mut demo: ResMut<Demo>,
    mut pool: ResMut<Playback>,
    mut limit: ResMut<VfxBudget>,
    mut eye: Single<&mut Transform, With<Camera>>,
    mut exit: ResMut<ExitRequest>,
) {
    use KeyCode::*;
    if input.key_just_pressed(Escape) {
        exit.exit(AppExit::Success);
    }
    let mut next = [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6]
        .into_iter()
        .position(|key| input.key_just_pressed(key));
    if input.key_just_pressed(Space) {
        next = Some(demo.mode);
    }
    demo.sample();
    if demo.tour && demo.samples == 120 {
        println!(
            "{} window median / p99 / worst ms {:?}",
            NAMES[demo.mode], demo.summary
        );
        let mode = demo.mode + 1;
        if mode >= NAMES.len() {
            exit.exit(AppExit::Success);
        } else {
            next = Some(mode);
        }
    }
    if let Some(mode) = next {
        demo.select(mode, time.tick, &mut pool, &mut limit);
    }
    **eye = demo.eye(time.tick);
}

fn pictures(app: &mut App, dir: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&dir)?;
    let gpu = Gpu::headless()?;
    app.add_gem(SceneGem)
        .insert_resource(VfxViewport([1280, 720]));
    Picture::set_up(app, &gpu);
    let camera = app
        .world_mut()
        .spawn((Camera::default(), Sector::ORIGIN, Transform::IDENTITY))
        .id();
    app.run_ticks(0)?;
    for (mode, name) in NAMES.iter().enumerate() {
        let world = app.world_mut();
        let now = world.resource::<TickTime>().tick;
        world.resource_scope(|world, mut demo: Mut<Demo>| {
            world.resource_scope(|world, mut limit: Mut<VfxBudget>| {
                demo.select(mode, now, &mut world.resource_mut::<Playback>(), &mut limit);
            });
            *world.get_mut::<Transform>(camera).unwrap() = demo.eye(now + 120);
        });
        world.resource_mut::<FrameTime>().delta = Duration::ZERO;
        for _ in 0..15 {
            app.run_ticks(8)?;
            app.world_mut().run_schedule(Render);
        }
        let image = Picture::take(app, [1280, 720]);
        let stats = app.world().resource::<VfxStats>();
        println!("{name} {stats:?}");
        assert_eq!(stats.running, [0, 12, 1, 3, 300, 300, 1000][mode]);
        assert_eq!((stats.warming, stats.dropped), (0, 0));
        image.save(dir.join(format!("demo-{mode}.png")))?;
    }
    Ok(())
}

fn main() -> Result<AppExit, Box<dyn std::error::Error>> {
    let mut assets = VfxAssets::default();
    arena::add_assets(&mut assets)?;
    for (id, file) in [
        (DUST, include_bytes!("assets/dust.avfx").as_slice()),
        (EMBERS, include_bytes!("assets/embers.avfx").as_slice()),
        (ARC, include_bytes!("assets/arc.avfx").as_slice()),
    ] {
        assets.add(VfxAsset::from_bytes(id, file)?)?;
    }
    let tour = std::env::args().any(|arg| arg == "--tour");
    let mode = if tour {
        0
    } else if std::env::args().any(|arg| arg == "--stress") {
        6
    } else {
        3
    };
    let mut demo = Demo {
        mode,
        start: 0,
        tour,
        previous: None,
        times: [0.; 120],
        summary: [0.; 3],
        samples: 0,
    };
    let mut pool = Playback::default();
    let mut limit = VfxBudget::default();
    demo.select(mode, 0, &mut pool, &mut limit);
    let eye = demo.eye(0);
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(assets)
        .insert_resource(pool)
        .insert_resource(limit)
        .insert_resource(demo)
        .add_systems(Startup, arena::build)
        .add_systems(RenderStartup, panel::install.after(SceneStartup));
    if let Some(dir) = std::env::args_os().skip_while(|a| a != "--pictures").nth(1) {
        pictures(&mut app, dir.into())?;
        return Ok(AppExit::Success);
    }
    app.world_mut()
        .spawn((Camera::default(), Sector::ORIGIN, eye));
    app.add_gem(ClientGem {
        window: WindowGem {
            title: "Astra VFX  /  Firing range".into(),
            ..Default::default()
        },
    })
    .add_systems(Update, update);
    Ok(app.run())
}
