//! Land from pictures, and back.

use std::fs::File;
use std::path::Path;

use ae_gem_terrain::*;
use astra_engine::prelude::*;
use tiff::encoder::{TiffEncoder, colortype};
use tiff::tags::Tag;

/// A number for each pixel, smooth and nowhere the same.
fn number(x: usize, z: usize) -> u16 {
    let wave = (x as f64 / 40.0).sin() * (z as f64 / 55.0).cos();
    (32_768.0 + wave * 20_000.0 + x as f64 * 7.0) as u16
}

fn png(path: &Path, first: [usize; 2], size: [usize; 2]) {
    let file = File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, size[0] as u32, size[1] as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let all = (0..size[1]).flat_map(|z| (0..size[0]).map(move |x| (x, z)));
    let bytes: Vec<u8> = all
        .flat_map(|(x, z)| number(first[0] + x, first[1] + z).to_be_bytes())
        .collect();
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&bytes).unwrap();
}

/// The height of a pixel in land that was made from pixels 2 m apart.
fn height(land: &Land, area: Area, x: usize, z: usize) -> f32 {
    let page = |v: usize, first: i32| {
        (
            i64::from(first) * 4 + (v / PAGE_QUADS) as i64,
            v % PAGE_QUADS,
        )
    };
    let ((px, x), (pz, z)) = (page(x, area.first.x), page(z, area.first.z));
    let id = PageId {
        level: 0,
        x: px,
        z: pz,
    };
    let page = land.read(id).unwrap();
    land.scale().metres(page.heights[z * (PAGE_QUADS + 1) + x])
}

fn check(import: &Import, folder: &Path) -> Land {
    assert_eq!(import.size(), [601, 401]);
    let area = import.area().unwrap();
    assert_eq!(area.size, [2, 1]);
    let land = cook(import, area, import.scale(), folder.join("land")).unwrap();
    let [low, high] = import.range;
    for (x, z) in [
        (0, 0),
        (3, 7),
        (200, 200),
        (201, 199),
        (600, 400),
        (433, 12),
    ] {
        let real = low + f32::from(number(x, z)) / 65_535.0 * (high - low);
        let own = height(&land, area, x, z);
        assert!((own - real).abs() < 0.05, "{x} {z}: {own} and not {real}");
    }
    land
}

#[test]
fn one_picture_and_its_tiles_give_the_same_land() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    png(&folder.join("whole.png"), [0; 2], [601, 401]);
    let mut whole = Import::open(folder.join("whole.png")).unwrap();
    assert_eq!((whole.tiles(), whole.knows_heights()), (1, false));
    whole.range = [-100.0, 300.0];
    let one = check(&whole, &folder.join("a"));

    // Three by two tiles that both have the pixels at their edges.
    for (x, z) in (0..2).flat_map(|z| (0..3).map(move |x| (x, z))) {
        let name = folder.join(format!("part_x{x}_y{z}.png"));
        png(&name, [x * 200, z * 200], [201, 201]);
    }
    let mut parts = Import::open(folder.join("part_x1_y1.png")).unwrap();
    assert_eq!(parts.tiles(), 6);
    parts.range = whole.range;
    let two = check(&parts, &folder.join("b"));
    let id = PageId::at(Position::new(Sector::ORIGIN, Vec3::ZERO), 1);
    assert!(one.read(id).unwrap() == two.read(id).unwrap());

    std::fs::remove_file(folder.join("part_x0_y1.png")).unwrap();
    let error = Import::open(folder.join("part_x1_y1.png")).unwrap_err();
    assert!(error.to_string().contains("missing"), "{error}");
}

