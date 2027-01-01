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
}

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
        }
    }

    /// The tile coordinates under a pixel.
    #[must_use]
    pub fn world_at(&self, pixel: (f32, f32), screen: (f32, f32)) -> (f32, f32) {
        (
            self.center.0 + (pixel.0 - screen.0 / 2.0) / self.zoom,
            self.center.1 + (pixel.1 - screen.1 / 2.0) / self.zoom,
        )
    }

    /// Moves the view by a drag of `delta` pixels.
    pub fn pan(&mut self, delta: (f32, f32)) {
        self.center.0 -= delta.0 / self.zoom;
        self.center.1 -= delta.1 / self.zoom;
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
}
