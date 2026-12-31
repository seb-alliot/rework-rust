//! What shines around a shape: its outline, blurred, laid under it.
use image::{GrayImage, imageops::blur};
use tiny_skia::{FillRule, Mask, Paint, Path, Pixmap, PixmapPaint, Shader, Transform};

use super::{Canvas, Ink};

#[derive(Clone, Copy)]
pub struct Halo {
    pub ink: Ink,
    /// How far it goes, as the blur of a shadow is told to a browser.
    pub blur: f32,
}

impl Canvas {
    /// Lays the halo of `path`, about to be filled with `paint`.
    pub(super) fn shine(&mut self, path: &Path, paint: &Paint<'_>) {
        let Some(halo) = self.halo else {
            return;
        };
        // The more a shape is seen through, the less it shines.
        let strength = match &paint.shader {
            Shader::SolidColor(color) => color.alpha(),
            _ => self.opacity as f32,
        };
        // A blur is told as twice what it spreads, and nothing shows past three times that.
        let spread = halo.blur / 2.0;
        let margin = spread * 3.0;
        let bounds = path.bounds();
        let left = (bounds.left() - margin).floor();
        let top = (bounds.top() - margin).floor();
        let width = (bounds.right() + margin - left).ceil() as u32;
        let height = (bounds.bottom() + margin - top).ceil() as u32;

        let (Some(mut shape), Some(mut light)) =
            (Mask::new(width, height), Pixmap::new(width, height))
        else {
            return;
        };
        let moved = Transform::from_translate(-left, -top);
        shape.fill_path(path, FillRule::Winding, true, moved);
        let Some(shape) = GrayImage::from_raw(width, height, shape.take()) else {
            return;
        };
        let blurred = blur(&shape, spread);
        for (point, shape) in light.pixels_mut().iter_mut().zip(blurred.pixels()) {
            *point = halo.ink.covering(shape.0[0]);
        }
        let seen = PixmapPaint {
            opacity: strength,
            ..PixmapPaint::default()
        };
        let (left, top) = (left as i32, top as i32);
        let usual = Transform::identity();
        self.pixels
            .draw_pixmap(left, top, light.as_ref(), &seen, usual, None);
    }
}
