//! Draws keys on a real (or software) GPU and reads the pixels back.

use antwika_render_wgpu::camera::Camera;
use antwika_render_wgpu::iso::{Lit, parse_isometric};
use antwika_render_wgpu::overlay::Overlay;
use antwika_render_wgpu::scene::{Bounds, Sprite};
use antwika_render_wgpu::tileset::parse_tileset;
use antwika_render_wgpu::{Cut, Image, Layers, Slice, flags, key, render_offscreen};

const BACKGROUND: (u8, u8, u8) = (12, 14, 20);

fn tileset() -> antwika_render_wgpu::tileset::Tileset {
    parse_tileset(include_str!("data/tiles.ron")).unwrap()
}

fn atlas() -> Image {
    Image::from_png(include_bytes!("data/tiles.png")).unwrap()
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
    render_offscreen(
        &tileset,
        &atlas(),
        BACKGROUND,
        bounds,
        Layers {
            keys: &[keys.to_vec()],
            sprites: &[],
            pictures: &[],
            decals: (&Overlay::default(), 0),
            overlay: &Overlay::default(),
            cut: None,
            iso: None,
        },
        &camera,
        size,
    )
    .expect("a GPU or a software Vulkan driver")
}

/// One test at a time on the GPU: the software Vulkan driver the tests
/// run on without a GPU crashes, now and then, with devices made on
/// several threads at once.
fn gpu() -> std::sync::MutexGuard<'static, ()> {
    static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());
    GPU.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[test]
fn zoomed_in_pixels_come_from_the_atlas() {
    let _gpu = gpu();
    let segment_on = key(tileset().index("segment-on").unwrap());
    // 16 pixels a tile: the 32 by 16 image is exactly the two tiles.
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
            turned: false,
        },
        (32, 16),
        segment_on,
    );
    let atlas = atlas();
    // Inner pixels, away from the rounded corners.
    assert_eq!(image.pixel(8, 8), atlas.pixel(3 * 16 + 8, 8));
    assert_eq!(image.pixel(24, 8), atlas.pixel(4 * 16 + 8, 8));
    // A transparent corner shows the background.
    assert_eq!(image.pixel(0, 0), [12, 14, 20, 255]);
}

#[test]
fn flags_and_empty_tiles_change_what_is_drawn() {
    let _gpu = gpu();
    let tileset = tileset();
    let mut hidden = key(tileset.index("segment-on").unwrap());
    hidden[3] = flags::EMPTY;
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
            turned: false,
        },
        (32, 16),
        hidden,
    );
    assert_eq!(image.pixel(24, 8), [12, 14, 20, 255]);
    let mut turned = key(tileset.index("nand-on").unwrap());
    turned[3] = flags::FLIP_X | flags::FLIP_Y | flags::ROTATE;
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 16.0,
            turned: false,
        },
        (32, 16),
        turned,
    );
    assert_ne!(image.pixel(24, 8), [12, 14, 20, 255]);
}

#[test]
fn zoomed_out_tiles_are_their_average_color() {
    let _gpu = gpu();
    let tileset = tileset();
    let segment_on = key(tileset.index("segment-on").unwrap());
    // One pixel a tile.
    let image = draw(
        Camera {
            center: (11.0, 20.5),
            zoom: 1.0,
            turned: false,
        },
        (2, 1),
        segment_on,
    );
    let (r, g, b, a) = tileset.tiles[4].color;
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
            turned: false,
        },
        (1, 1),
        segment_on,
    );
    assert_ne!(image.pixel(0, 0), [12, 14, 20, 255]);
}

