//! The live profile, and a real draw at a fixed instant.

use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const EMBERS: &str = include_str!("../examples/assets/embers.avfx");
const ARC: &str = include_str!("../examples/assets/arc.avfx");
const ID: EffectId = EffectId(7);

#[test]
fn accepts_the_examples_and_rejects_excess_work() {
    for source in [EMBERS, ARC] {
        VfxAsset::from_bytes(ID, source.as_bytes()).unwrap();
    }
    for invalid in [
        EMBERS.replace("900", "10000000"),
        EMBERS.replace("900", "1e999"),
        EMBERS.replace("900", "-1"),
        EMBERS.replace("900", "NaN"),
        EMBERS.replace("900", "900,\"shader\":\"run\""),
        EMBERS.replace("\"particles\"", "\"liquid\""),
        ARC.replace("0.35", "60"),
        ARC.replace("\"end\"", "\"no_pin\""),
        format!("{EMBERS}{}", " ".repeat(65536)),
    ] {
        assert!(VfxAsset::from_bytes(ID, invalid.as_bytes()).is_err());
    }
    assert!(VfxAsset::from_bytes(ID, &[0xff]).is_err());
}

#[test]
fn a_fixed_tick_repeats_and_stop_restores_the_background() {
    let Some(gpu) = Gpu::for_test() else { return };
    for source in [EMBERS, ARC] {
        let mut app = App::new();
        app.add_gem(SceneGem)
            .add_gem(VfxGem)
            .add_gem(VfxViewGem)
            .insert_resource(VfxAsset::from_bytes(ID, source.as_bytes()).unwrap());
        Picture::set_up(&mut app, &gpu);
        let sector = Sector::new(1_000_000, -1_000_000);
        app.world_mut()
            .spawn((Camera::default(), sector, Transform::at(Vec3::Z * 7.)));
        app.run_ticks(2).unwrap();
        let size = [320, 180];
        let empty = Picture::take(&mut app, size);
        let start = Start {
            id: ID,
            at: Position::new(sector, Vec3::ZERO),
            tick: 0,
        };
        assert!(app.world_mut().resource_mut::<Playback>().play(start));
        let first = Picture::take(&mut app, size);
        assert!(
            first
                .pixels
                .iter()
                .zip(&empty.pixels)
                .filter(|(a, b)| a != b)
                .count()
                > 10
        );
        // Render runs again, but neither the simulation tick nor its fraction moves.
        assert_eq!(first, Picture::take(&mut app, size));
        assert_eq!(app.world().resource::<TickTime>().tick, 2);
        app.world_mut().resource_mut::<Playback>().stop();
        assert_eq!(empty, Picture::take(&mut app, size));
    }
}
