//! A grid of 1 to 1,000 effects. Pass a count and optionally --mixed and --tight.
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;

fn main() -> std::io::Result<AppExit> {
    let count = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1000".into())
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=1000).contains(n))
        .ok_or_else(|| std::io::Error::other("expected an instance count from 1 to 1000"))?;
    let mixed = std::env::args().any(|s| s == "--mixed");
    let tight = std::env::args().any(|s| s == "--tight");
    let mut assets = VfxAssets::default();
    for (index, bytes) in [
        include_bytes!("assets/dust.avfx").as_slice(),
        include_bytes!("assets/arc.avfx").as_slice(),
        include_bytes!("assets/embers.avfx").as_slice(),
    ]
    .into_iter()
    .enumerate()
    {
        assets.add(VfxAsset::from_bytes(EffectId(index as u32), bytes)?)?;
    }
    let mut playback = Playback::default();
    let columns = (count as f32).sqrt().ceil() as u32;
    let rows = count.div_ceil(columns);
    for i in 0..count {
        let x = (i % columns) as f32 - 0.5 * (columns - 1) as f32;
        let y = (i / columns) as f32 - 0.5 * (rows - 1) as f32;
        let id = if mixed && i % 41 == 0 {
            1
        } else if mixed && i % 53 == 0 {
            2
        } else {
            0
        };
        let start = Start {
            id: EffectId(id),
            at: Position::new(Sector::ORIGIN, Vec3::new(x * 1.6, y * 1.3, 0.)),
            tick: u64::from(i % 17),
        };
        // The centre has priority in the constrained view.
        let priority = if tight && x.abs() < 4. && y.abs() < 4. {
            10
        } else {
            1
        };
        playback
            .spawn(start, priority)
            .expect("the example fits the pool");
    }
    let distance = if tight { 0.8 } else { 2.2 };
    let camera = Transform::at(Vec3::Z * (columns as f32 * distance + 2.));
    let mut app = App::new();
    if tight {
        app.insert_resource(VfxBudget::new(48_000, 0.5).unwrap());
    }
    app.insert_resource(assets)
        .insert_resource(playback)
        .add_gem(ClientGem::default())
        .add_gem(VfxGem)
        .add_gem(VfxViewGem);
    app.world_mut().spawn((Camera::default(), camera));
    app.add_systems(Update, |time: Res<FrameTime>, stats: Res<VfxStats>| {
        if time.frame.is_multiple_of(120) {
            println!("{:?}", *stats);
        }
    });
    Ok(app.run())
}