#[test]
fn uploads_again_without_new_textures_when_bounds_stay() {
    let _gpu = gpu();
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
    renderer.upload(bounds, &[vec![key(1)]]);
    renderer.upload(bounds, &[vec![key(2)]]);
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
    let camera = Camera {
        center: (0.5, 0.5),
        zoom: 4.0,
        turned: false,
    };
    let view = target.create_view(&Default::default());
    // Sprites take a buffer, made again only when more of them come.
    let sprite = Sprite {
        tile: 1,
        from: (0.0, 0.0),
        to: (0.0, 0.0),
        scale: 1.0,
        offset: (0.0, 0.0),
        hop: (0.0, 0.0),
    };
    let none = Overlay::default();
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[], 1.0),
        (&none, 0),
        (&none, None),
    );
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[vec![sprite; 3]], 1.0),
        (&none, 0),
        (&none, None),
    );
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[vec![sprite]], 1.0),
        (&none, 0),
        (&none, None),
    );
    // So does the overlay.
    let mut some = Overlay::default();
    some.fill((0.0, 0.0), (1.0, 1.0), [255; 4]);
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[], 1.0),
        (&none, 0),
        (&some, None),
    );
    some.text((0.0, 0.0), 1.0, [255; 4], "more and more");
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[], 1.0),
        (&none, 0),
        (&some, None),
    );
    renderer.draw(
        &view,
        &camera,
        (4, 4),
        (&[], 1.0),
        (&none, 0),
        (&some, None),
    );
}

/// A frame of one grey, cut across the middle from the left to the right.
#[test]
fn a_frame_cut_in_two_is_slid_apart_with_white_between_and_each_side_has_its_own() {
    // D-589.
    let _gpu = gpu();
    let mut under = Overlay::default();
    under.fill((0.0, 0.0), (64.0, 64.0), [90, 90, 90, 255]);
    let [mut one, mut two, mut over] = [(); 3].map(|()| Overlay::default());
    // Each over all of it, but seen on its own side alone.
    one.fill((0.0, 0.0), (8.0, 64.0), [250, 0, 0, 255]);
    two.fill((0.0, 0.0), (8.0, 64.0), [0, 250, 0, 255]);
    over.fill((60.0, 0.0), (4.0, 64.0), [0, 0, 250, 255]);
    let drawn = |slice: Slice| {
        let layers = Layers {
            keys: &[vec![key(0)]],
            sprites: &[],
            pictures: &[],
            decals: (&Overlay::default(), 0),
            overlay: &under,
            cut: Some(Cut {
                slice,
                marks: [&one, &two, &over],
            }),
            iso: None,
        };
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let camera = Camera {
            center: (0.5, 0.5),
            zoom: 16.0,
            turned: false,
        };
        render_offscreen(
            &tileset(),
            &atlas(),
            BACKGROUND,
            bounds,
            layers,
            &camera,
            (64, 64),
        )
        .unwrap()
    };
    let colors = [[[0, 0, 200], [0, 0, 100]], [[200, 100, 0], [100, 50, 0]]];
    let slice = Slice {
        slid: 20.0,
        gap: 4.0,
        colors,
        ..Slice::default()
    };
    let image = drawn(slice);
    // White between; the upper half slid to the left, the lower to the right, dark
    // where neither is now.
    assert_eq!(image.pixel(30, 32), [255; 4]);
    assert_eq!(image.pixel(30, 10), [90, 90, 90, 255]);
    assert!(image.pixel(54, 10)[0] < 60 && image.pixel(12, 54)[0] < 60);
    assert_eq!(image.pixel(54, 54), [90, 90, 90, 255]);
    // What is over each side is seen on that alone, and what is over all on both.
    assert_eq!(image.pixel(3, 10), [250, 0, 0, 255]);
    assert_eq!(image.pixel(3, 54), [0, 250, 0, 255]);
    assert_eq!((image.pixel(62, 10)[2], image.pixel(62, 54)[2]), (250, 250));
    // The fields come in from the edges, each in its colour, till they are there.
    let half = drawn(Slice {
        field: 0.4,
        ..slice
    });
    assert!(half.pixel(30, 1)[2] > 80 && half.pixel(30, 24)[0] == 90);
    let whole = drawn(Slice {
        field: 1.0,
        ..slice
    });
    assert!(whole.pixel(30, 24)[2] > 150 && whole.pixel(30, 40)[0] > 150);
    // The blade, before it parts; and all of it white, as it strikes.
    let blade = drawn(Slice {
        blade: 1.0,
        wide: 6.0,
        ..Slice::default()
    });
    assert_eq!(
        (blade.pixel(32, 33), blade.pixel(32, 50)[0]),
        ([255; 4], 90)
    );
    assert_eq!(
        drawn(Slice {
            flash: 1.0,
            ..slice
        })
        .pixel(30, 10),
        [255; 4]
    );
}

