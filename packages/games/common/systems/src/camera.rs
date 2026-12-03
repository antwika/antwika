//! The view following a body.

use antwika_abi::kernel::{CpuKernel, Kernel};
use antwika_domain::fixed_point::Fx;
use common_components::{Body, View};

/// The camera kernel. Settings: the `view`'s width, how far into it the
/// followed body is kept (`lead`), and the `width` of what can be seen.
pub struct Camera;

antwika_abi::reads! {
    /// The components `camera` reads.
    pub struct CameraReads {
        follow: crate::Follow,
        body: crate::Body,
    }
}

antwika_abi::writes! {
    /// The components `camera` writes.
    pub struct CameraWrites {
        view: crate::View,
    }
}

impl CpuKernel for Camera {
    fn run(kernel: &mut Kernel<'_>) -> Result<(), u32> {
        let reading = CameraReads::of(kernel);
        let setting = |key, default| i32::try_from(kernel.setting(key, default)).unwrap_or(0);
        let (view, lead, width) = (
            setting("view", 32),
            setting("lead", 10),
            setting("width", 32),
        );
        let (follows, bodies) = (reading.follow, reading.body);
        let followed = follows
            .slots
            .iter()
            .find_map(|&slot| bodies.get(slot))
            .map(Body::read);
        let Some(CameraWrites { view: views, .. }) = CameraWrites::of(kernel) else {
            return Err(1);
        };
        for (_, value) in views.entries() {
            let mut shown = View::read(value);
            followed.into_iter().for_each(|body| {
                let middle = body
                    .x
                    .saturating_add(body.w.saturating_div(Fx::from_int(2)))
                    .floor();
                shown.x = middle
                    .saturating_sub(lead)
                    .min(width.saturating_sub(view))
                    .max(0);
            });
            shown.write(value);
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::as_conversions)]
mod tests {
    use super::*;
    use crate::testing::system;
    use antwika_test_kit::{column, run_system};
    use common_components::Follow;
    use std::collections::BTreeMap;

    #[test]
    fn keeps_the_followed_body_in_view_within_the_level() {
        let system = system("camera");
        assert!(run_system(system.as_ref(), &[], &mut [], 0, &BTreeMap::new()).is_err());
        let at = |x| {
            Body {
                x: Fx::from_int(x),
                y: Fx::ZERO,
                w: Fx::ONE,
                h: Fx::ONE,
            }
            .to_words()
        };
        let config = BTreeMap::from([
            ("view".to_string(), 10),
            ("lead".to_string(), 3),
            ("width".to_string(), 40),
        ]);
        let view = |x: i32, follow: bool| {
            let followed: &[(u32, &[u32])] = if follow { &[(1, &[])] } else { &[] };
            let reads = [
                column(Follow::WORDS as u32, followed),
                column(Body::WORDS as u32, &[(1, &at(x))]),
            ];
            let mut writes = [column(View::WORDS as u32, &[(0, &[5, 0])])];
            run_system(system.as_ref(), &reads, &mut writes, 2, &config).unwrap();
            View::read(writes[0].get(0).unwrap()).x
        };
        assert_eq!(view(20, true), 17);
        assert_eq!(view(1, true), 0, "not before the start");
        assert_eq!(view(39, true), 30, "nor past the end");
        assert_eq!(view(20, false), 5, "nothing followed, nothing moves");
    }
}
