//! The camera: where the view looks and how close (D-14). Presentation
//! only, so it uses floats.

use crate::scene::Bounds;

/// The fewest pixels a tile may take: zoomed out to see vast areas.
pub const MIN_ZOOM: f32 = 1.0 / 64.0;
/// The most: zoomed in to see a gate's pixels.
pub const MAX_ZOOM: f32 = 256.0;

/// A camera: the tile at the center of the screen and the pixels per
/// tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The tile coordinates at the screen's center.
    pub center: (f32, f32),
    /// Pixels per tile.
    pub zoom: f32,
    /// Whether it sees the world isometric (D-597): an eighth turned and from above,
    /// what is east to the lower right and what is south to the lower left.
    pub turned: bool,
}

/// Of the isometric view, how far across the picture a tile east goes, and how far
/// down; and how far up it what is a tile high.
pub const ACROSS: f32 = std::f32::consts::FRAC_1_SQRT_2;
pub const DOWN: f32 = 0.408_248_3;
pub const UP: f32 = 0.816_496_6;
/// How high one that stands on a tile is, in tiles.
const TALL: f32 = 0.9;

impl Camera {
    /// A camera that shows all of `bounds` on a screen of `screen`
    /// pixels.
    #[must_use]
    pub fn fit(bounds: Bounds, screen: (f32, f32)) -> Self {
        let (width, height) = (tiles(bounds.width), tiles(bounds.height));
        let zoom = (screen.0 / width).min(screen.1 / height) * 0.95;
        Self {
            center: (tile(bounds.x) + width / 2.0, tile(bounds.y) + height / 2.0),
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            turned: false,
        }
    }

    /// It seeing the world isometric, or not (D-597), as close as shows about as much.
    #[must_use]
    pub fn turned(self, turned: bool) -> Self {
        Self { turned, ..self }
    }

    /// The pixel of the tile coordinates `at`, `up` tiles above the ground.
    #[must_use]
    pub fn pixel(&self, at: (f32, f32), up: f32, screen: (f32, f32)) -> (f32, f32) {
        let (x, y) = (at.0 - self.center.0, at.1 - self.center.1);
        let (x, y) = if self.turned {
            ((x - y) * ACROSS, (x + y) * DOWN - up * UP)
        } else {
            (x, y - up)
        };
        (
            x * self.zoom + screen.0 / 2.0,
            y * self.zoom + screen.1 / 2.0,
        )
    }

    /// The pixel of the top left corner of a box of a tile's size on the tile whose
    /// corner is at `at`: the tile itself, or round its middle if the view is turned.
    #[must_use]
    pub fn boxed(&self, at: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
        if !self.turned {
            return self.pixel(at, 0.0, screen);
        }
        let (x, y) = self.pixel((at.0 + 0.5, at.1 + 0.5), 0.0, screen);
        (x - self.zoom / 2.0, y - self.zoom / 2.0)
    }

    /// The pixel in the middle of the tile whose corner is at `at`, `down` tiles down
    /// the picture from that corner; if the view is turned, as far over or under what
    /// stands there.
    #[must_use]
    pub fn on(&self, at: (f32, f32), down: f32, screen: (f32, f32)) -> (f32, f32) {
        if self.turned {
            self.pixel((at.0 + 0.5, at.1 + 0.5), TALL - down, screen)
        } else {
            self.pixel((at.0 + 0.5, at.1 + down), 0.0, screen)
        }
    }

    /// How far on the ground `delta` pixels are, in tiles.
    fn ground(&self, delta: (f32, f32)) -> (f32, f32) {
        let (x, y) = (delta.0 / self.zoom, delta.1 / self.zoom);
        if self.turned {
            let (across, down) = (x / ACROSS / 2.0, y / DOWN / 2.0);
            (down + across, down - across)
        } else {
            (x, y)
        }
    }

    /// The tile coordinates under a pixel.
    #[must_use]
    pub fn world_at(&self, pixel: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
        let off = self.ground((pixel.0 - screen.0 / 2.0, pixel.1 - screen.1 / 2.0));
        (self.center.0 + off.0, self.center.1 + off.1)
    }

    /// The tile coordinates of what is so many tiles `up` under a pixel, if the view is
    /// turned (D-597); else what is on the ground there.
    #[must_use]
    pub fn world_over(&self, pixel: (f32, f32), up: f32, screen: (f32, f32)) -> (f32, f32) {
        let down = if self.turned {
            up * UP * self.zoom
        } else {
            0.0
        };
        self.world_at((pixel.0, pixel.1 + down), screen)
    }

    /// Moves the view by a drag of `delta` pixels.
    pub fn pan(&mut self, delta: (f32, f32)) {
        let off = self.ground(delta);
        self.center.0 -= off.0;
        self.center.1 -= off.1;
    }