#[test]
fn the_overlay_draws_boxes_and_text_over_the_world_in_screen_pixels() {
    let _gpu = gpu();
    let tileset = tileset();
    let mut overlay = Overlay::default();
    // A half-clear red box over the left half; a white `I` at (20, 0),
    // twice size: its top bar runs from x 22 to 31, rows 0 and 1.
    overlay.fill((0.0, 0.0), (16.0, 16.0), [255, 0, 0, 255]);
    overlay.text((20.0, 0.0), 2.0, [255, 255, 255, 255], "I");
    let image = render_offscreen(
        &tileset,
        &atlas(),
        BACKGROUND,
        Bounds {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        },
        Layers {
            keys: &[vec![key(0)]],
            sprites: &[],
            pictures: &[],
            decals: (&Overlay::default(), 0),
            overlay: &overlay,
            cut: None,
            iso: None,
        },
        &Camera {
            center: (0.5, 0.5),
            zoom: 16.0,
            turned: false,
        },
        (32, 16),
    )
    .unwrap();
    assert_eq!(image.pixel(4, 4), [255, 0, 0, 255]);
    assert_eq!(image.pixel(25, 0), [255, 255, 255, 255]);
    assert_eq!(
        &image.pixel(20, 0)[..3],
        &[BACKGROUND.0, BACKGROUND.1, BACKGROUND.2],
        "beside it"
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

#[test]
fn upper_layers_are_drawn_over_lower_ones() {
    let _gpu = gpu();
    let tileset = tileset();
    let (gate, segment) = (
        tileset.index("nand-on").unwrap(),
        tileset.index("segment-on").unwrap(),
    );
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    };
    let camera = Camera {
        center: (0.5, 0.5),
        zoom: 16.0,
        turned: false,
    };
    let layers = [vec![key(gate)], vec![key(segment)]];
    let image = render_offscreen(
        &tileset,
        &atlas(),
        BACKGROUND,
        bounds,
        Layers {
            keys: &layers,
            sprites: &[],
            pictures: &[],
            decals: (&Overlay::default(), 0),
            overlay: &Overlay::default(),
            cut: None,
            iso: None,
        },
        &camera,
        (16, 16),
    )
    .expect("a GPU or a software Vulkan driver");
    let atlas = atlas();
    let at = |index: u16, x: u32, y: u32| atlas.pixel(u32::from(index) * 16 + x, y);
    let pixels = (0..16).flat_map(|y| (0..16).map(move |x| (x, y)));
    // Where the segment is solid it hides the gate; where it is clear
    // the gate shows.
    let (x, y) = pixels
        .clone()
        .find(|&(x, y)| at(segment, x, y)[3] == 255)
        .unwrap();
    assert_eq!(image.pixel(x, y), at(segment, x, y));
    let (x, y) = pixels
        .clone()
        .find(|&(x, y)| at(segment, x, y)[3] == 0 && at(gate, x, y)[3] == 255)
        .unwrap();
    assert_eq!(image.pixel(x, y), at(gate, x, y));
}

/// A segment drawn on a 2 by 1 field, 16 pixels a tile, by the given
/// layers and sprites.
fn field(layers: &[Vec<[u8; 4]>], sprites: &[Vec<Sprite>], zoom: f32) -> Image {
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    let camera = Camera {
        center: (1.0, 0.5),
        zoom,
        turned: false,
    };
    let size = (2 * zoom as u32, zoom as u32);
    render_offscreen(
        &tileset(),
        &atlas(),
        BACKGROUND,
        bounds,
        Layers {
            keys: layers,
            sprites,
            pictures: &[],
            decals: (&Overlay::default(), 0),
            overlay: &Overlay::default(),
            cut: None,
            iso: None,
        },
        &camera,
        size,
    )
    .expect("a GPU or a software Vulkan driver")
}

#[test]
fn sprites_draw_like_the_grid_and_between_its_tiles() {
    let _gpu = gpu();
    let tileset = tileset();
    let (segment, gate) = (
        tileset.index("segment-on").unwrap(),
        tileset.index("nand-on").unwrap(),
    );
    let empty = vec![key(0); 2];
    let sprite = |tile, x| Sprite {
        tile,
        from: (x, 0.0),
        to: (x, 0.0),
        scale: 1.0,
        offset: (0.0, 0.0),
        hop: (0.0, 0.0),
    };
    // On a whole tile, a sprite is what the grid draws.
    let grid = field(&[vec![key(segment), key(0)]], &[], 16.0);
    let drawn = field(
        std::slice::from_ref(&empty),
        &[vec![sprite(segment, 0.0)]],
        16.0,
    );
    assert_eq!(drawn, grid);
    // Half a tile on, it is drawn half a tile on.
    let half = field(
        std::slice::from_ref(&empty),
        &[vec![sprite(segment, 0.5)]],
        16.0,
    );
    let atlas = atlas();
    let at = |index: u16, x: u32, y: u32| atlas.pixel(u32::from(index) * 16 + x, y);
    for (x, y) in [(3, 8), (8, 8), (12, 4)] {
        assert_eq!(half.pixel(8 + x, y), at(segment, x, y), "({x}, {y})");
    }
    // Zoomed out, it is its tile's average color, as on the grid.
    let far = field(
        std::slice::from_ref(&empty),
        &[vec![sprite(segment, 0.0)]],
        1.0,
    );
    let grid = field(&[vec![key(segment), key(0)]], &[], 1.0);
    assert_eq!(far.pixel(0, 0), grid.pixel(0, 0));
    // A sprite on the lower layer is under the upper layer's tiles.
    let under = field(
        &[empty.clone(), vec![key(gate), key(0)]],
        &[vec![sprite(segment, 0.0)], Vec::new()],
        16.0,
    );
    let (x, y) = (0..16)
        .flat_map(|y| (0..16).map(move |x| (x, y)))
        .find(|&(x, y)| at(gate, x, y)[3] == 255 && at(segment, x, y)[3] == 255)
        .unwrap();
    assert_eq!(under.pixel(x, y), at(gate, x, y));
}

#[test]
fn a_creature_is_drawn_from_its_own_picture_and_far_off_in_its_colour() {
    let _gpu = gpu();
    let tile = antwika_render_wgpu::figure::cells::FIGURE | 17;
    // Its picture red, but for its left half, which is clear, blue at its
    // middle.
    let pixel = |at: usize| match (at % 64, at / 64) {
        (32, 40) => [0, 0, 255, 255],
        (0..32, _) => [0; 4],
        _ => [255, 0, 0, 255],
    };
    let picture: Vec<u8> = (0..64 * 64).flat_map(pixel).collect();
    let sprite = Sprite {
        tile,
        from: (0.0, 0.0),
        to: (0.0, 0.0),
        scale: 2.0,
        offset: (0.0, 0.0),
        hop: (0.0, 0.0),
    };
    let draw = |zoom: f32, sprites: &[Vec<Sprite>], overlay: &Overlay| {
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        };
        let camera = Camera {
            center: (1.0, 1.0),
            zoom,
            turned: false,
        };
        let layers = Layers {
            keys: &[vec![key(0); 4]],
            sprites,
            pictures: &[(tile, picture.clone())],
            decals: (&Overlay::default(), 0),
            overlay,
            cut: None,
            iso: None,
        };
        let (atlas, size) = (atlas(), (2 * zoom as u32, 2 * zoom as u32));
        render_offscreen(
            &tileset(),
            &atlas,
            BACKGROUND,
            bounds,
            layers,
            &camera,
            size,
        )
        .expect("a GPU or a software Vulkan driver")
    };
    let none = Overlay::default();
    let (ground, red) = ([12, 14, 20, 255], [255, 0, 0, 255]);
    let near = draw(32.0, &[vec![sprite]], &none);
    assert_eq!([near.pixel(8, 8), near.pixel(40, 8)], [ground, red]);
    assert_eq!(near.pixel(32, 40), [0, 0, 255, 255]);
    let far = draw(1.0, &[vec![sprite]], &none);
    assert!((0..4).any(|at| far.pixel(at % 2, at / 2) == [0, 0, 255, 255]));
    assert!((0..4).all(|at| far.pixel(at % 2, at / 2) != red));
    // And in a box over the world, as a tile is.
    let mut overlay = Overlay::default();
    overlay.icon((0.0, 0.0), (64.0, 64.0), tile);
    let boxed = draw(32.0, &[], &overlay);
    assert_eq!([boxed.pixel(8, 8), boxed.pixel(40, 8)], [ground, red]);
}