#[test]
fn elevations_of_the_real_world_bring_their_size_along() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("alps.tif");
    let (wide, high) = (300_usize, 200_usize);
    let real = |x: usize, z: usize| f32::from(number(x, z)) / 20.0;
    {
        let mut encoder = TiffEncoder::new(File::create(&path).unwrap()).unwrap();
        let mut image = encoder
            .new_image::<colortype::Gray32Float>(wide as u32, high as u32)
            .unwrap();
        // A second of a degree, at 47° north.
        let second = 1.0 / 3600.0;
        let tags = image.encoder();
        tags.write_tag(Tag::ModelPixelScaleTag, &[second, second, 0.0][..])
            .unwrap();
        tags.write_tag(Tag::ModelTiepointTag, &[0.0, 0.0, 0.0, 10.0, 47.0, 0.0][..])
            .unwrap();
        let keys: [u16; 8] = [1, 1, 0, 1, 1024, 0, 1, 2];
        tags.write_tag(Tag::GeoKeyDirectoryTag, &keys[..]).unwrap();
        tags.write_tag(Tag::GdalNodata, "-9999").unwrap();
        let mut all: Vec<f32> = (0..high)
            .flat_map(|z| (0..wide).map(move |x| real(x, z)))
            .collect();
        all[5] = -9999.0;
        image.write_data(&all).unwrap();
    }
    let import = Import::open(&path).unwrap();
    assert!(import.knows_heights());
    let [x, z] = import.spacing;
    assert!((x - 21.1).abs() < 0.1 && (z - 30.9).abs() < 0.1, "{x} {z}");
    assert!(import.range[0] > 0.0 && import.range[1] < 65_535.0 / 20.0);
    let area = import.area().unwrap();
    let land = cook(&import, area, import.scale(), folder.path().join("land")).unwrap();
    let mut relief = Relief::new(land.scale());
    let id = PageId {
        level: 0,
        x: i64::from(area.first.x) * 4 + 3,
        z: i64::from(area.first.z) * 4 + 2,
    };
    relief.insert(id, &land.read(id).unwrap());
    let corner = id.corner_from(area.first);
    let metres = [3.5 * 256.0, 2.5 * 256.0];
    let at = Position::new(area.first, corner + Vec3::new(128.0, 0.0, 128.0));
    let own = relief.height(at).unwrap();
    let pixel = [metres[0] / x, metres[1] / z].map(|v| v.round() as usize);
    let real = real(pixel[0], pixel[1]);
    assert!((own - real).abs() < 25.0, "{own} and not {real}");
}

#[test]
fn land_goes_out_and_comes_back() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let area = Area {
        first: Sector::new(-1, -1),
        size: [2, 1],
    };
    let scale = Scale::for_range(-50.0, 900.0);
    let land = Land::create(folder.join("land"), scale, area).unwrap();
    let mut sculptor = Sculptor::new(land.clone());
    let at = Position::new(Sector::new(-1, -1), Vec3::new(500.0, 0.0, 20.0));
    let brush = LandBrush {
        radius: 200.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    sculptor.touch(at, &brush, Tool::Raise(300.0)).unwrap();
    sculptor.touch(at, &brush, Tool::Paint(2)).unwrap();
    let sand = folder.join("sand.png");
    land.export(Picture::Layer(2), 0, &sand).unwrap();
    for name in ["out.png", "out.r16"] {
        let path = folder.join(name);
        land.export(Picture::Heights, 0, &path).unwrap();
        let size = land.export_size(Picture::Heights, 0).unwrap();
        assert_eq!(size, [1025, 513]);
        if name == "out.r16" {
            assert_eq!(std::fs::metadata(&path).unwrap().len(), 1025 * 513 * 2);
            // Raw files do not say how wide they are.
            assert!(Import::open(&path).is_err());
            continue;
        }
        let mut import = Import::open(&path).unwrap();
        import.range = [scale.floor, scale.metres(u16::MAX)];
        import.mask(2, &sand).unwrap();
        let mut again = area;
        again.first = Sector::new(-1, -1);
        let back = cook(&import, again, scale, folder.join("back")).unwrap();
        for (x, z) in (-4..4).flat_map(|x| (-4..0).map(move |z| (x, z))) {
            let id = PageId { level: 0, x, z };
            let (old, new) = (land.read(id).unwrap(), back.read(id).unwrap());
            for (old, new) in old.heights.iter().zip(&new.heights) {
                assert!(old.abs_diff(*new) <= 1);
            }
            for (old, new) in old.weights[0].iter().zip(&new.weights[0]) {
                assert!(old[2].abs_diff(new[2]) <= 1);
            }
        }
    }
}

#[test]
fn damaged_files_say_what_is_wrong() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.png", "a.tif", "a.raw", "a.jpg"] {
        let path = folder.path().join(name);
        std::fs::write(&path, b"no picture").unwrap();
        let error = Import::open(&path).unwrap_err().to_string();
        assert!(error.contains(name), "{error}");
    }
}
