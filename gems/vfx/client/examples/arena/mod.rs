//! A small firing range shared by the interactive view and the GPU benchmark.
use ae_gem_vfx_client::*;
use astra_engine_client::{prelude::*, render::PointLight};
use std::f32::consts::TAU;

pub const COUNT: usize = 300;

pub fn build(mut commands: Commands, mut scene: ResMut<Scene>, mut sun: ResMut<Sun>) {
    sun.color = [0.48, 0.57, 0.85];
    sun.ambient = [0.12, 0.15, 0.26];
    sun.direction = Vec3::new(-0.6, 0.8, -0.4);
    let mut block = |rgb: [f32; 3], roughness| {
        let [r, g, b] = rgb;
        let mat = scene.add_material(Material {
            base_color: [r, g, b, 1.],
            roughness,
            metallic: 0.28,
            ..Default::default()
        });
        scene.add_mesh(&Mesh::cuboid(Vec3::ONE, mat)).unwrap()
    };
    let steel = block([0.075, 0.10, 0.17], 0.44);
    let floor = block([0.026, 0.04, 0.083], 0.31);
    let edge = block([0.17, 0.32, 0.44], 0.32);
    let cyan = block([0.16, 1.25, 1.7], 0.55);
    let gold = block([2.1, 0.56, 0.09], 0.55);
    let mut place = |mesh, at, scale, turn| {
        commands.spawn((
            MeshInstance(mesh),
            Transform {
                translation: at,
                rotation: Quat::from_rotation_y(turn),
                scale,
            },
        ));
    };
    place(
        floor,
        Vec3::new(0., -0.16, 0.),
        Vec3::new(95., 0.3, 92.),
        0.,
    );
    for i in 0..96 {
        let angle = i as f32 * TAU / 96.;
        let ray = Vec3::new(angle.sin(), 0., angle.cos());
        place(steel, ray * 2.48, Vec3::new(0.154, 0.18, 0.34), angle);
        let mark = i % 4 == 0;
        place(
            if mark { cyan } else { edge },
            ray * 2.18,
            Vec3::new(0.024, 0.035, if mark { 0.23 } else { 0.093 }),
            angle,
        );
        place(edge, ray * 1.13, Vec3::new(0.072, 0.025, 0.019), angle);
    }
    for i in -20..=20 {
        let x = i as f32 * 2.3;
        let h = (i * i * 7 + 31 * i + 75_i32).rem_euclid(17) as f32 + 3.;
        place(
            steel,
            Vec3::new(x, h * 0.5, -26.),
            Vec3::new(2.17, h, 3.),
            0.,
        );
        place(
            edge,
            Vec3::new(x, 1.8, -24.35),
            Vec3::new(2.25, 0.12, 0.3),
            0.,
        );
        place(
            cyan,
            Vec3::new(x - 0.8, h * 0.75, -24.48),
            Vec3::new(0.028, h * 0.34, 0.1),
            0.,
        );
    }
    for side in [-1., 1.] {
        for i in 0..8 {
            let z = 10. - i as f32 * 4.;
            let x = side * (6. + (i % 3) as f32 * 3.3);
            let base = Vec3::new(x, 0., z);
            place(steel, base + Vec3::Y * 0.68, Vec3::new(2.9, 1.36, 1.6), 0.);
            place(edge, base + Vec3::Y * 1.45, Vec3::new(1.95, 0.5, 1.14), 0.);
            place(
                floor,
                base + Vec3::new(-side * 1.32, 1.56, 0.),
                Vec3::new(2.34, 0.18, 0.25),
                0.,
            );
            place(
                if side < 0. { cyan } else { gold },
                base + Vec3::new(0., 0.86, 0.82),
                Vec3::new(1.24, 0.07, 0.04),
                0.,
            );
        }
        for i in -6..=6 {
            let z = i as f32 * 3.;
            place(
                steel,
                Vec3::new(side * 18., 3., z),
                Vec3::new(1., 6., 2.86),
                0.,
            );
            place(
                edge,
                Vec3::new(side * 3.4, 0., z),
                Vec3::new(0.033, 0.01, 2.8),
                0.,
            );
        }
    }
    for side in [-1., 1.] {
        for z in [-12., -5., 1., 8.] {
            let color = if side < 0. {
                [0.06, 0.47, 1.]
            } else {
                [1., 0.22, 0.04]
            };
            commands.spawn((
                PointLight {
                    color,
                    strength: 22.,
                    range: 8.,
                    radius: 0.6,
                },
                Transform::at(Vec3::new(3.6 * side, 1.62, z)),
            ));
        }
    }
}

// Vary the seed at load time. All clients use the same checked documents.
pub fn add_assets(assets: &mut VfxAssets) -> std::io::Result<()> {
    let source = include_str!("../assets/embers.avfx")
        .replace("\"life\":1.5", "\"life\":0.25")
        .replace("\"trail\":0.16", "\"trail\":0")
        .replace("\"variety\":0.7", "\"variety\":0")
        .replace("\"speed\":2.5", "\"speed\":5.4")
        .replace("\"size\":0.034", "\"size\":0.022");
    for i in 0..COUNT {
        let doc = source
            .replace("\"seed\": 61", &format!("\"seed\": {}", 23 + 7919 * i))
            .replace(
                "\"rate\":900",
                if i < 200 {
                    "\"rate\":4020"
                } else {
                    "\"rate\":3960"
                },
            );
        assets.add(VfxAsset::from_bytes(EffectId(i as u32), doc.as_bytes())?)?;
    }
    Ok(())
}

pub fn camera(inside: bool, phase: f32) -> Transform {
    if inside {
        Transform::at(Vec3::new(0.08 * phase.sin(), 2.3, 0.04 * phase.cos()))
    } else {
        Transform::at(Vec3::new(1.4 * phase.sin(), 6.8, 23.)).looking_at(Vec3::new(0., 2.1, -2.))
    }
}

pub fn start(pool: &mut Playback, inside: bool, tick: u64) {
    for i in 0..COUNT {
        let x = ((i % 20) as f32 + 0.5) / 20. - 0.5;
        let y = ((i / 20) as f32 + 0.5) / 15. - 0.5;
        let jitter = |n: usize| ((i * 73 + n * 17 + i * n * 5) % 101) as f32 / 101.;
        let at = if inside {
            let depth = 1.45 + 1.75 * jitter(1);
            Vec3::new(
                x * depth * 1.55,
                2.3 + y * depth * 0.92,
                if i % 19 == 0 { 0.18 } else { -depth },
            )
        } else {
            Vec3::new(
                x * (25. - 14. * y) + 0.6 * jitter(3),
                0.42 + jitter(5) * 3.1,
                y * 23. + jitter(4) - 2.5,
            )
        };
        let handle = pool
            .spawn(
                Start {
                    id: EffectId(i as u32),
                    at: Position::new(Sector::ORIGIN, at),
                    tick,
                },
                1,
            )
            .unwrap();
        let tint = if !inside && x < 0. {
            [0.08, 0.62, 1.95]
        } else {
            [1., 0.65 + 0.35 * jitter(2), 0.4]
        };
        let size = if inside { 2.8 } else { 1. };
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
    }
}

pub fn budget(inside: bool) -> VfxBudget {
    if inside {
        VfxBudget::new(512_000, 4.).unwrap()
    } else {
        VfxBudget::default()
    }
}