#[test]
fn what_lies_on_the_floor_is_over_the_ground_and_under_who_stands_there() {
    // D-573.
    let _gpu = gpu();
    let tileset = tileset();
    let gate = tileset.index("nand-on").unwrap();
    let mut blood = Overlay::default();
    blood.fill((0.0, 0.0), (32.0, 16.0), [200, 0, 0, 255]);
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 2,
        height: 1,
    };
    let camera = Camera {
        center: (1.0, 0.5),
        zoom: 16.0,
        turned: false,
    };
    let draw = |floor: usize| {
        let layers = Layers {
            // A gate on the ground to the left, and one standing to the right.
            keys: &[vec![key(gate), key(0)], vec![key(0), key(gate)]],
            sprites: &[],
            pictures: &[],
            decals: (&blood, floor),
            overlay: &Overlay::default(),
            cut: None,
            iso: None,
        };
        let atlas = atlas();
        render_offscreen(
            &tileset,
            &atlas,
            BACKGROUND,
            bounds,
            layers,
            &camera,
            (32, 16),
        )
        .expect("a GPU or a software Vulkan driver")
    };
    let red = |image: &Image, x: u32| {
        let [r, g, b, _] = image.pixel(x, 8);
        r > 150 && g < 20 && b < 20
    };
    let under = draw(1);
    assert!(red(&under, 8) && !red(&under, 24));
    // With nobody to be under, over all there is.
    let over = draw(2);
    assert!(red(&over, 8) && red(&over, 24));
}

