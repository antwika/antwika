//! Draws keys on a real (or software) GPU and reads the pixels back.

use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::scene::Bounds;
use antwika_render_wgpu::tileset::parse_tileset;
use antwika_render_wgpu::{Image, flags, key, render_offscreen};

const BACKGROUND: (u8, u8, u8) = (12, 14, 20);

fn tileset() -> antwika_render_wgpu::tileset::Tileset {
    parse_tileset(include_str!(
        "../../../games/logic-gates/data/tilesets/gates.ron"
    ))
    .unwrap()
}

fn atlas() -> Image {
    Image::from_png(include_bytes!(
        "../../../games/logic-gates/data/tilesets/gates.png"
    ))
    .unwrap()
}

/// Two tiles side by side, a segment and a lit segment, at (10, 20).
fn draw(camera: Camera, size: (u32, u32), second: [u8; 4]) -> Image {
    let tileset = tileset();
    let keys = [key(tileset.index("segment-off").unwrap()), second];
    let bounds = Bounds {
        x: 10,
        y: 20,
        width: 2,
        height: 1,
    };
    render_offscreen(&tileset, &atlas(), BACKGROUND, bounds, &keys, &camera, size)
        .expect("a GPU or a software Vulkan driver")
}

#[test]
fn zoomed_in_pixels_come_from_the_atlas() {
    let segment_on = key(tileset().index("segment-on").unwrap());
    // 16 pixels a tile: the 32 by 16 image is exactly the two tiles.
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
        },
        (32, 16),
        segment_on,
    );
    let atlas = atlas();
    // Inner pixels, away from the rounded corners.
    assert_eq!(image.pixel(8, 8), atlas.pixel(5 * 16 + 8, 8));
    assert_eq!(image.pixel(24, 8), atlas.pixel(6 * 16 + 8, 8));
    // A transparent corner shows the background.
    assert_eq!(image.pixel(0, 0), [12, 14, 20, 255]);
}

#[test]
fn flags_and_empty_tiles_change_what_is_drawn() {
    let tileset = tileset();
    let mut hidden = key(tileset.index("segment-on").unwrap());
    hidden[3] = flags::EMPTY;
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
        },
        (32, 16),
        hidden,
    );
    assert_eq!(image.pixel(24, 8), [12, 14, 20, 255]);
    let mut turned = key(tileset.index("clock-on").unwrap());
    turned[3] = flags::FLIP_X | flags::FLIP_Y | flags::ROTATE;
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
        },
        (32, 16),
        turned,
    );
    assert_ne!(image.pixel(24, 8), [12, 14, 20, 255]);
}

#[test]
fn zoomed_out_tiles_are_their_average_color() {
    let tileset = tileset();
    let segment_on = key(tileset.index("segment-on").unwrap());
    // One pixel a tile.
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 1.0,
        },
        (2, 1),
        segment_on,
    );
    let (r, g, b, a) = tileset.tiles[6].color;
    let over = |c: u8, bg: u8| (u32::from(c) + u32::from(bg) * (255 - u32::from(a)) / 255) as u8;
    let [pr, pg, pb, _] = image.pixel(1, 0);
    // The GPU blends in linear light, this estimate in sRGB: allow a
    // few steps of difference.
    for (got, want) in [(pr, over(r, 12)), (pg, over(g, 14)), (pb, over(b, 20))] {
        assert!(got.abs_diff(want) <= 4, "{got} vs {want}");
    }
    // A quarter pixel a tile reads the next mip level, where the lit
    // segment loses the tie to the lower index.
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 0.25,
        },
        (1, 1),
        segment_on,
    );
    assert_ne!(image.pixel(0, 0), [12, 14, 20, 255]);
}

#[test]
fn uploads_again_without_new_textures_when_bounds_stay() {
    let (device, queue) =
        antwika_render_wgpu::headless().expect("a GPU or a software Vulkan driver");
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = antwika_render_wgpu::Renderer::new(
        device.clone(),
        queue,
        format,
        &tileset(),
        &atlas(),
        BACKGROUND,
    );
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    renderer.upload(bounds, &[key(1)]);
    renderer.upload(bounds, &[key(2)]);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    renderer.draw(
        &target.create_view(&Default::default()),
        &Camera {
            center: (0.5, 0.5),
            zoom: 4.0,
        },
        (4, 4),
    );
}

#[test]
fn decodes_only_rgba_pngs() {
    assert!(Image::from_png(b"nope").is_err());
    let mut gray = Vec::new();
    let mut encoder = png::Encoder::new(&mut gray, 1, 1);
    encoder.set_color(png::ColorType::Grayscale);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[0])
        .unwrap();
    assert_eq!(
        Image::from_png(&gray),
        Err("not an 8-bit RGBA image".into())
    );
    let mut whole = Vec::new();
    let mut encoder = png::Encoder::new(&mut whole, 64, 64);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(
            &(0..64 * 64 * 4)
                .map(|i| (i * 7 % 251) as u8)
                .collect::<Vec<_>>(),
        )
        .unwrap();
    assert!(Image::from_png(&whole[..whole.len() - 40]).is_err());
    assert_eq!(atlas().pixel(10_000, 0), [0; 4]);
}