    /// Zooms by `factor`, keeping the tile under `pixel` where it is.
    pub fn zoom_at(&mut self, factor: f32, pixel: (f32, f32), screen: (f32, f32)) {
        let before = self.world_at(pixel, screen);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        let after = self.world_at(pixel, screen);
        self.center.0 += before.0 - after.0;
        self.center.1 += before.1 - after.1;
    }
}

fn tiles(count: u32) -> f32 {
    f32::from(u16::try_from(count.max(1)).unwrap_or(u16::MAX))
}

fn tile(value: i32) -> f32 {
    f32::from(i16::try_from(value).unwrap_or(if value < 0 { i16::MIN } else { i16::MAX }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_the_bounds_on_screen() {
        let camera = Camera::fit(
            Bounds {
                x: -10,
                y: 0,
                width: 20,
                height: 10,
            },
            (200.0, 200.0),
        );
        assert_eq!(camera.center, (0.0, 5.0));
        assert!((camera.zoom - 9.5).abs() < 1e-4);
        let far = Camera::fit(
            Bounds {
                x: 100_000,
                y: -100_000,
                width: 1,
                height: 1,
            },
            (1.0, 1.0),
        );
        assert_eq!(far.center, (32767.5, -32767.5));
    }

    #[test]
    fn pans_and_zooms_about_the_cursor() {
        let screen = (100.0, 100.0);
        let mut camera = Camera {
            center: (0.0, 0.0),
            zoom: 10.0,
            turned: false,
        };
        camera.pan((10.0, -20.0));
        assert_eq!(camera.center, (-1.0, 2.0));
        let under = camera.world_at((80.0, 30.0), screen);
        camera.zoom_at(2.0, (80.0, 30.0), screen);
        let after = camera.world_at((80.0, 30.0), screen);
        assert!((under.0 - after.0).abs() < 1e-4 && (under.1 - after.1).abs() < 1e-4);
        camera.zoom_at(1e9, (0.0, 0.0), screen);
        assert_eq!(camera.zoom, MAX_ZOOM);
        camera.zoom_at(1e-9, (0.0, 0.0), screen);
        assert_eq!(camera.zoom, MIN_ZOOM);
    }

    #[test]
    fn turned_it_sees_the_world_isometric_and_finds_its_way_back() {
        // D-597.
        let screen = (200.0, 100.0);
        let mut camera = Camera {
            center: (10.0, 20.0),
            zoom: 32.0,
            turned: false,
        };
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1) < 0.01;
        // From above, all is as it was.
        assert!(near(camera.pixel((11.0, 21.0), 0.5, screen), (132.0, 66.0)));
        assert!(near(camera.boxed((11.0, 21.0), screen), (132.0, 82.0)));
        assert!(near(camera.on((11.0, 21.0), 1.0, screen), (148.0, 114.0)));
        let down = camera.world_over((132.0, 82.0), 0.5, screen);
        assert!(near(down, (11.0, 21.0)));
        camera = camera.turned(true);
        // East is down to the right, south down to the left, and up is up.
        let east = camera.pixel((11.0, 20.0), 0.0, screen);
        let south = camera.pixel((10.0, 21.0), 0.0, screen);
        assert!(near(east, (122.63, 63.06)) && near(south, (77.37, 63.06)));
        assert!(near(
            camera.pixel((10.0, 20.0), 1.0, screen),
            (100.0, 23.87)
        ));
        // What is drawn round a tile is round its middle; and over who stands there.
        let middle = camera.pixel((11.5, 20.5), 0.0, screen);
        let boxed = camera.boxed((11.0, 20.0), screen);
        assert!(near(boxed, (middle.0 - 16.0, middle.1 - 16.0)));
        assert!(camera.on((11.0, 20.0), 0.0, screen).1 < middle.1 - 20.0);
        // And a pixel is the place it shows, on the ground or over it.
        for at in [(3.0, 30.0), (10.0, 20.0), (14.5, 18.25)] {
            let pixel = camera.pixel(at, 0.0, screen);
            assert!(near(camera.world_at(pixel, screen), at));
            let over = camera.pixel(at, 0.7, screen);
            assert!(near(camera.world_over(over, 0.7, screen), at));
        }
        // A drag moves the ground with the pointer, and a zoom keeps what is there.
        let under = camera.world_at((50.0, 40.0), screen);
        camera.pan((20.0, -10.0));
        assert!(near(camera.world_at((70.0, 30.0), screen), under));
        camera.zoom_at(2.0, (70.0, 30.0), screen);
        assert!(near(camera.world_at((70.0, 30.0), screen), under));
    }
}