/// Pictures of 32 by 32 pixels side by side, each all of a colour, as an atlas.
fn squares(colors: &[[u8; 4]]) -> Image {
    let wide = colors.len() * 32;
    let pixel = |at: usize| colors[at % wide / 32];
    Image {
        width: wide as u32,
        height: 32,
        rgba: (0..wide * 32).flat_map(pixel).collect(),
    }
}

#[test]
fn turned_the_ground_lies_slanting_with_blocks_and_what_stands_on_it() {
    // D-597.
    let _gpu = gpu();
    let (grey, green, blue) = ([90, 90, 90, 255], [20, 200, 20, 255], [20, 20, 220, 255]);
    let (top, side, red) = ([200, 200, 0, 255], [0, 200, 200, 255], [220, 20, 20, 255]);
    let tile = |name: &str| format!("(name: \"{name}\", color: (9, 9, 9, 255)),");
    let names = ["none", "ground", "block", "stands", "over"]
        .map(tile)
        .concat();
    let tileset = parse_tileset(&format!(
        "(tile_size: 32, columns: 5, image: \"\", tiles: [{names}])"
    ))
    .unwrap();
    let atlas = squares(&[[0; 4], grey, [1, 1, 1, 255], blue, green]);
    let mut own = squares(&[top, side, red]);
    // The view's own atlas is 64 tiles across.
    let row = |at: usize| own.rgba[at * 96 * 4..][..96 * 4].to_vec();
    let rows: Vec<u8> = (0..32)
        .flat_map(|at| {
            let mut row = row(at);
            row.resize(2048 * 4, 0);
            row
        })
        .collect();
    own = Image {
        width: 2048,
        height: 32,
        rgba: rows,
    };
    let set = parse_isometric(
        "(image: \"\", tiles: {2: (flat: Some(0), face: Some(1)), 3: (stands: Some((64, 0, 10, 30, 5, 28))), 4: (over: true)})",
    )
    .unwrap();
    // Seven tiles a side of ground, a block in the middle of it, one that stands to
    // the south west, and something said at the top.
    let mut ground = vec![key(1); 49];
    ground[24] = key(2);
    let mut things = vec![key(0); 49];
    things[5 * 7 + 1] = key(3);
    things[0] = key(4);
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: 7,
        height: 7,
    };
    let camera = Camera {
        center: (3.5, 3.5),
        zoom: 32.0,
        turned: true,
    };
    let size = (360, 240);
    let screen = (360.0, 240.0);
    // Something lies on the floor, under who stands there.
    let mut lies = Overlay::default();
    let (x, y) = camera.pixel((1.5, 5.5), 0.0, screen);
    lies.fill((x - 20.0, y - 1.0), (40.0, 2.0), [255, 255, 255, 255]);
    let none = Overlay::default();
    let under = std::cell::Cell::new(&none);
    let drawn = |lit: &Lit| {
        render_offscreen(
            &tileset,
            &atlas,
            BACKGROUND,
            bounds,
            Layers {
                keys: &[ground.clone(), things.clone()],
                sprites: &[],
                pictures: &[],
                decals: (under.get(), 0),
                overlay: &Overlay::default(),
                cut: None,
                iso: Some((&set, &own, lit)),
            },
            &camera,
            size,
        )
        .unwrap()
    };
    let day = drawn(&Lit::default());
    let near = |a: [u8; 4], b: [u8; 4]| (0..3).all(|at| a[at].abs_diff(b[at]) < 4);
    let at = |image: &Image, place: (f32, f32), up: f32| {
        let (x, y) = camera.pixel(place, up, screen);
        image.pixel(x as u32, y as u32)
    };
    // A corner of the picture is past the ground, which is a diamond.
    assert!(near(day.pixel(2, 2), [12, 14, 20, 255]));
    assert!(near(at(&day, (0.6, 3.5), 0.0), grey) && near(at(&day, (3.5, 6.4), 0.0), grey));
    // The block: its top as high as it is, and its two sides, the eastern in shade.
    assert!(near(at(&day, (3.5, 3.5), 15.0 / 32.0), top));
    assert!(near(at(&day, (3.5, 4.0), 0.25), side));
    let east = at(&day, (4.0, 3.5), 0.25);
    assert!(near([0, 0, 0, 0], [east[0], 0, 0, 0]) && east[1] < 180 && east[1] > 100);
    // What stands, over what is behind it, and its shadow beside it on the ground.
    assert!(near(at(&day, (1.5, 5.5), 0.5), red));
    let shadow = at(&day, (1.5 + 0.55 * 0.6, 5.5 - 0.2 * 0.6), 0.0);
    assert!(
        shadow[0] < 85 && shadow[0] > 40 && !near(shadow, grey),
        "{shadow:?}"
    );
    // What is over it all is as it is from above, where it is.
    assert!(near(at(&day, (0.5, 0.5), 0.0), green));
    under.set(&lies);
    let stained = drawn(&Lit::default());
    under.set(&none);
    let foot = (x as u32, y as u32);
    assert!(near(stained.pixel(foot.0 - 15, foot.1), [255; 4]));
    assert!(near(stained.pixel(foot.0, foot.1 - 3), red));
    // In the dark it is dark but by a light, whose shadows fall away from it.
    let lit = Lit {
        lights: vec![((1.0, 3.0), 4)],
        dark: Some(220),
    };
    let night = drawn(&lit);
    let (by, far) = (at(&night, (1.5, 3.2), 0.0), at(&night, (6.5, 0.6), 0.0));
    assert!(by[0] >= grey[0] && far[0] < 50, "{by:?} {far:?}");
    assert!(near(at(&night, (0.5, 0.5), 0.0), green));
    assert!(night.pixel(2, 2)[0] < 30);
    let behind = at(&night, (1.5, 6.3), 0.0);
    assert!(behind[0] < at(&night, (0.9, 5.3), 0.0)[0], "{behind:?}");
}
